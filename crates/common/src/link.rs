//! A message link that survives losing its connection.
//!
//! Messages are numbered implicitly. Each side keeps what it sent until the
//! peer acknowledges it, and after a reconnect both sides say how much they
//! received and the rest is sent again. Every message is therefore delivered
//! exactly once and in order (per lane), however often the ssh connection drops.
//!
//! Wire format: `[u32 length][u32 kind][payload]`, little endian.
use crate::sys::{cvtl, poll_fd, set_nonblock};
use std::collections::VecDeque;
use std::io;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const DATA: u32 = 0;
const ACK: u32 = 1;
const PING: u32 = 2;
const PONG: u32 = 3;
const MAGIC: &[u8; 12] = b"\x01\x02rdisk-v1\r\n";
const HELLO: usize = 12 + 16 + 8;
const MAX_FRAME: usize = 64 << 20;
const PING_EVERY: Duration = Duration::from_secs(2);
const TICK_MS: i32 = 200;

type Handler = Box<dyn Fn(Vec<u8>) + Send + Sync>;

#[derive(Default)]
struct St {
    high: VecDeque<Arc<Vec<u8>>>,
    low: VecDeque<Arc<Vec<u8>>>,
    /// Sent (or being sent) but not acknowledged. The first `cursor` were
    /// already written to the current connection.
    unacked: VecDeque<Arc<Vec<u8>>>,
    cursor: usize,
    acked: u64,
    rx_next: u64,
    rx_frames: u32,
    rx_bytes: usize,
    ack_due: bool,
    gen: u64,
    up: bool,
    ping: Option<u64>,
    pong: Option<u64>,
    last_rx: Option<Instant>,
    down_since: Option<Instant>,
    stats: Stats,
    why: String,
}

#[derive(Default, Clone, Copy, Debug)]
pub struct Stats {
    pub tx_bytes: u64,
    pub rx_bytes: u64,
    pub rtt_us: u64,
    pub connects: u64,
}

pub struct Link {
    st: Mutex<St>,
    wake: Condvar,
    handler: Handler,
    token: [u8; 16],
    /// Consider the peer dead after this much silence (client side only).
    dead_after: Option<Duration>,
    epoch: Instant,
    threads: Mutex<Vec<JoinHandle<()>>>,
}

impl Link {
    pub fn new(token: [u8; 16], dead_after: Option<Duration>, handler: Handler) -> Arc<Link> {
        Arc::new(Link {
            st: Mutex::new(St { down_since: Some(Instant::now()), ..Default::default() }),
            wake: Condvar::new(),
            handler,
            token,
            dead_after,
            epoch: Instant::now(),
            threads: Mutex::new(Vec::new()),
        })
    }

    /// Queue a message. `urgent` messages overtake queued bulk ones.
    pub fn send(&self, msg: Vec<u8>, urgent: bool) {
        let mut s = self.st.lock().unwrap();
        let idle = s.high.is_empty() && s.low.is_empty();
        let m = Arc::new(msg);
        if urgent { s.high.push_back(m) } else { s.low.push_back(m) }
        drop(s);
        if idle {
            self.wake.notify_all();
        }
    }

    pub fn is_up(&self) -> bool {
        self.st.lock().unwrap().up
    }
    /// How long the link has been down, if it is.
    pub fn down_for(&self) -> Option<Duration> {
        let s = self.st.lock().unwrap();
        if s.up { None } else { s.down_since.map(|t| t.elapsed()) }
    }
    pub fn stats(&self) -> Stats {
        self.st.lock().unwrap().stats
    }
    /// True when everything sent has been acknowledged or at least written out.
    pub fn flushed(&self) -> bool {
        let s = self.st.lock().unwrap();
        s.high.is_empty() && s.low.is_empty() && s.cursor == s.unacked.len()
    }

    /// The reason for the last loss of connection.
    pub fn why_down(&self) -> String {
        self.st.lock().unwrap().why.clone()
    }

