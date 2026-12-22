//! Shared mode, local side: stands between the kernel (/dev/fuse) and the
//! link, and hides the network latency where that is safe:
//!
//! * sequential reads are fetched ahead with a window that grows as needed;
//! * writes are acknowledged immediately and sent in the background. Errors
//!   surface at the next write, fsync or close, like on NFS;
//! * opening a small file or a directory brings its contents along.
use rd_common::fuse::{self as f, op};
use rd_common::link::Link;
use rd_common::sys::cvtl;
use std::collections::{HashMap, HashSet, VecDeque};
use std::io;
use std::os::fd::{AsRawFd, OwnedFd};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const MINE: u64 = 1 << 63;
const WIN_MIN: u64 = 256 << 10;
const CHUNK: u64 = 512 << 10;
const NEAR: u64 = 2 << 20;
const CHUNK_TTL: Duration = Duration::from_secs(5);
/// How long to believe where a file ends. Short, as someone on the other
/// machine may be appending to it (think of `tail -f`).
const EOF_TTL: Duration = Duration::from_millis(250);
const XATTR_TTL: Duration = Duration::from_secs(5);

pub struct Tuning {
    /// Largest read-ahead per file, and for all files together.
    pub window: u64,
    pub total: u64,
    /// How much written data may be on its way before writers have to wait.
    pub dirty: usize,
}

struct Chunk {
    id: u64,
    off: u64,
    len: u64,
    /// (message, where the data starts); None while it is on its way.
    data: Option<(Arc<Vec<u8>>, usize)>,
    at: Instant,
}

struct FileH {
    node: u64,
    flags: u32,
    chunks: VecDeque<Chunk>,
    waiters: Vec<(u64, f::ReadIn)>,
    end: u64,
    hits: u32,
    window: u64,
}

#[derive(Default)]
struct DirH {
    node: u64,
    buf: Vec<u8>,
    pos: usize,
    off: u64,
    eof: bool,
    waiter: Option<(u64, usize)>,
    fetch: Option<u64>,
}

enum Req {
    Pass { op: u32, node: u64 },
    Open { node: u64, flags: u32 },
    Create { flags: u32 },
    Opendir { node: u64 },
    Write { node: u64, len: usize },
    Flush { node: u64 },
    Chunk { fh: u64 },
    Dir { fh: u64 },
    /// Nobody waits for the answer.
    Ignore,
    /// The program was interrupted; undo what the answer grants us.
    Gone { op: u32 },
}

#[derive(Default)]
struct WNode {
    pending: u32,
    err: i32,
}

#[derive(Default)]
struct St {
    reqs: HashMap<u64, Req>,
    files: HashMap<u64, FileH>,
    by_node: HashMap<u64, Vec<u64>>,
    dirs: HashMap<u64, DirH>,
    writes: HashMap<u64, WNode>,
    /// Files being opened, and whether they changed since we asked.
    opening: HashMap<u64, bool>,
    no_xattrs: HashMap<u64, Instant>,
    dirty: usize,
    parked: VecDeque<(u64, u32)>,
    ra_bytes: u64,
    interrupted: HashSet<u64>,
    dead: bool,
}

/// Replies to give the kernel once the lock is released.
#[derive(Default)]
struct Out(Vec<(u64, i32, Body)>);
enum Body {
    Bytes(Vec<u8>),
    /// A whole server message, header included.
    Whole(Vec<u8>),
    Slices(Vec<(Arc<Vec<u8>>, usize, usize)>),
}
impl Out {
    fn err(&mut self, unique: u64, e: i32) {
        self.0.push((unique, e, Body::Bytes(vec![])));
    }
    fn ok(&mut self, unique: u64, b: Vec<u8>) {
        self.0.push((unique, 0, Body::Bytes(b)));
    }
}

pub struct Fuse {
    dev: OwnedFd,
    link: OnceLock<Arc<Link>>,
    st: Mutex<St>,
    next: AtomicU64,
    tune: Tuning,
}

enum Cover {
    Ready(Vec<(Arc<Vec<u8>>, usize, usize)>),
    Wait,
    /// Nothing known from this offset on.
    Miss(u64),
}

