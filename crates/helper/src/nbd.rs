//! Exclusive mode, local side. Runs as root on the machine that mounts:
//! creates /dev/nbdN on top of a unix socket served by the unprivileged
//! remotedisk process, mounts it, and undoes both when asked.
use rd_common::sys::*;
use std::os::unix::fs::MetadataExt;
use std::ffi::CString;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use crate::{disks, recover, session::daemonize};

const SET_SOCK: u64 = 0xab00;
const SET_BLKSIZE: u64 = 0xab01;
const DO_IT: u64 = 0xab03;
const CLEAR_SOCK: u64 = 0xab04;
const SET_SIZE_BLOCKS: u64 = 0xab07;
const DISCONNECT: u64 = 0xab08;
const SET_TIMEOUT: u64 = 0xab09;
const SET_FLAGS: u64 = 0xab0a;

pub struct Opts {
    pub sock: PathBuf,
    pub size: u64,
    pub bs: u64,
    pub rota: bool,
    pub discard: bool,
    pub ro: bool,
    pub fstype: String,
    pub target: PathBuf,
    /// Remote and local (uid, gid) that should be treated as the same person.
    pub remote: (u32, u32),
    pub local: (u32, u32),
    /// Only for the record that `remotedisk recover` reads.
    pub host: String,
    pub session: String,
}

fn ctl(fd: &File, req: u64, v: u64) -> Res<()> {
    cvt(unsafe { libc::ioctl(fd.as_raw_fd(), req as _, v) }).map(|_| ()).ctx("nbd")
}

fn free_device(sock: RawFd) -> Res<(File, String)> {
    if !Path::new("/sys/block/nbd0").exists() {
        let r = Command::new("modprobe").arg("nbd").output();
        if !Path::new("/sys/block/nbd0").exists() {
            let e = r.map(|o| String::from_utf8_lossy(&o.stderr).trim().to_string()).unwrap_or_else(|e| e.to_string());
            return Err(format!("This kernel has no nbd driver, which exclusive mode needs. {e}"));
        }
    }
    for i in 0..1024 {
        let n = format!("nbd{i}");
        if !Path::new("/sys/block").join(&n).exists() {
            break;
        }
        // Served, or broken with something still on it: never reuse that.
        if Path::new("/sys/block").join(&n).join("pid").exists() || recover::taken(&n) {
            continue;
        }
        let Ok(f) = fs::OpenOptions::new().read(true).write(true).open(format!("/dev/{n}")) else { continue };
        // Fails if someone else grabbed the device in the meantime.
        if ctl(&f, SET_SOCK, sock as u64).is_ok() {
            return Ok((f, n));
        }
    }
    Err("All nbd devices are in use".into())
}

/// Swap two ids and keep all others: the lines of a uid_map/gid_map.
pub fn swap_map(a: u32, b: u32) -> String {
    let (lo, hi) = (a.min(b) as u64, a.max(b) as u64);
    let end = u32::MAX as u64;
    if lo == hi {
        return format!("0 0 {end}\n");
    }
    let mut s = String::new();
    let mut add = |from: u64, to: u64, n: u64| {
        if n > 0 {
            s.push_str(&format!("{from} {to} {n}\n"));
        }
    };
    add(0, 0, lo);
    add(lo, hi, 1);
    add(lo + 1, lo + 1, hi - lo - 1);
    add(hi, lo, 1);
    add(hi + 1, hi + 1, end - hi - 1);
    s
}

/// A user namespace that exists only to carry the id mapping.
fn mapping_ns(uid: &str, gid: &str) -> Res<File> {
    let (mut r1, w1) = std::io::pipe().ctx("pipe")?;
    let (r2, w2) = std::io::pipe().ctx("pipe")?;
    let pid = cvt(unsafe { libc::fork() }).ctx("fork")?;
    if pid == 0 {
        unsafe {
            let ok = libc::unshare(libc::CLONE_NEWUSER) == 0;
            libc::write(w1.as_raw_fd(), [ok as u8].as_ptr().cast(), 1);
            libc::close(w2.as_raw_fd());
            libc::read(r2.as_raw_fd(), [0u8; 1].as_mut_ptr().cast(), 1);
            libc::_exit(0);
        }
    }
    let mut b = [0u8];
    let res = r1.read_exact(&mut b).ctx("read").and_then(|_| {
        if b[0] == 0 {
            return Err("cannot create a user namespace".into());
        }
        fs::write(format!("/proc/{pid}/uid_map"), uid).ctx("uid_map")?;
        fs::write(format!("/proc/{pid}/gid_map"), gid).ctx("gid_map")?;
        File::open(format!("/proc/{pid}/ns/user")).ctx("user namespace")
    });
    drop(w2);
    unsafe { libc::waitpid(pid, std::ptr::null_mut(), 0) };
    res
}