    fn fail(&self, gen: u64, why: &str) {
        let mut s = self.st.lock().unwrap();
        if s.gen == gen && s.up {
            s.up = false;
            s.down_since = Some(Instant::now());
            s.why = why.into();
        }
        drop(s);
        self.wake.notify_all();
    }

    pub fn disconnect(&self) {
        let g = self.st.lock().unwrap().gen;
        self.fail(g, "disconnected");
    }

    /// Take over a new connection: handshake, then resume where we left off.
    pub fn attach(self: &Arc<Self>, r: OwnedFd, w: OwnedFd, timeout: Duration) -> io::Result<()> {
        // One attach at a time; also guarantees the old reader finished
        // delivering, so messages stay in order across connections.
        let mut threads = self.threads.lock().unwrap();
        self.disconnect();
        for t in threads.drain(..) {
            let _ = t.join();
        }
        set_nonblock(r.as_raw_fd())?;
        set_nonblock(w.as_raw_fd())?;
        let deadline = Instant::now() + timeout;
        let mut hello = Vec::with_capacity(HELLO);
        hello.extend_from_slice(MAGIC);
        hello.extend_from_slice(&self.token);
        hello.extend_from_slice(&self.st.lock().unwrap().rx_next.to_le_bytes());
        write_all(w.as_raw_fd(), &hello, || Instant::now() < deadline)?;
        let peer_next = read_hello(r.as_raw_fd(), &self.token, deadline)?;

        let mut s = self.st.lock().unwrap();
        let sent = s.acked + s.unacked.len() as u64;
        if peer_next < s.acked || peer_next > sent {
            return Err(io::Error::other("the other side lost its session state"));
        }
        s.ack_to(peer_next);
        s.cursor = 0;
        s.gen += 1;
        s.up = true;
        s.ping = None;
        s.pong = None;
        s.ack_due = false;
        s.rx_frames = 0;
        s.rx_bytes = 0;
        s.last_rx = Some(Instant::now());
        s.stats.connects += 1;
        let gen = s.gen;
        drop(s);

        let (a, b) = (self.clone(), self.clone());
        threads.push(thread::Builder::new().name("link-rx".into()).spawn(move || {
            let r = a.reader(r, gen);
            a.fail(gen, &format!("receiving: {}", r.err().map_or("closed".into(), |e| e.to_string())));
        })?);
        threads.push(thread::Builder::new().name("link-tx".into()).spawn(move || {
            let r = b.writer(w, gen);
            b.fail(gen, &format!("sending: {}", r.err().map_or("closed".into(), |e| e.to_string())));
        })?);
        Ok(())
    }

    /// Block until the current connection is gone.
    pub fn wait_down(&self) {
        let mut s = self.st.lock().unwrap();
        while s.up {
            s = self.wake.wait_timeout(s, Duration::from_millis(500)).unwrap().0;
        }
    }