impl FileH {
    fn cover(&self, off: u64, size: u64) -> Cover {
        let (mut pos, end) = (off, off + size);
        let mut out = Vec::new();
        let mut wait = false;
        while pos < end {
            let Some(c) = self.chunks.iter().find(|c| c.off <= pos && pos < c.off + c.len) else { return Cover::Miss(pos) };
            match &c.data {
                None => {
                    wait = true;
                    pos = c.off + c.len;
                }
                Some((m, start)) => {
                    let have = (m.len() - start) as u64;
                    let to = end.min(c.off + have);
                    if pos < to {
                        out.push((m.clone(), start + (pos - c.off) as usize, (to - pos) as usize));
                    }
                    if have < c.len && to == c.off + have {
                        break; // end of file
                    }
                    pos = c.off + c.len;
                    if to == end {
                        break;
                    }
                }
            }
        }
        if wait { Cover::Wait } else { Cover::Ready(out) }
    }
    fn eof_known(&self) -> bool {
        self.chunks.back().is_some_and(|c| matches!(&c.data, Some((m, s)) if ((m.len() - s) as u64) < c.len))
    }
}

fn entry_len(b: &[u8]) -> Option<usize> {
    let d: f::Dirent = f::read(b.get(128..)?)?;
    let n = 128 + f::align8(24 + d.namelen as usize);
    (n <= b.len()).then_some(n)
}

impl Fuse {
    pub fn new(dev: OwnedFd, tune: Tuning) -> Arc<Fuse> {
        Arc::new(Fuse { dev, link: OnceLock::new(), st: Default::default(), next: AtomicU64::new(1), tune })
    }
    pub fn start(&self, link: Arc<Link>) {
        let _ = self.link.set(link);
    }
    pub fn dirty(&self) -> usize {
        self.st.lock().unwrap().dirty
    }
    /// Nothing the remote machine still has to do for us.
    pub fn idle(&self) -> bool {
        let s = self.st.lock().unwrap();
        s.dirty == 0 && s.reqs.values().all(|r| matches!(r, Req::Ignore | Req::Chunk { .. } | Req::Gone { .. }))
    }

    fn send(&self, mut m: Vec<u8>) {
        m.push(0);
        self.link.get().unwrap().send(m, false);
    }
    fn id(&self) -> u64 {
        MINE | self.next.fetch_add(1, Ordering::Relaxed)
    }
    /// Send a request of our own.
    fn ask(&self, s: &mut St, opcode: u32, node: u64, body: &[&[u8]], r: Req) -> u64 {
        let id = self.id();
        s.reqs.insert(id, r);
        self.send(f::request(opcode, id, node, body));
        id
    }
    fn forget(&self, node: u64, n: u64) {
        self.send(f::request(op::FORGET, self.id(), node, &[&n.to_le_bytes()]));
    }

    fn put(&self, out: Out) {
        for (unique, err, body) in out.0 {
            let mut iov: Vec<&[u8]> = Vec::new();
            let len = match &body {
                Body::Bytes(b) => b.len(),
                Body::Whole(_) => 0,
                Body::Slices(v) => v.iter().map(|x| x.2).sum(),
            };
            let h = f::OutHeader { len: (f::OUT_HDR + len) as u32, error: -err, unique };
            match &body {
                Body::Whole(b) => iov.push(b),
                Body::Bytes(b) => iov.extend([f::bytes(&h), b]),
                Body::Slices(v) => {
                    iov.push(f::bytes(&h));
                    iov.extend(v.iter().map(|(m, o, l)| &m[*o..o + l]));
                }
            }
            let iov: Vec<libc::iovec> = iov.iter().map(|b| libc::iovec { iov_base: b.as_ptr() as *mut _, iov_len: b.len() }).collect();
            // ENOENT means the request was aborted meanwhile. Nothing to do.
            unsafe { libc::writev(self.dev.as_raw_fd(), iov.as_ptr(), iov.len() as i32) };
        }
    }

    /// Serve the kernel until the file system is unmounted.
    pub fn run(self: &Arc<Self>) -> io::Result<()> {
        const BUF: usize = f::MAX_IO + 8192;
        let mut buf: Vec<u8> = Vec::with_capacity(BUF);
        loop {
            buf.clear();
            match cvtl(unsafe { libc::read(self.dev.as_raw_fd(), buf.as_mut_ptr().cast(), BUF) }) {
                Ok(n) => unsafe { buf.set_len(n) },
                Err(e) => match e.raw_os_error() {
                    Some(libc::ENODEV) => return Ok(()),
                    Some(libc::EINTR | libc::EAGAIN | libc::ENOENT) => continue,
                    _ => return Err(e),
                },
            }
            let msg = if buf.len() < BUF / 8 { buf.as_slice().to_vec() } else { std::mem::replace(&mut buf, Vec::with_capacity(BUF)) };
            let mut out = Out::default();
            self.request(msg, &mut out);
            self.put(out);
        }
    }

