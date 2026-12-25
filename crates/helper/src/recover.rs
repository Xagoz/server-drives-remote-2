//! NBD devices that remotedisk left behind: found by `nbd-list` (needs no
//! root), taken apart by `nbd-recover` (root).
//!
//! A device gets stuck when its connection ended while something here still
//! used it: a volume the user unlocked on it (`--locked`), a file system
//! mounted from it by hand, or programs with files open on it. The kernel
//! then fails every access, and file systems on it turn read-only.
use crate::disks;
use rd_common::sys::*;
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Command;

/// One file per device that nbd-run set up: who it is for, and what to
/// restore. Gone once the device is free again.
pub const RECORDS: &str = "/run/remotedisk-nbd";

pub fn write_record(name: &str, kv: &[(&str, String)]) {
    let _ = fs::create_dir_all(RECORDS);
    let s: String = kv.iter().map(|(k, v)| format!("{k}=\"{}\"\n", quote_kv(v))).collect();
    let _ = fs::write(Path::new(RECORDS).join(name), s);
}
pub fn remove_record(name: &str) {
    let _ = fs::remove_file(Path::new(RECORDS).join(name));
}
fn record(name: &str) -> Option<HashMap<String, String>> {
    let s = fs::read_to_string(Path::new(RECORDS).join(name)).ok()?;
    Some(s.lines().flat_map(|l| parse_kv(l)).collect())
}

fn sys(dev: &str, f: &str) -> String {
    fs::read_to_string(format!("/sys/block/{dev}/{f}")).unwrap_or_default().trim().to_string()
}
fn devnum(dev: &str) -> Option<(u32, u32)> {
    let s = sys(dev, "dev");
    let (a, b) = s.split_once(':')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}
/// Everything stacked on `dev`, the top first: device mapper (LUKS, LVM)
/// and the like.
fn holders(dev: &str) -> Vec<String> {
    let mut out = Vec::new();
    for e in fs::read_dir(format!("/sys/block/{dev}/holders")).into_iter().flatten().flatten() {
        let h = e.file_name().to_string_lossy().into_owned();
        for x in holders(&h) {
            if !out.contains(&x) {
                out.push(x);
            }
        }
        if !out.contains(&h) {
            out.push(h);
        }
    }
    out
}
fn label(dev: &str) -> String {
    match sys(dev, "dm/name") {
        n if n.is_empty() => dev.to_string(),
        n => format!("/dev/mapper/{n}"),
    }
}
fn mounts_on(dev: &str) -> Vec<String> {
    let Some(n) = devnum(dev) else { return vec![] };
    let mut v: Vec<String> = disks::mounts().into_iter().filter(|m| m.dev == n).map(|m| m.target).collect();
    // The deepest first, so that nothing is mounted below what goes next.
    v.sort_by_key(|t| std::cmp::Reverse(t.len()));
    v.dedup();
    v
}

/// The name of the program serving the device, if one still does. Its
/// name, not its path: only root may see where root's programs are.
fn server(dev: &str) -> Option<String> {
    let pid = sys(dev, "pid");
    if pid.is_empty() || pid == "0" {
        return None;
    }
    let comm = fs::read_to_string(format!("/proc/{pid}/comm")).ok()?;
    Some(comm.trim().to_string())
}

pub struct Nbd {
    pub name: String,
    /// "working" (remotedisk still serves it) or "stuck".
    pub state: &'static str,
    /// A record says remotedisk set it up. Without one it only looks so.
    pub known: bool,
    pub record: HashMap<String, String>,
    /// Stacked on it, the top first, and where each of those is mounted.
    pub stack: Vec<(String, Vec<String>)>,
    pub owner: u32,
}

fn inspect(name: &str) -> Option<Nbd> {
    let rec = record(name);
    let owner = fs::metadata(format!("/dev/{name}")).map(|m| m.uid()).unwrap_or(0);
    let mut stack: Vec<(String, Vec<String>)> = holders(name).into_iter().map(|h| (label(&h), mounts_on(&h))).collect();
    stack.push((format!("/dev/{name}"), mounts_on(name)));
    let used = stack.len() > 1 || !stack[0].1.is_empty();
    let state = match server(name) {
        Some(p) if p.starts_with("helper-") => "working",
        Some(_) => return None, // another program's (qemu-nbd, nbd-client)
        // Nobody serves it. Only remotedisk gives a device to the user, and
        // one that is in use without a server is broken either way.
        None if rec.is_some() || owner != 0 || used => "stuck",
        None => return None, // free
    };
    Some(Nbd { name: name.into(), state, known: rec.is_some(), record: rec.unwrap_or_default(), stack, owner })
}