/// Replace the mount at `target` with one where remote and local user are swapped.
fn idmap(target: &Path, o: &Opts) -> Res<()> {
    let ns = mapping_ns(&swap_map(o.remote.0, o.local.0), &swap_map(o.remote.1, o.local.1))?;
    let p = CString::new(target.as_os_str().as_encoded_bytes()).unwrap();
    unsafe {
        let t = cvtl(libc::syscall(libc::SYS_open_tree, libc::AT_FDCWD, p.as_ptr(), libc::OPEN_TREE_CLONE | libc::OPEN_TREE_CLOEXEC as u32) as isize).ctx("open_tree")?;
        let t = OwnedFd::from_raw_fd(t as i32);
        let mut a: libc::mount_attr = std::mem::zeroed();
        a.attr_set = libc::MOUNT_ATTR_IDMAP;
        a.userns_fd = ns.as_raw_fd() as u64;
        cvtl(libc::syscall(libc::SYS_mount_setattr, t.as_raw_fd(), c"".as_ptr(), libc::AT_EMPTY_PATH, &a, size_of::<libc::mount_attr>()) as isize).ctx("mount_setattr")?;
        cvt(libc::umount2(p.as_ptr(), libc::UMOUNT_NOFOLLOW)).ctx("umount")?;
        const MOVE_MOUNT_F_EMPTY_PATH: u32 = 4;
        cvtl(libc::syscall(libc::SYS_move_mount, t.as_raw_fd(), c"".as_ptr(), libc::AT_FDCWD, p.as_ptr(), MOVE_MOUNT_F_EMPTY_PATH) as isize).ctx("move_mount")?;
    }
    Ok(())
}

fn set_queue(n: &str, k: &str, v: &str) {
    let _ = fs::write(format!("/sys/block/{n}/queue/{k}"), v);
}