    fn request(&self, msg: Vec<u8>, out: &mut Out) {
        let Some(h) = f::read::<f::InHeader>(&msg) else { return };
        let b = &msg[f::IN_HDR..];
        let mut guard = self.st.lock().unwrap();
        let s = &mut *guard;
        if s.dead && !matches!(h.opcode, op::INIT | op::FORGET | op::BATCH_FORGET | op::RELEASE | op::RELEASEDIR | op::INTERRUPT) {
            return out.err(h.unique, libc::EIO);
        }
        macro_rules! arg {
            ($t:ty) => {
                match f::read::<$t>(b) {
                    Some(a) => a,
                    None => return out.err(h.unique, libc::EINVAL),
                }
            };
        }
        let r = match h.opcode {
            op::INIT => {
                let i = arg!(f::InitIn);
                if i.major != 7 || i.minor < 31 {
                    return out.err(h.unique, libc::EPROTO);
                }
                const ASYNC_READ: u32 = 1;
                const ATOMIC_O_TRUNC: u32 = 1 << 3;
                const BIG_WRITES: u32 = 1 << 5;
                const AUTO_INVAL_DATA: u32 = 1 << 12;
                const DO_READDIRPLUS: u32 = 1 << 13;
                const ASYNC_DIO: u32 = 1 << 15;
                const PARALLEL_DIROPS: u32 = 1 << 18;
                const MAX_PAGES: u32 = 1 << 22;
                const CACHE_SYMLINKS: u32 = 1 << 23;
                const HANDLE_KILLPRIV_V2: u32 = 1 << 28;
                let want = ASYNC_READ | ATOMIC_O_TRUNC | BIG_WRITES | AUTO_INVAL_DATA | DO_READDIRPLUS | ASYNC_DIO
                    | PARALLEL_DIROPS | MAX_PAGES | CACHE_SYMLINKS | HANDLE_KILLPRIV_V2;
                let o = f::InitOut {
                    major: 7, minor: i.minor.min(38), max_readahead: i.max_readahead, flags: i.flags & want,
                    max_background: 64, congestion_threshold: 48, max_write: f::MAX_IO as u32, time_gran: 1,
                    max_pages: (f::MAX_IO / 4096) as u16, ..Default::default()
                };
                return out.ok(h.unique, f::bytes(&o).to_vec());
            }
            op::FORGET => {
                s.no_xattrs.remove(&h.nodeid);
                if !s.dead {
                    self.send(msg);
                }
                return;
            }
            op::BATCH_FORGET => {
                for e in b.get(8..).unwrap_or(&[]).chunks_exact(16) {
                    s.no_xattrs.remove(&f::read::<f::ForgetOne>(e).unwrap().nodeid);
                }
                if !s.dead {
                    self.send(msg);
                }
                return;
            }
            op::DESTROY => return out.ok(h.unique, vec![]),
            op::INTERRUPT => {
                if let Some(u) = b.get(..8) {
                    s.interrupted.insert(u64::from_le_bytes(u.try_into().unwrap()));
                    if !self.link.get().unwrap().is_up() {
                        self.interrupts(s, out);
                    } else if s.interrupted.len() > 1000 {
                        let known: HashSet<u64> = s.interrupted.iter().copied().filter(|u| s.reqs.contains_key(u)).collect();
                        s.interrupted = known;
                    }
                }
                return;
            }
            op::READ => return self.read(s, out, &h, arg!(f::ReadIn), msg),
            op::WRITE => {
                let a = arg!(f::WriteIn);
                self.invalidate(s, h.nodeid);
                let w = s.writes.entry(h.nodeid).or_default();
                if w.err != 0 {
                    let e = std::mem::take(&mut w.err);
                    return out.err(h.unique, e);
                }
                if a.flags as i32 & (libc::O_SYNC | libc::O_DSYNC | libc::O_DIRECT) != 0 {
                    Req::Pass { op: op::WRITE, node: h.nodeid }
                } else {
                    let len = a.size as usize;
                    w.pending += 1;
                    s.dirty += len;
                    if s.dirty <= self.tune.dirty {
                        out.ok(h.unique, f::bytes(&f::WriteOut { size: a.size, padding: 0 }).to_vec());
                    } else {
                        s.parked.push_back((h.unique, a.size));
                    }
                    Req::Write { node: h.nodeid, len }
                }
            }
            op::FLUSH => {
                match s.writes.get(&h.nodeid) {
                    // Everything arrived already, so closing costs nothing.
                    None => return out.ok(h.unique, vec![]),
                    Some(w) if w.pending == 0 => {
                        let e = s.writes.remove(&h.nodeid).unwrap().err;
                        return out.err(h.unique, e);
                    }
                    _ => Req::Flush { node: h.nodeid },
                }
            }
            op::FSYNC => Req::Flush { node: h.nodeid },
            op::OPEN => {
                let a = arg!(f::OpenIn);
                if a.flags as i32 & libc::O_TRUNC != 0 {
                    self.invalidate(s, h.nodeid);
                }
                s.opening.insert(h.nodeid, false);
                Req::Open { node: h.nodeid, flags: a.flags }
            }
            op::CREATE => Req::Create { flags: arg!(f::CreateIn).flags },
            op::RELEASE | op::RELEASEDIR => {
                let fh = arg!(f::ReleaseIn).fh;
                if h.opcode == op::RELEASE {
                    if let Some(x) = s.files.remove(&fh) {
                        s.ra_bytes -= x.chunks.iter().map(|c| c.len).sum::<u64>();
                        if let Some(v) = s.by_node.get_mut(&x.node) {
                            v.retain(|&y| y != fh);
                            if v.is_empty() {
                                s.by_node.remove(&x.node);
                            }
                        }
                    }
                } else if let Some(mut d) = s.dirs.remove(&fh) {
                    self.unread(&mut d);
                }
                out.ok(h.unique, vec![]);
                if !s.dead {
                    self.ask(s, h.opcode, h.nodeid, &[b], Req::Ignore);
                }
                return;
            }
            op::OPENDIR => Req::Opendir { node: h.nodeid },
            op::READDIRPLUS => {
                let a = arg!(f::ReadIn);
                let Some(d) = s.dirs.get_mut(&a.fh) else { return out.err(h.unique, libc::EBADF) };
                if d.off != a.offset {
                    self.unread(d);
                    d.off = a.offset;
                    d.eof = false;
                }
                d.waiter = Some((h.unique, a.size as usize));
                return self.serve_dir(s, a.fh, out);
            }
            op::GETXATTR | op::LISTXATTR => {
                if s.no_xattrs.get(&h.nodeid).is_some_and(|t| t.elapsed() < XATTR_TTL) {
                    let a = arg!(f::GetxattrIn);
                    return match (h.opcode, a.size) {
                        (op::GETXATTR, _) => out.err(h.unique, libc::ENODATA),
                        (_, 0) => out.ok(h.unique, vec![0; 8]),
                        _ => out.ok(h.unique, vec![]),
                    };
                }
                Req::Pass { op: h.opcode, node: h.nodeid }
            }
            op::SETXATTR => {
                s.no_xattrs.remove(&h.nodeid);
                Req::Pass { op: h.opcode, node: h.nodeid }
            }
            op::SETATTR | op::FALLOCATE => {
                self.invalidate(s, h.nodeid);
                Req::Pass { op: h.opcode, node: h.nodeid }
            }
            op::COPY_FILE_RANGE => {
                let dst = arg!(f::CopyIn).nodeid_out;
                self.invalidate(s, dst);
                Req::Pass { op: h.opcode, node: dst }
            }
            op::LOOKUP | op::GETATTR | op::READLINK | op::SYMLINK | op::MKNOD | op::MKDIR | op::UNLINK | op::RMDIR | op::RENAME
            | op::LINK | op::STATFS | op::REMOVEXATTR | op::FSYNCDIR | op::ACCESS | op::RENAME2 | op::LSEEK => {
                Req::Pass { op: h.opcode, node: h.nodeid }
            }
            _ => return out.err(h.unique, libc::ENOSYS),
        };
        s.reqs.insert(h.unique, r);
        self.send(msg);
    }

