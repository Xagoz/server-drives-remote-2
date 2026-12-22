//! What disks does this machine have, and who is using them?
pub use rd_common::sys::users_of;
use rd_common::sys::*;
use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::process::Command;

#[derive(Clone, Debug)]
pub struct Mount {
    pub target: String,
    pub root: String,
    pub source: String,
    pub fstype: String,
    /// Per-mount options (`rw,nosuid,...`) and file system options.
    pub vfs_opts: String,
    pub fs_opts: String,
    pub dev: (u32, u32),
}

pub fn mounts() -> Vec<Mount> {
    let Ok(s) = fs::read_to_string("/proc/self/mountinfo") else { return vec![] };
    s.lines()
        .filter_map(|l| {
            let (a, b) = l.split_once(" - ")?;
            let a: Vec<&str> = a.split(' ').collect();
            let mut b = b.splitn(3, ' ');
            let (maj, min) = a.get(2)?.split_once(':')?;
            Some(Mount {
                dev: (maj.parse().ok()?, min.parse().ok()?),
                root: unescape(a.get(3)?),
                target: unescape(a.get(4)?),
                vfs_opts: a.get(5)?.to_string(),
                fstype: b.next()?.to_string(),
                source: unescape(b.next()?),
                fs_opts: b.next().unwrap_or("").to_string(),
            })
        })
        .collect()
}

/// Every mount of a block device, in mount order.
pub fn mounts_of(dev: &Path) -> Vec<Mount> {
    let Ok(real) = fs::canonicalize(dev) else { return vec![] };
    let rdev = fs::metadata(&real).map(|m| m.rdev()).unwrap_or(0);
    let id = (libc::major(rdev), libc::minor(rdev));
    // btrfs uses anonymous device numbers and FUSE file systems have their
    // own, so also compare the source path.
    mounts().into_iter().filter(|m| m.dev == id || fs::canonicalize(&m.source).is_ok_and(|s| s == real)).collect()
}

/// Mount points a running system needs. We never offer to unmount these.
pub fn is_system(target: &str) -> bool {
    const T: &[&str] = &["/", "/boot", "/boot/efi", "/boot/firmware", "/efi", "/usr", "/var", "/var/log", "/home", "/root", "/etc",
                         "/opt", "/srv", "/nix", "/nix/store", "/gnu/store", "/tmp", "/var/tmp"];
    T.contains(&target) || target.starts_with("/var/lib") || target.starts_with("/sysroot") || target.starts_with("/snap")
}

/// Print one record per disk or partition that has a file system.
pub fn list() -> Res<()> {
    for d in scan()? {
        println!("RD-DISK {}", d.iter().map(|(k, v)| format!("{k}=\"{}\"", quote_kv(v))).collect::<Vec<_>>().join(" "));
    }
    Ok(())
}

pub type Disk = std::collections::BTreeMap<&'static str, String>;