pub fn list() -> Vec<Nbd> {
    let mut names: Vec<String> = fs::read_dir("/sys/block").into_iter().flatten().flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.strip_prefix("nbd").is_some_and(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit())))
        .collect();
    names.sort_by_key(|n| n[3..].parse::<u32>().unwrap_or(0));
    names.iter().filter_map(|n| inspect(n)).collect()
}

/// Is the device busy for someone else? `nbd-run` must not pick such a
/// device: whatever sits on it would end up on another disk.
pub fn taken(name: &str) -> bool {
    !holders(name).is_empty() || record(name).is_some() || !mounts_on(name).is_empty()
}

/// Take a stuck device apart: unmount what is mounted from it, close what is
/// stacked on it, disconnect it, and give it back to root. What was written
/// after the connection ended is lost already; this only frees the device.
pub fn recover(name: &str) -> Res<String> {
    if !name.strip_prefix("nbd").is_some_and(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit())) {
        return Err(format!("{name} is not an nbd device"));
    }
    let d = inspect(name).ok_or(format!("/dev/{name} is not left over from remotedisk"))?;
    if d.state == "working" {
        return Err(format!("/dev/{name} still works. Unmount it with remotedisk instead"));
    }
    let mut notes = Vec::new();
    let mut failed = Vec::new();
    for (dev, mounts) in &d.stack {
        for t in mounts {
            let c = std::ffi::CString::new(t.as_str()).unwrap();
            if unsafe { libc::umount2(c.as_ptr(), libc::UMOUNT_NOFOLLOW) } != 0 {
                // Busy, or failing on the dead device: let go of it anyway.
                let users = users_of(std::slice::from_ref(t));
                if unsafe { libc::umount2(c.as_ptr(), libc::MNT_DETACH | libc::UMOUNT_NOFOLLOW) } != 0 {
                    failed.push(format!("could not unmount {t}: {}", std::io::Error::last_os_error()));
                    continue;
                }
                if !users.is_empty() {
                    notes.push(format!("{t} was still in use by {users}"));
                }
            }
            notes.push(format!("unmounted {t}"));
        }
        if let Some(n) = dev.strip_prefix("/dev/mapper/") {
            // Normally; if something still holds it, make it fail all I/O
            // instead, which frees what is below it.
            let rm = |force: bool| Command::new("dmsetup").args(["remove", "--retry"]).args(force.then_some("--force")).arg(n).output();
            match rm(false) {
                Ok(o) if o.status.success() => notes.push(format!("closed {dev}")),
                Ok(_) => match rm(true) {
                    Ok(o) if o.status.success() => notes.push(format!("closed {dev}")),
                    Ok(o) => {
                        let left = holders(name).is_empty();
                        if left {
                            notes.push(format!("{dev} stays until the programs using it close it, but no longer uses /dev/{name}"));
                        } else {
                            failed.push(format!("could not close {dev}: {}", String::from_utf8_lossy(&o.stderr).trim()));
                        }
                    }
                    Err(e) => failed.push(format!("could not close {dev}: dmsetup: {e}")),
                },
                Err(e) => failed.push(format!("could not close {dev}: dmsetup: {e}")),
            }
        } else if *dev != format!("/dev/{name}") {
            failed.push(format!("{dev} uses /dev/{name}; stop it by hand (mdadm --stop, ...)"));
        }
    }
    if let Ok(f) = fs::OpenOptions::new().read(true).open(format!("/dev/{name}")) {
        use std::os::fd::AsRawFd;
        unsafe {
            libc::ioctl(f.as_raw_fd(), 0xab08 as _, 0); // DISCONNECT
            libc::ioctl(f.as_raw_fd(), 0xab04 as _, 0); // CLEAR_SOCK
        }
    }
    let raw = users_of(&[format!("/dev/{name}")]);
    if !raw.is_empty() {
        notes.push(format!("/dev/{name} is still open in {raw}: those programs get errors until they close it"));
    }
    // Back to how udev made it.
    let (u, g) = match (d.record.get("owner").and_then(|o| o.split_once(':')), group_id("disk")) {
        (Some((u, g)), _) => (u.parse().unwrap_or(0), g.parse().unwrap_or(0)),
        (None, g) => (0, g.unwrap_or(0)),
    };
    let p = std::ffi::CString::new(format!("/dev/{name}")).unwrap();
    unsafe { libc::chown(p.as_ptr(), u, g) };
    if !failed.is_empty() {
        return Err(failed.join("\n"));
    }
    remove_record(name);
    Ok(notes.join("; "))
}

fn group_id(name: &str) -> Option<u32> {
    let s = fs::read_to_string("/etc/group").ok()?;
    s.lines().find_map(|l| {
        let mut f = l.split(':');
        (f.next()? == name).then(|| f.nth(1)?.parse().ok())?
    })
}
