//! The remote session: a background process that outlives any single ssh
//! connection, so a network drop does not lose open files.
//!
//! It listens on an abstract unix socket (no files, no ports) that only the
//! same user and root can use. Each ssh connection runs `attach`, which hands its
//! stdin/stdout to the session and then just waits.
use rd_common::link::Link;
use rd_common::sys::*;
use std::collections::HashMap;
use std::ffi::CString;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt};
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

use crate::{block::Block, disks, fs as rfs};

pub fn addr(id: &str) -> Res<SocketAddr> {
    SocketAddr::from_abstract_name(format!("remotedisk-{id}")).ctx("socket name")
}
fn token(id: &str) -> Res<[u8; 16]> {
    let b: Option<Vec<u8>> = (0..16).map(|i| id.get(2 * i..2 * i + 2).and_then(|h| u8::from_str_radix(h, 16).ok())).collect();
    b.filter(|_| id.len() == 32).and_then(|b| b.try_into().ok()).ok_or("bad session id".into())
}

#[derive(Clone)]
pub enum What {
    Path(PathBuf),
    /// Mount this device privately, then serve it.
    Device { dev: PathBuf, fstype: String },
    /// Serve the raw device.
    Block { dev: PathBuf, unmount: bool },
}

pub struct Opts {
    pub id: String,
    pub what: What,
    pub owner: (u32, u32),
    pub groups: Vec<u32>,
    pub local: (u32, u32),
    pub cache_ms: u64,
    pub ro: bool,
    pub grace: Duration,
    /// The passphrase, if the device is a locked LUKS volume.
    pub luks: Option<Vec<u8>>,
}

/// Unlock a LUKS volume for this session. Returns the decrypted device and
/// its file system type.
///
/// A small process stays behind, outside our private mount namespace, and
/// locks the volume again once we are gone, however that happens.
fn unlock(dev: &Path, id: &str, key: &[u8]) -> Res<(PathBuf, String)> {
    use std::process::{Command, Stdio};
    let name = format!("remotedisk-{}", &id[..16.min(id.len())]);
    let c = Command::new("cryptsetup").args(["open", "--type", "luks", "--key-file=-"]).arg(dev).arg(&name)
        .stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn();
    let mut c = c.map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "cryptsetup is not installed on the remote machine".into() } else { format!("cryptsetup: {e}") })?;
    // Exactly the passphrase: a key file from stdin is not cut at a newline.
    let _ = c.stdin.take().unwrap().write_all(key);
    let o = c.wait_with_output().ctx("cryptsetup")?;
    if !o.status.success() {
        let e = String::from_utf8_lossy(&o.stderr).trim().to_string();
        return Err(match o.status.code() {
            Some(2) => format!("Wrong passphrase for {}", dev.display()),
            _ => format!("Could not unlock {}: {e}", dev.display()),
        });
    }
    let (r, w) = std::io::pipe().ctx("pipe")?;
    match cvt(unsafe { libc::fork() }).ctx("fork")? {
        0 => unsafe {
            // Hold nothing of the session's, or its client would wait for us.
            libc::dup2(r.as_raw_fd(), 0);
            libc::close_range(1, u32::MAX, 0);
            let mut b = [0u8; 1];
            while libc::read(0, b.as_mut_ptr().cast(), 1) > 0 {}
            // The session's mounts go away with its namespace, shortly after.
            for _ in 0..150 {
                let s = Command::new("cryptsetup").args(["close", &name]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
                if s.is_ok_and(|s| s.success()) || !Path::new("/dev/mapper").join(&name).exists() {
                    libc::_exit(0);
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            libc::_exit(1)
        },
        _ => {
            drop(r);
            std::mem::forget(w); // closed when this process ends
        }
    }
    let mapped = Path::new("/dev/mapper").join(&name);
    let o = Command::new("blkid").args(["-p", "-o", "value", "-s", "TYPE"]).arg(&mapped).output().ctx("blkid")?;
    let fstype = String::from_utf8_lossy(&o.stdout).trim().to_string();
    match fstype.as_str() {
        t if t.ends_with("_member") => Err(format!("{} contains {t}, not a file system; that is not supported", dev.display())),
        _ => Ok((mapped, fstype)),
    }
}

/// Fork `f` into the background. It reports success through the callback it
/// is given; until then its errors are ours.
pub fn daemonize(f: impl FnOnce(&mut dyn FnMut(&str)) -> Res<()>) -> Res<String> {
    let (mut r, w) = std::io::pipe().ctx("pipe")?;
    match cvt(unsafe { libc::fork() }).ctx("fork")? {
        0 => {
            let mut w = Some(w);
            drop(r);
            unsafe {
                libc::setsid();
                libc::signal(libc::SIGHUP, libc::SIG_IGN);
                libc::signal(libc::SIGPIPE, libc::SIG_IGN);
            }
            let _ = std::env::set_current_dir("/");
            let mut ready = |s: &str| {
                if let Some(mut w) = w.take() {
                    null_stdio();
                    let _ = write!(w, "+{s}");
                }
            };
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut ready)));
            let code = match r {
                Ok(Ok(())) => 0,
                Ok(Err(e)) => {
                    if let Some(mut w) = w.take() {
                        let _ = write!(w, "-{e}");
                    }
                    1
                }
                Err(_) => 2,
            };
            // Threads may still be running; do not wait for them.
            unsafe { libc::_exit(code) }
        }
        _ => {
            drop(w);
            let mut s = String::new();
            r.read_to_string(&mut s).ctx("read")?;
            match s.split_at_checked(1) {
                Some(("+", v)) => Ok(v.to_string()),
                Some((_, e)) => Err(e.to_string()),
                None => Err("the helper stopped unexpectedly".into()),
            }
        }
    }
}