pub fn scan() -> Res<Vec<Disk>> {
    let mut found = Vec::new();
    let mut cols = "NAME,KNAME,PATH,SIZE,TYPE,FSTYPE,LABEL,UUID,MODEL,RO,RM,PKNAME,LOG-SEC,ROTA,PTTYPE".to_string();
    let run = |c: &str| Command::new("lsblk").args(["-b", "-P", "-o", c]).env("LC_ALL", "C").output();
    let mut o = run(&cols).ctx("lsblk")?;
    if !o.status.success() {
        cols = cols.replace("PATH,", ""); // util-linux before 2.33
        o = run(&cols).ctx("lsblk")?;
    }
    if !o.status.success() {
        return Err(format!("lsblk: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    let swaps = fs::read_to_string("/proc/swaps").unwrap_or_default();
    let text = String::from_utf8_lossy(&o.stdout).into_owned();
    let rows: Vec<HashMap<String, String>> = text.lines().map(parse_kv).collect();
    let mut seen = std::collections::HashSet::new();
    for r in &rows {
        let g = |k: &str| r.get(k).map(|s| s.as_str()).unwrap_or("");
        let path = if g("PATH").is_empty() { format!("/dev/{}", g("NAME")) } else { g("PATH").to_string() };
        if !seen.insert(path.clone()) || g("TYPE") == "loop" && g("FSTYPE") == "squashfs" || g("KNAME").starts_with("nbd") {
            continue;
        }
        let holders = fs::read_dir(format!("/sys/class/block/{}/holders", g("KNAME"))).map(|d| d.count()).unwrap_or(0);
        let ms: Vec<Mount> = mounts_of(Path::new(&path));
        // Containers (LVM, RAID) and swap cannot be mounted themselves; what
        // is inside them has its own row. So has an unlocked LUKS volume, but
        // a locked one is offered: we unlock it for the session.
        let kind = g("FSTYPE");
        let luks = kind == "crypto_LUKS";
        if ms.is_empty() && (kind == "swap" || kind.ends_with("_member") || luks && holders > 0) {
            continue;
        }
        // No file system we know: offered as a whole device (exclusive mode),
        // unless it is really something else. A disk with partitions has
        // them as rows; an empty drive or a RAM disk has nothing to offer.
        if ms.is_empty() && kind.is_empty() {
            let k = g("KNAME");
            let parts = rows.iter().any(|c| c.get("PKNAME").is_some_and(|p| p == k));
            let special = k.starts_with("zram") || k.starts_with("ram") || k.contains("boot") && k.starts_with("mmcblk") || k.ends_with("rpmb");
            // (lsblk shows a partition's table type on the partition, too.)
            if parts || g("TYPE") != "part" && !g("PTTYPE").is_empty() || g("SIZE") == "0" || g("TYPE") == "rom" || holders > 0 || special {
                continue;
            }
        }
        let parent = rows.iter().find(|p| p.get("KNAME") == r.get("PKNAME"));
        let model = if g("MODEL").is_empty() { parent.and_then(|p| p.get("MODEL")).cloned().unwrap_or_default() } else { g("MODEL").into() };
        let mut why = "";
        if swaps.lines().any(|l| l.split(' ').next() == Some(&path)) {
            why = "it is used as swap space";
        } else if holders > 0 {
            why = "it is part of a RAID, LVM or encrypted volume";
        } else if ms.iter().any(|m| is_system(&m.target)) {
            why = "the remote system itself runs from it";
        } else if ms.iter().any(|m| m.root != "/" && m.fstype != "btrfs") {
            why = "part of it is bind-mounted elsewhere";
        }
        // The first mount that shows the whole file system.
        let best = ms.iter().find(|m| m.root == "/").or(ms.first());
        let kv = [
            ("path", path.as_str()),
            ("size", g("SIZE")),
            ("fstype", if kind.is_empty() { best.map(|m| m.fstype.as_str()).unwrap_or("") } else { kind }),
            ("label", g("LABEL")),
            ("uuid", g("UUID")),
            ("model", model.trim()),
            ("ro", g("RO")),
            ("rota", g("ROTA")),
            ("mounted", best.map(|m| m.target.as_str()).unwrap_or("")),
            ("noexclusive", why),
            ("luks", if luks { "1" } else { "" }),
        ];
        found.push(kv.into_iter().map(|(k, v)| (k, v.to_string())).collect());
    }
    Ok(found)
}

fn run(cmd: &mut Command) -> Res<()> {
    let o = cmd.env("LC_ALL", "C").output().ctx(&format!("{:?}", cmd.get_program()))?;
    if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
}

/// Unmount a device everywhere, or not at all.
pub fn unmount_all(dev: &Path) -> Res<Vec<Mount>> {
    let ms = mounts_of(dev);
    if let Some(m) = ms.iter().find(|m| is_system(&m.target)) {
        return Err(format!("{} is mounted at {}, which the remote system needs", dev.display(), m.target));
    }
    if let Some(m) = ms.iter().find(|m| m.root != "/" && m.fstype != "btrfs") {
        return Err(format!("{} is bind-mounted at {}", dev.display(), m.target));
    }
    let mut done: Vec<Mount> = Vec::new();
    for m in ms.iter().rev() {
        if let Err(e) = run(Command::new("umount").arg("--").arg(&m.target)) {
            let users = users_of(&[m.target.clone()]);
            done.reverse();
            remount(&done);
            let by = if users.is_empty() { String::new() } else { format!("\nIn use by: {users}") };
            return Err(format!("Could not unmount {} on the remote machine: {e}{by}", m.target));
        }
        done.push(m.clone());
    }
    done.reverse();
    Ok(done)
}

/// Put mounts back the way they were. Returns the ones that failed.
pub fn remount(ms: &[Mount]) -> Vec<String> {
    let mut bad = Vec::new();
    for m in ms {
        // Desktops remove their mount directory after unmounting.
        let _ = fs::create_dir(&m.target);
        let try_with = |o: &str| run(Command::new("mount").args(["-t", &m.fstype, "-o", o, "--"]).arg(&m.source).arg(&m.target));
        let full = format!("{},{}", m.vfs_opts, m.fs_opts);
        if try_with(&full).is_err() && run(Command::new("mount").arg("--").arg(&m.target)).is_err() {
            if let Err(e) = try_with(&m.vfs_opts) {
                bad.push(format!("{}: {e}", m.target));
            }
        }
    }
    bad
}

/// File systems without Unix owners: everything belongs to whoever we say.
pub fn owner_opts(fstype: &str, uid: u32, gid: u32) -> Option<String> {
    matches!(fstype, "vfat" | "msdos" | "exfat" | "ntfs" | "ntfs3" | "ntfs-3g" | "fuseblk" | "hfs" | "hfsplus" | "udf" | "iso9660")
        .then(|| format!("uid={uid},gid={gid}"))
}

/// Mount `dev` with the first driver that works.
pub fn mount_dev(dev: &Path, target: &Path, fstype: &str, uid: u32, gid: u32, ro: bool) -> Res<()> {
    let mut last = String::new();
    let types = match fstype {
        "ntfs" => vec!["ntfs3", "ntfs-3g", "ntfs"],
        "" => vec!["auto"],
        t => vec![t],
    };
    for t in types {
        let mut o = format!("{},nosuid,nodev", if ro { "ro" } else { "rw" });
        if let Some(x) = owner_opts(fstype, uid, gid) {
            o = format!("{o},{x}");
        }
        match run(Command::new("mount").args(["-t", t, "-o", &o, "--"]).arg(dev).arg(target)) {
            Ok(()) => return Ok(()),
            Err(e) => last = e,
        }
    }
    Err(format!("Could not mount {}: {last}", dev.display()))
}
