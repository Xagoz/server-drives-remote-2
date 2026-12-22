//! Shared mode: executes FUSE requests against a directory of this machine,
//! as the user who logged in. The kernel here does all permission checks.
//!
//! Inodes are remembered by name (parent + name), not by open descriptor, so
//! caching a million files locally costs no descriptors here. Every use checks
//! that the name still leads to the same inode; if someone on this machine
//! renamed or replaced it we answer ESTALE and the kernel looks it up again.
use rd_common::fuse::{self as f, op, Pod};
use rd_common::link::Link;
use rd_common::sys::{cvt, cvtl};
use std::collections::{HashMap, VecDeque};
use std::ffi::{CStr, CString};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, RwLock};

use crate::pool::Pool;

type R<T> = io::Result<T>;
/// (device, inode, birth time): the birth time catches reused inode numbers.
type Key = (u64, u64, u64);

const WRITERS: usize = 8;
const WORKERS: usize = 24;
const MAX_NAMES: usize = 8;

pub struct Config {
    /// (remote uid, local uid), swapped in both directions.
    pub uid: (u32, u32),
    pub gid: (u32, u32),
    /// How long the local kernel may trust attributes and names.
    pub cache_ms: u64,
    pub max_dir_fds: usize,
    pub read_only: bool,
}

struct Node {
    id: u64,
    key: Key,
    st: Mutex<NodeSt>,
    /// Writes that were received but not executed yet. Everything that could
    /// observe the file waits for them.
    writes: Mutex<u32>,
    wcv: Condvar,
}

#[derive(Default)]
struct NodeSt {
    names: VecDeque<(u64, CString)>,
    refs: u64,
    dirfd: Option<Arc<OwnedFd>>,
    open: Vec<Arc<Handle>>,
    /// (mtime, ctime, size) when last opened, to decide if the page cache is valid.
    sig: Option<(i64, i64, u64)>,
}

struct Handle {
    fh: u64,
    fd: OwnedFd,
    append: bool,
    dir: Mutex<DirPos>,
}

#[derive(Default)]
struct DirPos {
    buf: Vec<u8>,
    pos: usize,
    off: u64,
}

#[derive(Default)]
struct Nodes {
    by_id: HashMap<u64, Arc<Node>>,
    by_key: HashMap<Key, u64>,
}

pub struct Fs {
    cfg: Config,
    root_dev: u64,
    nodes: RwLock<Nodes>,
    handles: RwLock<HashMap<u64, Arc<Handle>>>,
    next: AtomicU64,
    dirfds: Mutex<VecDeque<u64>>,
    link: OnceLock<Arc<Link>>,
    workers: OnceLock<Arc<Pool>>,
    writers: OnceLock<Vec<Arc<Pool>>>,
}

fn err<T>(e: i32) -> R<T> {
    Err(io::Error::from_raw_os_error(e))
}
fn stale<T>() -> R<T> {
    err(libc::ESTALE)
}