    // ---- reading ----

    fn read(&self, s: &mut St, out: &mut Out, h: &f::InHeader, a: f::ReadIn, msg: Vec<u8>) {
        let pass = |s: &mut St| {
            s.reqs.insert(h.unique, Req::Pass { op: op::READ, node: h.nodeid });
        };
        let Some(x) = s.files.get_mut(&a.fh).filter(|x| x.flags as i32 & libc::O_DIRECT == 0) else {
            pass(s);
            return self.send(msg);
        };
        let (off, size) = (a.offset, a.size as u64);
        let mut freed = 0;
        if x.waiters.is_empty() && x.chunks.front().is_some_and(|c| c.data.is_some() && c.at.elapsed() > CHUNK_TTL) {
            freed += x.chunks.drain(..).map(|c| c.len).sum::<u64>();
        }
        if x.eof_known() {
            let c = x.chunks.back().unwrap();
            let eof = c.off + c.data.as_ref().map_or(0, |(m, s)| (m.len() - s) as u64);
            if c.at.elapsed() > EOF_TTL && off + size > eof {
                freed += x.chunks.pop_back().unwrap().len;
            }
        }
        let near = off <= x.end + NEAR && off + NEAR >= x.end;
        if !near {
            // A jump: forget what we fetched and start over.
            if x.waiters.is_empty() && !matches!(x.cover(off, size), Cover::Ready(_)) {
                freed += x.chunks.drain(..).map(|c| c.len).sum::<u64>();
            }
            x.hits = 0;
            x.window = WIN_MIN;
            x.end = off + size;
        } else {
            x.hits += 1;
            x.end = x.end.max(off + size);
        }
        while x.chunks.front().is_some_and(|c| c.data.is_some() && c.off + c.len + NEAR <= x.end) {
            freed += x.chunks.pop_front().unwrap().len;
        }
        s.ra_bytes -= freed;

        // A read that starts in fetched data and runs past it: fetch the rest.
        let mut cover = x.cover(off, size);
        if let Cover::Miss(p) = cover {
            if p > off || (x.hits >= 2 && x.chunks.back().is_some_and(|c| c.off + c.len == p)) {
                let len = (off + size - p).max(WIN_MIN);
                self.fetch(s, a.fh, h.nodeid, p, len);
                cover = Cover::Wait;
            }
        }
        let x = s.files.get_mut(&a.fh).unwrap();
        match cover {
            Cover::Ready(v) => out.0.push((h.unique, 0, Body::Slices(v))),
            Cover::Wait => {
                x.waiters.push((h.unique, a));
                x.window = (x.window * 2).min(self.tune.window); // not far enough ahead
            }
            Cover::Miss(_) => {
                pass(s);
                self.send(msg);
            }
        }
        let x = s.files.get(&a.fh).unwrap();
        if x.hits >= 2 && !x.eof_known() {
            let to = x.end + x.window;
            let step = CHUNK.min(x.window / 2);
            let mut p = x.chunks.back().map_or(x.end, |c| c.off + c.len);
            while p < to && s.ra_bytes < self.tune.total {
                self.fetch(s, a.fh, h.nodeid, p, step);
                p += step;
            }
        }
    }

