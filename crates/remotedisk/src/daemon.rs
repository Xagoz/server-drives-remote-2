//! One background process per mount. It owns the ssh connection, keeps it
//! alive, and serves either /dev/fuse (shared) or the kernel's nbd socket
//! (exclusive). It runs as the user and is controlled through a unix socket.
use crate::fuse::{Fuse, Tuning};
use crate::ssh::{wait_max, Ssh, Target};
use rd_common::link::Link;
use rd_common::sys::*;
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

const DEAD_AFTER: Duration = Duration::from_secs(20);

pub type Conf = HashMap<String, String>;

pub fn write_conf(dir: &Path, c: &Conf) -> Res<()> {
    let t: String = c.iter().map(|(k, v)| format!("{k}=\"{}\"\n", quote_kv(v))).collect();
    fs::write(dir.join("conf"), t).ctx("conf")
}
pub fn read_conf(dir: &Path) -> Res<Conf> {
    Ok(parse_kv(&fs::read_to_string(dir.join("conf")).ctx("conf")?.replace('\n', " ")))
}

struct Daemon {
    dir: PathBuf,
    conf: Conf,
    ssh: Mutex<Ssh>,
    link: Arc<Link>,
    fuse: Option<Arc<Fuse>>,
    nbd: OnceLock<UnixStream>,
    root: Mutex<Option<BufReader<UnixStream>>>,
    state: Mutex<String>,
    session: Mutex<mpsc::Receiver<String>>,
    /// Set when the mount is gone and the daemon should finish.
    done: Mutex<Option<mpsc::Sender<Result<(), String>>>>,
    /// No more reconnecting: we are finished, or were told to give up.
    stop: AtomicBool,
    /// Control clients that still wait for an answer.
    clients: AtomicUsize,
    /// What to tell whoever asked for the unmount.
    result: Mutex<Option<String>>,
}

/// Mount FUSE without root, through the setuid fusermount3.
fn fuse_mount(target: &str, opts: &str) -> Res<OwnedFd> {
    let (a, b) = UnixStream::pair().ctx("socketpair")?;
    unsafe { libc::fcntl(b.as_raw_fd(), libc::F_SETFD, 0) };
    let run = |p: &str| Command::new(p).env("_FUSE_COMMFD", b.as_raw_fd().to_string()).args(["-o", opts, "--", target]).stdin(Stdio::null()).output();
    let o = run("fusermount3").or_else(|_| run("fusermount")).map_err(|_| "Shared mode needs fusermount3. Install the “fuse3” package.".to_string())?;
    if !o.status.success() {
        return Err(String::from_utf8_lossy(&o.stderr).trim().to_string());
    }
    let (_, mut fds) = recv_fds(a.as_raw_fd()).ctx("fusermount3")?;
    fds.pop().ok_or("fusermount3 sent no descriptor".into())
}

fn fuse_unmount(target: &str, lazy: bool) -> Res<()> {
    let run = |p: &str| Command::new(p).env("LC_ALL", "C").arg(if lazy { "-uz" } else { "-u" }).arg("--").arg(target).output();
    let o = run("fusermount3").or_else(|_| run("fusermount")).ctx("fusermount3")?;
    if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
}