fn statx(dir: RawFd, name: &CStr) -> R<libc::statx> {
    let mut s: libc::statx = unsafe { std::mem::zeroed() };
    let fl = libc::AT_SYMLINK_NOFOLLOW | libc::AT_NO_AUTOMOUNT | libc::AT_EMPTY_PATH;
    cvt(unsafe { libc::statx(dir, name.as_ptr(), fl, libc::STATX_BASIC_STATS | libc::STATX_BTIME, &mut s) })?;
    Ok(s)
}
fn dev_of(s: &libc::statx) -> u64 {
    libc::makedev(s.stx_dev_major, s.stx_dev_minor)
}
fn key_of(s: &libc::statx) -> Key {
    let b = if s.stx_mask & libc::STATX_BTIME != 0 {
        (s.stx_btime.tv_sec as u64).wrapping_mul(1_000_000_000).wrapping_add(s.stx_btime.tv_nsec as u64)
    } else {
        0
    };
    (dev_of(s), s.stx_ino, b)
}
fn ns(t: &libc::statx_timestamp) -> i64 {
    t.tv_sec.wrapping_mul(1_000_000_000).wrapping_add(t.tv_nsec as i64)
}
fn sig_of(s: &libc::statx) -> (i64, i64, u64) {
    (ns(&s.stx_mtime), ns(&s.stx_ctime), s.stx_size)
}
fn is_dir(s: &libc::statx) -> bool {
    s.stx_mode as u32 & libc::S_IFMT == libc::S_IFDIR
}
fn openat(dir: RawFd, name: &CStr, flags: i32, mode: u32) -> R<OwnedFd> {
    let fd = cvt(unsafe { libc::openat(dir, name.as_ptr(), flags | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NOCTTY, mode) })?;
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// Where an operation should be applied: an open descriptor, or a name in a directory.
enum At {
    Fd(Arc<Handle>),
    Dir(Arc<OwnedFd>),
    Name(Arc<OwnedFd>, CString),
}
impl At {
    fn raw(&self) -> (RawFd, &CStr) {
        match self {
            At::Fd(h) => (h.fd.as_raw_fd(), c""),
            At::Dir(d) => (d.as_raw_fd(), c""),
            At::Name(d, n) => (d.as_raw_fd(), n),
        }
    }
    /// A path that reaches the object, for calls that only take paths.
    fn proc_path(&self) -> CString {
        let s = match self {
            At::Fd(h) => format!("/proc/self/fd/{}", h.fd.as_raw_fd()).into_bytes(),
            At::Dir(d) => format!("/proc/self/fd/{}/.", d.as_raw_fd()).into_bytes(),
            At::Name(d, n) => {
                let mut v = format!("/proc/self/fd/{}/", d.as_raw_fd()).into_bytes();
                v.extend_from_slice(n.to_bytes());
                v
            }
        };
        CString::new(s).unwrap()
    }
    /// Whether the final path component must not be followed if it is a link.
    fn is_fd(&self) -> bool {
        matches!(self, At::Fd(_))
    }
}

fn arg<T: Pod>(b: &[u8]) -> R<T> {
    f::read(b).ok_or_else(|| io::Error::from_raw_os_error(libc::EINVAL))
}
fn arg_name(b: &[u8]) -> R<(CString, &[u8])> {
    let i = b.iter().position(|&c| c == 0).ok_or_else(|| io::Error::from_raw_os_error(libc::EINVAL))?;
    Ok((CString::new(&b[..i]).unwrap(), &b[i + 1..]))
}
/// Names from the other side must be single path components.
fn name(b: &[u8]) -> R<(CString, &[u8])> {
    let (n, r) = arg_name(b)?;
    let v = n.to_bytes();
    if v.is_empty() || v == b"." || v == b".." || v.contains(&b'/') { err(libc::EINVAL) } else { Ok((n, r)) }
}

impl Fs {
    pub fn new(root: OwnedFd, cfg: Config) -> R<Arc<Fs>> {
        let s = statx(root.as_raw_fd(), c"")?;
        if !is_dir(&s) {
            return err(libc::ENOTDIR);
        }
        let node = Arc::new(Node {
            id: f::ROOT,
            key: key_of(&s),
            st: Mutex::new(NodeSt { refs: 1, dirfd: Some(Arc::new(root)), ..Default::default() }),
            writes: Mutex::new(0),
            wcv: Condvar::new(),
        });
        let mut nodes = Nodes::default();
        nodes.by_key.insert(node.key, f::ROOT);
        nodes.by_id.insert(f::ROOT, node);
        unsafe { libc::umask(0) }; // the local kernel already applied the caller's umask
        Ok(Arc::new(Fs {
            cfg,
            root_dev: dev_of(&s),
            nodes: RwLock::new(nodes),
            handles: RwLock::new(HashMap::new()),
            next: AtomicU64::new(2),
            dirfds: Mutex::new(VecDeque::new()),
            link: OnceLock::new(),
            workers: OnceLock::new(),
            writers: OnceLock::new(),
        }))
    }

    pub fn start(self: &Arc<Self>, link: Arc<Link>) {
        let _ = self.link.set(link);
        let me = self.clone();
        let _ = self.workers.set(Pool::new("worker", WORKERS, move |m| me.handle(m)));
        let w = (0..WRITERS).map(|_| {
            let me = self.clone();
            Pool::new("writer", 1, move |m| me.handle_write(m))
        });
        let _ = self.writers.set(w.collect());
    }

    /// Called by the link for each message, in order.
    pub fn dispatch(&self, msg: Vec<u8>) {
        let Some(h) = f::read::<f::InHeader>(&msg) else { return };
        if h.opcode == op::WRITE {
            // All writes to one file go through one thread, so they are
            // applied in the order they were made.
            if let Ok(n) = self.node(h.nodeid) {
                *n.writes.lock().unwrap() += 1;
            }
            self.writers.get().unwrap()[h.nodeid as usize % WRITERS].push(msg);
        } else {
            self.workers.get().unwrap().push(msg);
        }
    }

    /// Finish queued work and push everything to the disk.
    pub fn finish(&self) -> R<()> {
        self.writers.get().unwrap().iter().for_each(|w| w.drain());
        self.workers.get().unwrap().drain();
        let r = self.node(f::ROOT).and_then(|n| {
            let d = openat(self.dirfd(&n)?.as_raw_fd(), c".", libc::O_RDONLY | libc::O_DIRECTORY, 0)?;
            cvt(unsafe { libc::syncfs(d.as_raw_fd()) }).map(|_| ())
        });
        self.handles.write().unwrap().clear();
        self.nodes.write().unwrap().by_id.clear();
        r
    }

    fn reply(&self, unique: u64, r: R<Vec<u8>>) {
        let mut m = match r {
            Ok(b) => f::reply(unique, 0, &b),
            Err(e) => f::reply(unique, e.raw_os_error().unwrap_or(libc::EIO), &[]),
        };
        let urgent = m.len() < 4096;
        m.push(0); // tag: reply to a disk request
        self.link.get().unwrap().send(m, urgent);
    }

    // ---- nodes ----

    fn node(&self, id: u64) -> R<Arc<Node>> {
        self.nodes.read().unwrap().by_id.get(&id).cloned().ok_or_else(|| io::Error::from_raw_os_error(libc::ESTALE))
    }

    fn settle(&self, n: &Node) {
        let mut w = n.writes.lock().unwrap();
        while *w > 0 {
            w = n.wcv.wait(w).unwrap();
        }
    }

    /// The descriptor of a directory, reopened by name if we dropped it.
    fn dirfd(&self, n: &Arc<Node>) -> R<Arc<OwnedFd>> {
        if let Some(d) = &n.st.lock().unwrap().dirfd {
            return Ok(d.clone());
        }
        let names: Vec<_> = n.st.lock().unwrap().names.iter().cloned().collect();
        for (p, name) in names {
            let Ok(pfd) = self.node(p).and_then(|p| self.dirfd(&p)) else { continue };
            let Ok(d) = openat(pfd.as_raw_fd(), &name, libc::O_PATH | libc::O_DIRECTORY, 0) else { continue };
            if statx(d.as_raw_fd(), c"").is_ok_and(|s| key_of(&s) == n.key) {
                let d = Arc::new(d);
                n.st.lock().unwrap().dirfd = Some(d.clone());
                let mut q = self.dirfds.lock().unwrap();
                q.push_back(n.id);
                let old = if q.len() > self.cfg.max_dir_fds { q.pop_front() } else { None };
                drop(q);
                if let Some(o) = old.filter(|&o| o != n.id).and_then(|o| self.node(o).ok()) {
                    o.st.lock().unwrap().dirfd = None;
                }
                return Ok(d);
            }
        }
        stale()
    }
    fn dir(&self, id: u64) -> R<Arc<OwnedFd>> {
        self.dirfd(&self.node(id)?)
    }

    /// Find an object and its current attributes.
    fn find(&self, n: &Arc<Node>) -> R<(At, libc::statx)> {
        let (open, is_dirfd, names) = {
            let s = n.st.lock().unwrap();
            (s.open.last().cloned(), s.dirfd.clone(), s.names.clone())
        };
        if let Some(h) = open {
            let s = statx(h.fd.as_raw_fd(), c"")?;
            return Ok((At::Fd(h), s));
        }
        if let Some(d) = is_dirfd {
            let s = statx(d.as_raw_fd(), c"")?;
            return Ok((At::Dir(d), s));
        }
        for (p, name) in names {
            let Ok(d) = self.dir(p) else { continue };
            match statx(d.as_raw_fd(), &name) {
                Ok(s) if key_of(&s) == n.key => return Ok((At::Name(d, name), s)),
                Err(e) if !matches!(e.raw_os_error(), Some(libc::ENOENT | libc::ENOTDIR)) => return Err(e),
                _ => {}
            }
        }
        stale()
    }

    /// Register that the kernel now knows `parent/name`, which is `s`.
    fn remember(&self, parent: u64, name: &CStr, s: &libc::statx) -> Arc<Node> {
        let key = key_of(s);
        let mut t = self.nodes.write().unwrap();
        let n = match t.by_key.get(&key).and_then(|id| t.by_id.get(id)) {
            Some(n) => n.clone(),
            None => {
                let n = Arc::new(Node {
                    id: self.next.fetch_add(1, Ordering::Relaxed),
                    key,
                    st: Default::default(),
                    writes: Mutex::new(0),
                    wcv: Condvar::new(),
                });
                t.by_key.insert(key, n.id);
                t.by_id.insert(n.id, n.clone());
                n
            }
        };
        let mut st = n.st.lock().unwrap();
        st.refs += 1;
        if n.id != f::ROOT && st.names.front().is_none_or(|(p, x)| *p != parent || x.as_c_str() != name) {
            st.names.retain(|(p, x)| *p != parent || x.as_c_str() != name);
            st.names.push_front((parent, name.to_owned()));
            st.names.truncate(MAX_NAMES);
        }
        drop(st);
        n
    }

    fn forget(&self, id: u64, count: u64) {
        let mut t = self.nodes.write().unwrap();
        let Some(n) = t.by_id.get(&id).cloned() else { return };
        let mut st = n.st.lock().unwrap();
        st.refs = st.refs.saturating_sub(count);
        if st.refs == 0 && id != f::ROOT {
            t.by_id.remove(&id);
            t.by_key.remove(&n.key);
        }
    }

    fn drop_name(&self, parent: u64, name: &CStr, key: Option<Key>) {
        let t = self.nodes.read().unwrap();
        if let Some(n) = key.and_then(|k| t.by_key.get(&k)).and_then(|id| t.by_id.get(id)) {
            n.st.lock().unwrap().names.retain(|(p, x)| *p != parent || x.as_c_str() != name);
        }
    }

    // ---- replies ----

    fn swap(&self, id: u32, (a, b): (u32, u32)) -> u32 {
        if id == a { b } else if id == b { a } else { id }
    }

    fn attr(&self, s: &libc::statx) -> f::Attr {
        // Keep inode numbers unique if another file system is mounted below.
        let dev = dev_of(s);
        let ino = if dev == self.root_dev { s.stx_ino } else { s.stx_ino ^ dev.wrapping_mul(0x9E37_79B9_7F4A_7C15) };
        f::Attr {
            ino,
            size: s.stx_size,
            blocks: s.stx_blocks,
            atime: s.stx_atime.tv_sec as u64,
            mtime: s.stx_mtime.tv_sec as u64,
            ctime: s.stx_ctime.tv_sec as u64,
            atimensec: s.stx_atime.tv_nsec,
            mtimensec: s.stx_mtime.tv_nsec,
            ctimensec: s.stx_ctime.tv_nsec,
            mode: s.stx_mode as u32,
            nlink: s.stx_nlink,
            uid: self.swap(s.stx_uid, self.cfg.uid),
            gid: self.swap(s.stx_gid, self.cfg.gid),
            rdev: (s.stx_rdev_minor & 0xff) | (s.stx_rdev_major << 8) | ((s.stx_rdev_minor & !0xff) << 12),
            blksize: s.stx_blksize,
            flags: 0,
        }
    }
    fn valid(&self) -> (u64, u32) {
        (self.cfg.cache_ms / 1000, (self.cfg.cache_ms % 1000) as u32 * 1_000_000)
    }
    fn entry(&self, id: u64, s: &libc::statx) -> f::EntryOut {
        let (sec, nsec) = self.valid();
        f::EntryOut {
            nodeid: id, generation: 0, entry_valid: sec, attr_valid: sec,
            entry_valid_nsec: nsec, attr_valid_nsec: nsec, attr: self.attr(s),
        }
    }
    fn attr_out(&self, s: &libc::statx) -> Vec<u8> {
        let (sec, nsec) = self.valid();
        f::bytes(&f::AttrOut { attr_valid: sec, attr_valid_nsec: nsec, dummy: 0, attr: self.attr(s) }).to_vec()
    }

    /// Look a name up and register it. Waits for writes still in flight so
    /// that the size is right.
    fn look(&self, parent: u64, d: &OwnedFd, name: &CStr) -> R<(Arc<Node>, f::EntryOut)> {
        let mut s = statx(d.as_raw_fd(), name)?;
        let n = self.remember(parent, name, &s);
        if *n.writes.lock().unwrap() > 0 {
            self.settle(&n);
            if let Ok((_, t)) = self.find(&n) {
                s = t;
            }
        }
        let mut e = self.entry(n.id, &s);
        let p = CString::new([format!("/proc/self/fd/{}/", d.as_raw_fd()).as_bytes(), name.to_bytes()].concat()).unwrap();
        e.attr.flags = xattr_flag(unsafe { libc::llistxattr(p.as_ptr(), std::ptr::null_mut(), 0) });
        Ok((n, e))
    }

    fn handle_ref(&self, fh: u64) -> R<Arc<Handle>> {
        self.handles.read().unwrap().get(&fh).cloned().ok_or_else(|| io::Error::from_raw_os_error(libc::EBADF))
    }
    fn add_handle(&self, n: &Node, fd: OwnedFd, append: bool) -> Arc<Handle> {
        let fh = self.next.fetch_add(1, Ordering::Relaxed);
        let h = Arc::new(Handle { fh, fd, append, dir: Default::default() });
        self.handles.write().unwrap().insert(fh, h.clone());
        n.st.lock().unwrap().open.push(h.clone());
        h
    }

    // ---- requests ----

    fn handle(&self, msg: Vec<u8>) {
        let h: f::InHeader = f::read(&msg).unwrap();
        let b = &msg[f::IN_HDR..];
        match h.opcode {
            op::FORGET => {
                if let Ok(c) = arg::<u64Pod>(b) {
                    self.forget(h.nodeid, c.0);
                }
            }
            op::BATCH_FORGET => {
                if let Ok(c) = arg::<f::BatchForgetIn>(b) {
                    for e in b[8..].chunks_exact(16).take(c.count as usize) {
                        let e: f::ForgetOne = f::read(e).unwrap();
                        self.forget(e.nodeid, e.nlookup);
                    }
                }
            }
            _ => {
                let r = if self.cfg.read_only && mutates(h.opcode, b) { err(libc::EROFS) } else { self.run(&h, b) };
                self.reply(h.unique, r)
            }
        }
    }

    fn handle_write(&self, msg: Vec<u8>) {
        let h: f::InHeader = f::read(&msg).unwrap();
        let r = if self.cfg.read_only { err(libc::EROFS) } else { self.write(&msg[f::IN_HDR..]) };
        // Reply first: a flush that waited for this write must be answered later.
        self.reply(h.unique, r);
        if let Ok(n) = self.node(h.nodeid) {
            let mut w = n.writes.lock().unwrap();
            *w = w.saturating_sub(1);
            if *w == 0 {
                n.wcv.notify_all();
            }
        }
    }

    fn write(&self, b: &[u8]) -> R<Vec<u8>> {
        let a: f::WriteIn = arg(b)?;
        let mut data = b.get(size_of::<f::WriteIn>()..).and_then(|d| d.get(..a.size as usize)).ok_or_else(|| io::Error::from_raw_os_error(libc::EINVAL))?;
        let h = self.handle_ref(a.fh)?;
        let mut off = a.offset as i64;
        // Pages written through mmap have a fixed place even in append mode.
        let append = h.append && a.write_flags & f::WRITE_CACHE == 0;
        while !data.is_empty() {
            let n = if append {
                let iov = libc::iovec { iov_base: data.as_ptr() as *mut _, iov_len: data.len() };
                cvtl(unsafe { libc::pwritev2(h.fd.as_raw_fd(), &iov, 1, 0, libc::RWF_APPEND) })
            } else {
                cvtl(unsafe { libc::pwrite(h.fd.as_raw_fd(), data.as_ptr().cast(), data.len(), off) })
            };
            match n {
                Ok(0) => return err(libc::EIO),
                Ok(n) => {
                    data = &data[n..];
                    off += n as i64;
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(f::bytes(&f::WriteOut { size: a.size, padding: 0 }).to_vec())
    }

    fn run(&self, h: &f::InHeader, b: &[u8]) -> R<Vec<u8>> {
        let n = if h.nodeid != 0 {
            let n = self.node(h.nodeid)?;
            self.settle(&n);
            Some(n)
        } else {
            None
        };
        let n = || n.as_ref().ok_or_else(|| io::Error::from_raw_os_error(libc::EINVAL));
        match h.opcode {
            op::LOOKUP => {
                let (name, _) = name(b)?;
                match self.look(h.nodeid, &*self.dirfd(n()?)?, &name) {
                    Ok((_, e)) => Ok(f::bytes(&e).to_vec()),
                    Err(e) if e.raw_os_error() == Some(libc::ENOENT) => {
                        // Let the kernel remember for a moment that it does not exist.
                        let (sec, nsec) = self.valid();
                        Ok(f::bytes(&f::EntryOut { entry_valid: sec, entry_valid_nsec: nsec, ..Default::default() }).to_vec())
                    }
                    Err(e) => Err(e),
                }
            }
            op::GETATTR => Ok(self.attr_out(&self.find(n()?)?.1)),
            op::SETATTR => self.setattr(n()?, arg(b)?),
            op::READLINK => {
                let (at, _) = self.find(n()?)?;
                let (d, name) = at.raw();
                let mut v = vec![0u8; 4096];
                let l = cvtl(unsafe { libc::readlinkat(d, name.as_ptr(), v.as_mut_ptr().cast(), v.len()) })?;
                v.truncate(l);
                Ok(v)
            }
            op::SYMLINK => {
                let (name, rest) = name(b)?;
                let (target, _) = arg_name(rest)?;
                self.make(n()?, &name, |d| unsafe { libc::symlinkat(target.as_ptr(), d, name.as_ptr()) })
            }
            op::MKNOD => {
                let a: f::MknodIn = arg(b)?;
                let (name, _) = name(&b[size_of::<f::MknodIn>()..])?;
                let dev = libc::makedev((a.rdev >> 8) & 0xfff, (a.rdev & 0xff) | ((a.rdev >> 12) & 0xfff00));
                self.make(n()?, &name, |d| unsafe { libc::mknodat(d, name.as_ptr(), a.mode, dev) })
            }
            op::MKDIR => {
                let a: f::MkdirIn = arg(b)?;
                let (name, _) = name(&b[size_of::<f::MkdirIn>()..])?;
                self.make(n()?, &name, |d| unsafe { libc::mkdirat(d, name.as_ptr(), a.mode) })
            }
            op::UNLINK | op::RMDIR => {
                let (name, _) = name(b)?;
                let d = self.dirfd(n()?)?;
                let key = statx(d.as_raw_fd(), &name).ok().map(|s| key_of(&s));
                let fl = if h.opcode == op::RMDIR { libc::AT_REMOVEDIR } else { 0 };
                cvt(unsafe { libc::unlinkat(d.as_raw_fd(), name.as_ptr(), fl) })?;
                self.drop_name(h.nodeid, &name, key);
                Ok(vec![])
            }
            op::RENAME | op::RENAME2 => {
                let (newdir, flags, rest) = if h.opcode == op::RENAME {
                    (arg::<u64Pod>(b)?.0, 0, &b[8..])
                } else {
                    let a: f::Rename2In = arg(b)?;
                    (a.newdir, a.flags, &b[size_of::<f::Rename2In>()..])
                };
                let (from, rest) = name(rest)?;
                let (to, _) = name(rest)?;
                let (d1, d2) = (self.dirfd(n()?)?, self.dir(newdir)?);
                let key = |d: &OwnedFd, x: &CStr| statx(d.as_raw_fd(), x).ok().map(|s| key_of(&s));
                let (k1, k2) = (key(&d1, &from), key(&d2, &to));
                let r = unsafe { libc::syscall(libc::SYS_renameat2, d1.as_raw_fd(), from.as_ptr(), d2.as_raw_fd(), to.as_ptr(), flags) };
                cvtl(r as isize)?;
                self.drop_name(h.nodeid, &from, k1);
                self.drop_name(newdir, &to, k2);
                self.add_name(newdir, &to, k1);
                if flags & libc::RENAME_EXCHANGE != 0 {
                    self.add_name(h.nodeid, &from, k2);
                }
                Ok(vec![])
            }
            op::LINK => {
                let old = self.node(arg::<u64Pod>(b)?.0)?;
                let (name, _) = name(&b[8..])?;
                self.settle(&old);
                let (at, _) = self.find(&old)?;
                let d = self.dirfd(n()?)?;
                let r = if at.is_fd() {
                    let p = at.proc_path();
                    unsafe { libc::linkat(libc::AT_FDCWD, p.as_ptr(), d.as_raw_fd(), name.as_ptr(), libc::AT_SYMLINK_FOLLOW) }
                } else {
                    let (o, on) = at.raw();
                    unsafe { libc::linkat(o, on.as_ptr(), d.as_raw_fd(), name.as_ptr(), 0) }
                };
                cvt(r)?;
                Ok(f::bytes(&self.look(h.nodeid, &d, &name)?.1).to_vec())
            }
            op::OPEN => self.open(n()?, arg::<f::OpenIn>(b)?.flags as i32),
            op::CREATE => {
                let a: f::CreateIn = arg(b)?;
                let (name, _) = name(&b[size_of::<f::CreateIn>()..])?;
                let d = self.dirfd(n()?)?;
                let fl = a.flags as i32;
                let keep = libc::O_ACCMODE | libc::O_EXCL | libc::O_TRUNC;
                let fd = openat(d.as_raw_fd(), &name, (fl & keep) | libc::O_CREAT, a.mode & 0o7777)?;
                let s = statx(fd.as_raw_fd(), c"")?;
                let c = self.remember(h.nodeid, &name, &s);
                let hd = self.add_handle(&c, fd, fl & libc::O_APPEND != 0);
                let mut e = self.entry(c.id, &s);
                e.attr.flags = xattr_flag(unsafe { libc::flistxattr(hd.fd.as_raw_fd(), std::ptr::null_mut(), 0) });
                let mut v = f::bytes(&e).to_vec();
                v.extend_from_slice(f::bytes(&f::OpenOut { fh: hd.fh, open_flags: 0, backing_id: 0 }));
                Ok(v)
            }
            op::READ => {
                let a: f::ReadIn = arg(b)?;
                let hd = self.handle_ref(a.fh)?;
                read_at(hd.fd.as_raw_fd(), a.offset, (a.size as usize).min(4 * f::MAX_IO))
            }
            op::STATFS => {
                let d = self.dir(f::ROOT)?;
                let mut s: libc::statvfs64 = unsafe { std::mem::zeroed() };
                // An O_PATH descriptor is fine for fstatvfs since Linux 3.12.
                cvt(unsafe { libc::fstatvfs64(d.as_raw_fd(), &mut s) })?;
                Ok(f::bytes(&f::StatfsOut {
                    blocks: s.f_blocks, bfree: s.f_bfree, bavail: s.f_bavail, files: s.f_files, ffree: s.f_ffree,
                    bsize: s.f_bsize as u32, namelen: s.f_namemax as u32, frsize: s.f_frsize as u32, ..Default::default()
                }).to_vec())
            }
            op::RELEASE | op::RELEASEDIR => {
                let a: f::ReleaseIn = arg(b)?;
                self.handles.write().unwrap().remove(&a.fh);
                n()?.st.lock().unwrap().open.retain(|h| h.fh != a.fh);
                Ok(vec![])
            }
            op::FLUSH => Ok(vec![]), // settle() above waited for the writes
            op::FSYNC | op::FSYNCDIR => {
                let a: f::FsyncIn = arg(b)?;
                let hd = self.handle_ref(a.fh)?;
                let fd = hd.fd.as_raw_fd();
                cvt(unsafe { if a.flags & 1 != 0 { libc::fdatasync(fd) } else { libc::fsync(fd) } })?;
                Ok(vec![])
            }
            op::SETXATTR => {
                let a: f::SetxattrIn = arg(b)?;
                let (name, val) = arg_name(&b[size_of::<f::SetxattrIn>()..])?;
                let val = val.get(..a.size as usize).ok_or_else(|| io::Error::from_raw_os_error(libc::EINVAL))?;
                let (at, _) = self.find(n()?)?;
                let p = at.proc_path();
                let call = if at.is_fd() { libc::setxattr } else { libc::lsetxattr };
                cvt(unsafe { call(p.as_ptr(), name.as_ptr(), val.as_ptr().cast(), val.len(), a.flags as i32) })?;
                Ok(vec![])
            }
            op::GETXATTR | op::LISTXATTR => {
                let a: f::GetxattrIn = arg(b)?;
                let (at, _) = self.find(n()?)?;
                let p = at.proc_path();
                let mut v = vec![0u8; (a.size as usize).min(1 << 17)];
                let l = if h.opcode == op::GETXATTR {
                    let (name, _) = arg_name(&b[size_of::<f::GetxattrIn>()..])?;
                    let call = if at.is_fd() { libc::getxattr } else { libc::lgetxattr };
                    cvtl(unsafe { call(p.as_ptr(), name.as_ptr(), v.as_mut_ptr().cast(), v.len()) })?
                } else {
                    let call = if at.is_fd() { libc::listxattr } else { libc::llistxattr };
                    cvtl(unsafe { call(p.as_ptr(), v.as_mut_ptr().cast(), v.len()) })?
                };
                if a.size == 0 {
                    return Ok(f::bytes(&f::GetxattrIn { size: l as u32, padding: 0 }).to_vec());
                }
                v.truncate(l);
                Ok(v)
            }
            op::REMOVEXATTR => {
                let (name, _) = arg_name(b)?;
                let (at, _) = self.find(n()?)?;
                let p = at.proc_path();
                let call = if at.is_fd() { libc::removexattr } else { libc::lremovexattr };
                cvt(unsafe { call(p.as_ptr(), name.as_ptr()) })?;
                Ok(vec![])
            }
            op::ACCESS => {
                let a: f::AccessIn = arg(b)?;
                let (at, _) = self.find(n()?)?;
                let p = at.proc_path();
                cvt(unsafe { libc::access(p.as_ptr(), a.mask as i32) })?;
                Ok(vec![])
            }
            op::OPENDIR => {
                let n = n()?;
                let d = openat(self.dirfd(n)?.as_raw_fd(), c".", libc::O_RDONLY | libc::O_DIRECTORY, 0)?;
                let hd = self.add_handle(n, d, false);
                let mut v = f::bytes(&f::OpenOut { fh: hd.fh, open_flags: 0, backing_id: 0 }).to_vec();
                // The listing itself comes along; if that fails the client asks again.
                if let Ok(l) = self.readdir(n, &hd, 0, f::DIR_FIRST) {
                    v.extend_from_slice(&l);
                }
                Ok(v)
            }
            op::READDIRPLUS => {
                let a: f::ReadIn = arg(b)?;
                self.readdir(n()?, &*self.handle_ref(a.fh)?, a.offset, a.size as usize)
            }
            op::FALLOCATE => {
                let a: f::FallocateIn = arg(b)?;
                let hd = self.handle_ref(a.fh)?;
                cvt(unsafe { libc::fallocate64(hd.fd.as_raw_fd(), a.mode as i32, a.offset as i64, a.length as i64) })?;
                Ok(vec![])
            }
            op::LSEEK => {
                let a: f::LseekIn = arg(b)?;
                let hd = self.handle_ref(a.fh)?;
                let r = unsafe { libc::lseek64(hd.fd.as_raw_fd(), a.offset as i64, a.whence as i32) };
                if r < 0 { Err(io::Error::last_os_error()) } else { Ok((r as u64).to_le_bytes().to_vec()) }
            }
            op::COPY_FILE_RANGE => {
                let a: f::CopyIn = arg(b)?;
                self.settle(&*self.node(a.nodeid_out)?);
                let (i, o) = (self.handle_ref(a.fh_in)?, self.handle_ref(a.fh_out)?);
                let (mut oi, mut oo) = (a.off_in as i64, a.off_out as i64);
                // Bounded, so one huge copy does not look like a hang.
                let len = a.len.min(256 << 20) as usize;
                let r = cvtl(unsafe { libc::copy_file_range(i.fd.as_raw_fd(), &mut oi, o.fd.as_raw_fd(), &mut oo, len, 0) })?;
                Ok(f::bytes(&f::WriteOut { size: r as u32, padding: 0 }).to_vec())
            }
            _ => err(libc::ENOSYS),
        }
    }

    fn add_name(&self, parent: u64, name: &CStr, key: Option<Key>) {
        let t = self.nodes.read().unwrap();
        if let Some(n) = key.and_then(|k| t.by_key.get(&k)).and_then(|id| t.by_id.get(id)) {
            let mut st = n.st.lock().unwrap();
            st.names.push_front((parent, name.to_owned()));
            st.names.truncate(MAX_NAMES);
        }
    }

    fn make(&self, parent: &Arc<Node>, name: &CStr, f: impl Fn(RawFd) -> i32) -> R<Vec<u8>> {
        let d = self.dirfd(parent)?;
        cvt(f(d.as_raw_fd()))?;
        Ok(f::bytes(&self.look(parent.id, &d, name)?.1).to_vec())
    }

    fn open(&self, n: &Arc<Node>, flags: i32) -> R<Vec<u8>> {
        let (at, _) = self.find(n)?;
        let acc = flags & libc::O_ACCMODE;
        let fd = if at.is_fd() {
            // Already open: also works if it was deleted meanwhile.
            let p = at.proc_path();
            unsafe { OwnedFd::from_raw_fd(cvt(libc::open(p.as_ptr(), acc | libc::O_CLOEXEC | libc::O_NOCTTY))?) }
        } else {
            let (d, name) = at.raw();
            openat(d, name, acc, 0)?
        };
        let mut s = statx(fd.as_raw_fd(), c"")?;
        if key_of(&s) != n.key {
            return stale(); // replaced since we looked
        }
        if flags & libc::O_TRUNC != 0 {
            cvt(unsafe { libc::ftruncate(fd.as_raw_fd(), 0) })?;
            s = statx(fd.as_raw_fd(), c"")?;
        }
        let sig = sig_of(&s);
        let keep = n.st.lock().unwrap().sig.replace(sig) == Some(sig);
        let h = self.add_handle(n, fd, flags & libc::O_APPEND != 0);
        let mut v = f::bytes(&f::OpenOut { fh: h.fh, open_flags: if keep { f::FOPEN_KEEP_CACHE } else { 0 }, backing_id: 0 }).to_vec();
        if acc == libc::O_RDONLY && !keep && s.stx_size > 0 {
            if let Ok(d) = read_at(h.fd.as_raw_fd(), 0, f::OPEN_DATA) {
                v.extend_from_slice(&d);
            }
        }
        Ok(v)
    }

    fn setattr(&self, n: &Arc<Node>, a: f::SetattrIn) -> R<Vec<u8>> {
        let at = match a.valid & f::FATTR_FH != 0 {
            true => At::Fd(self.handle_ref(a.fh)?),
            false => self.find(n)?.0,
        };
        let (d, name) = at.raw();
        if a.valid & (f::FATTR_UID | f::FATTR_GID) != 0 {
            let id = |bit, v, m| if a.valid & bit != 0 { self.swap(v, m) } else { u32::MAX };
            let (u, g) = (id(f::FATTR_UID, a.uid, self.cfg.uid), id(f::FATTR_GID, a.gid, self.cfg.gid));
            cvt(unsafe { libc::fchownat(d, name.as_ptr(), u, g, libc::AT_SYMLINK_NOFOLLOW | libc::AT_EMPTY_PATH) })?;
        }
        if a.valid & f::FATTR_MODE != 0 {
            let p = at.proc_path();
            cvt(unsafe { libc::chmod(p.as_ptr(), a.mode & 0o7777) })?;
        }
        if a.valid & f::FATTR_SIZE != 0 {
            let writable = |h: &Handle| unsafe { libc::fcntl(h.fd.as_raw_fd(), libc::F_GETFL) } & libc::O_ACCMODE != libc::O_RDONLY;
            match &at {
                At::Fd(h) if writable(h) => cvt(unsafe { libc::ftruncate64(d, a.size as i64) })?,
                _ => {
                    let p = at.proc_path();
                    cvt(unsafe { libc::truncate64(p.as_ptr(), a.size as i64) })?
                }
            };
        }
        if a.valid & (f::FATTR_ATIME | f::FATTR_MTIME) != 0 {
            let t = |set, now, sec: u64, nsec: u32| libc::timespec {
                tv_sec: sec as i64,
                tv_nsec: if a.valid & set == 0 { libc::UTIME_OMIT } else if a.valid & now != 0 { libc::UTIME_NOW } else { nsec as i64 },
            };
            let ts = [
                t(f::FATTR_ATIME, f::FATTR_ATIME_NOW, a.atime, a.atimensec),
                t(f::FATTR_MTIME, f::FATTR_MTIME_NOW, a.mtime, a.mtimensec),
            ];
            let p = at.proc_path();
            let fl = if at.is_fd() { 0 } else { libc::AT_SYMLINK_NOFOLLOW };
            cvt(unsafe { libc::utimensat(libc::AT_FDCWD, p.as_ptr(), ts.as_ptr(), fl) })?;
        }
        Ok(self.attr_out(&statx(d, name)?))
    }

    /// `[u64 at_end][entries]`; at most `max` bytes of entries.
    fn readdir(&self, n: &Arc<Node>, h: &Handle, off: u64, max: usize) -> R<Vec<u8>> {
        let mut p = h.dir.lock().unwrap();
        let fd = h.fd.as_raw_fd();
        if off != p.off || off == 0 {
            if unsafe { libc::lseek64(fd, off as i64, libc::SEEK_SET) } < 0 {
                return Err(io::Error::last_os_error());
            }
            p.buf.clear();
            p.pos = 0;
            p.off = off;
        }
        let mut out = 0u64.to_le_bytes().to_vec();
        let hdr = std::mem::offset_of!(libc::dirent64, d_name);
        loop {
            if p.pos >= p.buf.len() {
                let mut b = vec![0u8; 64 << 10];
                let r = cvtl(unsafe { libc::syscall(libc::SYS_getdents64, fd, b.as_mut_ptr(), b.len()) } as isize)?;
                b.truncate(r);
                p.buf = b;
                p.pos = 0;
                if r == 0 {
                    out[..8].copy_from_slice(&1u64.to_le_bytes());
                    return Ok(out);
                }
            }
            let e = &p.buf[p.pos..];
            let ino = u64::from_ne_bytes(e[..8].try_into().unwrap());
            let doff = u64::from_ne_bytes(e[8..16].try_into().unwrap());
            let reclen = u16::from_ne_bytes(e[16..18].try_into().unwrap()) as usize;
            let typ = e[18];
            let name = CStr::from_bytes_until_nul(&e[hdr..reclen]).map_err(|_| io::Error::from_raw_os_error(libc::EIO))?.to_owned();
            let nb = name.to_bytes();
            let need = size_of::<f::EntryOut>() + f::align8(size_of::<f::Dirent>() + nb.len());
            if out.len() - 8 + need > max {
                return Ok(out);
            }
            let mut ent = f::EntryOut::default();
            if nb != b"." && nb != b".." {
                if let Ok((_, e)) = self.look(n.id, &h.fd, &name) {
                    ent = e;
                }
            }
            let ino = if ent.nodeid != 0 { ent.attr.ino } else { ino };
            out.extend_from_slice(f::bytes(&ent));
            out.extend_from_slice(f::bytes(&f::Dirent { ino, off: doff, namelen: nb.len() as u32, typ: typ as u32 }));
            out.extend_from_slice(nb);
            out.resize(f::align8(out.len()), 0);
            p.pos += reclen;
            p.off = doff;
        }
    }
}

#[allow(non_camel_case_types)]
#[repr(transparent)]
#[derive(Clone, Copy)]
struct u64Pod(u64);
unsafe impl Pod for u64Pod {}

/// `NO_XATTRS` if listxattr returned that there are none, or cannot be any.
fn xattr_flag(r: isize) -> u32 {
    let none = r == 0 || r < 0 && io::Error::last_os_error().raw_os_error() == Some(libc::EOPNOTSUPP);
    if none { f::NO_XATTRS } else { 0 }
}

fn mutates(opcode: u32, b: &[u8]) -> bool {
    match opcode {
        op::OPEN => arg::<f::OpenIn>(b).is_ok_and(|a| a.flags as i32 & (libc::O_ACCMODE | libc::O_TRUNC) != 0),
        op::SETATTR | op::SYMLINK | op::MKNOD | op::MKDIR | op::UNLINK | op::RMDIR | op::RENAME | op::RENAME2
        | op::LINK | op::CREATE | op::SETXATTR | op::REMOVEXATTR | op::FALLOCATE | op::COPY_FILE_RANGE => true,
        _ => false,
    }
}

fn read_at(fd: RawFd, off: u64, max: usize) -> R<Vec<u8>> {
    let mut v: Vec<u8> = Vec::with_capacity(max);
    while v.len() < max {
        let p = v.spare_capacity_mut().as_mut_ptr();
        match cvtl(unsafe { libc::pread64(fd, p.cast(), max - v.len(), (off + v.len() as u64) as i64) }) {
            Ok(0) => break,
            Ok(n) => unsafe { v.set_len(v.len() + n) },
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) if v.is_empty() => return Err(e),
            Err(_) => break,
        }
    }
    v.shrink_to(v.len() + v.len() / 2);
    Ok(v)
}