    fn fetch(&self, s: &mut St, fh: u64, node: u64, off: u64, len: u64) {
        let a = f::ReadIn { fh, offset: off, size: len as u32, ..Default::default() };
        let id = self.ask(s, op::READ, node, &[f::bytes(&a)], Req::Chunk { fh });
        s.ra_bytes += len;
        s.files.get_mut(&fh).unwrap().chunks.push_back(Chunk { id, off, len, data: None, at: Instant::now() });
    }

    /// The file changes: drop what we fetched ahead.
    fn invalidate(&self, s: &mut St, node: u64) {
        if let Some(changed) = s.opening.get_mut(&node) {
            *changed = true;
        }
        let Some(fhs) = s.by_node.get(&node) else { return };
        for fh in fhs.clone() {
            let Some(x) = s.files.get_mut(&fh) else { continue };
            s.ra_bytes -= x.chunks.drain(..).map(|c| c.len).sum::<u64>();
            for (unique, a) in std::mem::take(&mut x.waiters) {
                self.plain_read(s, node, unique, a);
            }
        }
    }
    fn plain_read(&self, s: &mut St, node: u64, unique: u64, a: f::ReadIn) {
        s.reqs.insert(unique, Req::Pass { op: op::READ, node });
        self.send(f::request(op::READ, unique, node, &[f::bytes(&a)]));
    }

    fn wake_readers(&self, s: &mut St, fh: u64, out: &mut Out) {
        let Some(x) = s.files.get_mut(&fh) else { return };
        let node = x.node;
        for (unique, a) in std::mem::take(&mut x.waiters) {
            let x = s.files.get_mut(&fh).unwrap();
            match x.cover(a.offset, a.size as u64) {
                Cover::Ready(v) => out.0.push((unique, 0, Body::Slices(v))),
                Cover::Wait => x.waiters.push((unique, a)),
                Cover::Miss(_) => self.plain_read(s, node, unique, a),
            }
        }
    }

    // ---- directories ----

    /// Give back the references of entries the kernel never saw.
    fn unread(&self, d: &mut DirH) {
        while let Some(n) = d.buf.get(d.pos..).and_then(entry_len) {
            let id = u64::from_le_bytes(d.buf[d.pos..d.pos + 8].try_into().unwrap());
            if id != 0 {
                self.forget(id, 1);
            }
            d.pos += n;
        }
        d.buf.clear();
        d.pos = 0;
    }