pub fn run(o: Opts) -> Res<String> {
    daemonize(move |ready| {
        let data = UnixStream::connect(&o.sock).ctx("connect")?;
        (&data).write_all(b"D").ctx("connect")?;
        let control = UnixStream::connect(&o.sock).ctx("connect")?;
        (&control).write_all(b"C").ctx("connect")?;

        let (dev, name) = free_device(data.as_raw_fd())?;
        let setup = || -> Res<()> {
            ctl(&dev, SET_BLKSIZE, o.bs)?;
            ctl(&dev, SET_SIZE_BLOCKS, o.size / o.bs)?;
            // No timeout: while the network is down, I/O waits instead of failing.
            ctl(&dev, SET_TIMEOUT, 0)?;
            let flags = 1 | (o.ro as u64) << 1 | 1 << 2 | 1 << 3 | (o.rota as u64) << 4 | (o.discard as u64) << 5;
            ctl(&dev, SET_FLAGS, flags)
        };
        if let Err(e) = setup() {
            let _ = ctl(&dev, CLEAR_SOCK, 0);
            return Err(e);
        }
        drop(data); // the kernel has it now, and must see the end of it
        let d2 = dev.try_clone().ctx("dup")?;
        let nbd = thread::spawn(move || {
            let _ = ctl(&d2, DO_IT, 0);
            let _ = ctl(&d2, CLEAR_SOCK, 0);
        });
        let end = Instant::now() + Duration::from_secs(10);
        while !Path::new(&format!("/sys/block/{name}/pid")).exists() && Instant::now() < end {
            thread::sleep(Duration::from_millis(5));
        }
        // Large requests and deep read-ahead hide the network latency.
        set_queue(&name, "max_sectors_kb", "1024");
        set_queue(&name, "read_ahead_kb", "8192");
        set_queue(&name, "scheduler", "none");

        let path = PathBuf::from(format!("/dev/{name}"));
        let mut note = String::new();
        // The remote computer did not know the file system; maybe we do.
        let mut fstype = o.fstype.clone();
        if fstype.is_empty() {
            let b = std::process::Command::new("blkid").args(["-p", "-o", "value", "-s", "TYPE"]).arg(&path).output();
            fstype = b.map(|b| String::from_utf8_lossy(&b.stdout).trim().to_string()).unwrap_or_default();
        }
        // A locked LUKS volume, passed on as it is: the user unlocks it here.
        let locked = fstype == "crypto_LUKS";
        if fstype.ends_with("_member") || locked || fstype == "swap" {
            fstype.clear(); // not something to mount
        }
        // Not even here: the device itself is what the user gets.
        let raw = fstype.is_empty();
        let pc = CString::new(path.as_os_str().as_encoded_bytes()).unwrap();
        let was = std::fs::metadata(&path).map(|m| (m.uid(), m.gid())).unwrap_or((0, 0));
        recover::write_record(&name, &[
            ("user", format!("{}:{}", o.local.0, o.local.1)), ("owner", format!("{}:{}", was.0, was.1)),
            ("target", o.target.display().to_string()), ("host", o.host.clone()), ("session", o.session.clone()),
        ]);
        // Free again, or left in use (and so broken) when the connection
        // ended under it: then `remotedisk recover` needs the record.
        let release = || {
            if !in_use(&path) {
                recover::remove_record(&name);
            }
        };
        if raw {
            if let Err(e) = cvt(unsafe { libc::chown(pc.as_ptr(), o.local.0, o.local.1) }).ctx("chown") {
                let _ = ctl(&dev, DISCONNECT, 0);
                let _ = nbd.join();
                release();
                return Err(e);
            }
            note = if locked {
                format!("It is encrypted and still locked, so nothing is mounted at {t}. The disk is {p}, which is yours until you unmount it. Unlock it with your file manager, or: sudo cryptsetup open {p} NAME, then mount /dev/mapper/NAME. Close it again (sudo cryptsetup close NAME) before you unmount it here. If it ever stops working, remotedisk recover cleans up.", t = o.target.display(), p = path.display())
            } else {
                format!("No file system was recognized, so nothing is mounted at {}. The disk is {}, which is yours until you unmount it.", o.target.display(), path.display())
            };
        } else if let Err(e) = disks::mount_dev(&path, &o.target, &fstype, o.local.0, o.local.1, o.ro) {
            let _ = ctl(&dev, DISCONNECT, 0);
            let _ = nbd.join();
            release();
            return Err(e);
        }
        // The next user of this device must not inherit our access.
        let give_back = || unsafe {
            if raw {
                libc::chown(pc.as_ptr(), was.0, was.1);
            }
        };
        if !raw && o.remote != o.local && disks::owner_opts(&fstype, 0, 0).is_none() {
            if let Err(e) = idmap(&o.target, &o) {
                note = format!("Files keep their numeric owners: this kernel cannot map them for {fstype} ({e})");
            }
        }
        ready(&format!("dev=\"{name}\" note=\"{}\"", quote_kv(&note)));

        let t = CString::new(o.target.as_os_str().as_encoded_bytes()).unwrap();
        let _ = control.set_read_timeout(Some(Duration::from_secs(2)));
        let mut lines = BufReader::new(&control);
        loop {
            let mut l = String::new();
            match lines.read_line(&mut l) {
                Ok(0) => break,
                Ok(_) if l.trim() != "unmount" => continue,
                Ok(_) => {}
                // Every now and then, see if someone unmounted it by hand.
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    if raw || !disks::mounts_of(&path).is_empty() {
                        continue;
                    }
                }
                Err(_) => break,
            }
            // The user may have unlocked or mounted the device itself: going
            // away under that would lose data. Both hold it exclusively.
            if raw && in_use(&path) {
                let what = if locked { "is still unlocked here. Close it first: sudo cryptsetup close NAME" } else { "is still in use here (mounted?). Stop that first" };
                let _ = writeln!(&control, "busy {} {what}", path.display());
                continue;
            }
            let r = if raw { Ok(0) } else { cvt(unsafe { libc::umount2(t.as_ptr(), libc::UMOUNT_NOFOLLOW) }) };
            // EINVAL: someone already unmounted it by hand.
            if let Some(e) = r.err().filter(|e| e.raw_os_error() != Some(libc::EINVAL)) {
                let users = disks::users_of(&[o.target.display().to_string()]);
                let _ = writeln!(&control, "busy {e}{}{users}", if users.is_empty() { "" } else { "; in use by " });
                continue;
            }
            let ok = o.ro || dev.sync_all().is_ok();
            give_back();
            let _ = ctl(&dev, DISCONNECT, 0);
            let _ = nbd.join();
            release();
            let _ = writeln!(&control, "{}", if ok { "ok" } else { "ok-unsynced" });
            return Ok(());
        }
        // The unprivileged side is gone, so the device is dead. Clean up.
        give_back();
        let _ = ctl(&dev, DISCONNECT, 0);
        unsafe { libc::umount2(t.as_ptr(), libc::MNT_DETACH | libc::UMOUNT_NOFOLLOW) };
        let _ = nbd.join();
        release();
        Ok(())
    })
}

/// Something holds the device exclusively: a mount, or device mapper.
fn in_use(dev: &Path) -> bool {
    use std::os::unix::fs::OpenOptionsExt;
    let r = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_EXCL).open(dev);
    r.is_err_and(|e| e.raw_os_error() == Some(libc::EBUSY))
}

#[cfg(test)]
mod tests {
    #[test]
    fn maps() {
        assert_eq!(super::swap_map(1000, 1001), "0 0 1000\n1000 1001 1\n1001 1000 1\n1002 1002 4294966293\n");
        assert_eq!(super::swap_map(1000, 1000), "0 0 4294967295\n");
    }
}