fn open_dir(p: &Path) -> Res<OwnedFd> {
    let f = fs::OpenOptions::new().read(true).custom_flags(libc::O_PATH | libc::O_DIRECTORY).open(p);
    f.map(Into::into).ctx(&p.display().to_string())
}

/// Mount in a private mount namespace. Nobody else sees it, and the kernel
/// cleans it up when this process ends for whatever reason.
fn private_mount(dev: &Path, fstype: &str, o: &Opts) -> Res<PathBuf> {
    cvt(unsafe { libc::unshare(libc::CLONE_NEWNS) }).ctx("unshare")?;
    let none = CString::new("none").unwrap();
    cvt(unsafe { libc::mount(none.as_ptr(), c"/".as_ptr(), std::ptr::null(), libc::MS_REC | libc::MS_PRIVATE, std::ptr::null()) }).ctx("mount --make-rprivate")?;
    let at = ["/mnt", "/media", "/srv", "/opt"].iter().map(Path::new).find(|p| p.is_dir()).ok_or("no directory to mount on")?;
    disks::mount_dev(dev, at, fstype, o.owner.0, o.owner.1, o.ro)?;
    Ok(at.to_path_buf())
}

fn drop_root(o: &Opts) -> Res<()> {
    unsafe {
        cvt(libc::setgroups(o.groups.len(), o.groups.as_ptr())).ctx("setgroups")?;
        cvt(libc::setresgid(o.owner.1, o.owner.1, o.owner.1)).ctx("setgid")?;
        cvt(libc::setresuid(o.owner.0, o.owner.0, o.owner.0)).ctx("setuid")?;
    }
    Ok(())
}

fn ioctl_get<T: Default>(f: &File, req: libc::c_ulong) -> Res<T> {
    let mut v = T::default();
    cvt(unsafe { libc::ioctl(f.as_raw_fd(), req as _, &mut v) }).ctx("ioctl")?;
    Ok(v)
}

enum Serve {
    Fs(Arc<rfs::Fs>),
    Block(Arc<Block>),
}