    fn fill_dir(&self, s: &mut St, fh: u64, msg: Vec<u8>, start: usize) {
        let now = Instant::now();
        let mut p = start + 8;
        let mut msg = msg;
        while let Some(n) = msg.get(p..).and_then(entry_len) {
            note_xattrs(&mut s.no_xattrs, &mut msg[p..], now);
            p += n;
        }
        match s.dirs.get_mut(&fh) {
            Some(d) => {
                d.eof = msg.get(start..start + 8).is_some_and(|b| b[0] == 1);
                d.pos = (start + 8).min(msg.len());
                d.buf = msg;
            }
            None => self.unread(&mut DirH { pos: (start + 8).min(msg.len()), buf: msg, ..Default::default() }),
        }
    }

    fn serve_dir(&self, s: &mut St, fh: u64, out: &mut Out) {
        let Some(d) = s.dirs.get_mut(&fh) else { return };
        let Some((unique, size)) = d.waiter.take() else { return };
        let from = d.pos;
        while let Some(n) = d.buf.get(d.pos..).and_then(entry_len) {
            if d.pos + n - from > size {
                break;
            }
            d.off = f::read::<f::Dirent>(&d.buf[d.pos + 128..]).unwrap().off;
            d.pos += n;
        }
        if d.pos > from || d.eof {
            return out.ok(unique, d.buf[from..d.pos].to_vec());
        }
        d.waiter = Some((unique, size));
        let a = f::ReadIn { fh, offset: d.off, size: f::DIR_CHUNK as u32, ..Default::default() };
        let node = d.node;
        let id = self.ask(s, op::READDIRPLUS, node, &[f::bytes(&a)], Req::Dir { fh });
        s.dirs.get_mut(&fh).unwrap().fetch = Some(id);
    }

    // ---- answers from the remote machine ----