/// Entry point of `remotedisk __daemon DIR`. Prints `RD-OK` once it works.
pub fn main(dir: &Path) -> Res<()> {
    unsafe {
        libc::setsid();
        libc::signal(libc::SIGHUP, libc::SIG_IGN);
        libc::signal(libc::SIGPIPE, libc::SIG_IGN);
        // SIGTERM and SIGINT are handled by a thread; block them everywhere.
        let mut set: libc::sigset_t = std::mem::zeroed();
        libc::sigaddset(&mut set, libc::SIGTERM);
        libc::sigaddset(&mut set, libc::SIGINT);
        libc::pthread_sigmask(libc::SIG_BLOCK, &set, std::ptr::null_mut());
    }
    raise_nofile();
    let conf = read_conf(dir)?;
    let get = |k: &str| conf.get(k).cloned().unwrap_or_default();
    let shared = get("mode") == "shared";
    let opts = get("sshopts").split('\n').filter(|s| !s.is_empty()).map(String::from).collect();
    let mut ssh = Ssh::new(Target { host: get("host"), opts }, dir.to_path_buf());
    ssh.set_helper_id(&get("helper"));
    ssh.service = get("service") == "1";
    let id = get("session");
    let mut tok = [0u8; 16];
    for (i, t) in tok.iter_mut().enumerate() {
        *t = id.get(2 * i..2 * i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).ok_or("bad session")?;
    }

    let fuse = match shared {
        false => None,
        true => {
            let o = format!("{},nosuid,nodev,fsname={},subtype=remotedisk,max_read={}",
                if get("ro") == "1" { "ro" } else { "rw" }, get("source").replace(['\\', ','], "_"), rd_common::fuse::MAX_IO);
            let num = |k: &str, d: u64| get(k).parse().unwrap_or(d) << 20;
            Some(Fuse::new(fuse_mount(&get("target"), &o)?, Tuning { window: num("window", 16), total: 256 << 20, dirty: num("dirty", 64) as usize }))
        }
    };
    let (stx, srx) = mpsc::channel();
    let nbd_out: Arc<OnceLock<UnixStream>> = Arc::new(OnceLock::new());
    let link = {
        let (fuse, nbd_out, stx) = (fuse.clone(), nbd_out.clone(), Mutex::new(stx));
        Link::new(tok, Some(DEAD_AFTER), Box::new(move |mut m| match m.pop() {
            Some(0) => match (&fuse, nbd_out.get()) {
                (Some(f), _) => f.answer(m),
                (_, Some(mut n)) => drop(n.write_all(&m)),
                _ => {}
            },
            Some(1) => drop(stx.lock().unwrap().send(String::from_utf8_lossy(&m).into_owned())),
            _ => {}
        }))
    };
    if let Some(f) = &fuse {
        f.start(link.clone());
    }
    let (dtx, drx) = mpsc::channel();
    let d = Arc::new(Daemon {
        dir: dir.to_path_buf(),
        ssh: Mutex::new(ssh),
        link,
        fuse,
        nbd: OnceLock::new(),
        root: Mutex::new(None),
        state: Mutex::new("connecting".into()),
        session: Mutex::new(srx),
        done: Mutex::new(Some(dtx)),
        stop: AtomicBool::new(false),
        clients: AtomicUsize::new(0),
        result: Mutex::new(None),
        conf: conf.clone(),
    });

    let undo = |e: String| {
        if shared {
            let _ = fuse_unmount(&get("target"), true);
        }
        Err(e)
    };
    if let Err(e) = d.attach(Duration::from_secs(20)) {
        return undo(match e { Down::Retry(e) | Down::Login(e) => e, Down::Lost => "The remote session ended unexpectedly".into() });
    }
    *d.state.lock().unwrap() = "connected".into();
    let ctl = match UnixListener::bind(dir.join("ctl")).ctx("ctl") {
        Ok(c) => c,
        Err(e) => return undo(e),
    };
    if !shared {
        let l = UnixListener::bind(dir.join("nbd")).ctx("nbd socket")?;
        let (d, out) = (d.clone(), nbd_out);
        thread::spawn(move || d.accept_root(l, out));
    }
    {
        let d = d.clone();
        thread::spawn(move || d.keep_connected());
    }
    {
        let d = d.clone();
        thread::spawn(move || {
            for c in ctl.incoming().flatten() {
                let d = d.clone();
                d.clients.fetch_add(1, Ordering::SeqCst);
                thread::spawn(move || {
                    d.control(c);
                    d.clients.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
    }
    {
        let d = d.clone();
        thread::spawn(move || unsafe {
            let mut set: libc::sigset_t = std::mem::zeroed();
            libc::sigaddset(&mut set, libc::SIGTERM);
            libc::sigaddset(&mut set, libc::SIGINT);
            let mut sig = 0;
            libc::sigwait(&set, &mut sig);
            // Logout, shutdown, or someone stopping us: save everything and
            // unmount properly if possible. Forcing loses unsaved writes,
            // and breaks what the user stacked on an exclusive disk.
            if d.unmount(false).is_err() {
                let _ = d.unmount(true);
            }
        });
    }
    if let Some(f) = d.fuse.clone() {
        let d = d.clone();
        thread::spawn(move || {
            let r = f.run().map_err(|e| format!("/dev/fuse: {e}"));
            d.finished(r);
        });
    }
    println!("RD-OK");
    // Keep stderr: it goes to daemon.log.
    unsafe {
        let n = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR | libc::O_CLOEXEC);
        libc::dup2(n, 1);
    }

    let r = drx.recv().unwrap_or(Ok(()));
    d.finish(r);
    // Let whoever asked for the unmount read the result.
    let end = Instant::now() + Duration::from_secs(5);
    while d.clients.load(Ordering::SeqCst) > 0 && Instant::now() < end {
        thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

fn now() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
    format!("{:02}:{:02}:{:02}Z", s / 3600 % 24, s / 60 % 60, s % 60)
}

enum Down {
    Retry(String),
    Login(String),
    Lost,
}

impl Daemon {
    fn get(&self, k: &str) -> &str {
        self.conf.get(k).map(|s| s.as_str()).unwrap_or("")
    }
    fn finished(&self, r: Result<(), String>) {
        if let Some(t) = self.done.lock().unwrap().take() {
            let _ = t.send(r);
        }
    }
    fn is_done(&self) -> bool {
        self.done.lock().unwrap().is_none()
    }

    /// Run the attach command and resume the link over it.
    fn attach(&self, max: Duration) -> Result<(), Down> {
        let mut ssh = self.ssh.lock().unwrap();
        for _ in 0..2 {
            let mut c = ssh.attach(self.get("session")).map_err(Down::Retry)?;
            let (r, w) = (c.stdout.take().unwrap(), c.stdin.take().unwrap());
            match self.link.attach(r.into(), w.into(), max) {
                Ok(()) => {
                    thread::spawn(move || c.wait());
                    return Ok(());
                }
                Err(e) => match wait_max(&mut c, Duration::from_secs(1)) {
                    Some(99) => ssh.install_helper().map_err(Down::Retry)?,
                    Some(1) => return Err(Down::Lost),
                    _ if e.to_string().contains("session state") => return Err(Down::Lost),
                    _ => return Err(Down::Retry(e.to_string())),
                },
            }
        }
        Err(Down::Retry("could not start the helper".into()))
    }

    fn reconnect(&self) -> Result<(), Down> {
        let ssh = self.ssh.lock().unwrap();
        if !ssh.alive(Duration::from_secs(4)) {
            ssh.close();
            if let Err(e) = ssh.open(false) {
                let ask = ["Permission denied", "Host key verification", "passphrase"].iter().any(|s| e.contains(s));
                return Err(if ask { Down::Login(e) } else { Down::Retry(e) });
            }
        }
        drop(ssh);
        self.attach(Duration::from_secs(15))
    }

    fn keep_connected(&self) {
        loop {
            self.link.wait_down();
            eprintln!("{}: connection lost: {}", now(), self.link.why_down());
            if self.stop.load(Ordering::Relaxed) {
                return;
            }
            *self.state.lock().unwrap() = "reconnecting".into();
            if let Some(f) = &self.fuse {
                f.on_down();
            }
            let mut wait = 1;
            loop {
                if self.stop.load(Ordering::Relaxed) {
                    return;
                }
                match self.reconnect() {
                    Ok(()) => break,
                    Err(Down::Lost) => {
                        *self.state.lock().unwrap() = "lost".into();
                        if let Some(f) = &self.fuse {
                            f.kill();
                        }
                        if let Some(n) = self.nbd.get() {
                            let _ = n.shutdown(std::net::Shutdown::Both);
                        }
                        return;
                    }
                    Err(Down::Login(_)) => *self.state.lock().unwrap() = "needs login".into(),
                    Err(Down::Retry(_)) => *self.state.lock().unwrap() = "reconnecting".into(),
                }
                let end = Instant::now() + Duration::from_secs(wait);
                let sock = self.dir.join("ssh");
                // Wake early if `remotedisk reconnect` opened a connection.
                while Instant::now() < end && !sock.exists() && !self.stop.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(200));
                }
                wait = (wait * 2).min(15);
            }
            *self.state.lock().unwrap() = "connected".into();
        }
    }

    // ---- exclusive mode ----

    /// The root helper connects twice: once for disk traffic (that socket is
    /// then handed to the kernel) and once for control.
    fn accept_root(self: Arc<Self>, l: UnixListener, out: Arc<OnceLock<UnixStream>>) {
        for mut c in l.incoming().flatten() {
            if !peer_uid(&c).is_ok_and(|u| u == 0 || u == unsafe { libc::getuid() }) {
                continue;
            }
            let mut t = [0u8];
            if c.read_exact(&mut t).is_err() {
                continue;
            }
            match t[0] {
                b'D' if out.get().is_none() => {
                    let _ = out.set(c.try_clone().unwrap());
                    let _ = self.nbd.set(c.try_clone().unwrap());
                    let d = self.clone();
                    thread::spawn(move || d.pump_nbd(c));
                }
                b'C' => *self.root.lock().unwrap() = Some(BufReader::new(c)),
                _ => {}
            }
        }
    }

    /// Forward the kernel's NBD requests as they are.
    fn pump_nbd(&self, c: UnixStream) {
        let mut r = BufReader::with_capacity(256 << 10, c);
        loop {
            let mut h = [0u8; 28];
            if r.read_exact(&mut h).is_err() || h[..4] != 0x25609513u32.to_be_bytes() {
                break;
            }
            let typ = u32::from_be_bytes(h[4..8].try_into().unwrap()) & 0xffff;
            let len = u32::from_be_bytes(h[24..28].try_into().unwrap()) as usize;
            if typ == 2 {
                break;
            }
            let body = if typ == 1 { len } else { 0 };
            let mut m = Vec::with_capacity(29 + body);
            m.extend_from_slice(&h);
            if body > 0 && (&mut r).take(body as u64).read_to_end(&mut m).is_ok_and(|n| n != body) {
                break;
            }
            m.push(0);
            self.link.send(m, body == 0);
        }
        // The device is gone: unmounted by us, or by hand. The kernel waits
        // for us to hang up, too.
        let _ = r.get_ref().shutdown(std::net::Shutdown::Both);
        self.finished(Ok(()));
    }

    // ---- control ----

    fn unmount(&self, force: bool) -> Res<()> {
        let target = self.get("target");
        if self.is_done() {
            return Ok(()); // already unmounted, and finishing right now
        }
        if !force && *self.state.lock().unwrap() == "lost" {
            // Nothing can be saved any more, so do not insist on it.
            return self.unmount(true);
        }
        if !force && !self.link.is_up() {
            return Err("There is no connection to the remote machine right now, so recent changes cannot be saved.\nWait until it is back, or force the unmount and lose them.".into());
        }
        if force && !self.link.is_up() {
            self.stop.store(true, Ordering::Relaxed);
        }
        if self.fuse.is_some() {
            return match fuse_unmount(target, false) {
                Ok(()) => Ok(()),
                Err(e) if force => {
                    fuse_unmount(target, true).map_err(|_| e)?;
                    self.finished(Ok(()));
                    Ok(())
                }
                Err(e) if e.contains("busy") => {
                    let u = users_of(&[target.to_string()]);
                    Err(format!("{target} is still in use{}", if u.is_empty() { ".".into() } else { format!(" by {u}.") }))
                }
                Err(e) => Err(e),
            };
        }
        if force && !self.link.is_up() {
            // Fail all pending I/O, or unmounting would wait forever.
            if let Some(n) = self.nbd.get() {
                let _ = n.shutdown(std::net::Shutdown::Both);
            }
            self.root.lock().unwrap().take();
            self.finished(Ok(()));
            return Ok(());
        }
        let mut g = self.root.lock().unwrap();
        let r = g.as_mut().ok_or("not mounted")?;
        writeln!(r.get_mut(), "unmount").ctx("unmount")?;
        let mut l = String::new();
        r.read_line(&mut l).ctx("unmount")?;
        match l.trim() {
            "ok" => {}
            "ok-unsynced" => *self.result.lock().unwrap() = Some("error: some data could not be written to the disk".into()),
            "" => return Err("the local root helper is gone".into()),
            // Dropping the socket makes the root helper detach the mount.
            _ if force => drop(g.take()),
            s => return Err(format!("{target} is still in use: {}", s.trim_start_matches("busy "))),
        }
        drop(g);
        self.finished(Ok(()));
        Ok(())
    }

    fn control(&self, mut c: UnixStream) {
        let mut l = String::new();
        let _ = BufReader::new(&c).read_line(&mut l);
        let force = l.trim() == "force";
        match l.trim() {
            "status" => {
                let s = self.link.stats();
                let _ = write!(c, "state=\"{}\" rtt=\"{}\" tx=\"{}\" rx=\"{}\" dirty=\"{}\" connects=\"{}\"", self.state.lock().unwrap(), s.rtt_us,
                    s.tx_bytes, s.rx_bytes, self.fuse.as_ref().map_or(0, |f| f.dirty()), s.connects);
            }
            "unmount" | "force" => {
                if let Err(e) = self.unmount(force) {
                    let _ = write!(c, "error: {e}");
                    return;
                }
                let end = Instant::now() + Duration::from_secs(600);
                while Instant::now() < end {
                    if self.is_done() {
                        if let Some(r) = self.result.lock().unwrap().clone().filter(|r| r.starts_with("final:")) {
                            let _ = write!(c, "{}", r.trim_start_matches("final:"));
                            return;
                        }
                    }
                    thread::sleep(Duration::from_millis(20));
                }
            }
            // Exclusive mode could not be set up: end the session.
            "abort" => {
                self.finished(Ok(()));
                while self.dir.exists() {
                    thread::sleep(Duration::from_millis(20));
                }
            }
            _ => {}
        }
    }

    /// The mount is gone. Finish the remote side and clean up.
    fn finish(&self, r: Result<(), String>) {
        let mut msg = r.err().map(|e| format!("error: {e}"));
        // In exclusive mode the kernel hangs up before the root helper is
        // done; it holds this lock while it is being asked to unmount.
        drop(self.root.lock().unwrap());
        // Unmounted by hand while the network is down: the last writes are
        // still here, so keep trying until they are delivered.
        let gone = || self.stop.load(Ordering::Relaxed) || *self.state.lock().unwrap() == "lost";
        let mut confirmed = false;
        let mut asked = false;
        while !gone() {
            if !asked && self.fuse.as_ref().is_none_or(|f| f.idle()) {
                self.link.send(b"quit\x01".to_vec(), false);
                asked = true;
            }
            if let Ok(m) = self.session.lock().unwrap().recv_timeout(Duration::from_millis(if asked { 200 } else { 5 })) {
                if m != "ok" {
                    msg.get_or_insert(m);
                }
                confirmed = true;
                break;
            }
        }
        self.stop.store(true, Ordering::Relaxed);
        if let Some(m) = self.result.lock().unwrap().take() {
            msg.get_or_insert(m);
        }
        if !confirmed {
            msg.get_or_insert("error: unmounted without a connection to the remote machine; recent changes may be lost".into());
        }
        self.link.disconnect();
        let ssh = self.ssh.lock().unwrap();
        if ssh.dir.join("ssh").exists() {
            if ssh.alive(Duration::from_secs(4)) {
                ssh.remove_helper();
            }
            ssh.close();
        }
        if self.get("made_target") == "1" {
            let t = Path::new(self.get("target"));
            let _ = fs::remove_dir(t);
            if let Some(p) = t.parent().filter(|p| p.ends_with("remotedisk")) {
                let _ = fs::remove_dir(p); // only if empty
            }
        }
        let _ = fs::remove_dir_all(&self.dir);
        *self.result.lock().unwrap() = Some(format!("final:{}", msg.unwrap_or("ok".into())));
    }
}

/// Talk to a running daemon.
pub fn ask(dir: &Path, cmd: &str, timeout: Option<Duration>) -> Res<String> {
    let mut s = UnixStream::connect(dir.join("ctl")).ctx("not running")?;
    s.set_read_timeout(timeout).ctx("timeout")?;
    writeln!(s, "{cmd}").ctx("ctl")?;
    let mut o = String::new();
    s.read_to_string(&mut o).ctx("ctl")?;
    Ok(o)
}