    /// Like `wait_down`, but gives up after `max`.
    pub fn wait_down_or(&self, max: Duration) {
        let end = Instant::now() + max;
        while self.is_up() && Instant::now() < end {
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn live(&self, gen: u64) -> bool {
        let s = self.st.lock().unwrap();
        s.up && s.gen == gen && !matches!((self.dead_after, s.last_rx), (Some(d), Some(t)) if t.elapsed() > d)
    }

    fn writer(&self, fd: OwnedFd, gen: u64) -> io::Result<()> {
        let mut last_ping = Instant::now() - PING_EVERY;
        loop {
            let mut ctl: Vec<u8> = Vec::new();
            let mut batch: Vec<Arc<Vec<u8>>> = Vec::new();
            {
                let mut s = self.st.lock().unwrap();
                loop {
                    if s.gen != gen || !s.up {
                        return Ok(());
                    }
                    if self.dead_after.is_some() && last_ping.elapsed() >= PING_EVERY {
                        last_ping = Instant::now();
                        s.ping = Some(self.epoch.elapsed().as_micros() as u64);
                        s.ack_due |= s.rx_frames > 0;
                    }
                    if s.cursor < s.unacked.len() || !s.high.is_empty() || !s.low.is_empty()
                        || s.ack_due || s.ping.is_some() || s.pong.is_some() {
                        break;
                    }
                    s = self.wake.wait_timeout(s, Duration::from_millis(500)).unwrap().0;
                }
                if let Some(t) = s.ping.take() {
                    push_ctl(&mut ctl, PING, t);
                }
                if let Some(t) = s.pong.take() {
                    push_ctl(&mut ctl, PONG, t);
                    s.ack_due |= s.rx_frames > 0;
                }
                if s.ack_due || s.rx_frames >= 16 {
                    push_ctl(&mut ctl, ACK, s.rx_next);
                    s.ack_due = false;
                    s.rx_frames = 0;
                    s.rx_bytes = 0;
                }
                // Batch small messages, but keep batches short so urgent
                // messages do not wait behind bulk data.
                let mut total = 0;
                while batch.len() < 64 && total < 128 << 10 {
                    if s.cursor == s.unacked.len() {
                        let Some(m) = s.high.pop_front().or_else(|| s.low.pop_front()) else { break };
                        s.unacked.push_back(m);
                    }
                    let m = s.unacked[s.cursor].clone();
                    s.cursor += 1;
                    total += m.len() + 8;
                    batch.push(m);
                }
                s.stats.tx_bytes += (total + ctl.len()) as u64;
            }
            let heads: Vec<[u8; 8]> = batch.iter().map(|m| head(m.len(), DATA)).collect();
            let mut parts: Vec<&[u8]> = Vec::with_capacity(1 + 2 * batch.len());
            parts.push(&ctl);
            for (h, m) in heads.iter().zip(&batch) {
                parts.push(h);
                parts.push(m);
            }
            writev_all(fd.as_raw_fd(), &parts, || self.live(gen))?;
        }
    }

    fn reader(&self, fd: OwnedFd, gen: u64) -> io::Result<()> {
        let fd = fd.as_raw_fd();
        let mut buf = vec![0u8; 256 << 10];
        let (mut pos, mut end) = (0, 0);
        loop {
            while end - pos < 8 {
                buf.copy_within(pos..end, 0);
                end -= pos;
                pos = 0;
                end += self.read_some(fd, gen, buf[end..].as_mut_ptr(), buf.len() - end)?;
            }
            let len = u32::from_le_bytes(buf[pos..pos + 4].try_into().unwrap()) as usize;
            let kind = u32::from_le_bytes(buf[pos + 4..pos + 8].try_into().unwrap());
            pos += 8;
            if len > MAX_FRAME {
                return Err(io::Error::other("corrupt stream"));
            }
            let mut msg: Vec<u8> = Vec::with_capacity(len);
            let have = len.min(end - pos);
            msg.extend_from_slice(&buf[pos..pos + have]);
            pos += have;
            while msg.len() < len {
                let left = len - msg.len();
                if left >= 16 << 10 {
                    // Large message: read straight into place.
                    let n = self.read_some(fd, gen, msg.spare_capacity_mut().as_mut_ptr().cast(), left)?;
                    unsafe { msg.set_len(msg.len() + n) };
                } else {
                    pos = 0;
                    end = self.read_some(fd, gen, buf.as_mut_ptr(), buf.len())?;
                    let n = left.min(end);
                    msg.extend_from_slice(&buf[..n]);
                    pos += n;
                }
            }
            let val = || msg.get(..8).map(|b| u64::from_le_bytes(b.try_into().unwrap()));
            let mut s = self.st.lock().unwrap();
            if s.gen != gen || !s.up {
                return Ok(());
            }
            match kind {
                DATA => {
                    s.rx_next += 1;
                    s.rx_frames += 1;
                    s.rx_bytes += len;
                    if s.rx_frames >= 64 || s.rx_bytes >= 256 << 10 {
                        s.ack_due = true;
                        self.wake.notify_all();
                    }
                    drop(s);
                    (self.handler)(msg);
                }
                ACK => {
                    let v = val().ok_or_else(|| io::Error::other("corrupt stream"))?;
                    if v > s.acked + s.cursor as u64 {
                        return Err(io::Error::other("corrupt stream"));
                    }
                    s.ack_to(v);
                }
                PING => {
                    s.pong = val();
                    self.wake.notify_all();
                }
                PONG => {
                    if let Some(t) = val() {
                        s.stats.rtt_us = (self.epoch.elapsed().as_micros() as u64).saturating_sub(t);
                    }
                }
                _ => return Err(io::Error::other("corrupt stream")),
            }
        }
    }

    fn read_some(&self, fd: RawFd, gen: u64, p: *mut u8, max: usize) -> io::Result<usize> {
        loop {
            match cvtl(unsafe { libc::read(fd, p.cast(), max) }) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => {
                    let mut s = self.st.lock().unwrap();
                    s.last_rx = Some(Instant::now());
                    s.stats.rx_bytes += n as u64;
                    return Ok(n);
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    if !poll_fd(fd, libc::POLLIN, TICK_MS)? && !self.live(gen) {
                        return Err(io::ErrorKind::TimedOut.into());
                    }
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
    }
}

impl St {
    fn ack_to(&mut self, v: u64) {
        while self.acked < v && self.unacked.pop_front().is_some() {
            self.acked += 1;
            self.cursor = self.cursor.saturating_sub(1);
        }
    }
}

fn head(len: usize, kind: u32) -> [u8; 8] {
    let mut h = [0; 8];
    h[..4].copy_from_slice(&(len as u32).to_le_bytes());
    h[4..].copy_from_slice(&kind.to_le_bytes());
    h
}
fn push_ctl(v: &mut Vec<u8>, kind: u32, val: u64) {
    v.extend_from_slice(&head(8, kind));
    v.extend_from_slice(&val.to_le_bytes());
}

fn write_all(fd: RawFd, b: &[u8], ok: impl Fn() -> bool) -> io::Result<()> {
    writev_all(fd, &[b], ok)
}

fn writev_all(fd: RawFd, parts: &[&[u8]], ok: impl Fn() -> bool) -> io::Result<()> {
    let mut iov: Vec<libc::iovec> = parts
        .iter()
        .filter(|p| !p.is_empty())
        .map(|p| libc::iovec { iov_base: p.as_ptr() as *mut _, iov_len: p.len() })
        .collect();
    let mut i = 0;
    while i < iov.len() {
        let n = (iov.len() - i).min(1024) as i32;
        match cvtl(unsafe { libc::writev(fd, iov[i..].as_ptr(), n) }) {
            Ok(mut n) => {
                while i < iov.len() && n >= iov[i].iov_len {
                    n -= iov[i].iov_len;
                    i += 1;
                }
                if i < iov.len() {
                    iov[i].iov_base = unsafe { iov[i].iov_base.add(n) };
                    iov[i].iov_len -= n;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                if !poll_fd(fd, libc::POLLOUT, TICK_MS)? && !ok() {
                    return Err(io::ErrorKind::TimedOut.into());
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

/// Find the peer's hello, skipping anything a chatty shell startup file printed.
fn read_hello(fd: RawFd, token: &[u8; 16], deadline: Instant) -> io::Result<u64> {
    let mut got: Vec<u8> = Vec::new();
    loop {
        // One byte at a time: whatever follows the hello belongs to the reader.
        let mut b = [0u8];
        match cvtl(unsafe { libc::read(fd, b.as_mut_ptr().cast(), 1) }) {
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(_) => got.push(b[0]),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                poll_fd(fd, libc::POLLIN, TICK_MS)?;
                if Instant::now() > deadline {
                    return Err(io::ErrorKind::TimedOut.into());
                }
                continue;
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        }
        if got.len() >= HELLO {
            let h = &got[got.len() - HELLO..];
            if h.starts_with(MAGIC) {
                if &h[12..28] != token {
                    return Err(io::Error::other("wrong session"));
                }
                return Ok(u64::from_le_bytes(h[28..].try_into().unwrap()));
            }
            if got.len() > 256 << 10 {
                return Err(io::Error::other("no hello from the other side"));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc;

    fn pair(s: UnixStream) -> (OwnedFd, OwnedFd) {
        (s.try_clone().unwrap().into(), s.into())
    }
    fn connect(a: &Arc<Link>, b: &Arc<Link>, noise: bool) -> UnixStream {
        let (x, y) = UnixStream::pair().unwrap();
        let kill = x.try_clone().unwrap();
        if noise {
            use std::io::Write;
            (&y).write_all(b"Welcome to my .bashrc!\n\x01\x02rdisk").unwrap();
        }
        let b = b.clone();
        let t = thread::spawn(move || {
            let (r, w) = pair(y);
            b.attach(r, w, Duration::from_secs(5)).unwrap()
        });
        let (r, w) = pair(x);
        a.attach(r, w, Duration::from_secs(5)).unwrap();
        t.join().unwrap();
        kill
    }

    #[test]
    fn exactly_once_in_order_across_drops() {
        let (atx, arx) = mpsc::channel::<Vec<u8>>();
        let (btx, brx) = mpsc::channel::<Vec<u8>>();
        let a = Link::new([7; 16], Some(Duration::from_secs(10)), Box::new(move |m| atx.send(m).unwrap()));
        let b = Link::new([7; 16], None, Box::new(move |m| btx.send(m).unwrap()));
        const N: u64 = 6000;
        let send = |l: Arc<Link>| thread::spawn(move || {
            for i in 0..N {
                let mut m = i.to_le_bytes().to_vec();
                m.resize(8 + (i as usize * 7919) % 60000, i as u8);
                l.send(m, false);
                if i % 50 == 0 { thread::sleep(Duration::from_millis(3)); }
            }
        });
        let check = |rx: mpsc::Receiver<Vec<u8>>| thread::spawn(move || {
            for i in 0..N {
                let m = rx.recv_timeout(Duration::from_secs(30)).expect("message lost");
                assert_eq!(u64::from_le_bytes(m[..8].try_into().unwrap()), i);
                assert_eq!(m.len(), 8 + (i as usize * 7919) % 60000);
                assert!(m[8..].iter().all(|&x| x == i as u8));
            }
            assert!(rx.recv_timeout(Duration::from_millis(300)).is_err(), "duplicate");
        });
        let ts = [send(a.clone()), send(b.clone()), check(arx), check(brx)];
        for i in 0..12 {
            let k = connect(&a, &b, i == 0);
            thread::sleep(Duration::from_millis(20 + 7 * i));
            let _ = k.shutdown(std::net::Shutdown::Both);
        }
        let _k = connect(&a, &b, false);
        for t in ts { t.join().unwrap(); }
        assert_eq!(a.stats().connects, 13);
    }

    #[test]
    fn silent_peer_is_detected() {
        let a = Link::new([1; 16], Some(Duration::from_millis(600)), Box::new(|_| {}));
        let (x, y) = UnixStream::pair().unwrap();
        // A peer that says hello and then nothing, like a dead network.
        let mut h = MAGIC.to_vec();
        h.extend_from_slice(&[1; 16]);
        h.extend_from_slice(&0u64.to_le_bytes());
        std::io::Write::write_all(&mut &y, &h).unwrap();
        let (r, w) = pair(x);
        a.attach(r, w, Duration::from_secs(1)).unwrap();
        assert!(a.is_up());
        let t = Instant::now();
        a.wait_down();
        assert!(t.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn urgent_overtakes_bulk() {
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        let a = Link::new([2; 16], None, Box::new(|_| {}));
        let b = Link::new([2; 16], None, Box::new(move |m| tx.send(m).unwrap()));
        for _ in 0..10 { a.send(vec![0; 1000], false); }
        a.send(vec![1], true);
        let _k = connect(&a, &b, false);
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), vec![1]);
    }
}