/// Start a session and return what the client needs to know about it.
pub fn start(o: Opts) -> Res<String> {
    let tok = token(&o.id)?;
    daemonize(move |ready| {
        let limit = raise_nofile();
        let mut info = String::new();
        let mut restore = Vec::new();
        // A locked LUKS volume: from here on, use what is inside.
        let mut what = o.what.clone();
        if let Some(key) = &o.luks {
            match &mut what {
                What::Block { dev, .. } => {
                    let (d, t) = unlock(dev, &o.id, key)?;
                    *dev = d;
                    info = format!("fstype=\"{}\" ", quote_kv(&t));
                }
                What::Device { dev, fstype } => {
                    (*dev, *fstype) = unlock(dev, &o.id, key)?;
                    if fstype.is_empty() {
                        return Err("It is unlocked, but there is no file system in it that the remote machine recognizes. It can only be used exclusively.".into());
                    }
                }
                What::Path(_) => return Err("not an encrypted device".into()),
            }
        }
        let serve = match &what {
            What::Block { dev, unmount } => {
                let meta = fs::metadata(dev).ctx(&dev.display().to_string())?;
                if !meta.file_type().is_block_device() {
                    return Err(format!("{} is not a block device", dev.display()));
                }
                if *unmount {
                    restore = disks::unmount_all(dev)?;
                }
                // O_EXCL on a block device makes the kernel refuse if anything
                // uses it, and refuse everyone else as long as we have it.
                let f = fs::OpenOptions::new().read(true).write(!o.ro).custom_flags(libc::O_EXCL).open(dev);
                let f = f.map_err(|e| {
                    let bad = disks::remount(&restore);
                    let extra = if bad.is_empty() { String::new() } else { format!("\nCould not mount again: {}", bad.join("; ")) };
                    if e.raw_os_error() == Some(libc::EBUSY) {
                        format!("{} is in use on the remote machine (mounted, or used by RAID, LVM, encryption, swap or another remotedisk session){extra}", dev.display())
                    } else {
                        format!("{}: {e}{extra}", dev.display())
                    }
                })?;
                let size: u64 = ioctl_get(&f, 0x80081272)?;
                let bs: i32 = ioctl_get(&f, 0x1268)?;
                let sys = format!("/sys/dev/block/{}:{}", libc::major(meta.rdev()), libc::minor(meta.rdev()));
                let q = |n: &str| {
                    [format!("{sys}/queue/{n}"), format!("{sys}/../queue/{n}")].iter().find_map(|p| fs::read_to_string(p).ok()).unwrap_or_default().trim().to_string()
                };
                let discard = q("discard_max_bytes").parse().unwrap_or(0u64) > 0;
                info += &format!("size=\"{size}\" bs=\"{bs}\" rota=\"{}\" discard=\"{}\"", q("rotational"), discard as u8);
                Serve::Block(Block::new(f, o.ro))
            }
            w => {
                let root = match w {
                    What::Device { dev, fstype } => {
                        let p = private_mount(dev, fstype, &o)?;
                        let d = open_dir(&p);
                        drop_root(&o)?;
                        d?
                    }
                    What::Path(p) => {
                        // The server service starts us as root: access must
                        // still be exactly that of the user.
                        if unsafe { libc::geteuid() } == 0 {
                            drop_root(&o)?;
                        }
                        open_dir(p)?
                    }
                    What::Block { .. } => unreachable!(),
                };
                let cfg = rfs::Config {
                    uid: (o.owner.0, o.local.0),
                    gid: (o.owner.1, o.local.1),
                    cache_ms: o.cache_ms,
                    max_dir_fds: (limit / 2).clamp(16, 20000) as usize,
                    read_only: o.ro,
                };
                Serve::Fs(rfs::Fs::new(root, cfg).ctx("open")?)
            }
        };

        let lis = UnixListener::bind_addr(&addr(&o.id)?).ctx("listen")?;
        let serve = Arc::new(serve);
        let (qtx, qrx) = mpsc::channel::<()>();
        let link = {
            let s = serve.clone();
            let qtx = Mutex::new(qtx.clone());
            // First byte: 0 = request for the disk, 1 = message for the session.
            Link::new(tok, None, Box::new(move |mut m| match m.pop() {
                Some(0) => match &*s {
                    Serve::Fs(f) => f.dispatch(m),
                    Serve::Block(b) => b.dispatch(m),
                },
                Some(1) if m == b"quit" => drop(qtx.lock().unwrap().send(())),
                _ => {}
            }))
        };
        match &*serve {
            Serve::Fs(f) => f.start(link.clone()),
            Serve::Block(b) => b.start(link.clone()),
        }
        {
            let (link, qtx) = (link.clone(), qtx.clone());
            let owner = o.owner.0;
            let desc = match &o.what {
                What::Path(p) => format!("shared {}", p.display()),
                What::Device { dev, .. } => format!("shared {}", dev.display()),
                What::Block { dev, .. } => format!("exclusive {}", dev.display()),
            };
            std::thread::spawn(move || {
                for c in lis.incoming().flatten() {
                    if !peer_uid(&c).is_ok_and(|u| u == owner || u == 0) {
                        continue;
                    }
                    let _ = c.set_read_timeout(Some(Duration::from_secs(5)));
                    let Ok((tag, fds)) = recv_fds(c.as_raw_fd()) else { continue };
                    match tag {
                        b'A' if fds.len() == 2 => {
                            let link = link.clone();
                            std::thread::spawn(move || {
                                let mut it = fds.into_iter();
                                let (r, w) = (it.next().unwrap(), it.next().unwrap());
                                if link.attach(r, w, Duration::from_secs(20)).is_ok() {
                                    link.wait_down();
                                }
                                drop(c); // lets the ssh command end
                            });
                        }
                        b'I' => {
                            let st = if link.is_up() { "connected".into() } else { format!("disconnected for {}s", link.down_for().map_or(0, |d| d.as_secs())) };
                            let _ = write!(&c, "{desc} ({st})");
                        }
                        b'Q' => {
                            let _ = qtx.send(());
                        }
                        _ => {}
                    }
                }
            });
        }
        ready(&info);

        // Wait for the client to say goodbye, or give up on it.
        let quit = loop {
            match qrx.recv_timeout(Duration::from_secs(1)) {
                Ok(()) => break true,
                _ if link.down_for().is_some_and(|d| d > o.grace) => break false,
                _ => {}
            }
        };
        let r = match &*serve {
            Serve::Fs(f) => f.finish(),
            Serve::Block(b) => b.finish(),
        };
        let mut msg = match r {
            Ok(()) => "ok".to_string(),
            Err(e) => format!("error: the remote machine could not write everything to the disk: {e}"),
        };
        if let Serve::Block(_) = &*serve {
            // Release the device before mounting it again.
            unsafe { close_block_fds() };
            let bad = disks::remount(&restore);
            if !bad.is_empty() {
                msg = format!("{msg}\nCould not mount again on the remote machine: {}", bad.join("; "));
            }
        }
        if quit {
            msg.push('\x01');
            // The last byte says "session message", see above.
            link.send(msg.into_bytes(), true);
            link.wait_down_or(Duration::from_secs(10));
        }
        Ok(())
    })
}