    pub fn answer(&self, mut msg: Vec<u8>) {
        let Some(h) = f::read::<f::OutHeader>(&msg) else { return };
        let mut out = Out::default();
        let mut guard = self.st.lock().unwrap();
        let s = &mut *guard;
        let Some(r) = s.reqs.remove(&h.unique) else { return };
        if !s.interrupted.is_empty() {
            s.interrupted.remove(&h.unique);
        }
        let err = -h.error;
        let mine = h.unique & MINE != 0;
        match r {
            Req::Pass { op: o, node } => {
                if matches!(o, op::SETATTR | op::FALLOCATE | op::COPY_FILE_RANGE) {
                    self.invalidate(s, node);
                }
                if err == 0 && matches!(o, op::LOOKUP | op::MKDIR | op::MKNOD | op::SYMLINK | op::LINK) {
                    note_xattrs(&mut s.no_xattrs, &mut msg[f::OUT_HDR..], Instant::now());
                }
                out.0.push((h.unique, err, Body::Whole(msg)));
            }
            Req::Open { node, flags } => {
                let changed = s.opening.remove(&node).unwrap_or(true);
                if err == 0 {
                    let o: f::OpenOut = f::read(&msg[f::OUT_HDR..]).unwrap();
                    let start = f::OUT_HDR + size_of::<f::OpenOut>();
                    out.ok(h.unique, f::bytes(&o).to_vec());
                    let mut x = new_file(node, flags);
                    if msg.len() > start && !changed {
                        x.chunks.push_back(Chunk { id: 0, off: 0, len: f::OPEN_DATA as u64, data: Some((Arc::new(msg), start)), at: Instant::now() });
                        s.ra_bytes += f::OPEN_DATA as u64;
                    }
                    s.files.insert(o.fh, x);
                    s.by_node.entry(node).or_default().push(o.fh);
                } else {
                    out.err(h.unique, err);
                }
            }
            Req::Create { flags } => {
                if err == 0 {
                    let e: f::EntryOut = f::read(&msg[f::OUT_HDR..]).unwrap();
                    let o: f::OpenOut = f::read(&msg[f::OUT_HDR + 128..]).unwrap();
                    note_xattrs(&mut s.no_xattrs, &mut msg[f::OUT_HDR..], Instant::now());
                    s.files.insert(o.fh, new_file(e.nodeid, flags));
                    s.by_node.entry(e.nodeid).or_default().push(o.fh);
                }
                out.0.push((h.unique, err, Body::Whole(msg)));
            }
            Req::Opendir { node } => {
                if err == 0 {
                    let o: f::OpenOut = f::read(&msg[f::OUT_HDR..]).unwrap();
                    out.ok(h.unique, f::bytes(&o).to_vec());
                    s.dirs.insert(o.fh, DirH { node, ..Default::default() });
                    let start = f::OUT_HDR + size_of::<f::OpenOut>();
                    if msg.len() >= start + 8 {
                        self.fill_dir(s, o.fh, msg, start);
                    }
                } else {
                    out.err(h.unique, err);
                }
            }
            Req::Write { node, len } => {
                s.dirty -= len;
                if let Some(w) = s.writes.get_mut(&node) {
                    w.pending -= 1;
                    if err != 0 {
                        w.err = err;
                    } else if w.pending == 0 && w.err == 0 {
                        s.writes.remove(&node);
                    }
                }
                while s.dirty <= self.tune.dirty {
                    let Some((u, size)) = s.parked.pop_front() else { break };
                    out.ok(u, f::bytes(&f::WriteOut { size, padding: 0 }).to_vec());
                }
            }
            Req::Flush { node } => {
                // Replies to the writes came before this one, so errors are known.
                let mut e = err;
                if let Some(w) = s.writes.get_mut(&node) {
                    let late = std::mem::take(&mut w.err);
                    e = if e == 0 { late } else { e };
                    if w.pending == 0 {
                        s.writes.remove(&node);
                    }
                }
                out.err(h.unique, e);
            }
            Req::Chunk { fh } => {
                if let Some(x) = s.files.get_mut(&fh) {
                    if let Some(i) = x.chunks.iter().position(|c| c.id == h.unique) {
                        if err == 0 {
                            let c = &mut x.chunks[i];
                            c.data = Some((Arc::new(msg), f::OUT_HDR));
                            c.at = Instant::now();
                        } else {
                            // Let the real read report the error.
                            s.ra_bytes -= x.chunks.drain(i..).map(|c| c.len).sum::<u64>();
                        }
                        self.wake_readers(s, fh, &mut out);
                    }
                }
            }
            // Superseded by a newer request after an interrupted one.
            Req::Dir { fh } if s.dirs.get(&fh).is_none_or(|d| d.fetch != Some(h.unique)) => {
                if err == 0 {
                    self.unread(&mut DirH { pos: f::OUT_HDR + 8, buf: msg, ..Default::default() });
                }
            }
            Req::Dir { fh } => {
                if err == 0 {
                    self.fill_dir(s, fh, msg, f::OUT_HDR);
                    self.serve_dir(s, fh, &mut out);
                } else if let Some((u, _)) = s.dirs.get_mut(&fh).and_then(|d| d.waiter.take()) {
                    out.err(u, err);
                }
            }
            Req::Ignore => {}
            Req::Gone { op: o } if err == 0 && !mine => self.undo(s, o, &msg[f::OUT_HDR..]),
            Req::Gone { .. } => {}
        }
        drop(guard);
        self.put(out);
    }

    /// The program that asked for this gave up, so nobody will release it.
    fn undo(&self, s: &mut St, o: u32, b: &[u8]) {
        let node = f::read::<u64Le>(b).map_or(0, |x| x.0);
        match o {
            op::LOOKUP | op::MKDIR | op::MKNOD | op::SYMLINK | op::LINK if node != 0 => self.forget(node, 1),
            op::OPEN | op::OPENDIR | op::CREATE => {
                let at = if o == op::CREATE { 128 } else { 0 };
                let Some(x) = f::read::<f::OpenOut>(&b[at..]) else { return };
                let rel = if o == op::OPENDIR { op::RELEASEDIR } else { op::RELEASE };
                let a = f::ReleaseIn { fh: x.fh, ..Default::default() };
                let n = if o == op::CREATE { node } else { f::ROOT };
                self.ask(s, rel, n, &[f::bytes(&a)], Req::Ignore);
                if o == op::CREATE {
                    self.forget(node, 1);
                }
                if o == op::OPENDIR && b.len() > 24 {
                    self.unread(&mut DirH { pos: 24, buf: b.to_vec(), ..Default::default() });
                }
            }
            _ => {}
        }
    }