/// The device is owned by thread pools that never end, so close it by number.
///
/// # Safety
/// Only call once all requests are finished; the process exits right after.
unsafe fn close_block_fds() {
    for e in fs::read_dir("/proc/self/fd").into_iter().flatten().flatten() {
        let Some(n) = e.file_name().to_str().and_then(|s| s.parse::<i32>().ok()) else { continue };
        if fs::metadata(format!("/proc/self/fd/{n}")).is_ok_and(|m| m.file_type().is_block_device()) {
            drop(OwnedFd::from_raw_fd(n));
        }
    }
}

/// `owner`: whose sessions to accept besides our own, when called by root.
fn connect(id: &str, owner: Option<u32>) -> Res<UnixStream> {
    let s = UnixStream::connect_addr(&addr(id)?).map_err(|_| "RD-GONE".to_string())?;
    // Someone else could have taken the name after our session ended.
    let me = unsafe { libc::getuid() };
    match peer_uid(&s) {
        Ok(u) if u == me || u == 0 || me == 0 && Some(u) == owner => Ok(s),
        _ => Err("RD-GONE".into()),
    }
}

pub fn attach(id: &str, owner: Option<u32>) -> Res<()> {
    let mut s = connect(id, owner)?;
    send_fds(s.as_raw_fd(), b'A', &[0, 1]).ctx("attach")?;
    let _ = s.read(&mut [0]);
    Ok(())
}

fn ids() -> Vec<String> {
    let t = fs::read_to_string("/proc/net/unix").unwrap_or_default();
    let mut v: Vec<String> = t.lines().filter_map(|l| l.split_once("@remotedisk-").map(|x| x.1.trim().to_string())).collect();
    v.sort();
    v.dedup();
    v
}

/// Sessions of this user that are still running.
pub fn sessions(owner: Option<u32>) -> HashMap<String, String> {
    let mut m = HashMap::new();
    for id in ids() {
        if let Ok(mut s) = connect(&id, owner) {
            let mut t = String::new();
            if send_fds(s.as_raw_fd(), b'I', &[]).is_ok() && s.read_to_string(&mut t).is_ok() {
                m.insert(id, t);
            }
        }
    }
    m
}

pub fn stop(id: &str, owner: Option<u32>) -> Res<()> {
    let s = connect(id, owner).map_err(|_| "no such session".to_string())?;
    send_fds(s.as_raw_fd(), b'Q', &[]).ctx("stop")
}