    /// While there is no connection, let interrupted programs go.
    fn interrupts(&self, s: &mut St, out: &mut Out) {
        for u in std::mem::take(&mut s.interrupted) {
            let o = match s.reqs.get(&u) {
                Some(Req::Pass { op, .. }) => *op,
                Some(Req::Open { .. }) => op::OPEN,
                Some(Req::Create { .. }) => op::CREATE,
                Some(Req::Opendir { .. }) => op::OPENDIR,
                Some(Req::Flush { .. }) => op::FLUSH,
                Some(_) => {
                    if let Some(i) = s.parked.iter().position(|p| p.0 == u) {
                        // Already queued for sending, so it counts as written.
                        let (u, size) = s.parked.remove(i).unwrap();
                        out.ok(u, f::bytes(&f::WriteOut { size, padding: 0 }).to_vec());
                    }
                    continue;
                }
                None => {
                    for x in s.files.values_mut() {
                        x.waiters.retain(|w| w.0 != u || { out.err(u, libc::EINTR); false });
                    }
                    for d in s.dirs.values_mut() {
                        if d.waiter.is_some_and(|w| w.0 == u) {
                            d.waiter = None;
                            out.err(u, libc::EINTR);
                        }
                    }
                    continue;
                }
            };
            s.reqs.insert(u, Req::Gone { op: o });
            out.err(u, libc::EINTR);
        }
    }

    pub fn on_down(&self) {
        let mut out = Out::default();
        self.interrupts(&mut self.st.lock().unwrap(), &mut out);
        self.put(out);
    }

    /// The session is lost for good: fail everything, now and later.
    pub fn kill(&self) {
        let mut out = Out::default();
        let mut s = self.st.lock().unwrap();
        s.dead = true;
        for (u, r) in std::mem::take(&mut s.reqs) {
            if u & MINE == 0 && !matches!(r, Req::Write { .. } | Req::Gone { .. } | Req::Ignore) {
                out.err(u, libc::EIO);
            }
        }
        for (u, _) in std::mem::take(&mut s.parked) {
            out.err(u, libc::EIO);
        }
        for x in s.files.values_mut() {
            x.chunks.clear();
            x.waiters.drain(..).for_each(|w| out.err(w.0, libc::EIO));
        }
        for d in s.dirs.values_mut() {
            if let Some(w) = d.waiter.take() {
                out.err(w.0, libc::EIO);
            }
        }
        drop(s);
        self.put(out);
    }
}

fn new_file(node: u64, flags: u32) -> FileH {
    FileH { node, flags, chunks: VecDeque::new(), waiters: vec![], end: 0, hits: 0, window: WIN_MIN }
}

/// Take our private flag out of an entry and remember what it said.
fn note_xattrs(m: &mut HashMap<u64, Instant>, e: &mut [u8], now: Instant) {
    let Some(b) = e.get_mut(..128) else { return };
    let node = u64::from_le_bytes(b[..8].try_into().unwrap());
    let fl = u32::from_le_bytes(b[f::ENTRY_FLAGS..128].try_into().unwrap());
    b[f::ENTRY_FLAGS..128].copy_from_slice(&(fl & !f::NO_XATTRS).to_le_bytes());
    if node != 0 {
        if fl & f::NO_XATTRS != 0 {
            m.insert(node, now);
        } else {
            m.remove(&node);
        }
    }
}

#[allow(non_camel_case_types)]
#[repr(transparent)]
#[derive(Clone, Copy)]
struct u64Le(u64);
unsafe impl f::Pod for u64Le {}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(off: u64, len: u64, have: Option<usize>) -> Chunk {
        Chunk { id: 1, off, len, data: have.map(|n| (Arc::new(vec![0; 16 + n]), 16)), at: Instant::now() }
    }
    fn total(c: Cover) -> Option<usize> {
        match c {
            Cover::Ready(v) => Some(v.iter().map(|x| x.2).sum()),
            _ => None,
        }
    }

    #[test]
    fn cover_joins_chunks_and_stops_at_eof() {
        let mut x = new_file(1, 0);
        x.chunks.push_back(chunk(0, 100, Some(100)));
        x.chunks.push_back(chunk(100, 100, Some(30)));
        assert_eq!(total(x.cover(50, 60)), Some(60));
        assert_eq!(total(x.cover(50, 100)), Some(80)); // short: end of file at 130
        assert_eq!(total(x.cover(130, 10)), Some(0));
        assert!(matches!(x.cover(200, 10), Cover::Miss(200)));
        assert!(x.eof_known());
    }

    #[test]
    fn cover_waits_for_missing_data() {
        let mut x = new_file(1, 0);
        x.chunks.push_back(chunk(0, 100, Some(100)));
        x.chunks.push_back(chunk(100, 100, None));
        assert!(matches!(x.cover(0, 150), Cover::Wait));
        assert!(matches!(x.cover(0, 250), Cover::Miss(200)));
        assert_eq!(total(x.cover(0, 100)), Some(100));
    }
}
