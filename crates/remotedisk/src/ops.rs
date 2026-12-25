//! The steps behind the commands, shared by the command line and the UI.
use crate::daemon::{self, Conf};
use crate::ssh::{helper_path, parse_helper, HelperErr, Ssh, Target};
use rd_common::sys::*;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

/// How to talk to the user while something is going on.
pub trait Ask {
    fn secret(&self, what: &str, wrong: bool) -> Option<String>;
    fn step(&self, msg: &str);
    /// Run something that may ask questions on the terminal itself.
    fn terminal(&self, f: &mut dyn FnMut() -> Res<()>) -> Res<()>;
    /// Something worth knowing that does not stop anything.
    fn warn(&self, _msg: &str) {}
}

pub const CANCELLED: &str = "Cancelled";

fn base() -> Res<PathBuf> {
    let uid = unsafe { libc::getuid() };
    let b = match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(d) if Path::new(&d).is_dir() => Path::new(&d).join("remotedisk"),
        _ => PathBuf::from(format!("/tmp/remotedisk-{uid}")),
    };
    let _ = fs::DirBuilder::new().mode(0o700).create(&b);
    let m = fs::symlink_metadata(&b).ctx(&b.display().to_string())?;
    if !m.is_dir() || m.uid() != uid || m.permissions().mode() & 0o077 != 0 {
        return Err(format!("{} is not a private directory of yours", b.display()));
    }
    Ok(b)
}

#[derive(Clone, Debug)]
pub struct Disk {
    pub path: String,
    pub size: u64,
    pub fstype: String,
    pub label: String,
    pub uuid: String,
    pub model: String,
    pub ro: bool,
    /// Where it is mounted on the remote machine ("" if it is not).
    pub mounted: String,
    /// Why exclusive mode is impossible ("" if it is possible).
    pub noexclusive: String,
    /// A locked LUKS volume: it is unlocked for the session.
    pub luks: bool,
}

impl Disk {
    /// No file system the remote computer knows, and not mounted there: only
    /// exclusive mode can use it.
    pub fn raw(&self) -> bool {
        self.fstype.is_empty() && self.mounted.is_empty() && !self.luks
    }
}

pub fn human(n: u64) -> String {
    let mut v = n as f64;
    for u in ["B", "K", "M", "G", "T"] {
        if v < 1000.0 {
            return if v < 10.0 && u != "B" { format!("{v:.1}{u}") } else { format!("{v:.0}{u}") };
        }
        v /= 1024.0;
    }
    format!("{v:.1}P")
}

/// A connection that is not (yet) used by a mount. Closed when dropped.
pub struct Conn {
    pub ssh: Ssh,
    /// ssh logged in without asking anything.
    pub unattended: bool,
    keep: bool,
}
impl Drop for Conn {
    fn drop(&mut self) {
        if !self.keep {
            self.ssh.remove_helper();
            self.ssh.close();
            let _ = fs::remove_dir_all(&self.ssh.dir);
        }
    }
}

pub fn connect(target: Target, ask: &dyn Ask) -> Res<Conn> {
    let dir = base()?.join(random_hex(3));
    fs::DirBuilder::new().mode(0o700).create(&dir).ctx("runtime directory")?;
    let _ = fs::write(dir.join("pid"), std::process::id().to_string());
    ask.step(&format!("Connecting to {}...", target.host));
    let mut c = Conn { ssh: Ssh::new(target, dir), unattended: true, keep: false };
    if c.ssh.open(false).is_err() {
        // Needs a password, a new host key confirmed, or has a real problem.
        ask.terminal(&mut || c.ssh.open(true))?;
        // Accepting a host key is a one-time question.
        c.unattended = c.ssh.asks_nothing();
    }
    c.ssh.install_helper()?;
    if let Some(w) = c.ssh.version_warning() {
        ask.warn(&w);
    }
    Ok(c)
}

impl Conn {
    pub fn disks(&self) -> Res<Vec<Disk>> {
        let l = self.ssh.helper("list", None)?;
        Ok(l.iter()
            .filter_map(|l| l.strip_prefix("RD-DISK "))
            .map(|l| {
                let mut m = parse_kv(l);
                let mut g = |k: &str| m.remove(k).unwrap_or_default();
                Disk {
                    path: g("path"), size: g("size").parse().unwrap_or(0), fstype: g("fstype"), label: g("label"), uuid: g("uuid"), model: g("model"),
                    ro: g("ro") == "1", mounted: g("mounted"), noexclusive: g("noexclusive"), luks: g("luks") == "1",
                }
            })
            .collect())
    }

    /// Find a disk by device, UUID= or label. A directory is itself.
    pub fn find(&self, w: &str) -> Res<Result<Disk, String>> {
        let id = w.strip_prefix("UUID=");
        let hit = self.disks()?.into_iter().find(|d| match id {
            Some(u) => d.uuid == u,
            None => d.path == w || (!w.starts_with('/') && d.label == w),
        });
        match hit {
            Some(d) => Ok(Ok(d)),
            None if w.starts_with('/') && !w.starts_with("/dev/") => Ok(Err(w.into())),
            None if id.is_none() && !w.starts_with('/') => Err(format!("There is no disk labelled “{w}” on the remote machine. See: remotedisk list {}", self.ssh.target.host)),
            None => Err(format!("There is no disk {w} with a file system on the remote machine. See: remotedisk list {}", self.ssh.target.host)),
        }
    }

    /// Can this be mounted at login, when nobody is there to answer questions?
    pub fn can_save(&self, q: &Request) -> Result<(), String> {
        if q.exclusive {
            return Err("Exclusive mounts need your sudo password here, so they cannot be mounted automatically".into());
        }
        if q.what.as_ref().is_ok_and(|d| d.luks) {
            return Err("Encrypted disks need their passphrase, so they cannot be mounted automatically".into());
        }
        if !self.unattended {
            return Err("ssh needs your input to log in, so this cannot be mounted automatically. Use a key without a passphrase (-i)".into());
        }
        if q.what.as_ref().is_ok_and(|d| d.mounted.is_empty()) && !self.ssh.sudo_free() {
            return Err("Mounting this disk needs a sudo password on the remote machine, so it cannot be done automatically. Install the server service there first".into());
        }
        Ok(())
    }

    /// Run a helper command as root on the remote machine.
    fn sudo(&self, args: &str, ask: &dyn Ask) -> Res<Vec<String>> {
        self.sudo_luks(args, ask, None)
    }

    /// The same, and send the passphrase of the LUKS volume `luks`.
    fn sudo_luks(&self, args: &str, ask: &dyn Ask, luks: Option<&str>) -> Res<Vec<String>> {
        let host = &self.ssh.target.host;
        let what = format!("sudo password on {host}");
        // Kept when only the sudo password was wrong.
        let key: std::cell::RefCell<Option<String>> = Default::default();
        with_password(&what, ask, self.ssh.sudo_free(), |p| {
            let Some(dev) = luks else { return self.ssh.helper(args, Some(p)) };
            for i in 0.. {
                let k = match key.take() {
                    Some(k) => k,
                    None => ask.secret(&format!("passphrase of {dev} on {host}"), i > 0).ok_or(HelperErr::Msg(CANCELLED.into()))?,
                };
                let hex: String = k.bytes().map(|b| format!("{b:02x}")).collect();
                match self.ssh.helper_with(args, Some(p), &format!("RD-KEY {hex}\n")) {
                    Err(HelperErr::Msg(m)) if m.starts_with("Wrong passphrase") && i < 2 => {}
                    Err(HelperErr::Sudo(e)) => {
                        key.replace(Some(k));
                        return Err(HelperErr::Sudo(e));
                    }
                    r => return r,
                }
            }
            unreachable!()
        })
    }
}

fn with_password<T>(what: &str, ask: &dyn Ask, free: bool, f: impl Fn(&str) -> Result<T, HelperErr>) -> Res<T> {
    if free {
        return f("").map_err(Into::into);
    }
    let mut last = String::new();
    for i in 0..3 {
        let p = ask.secret(what, i > 0).ok_or(CANCELLED)?;
        if p.is_empty() {
            last = "No password given".into();
            continue;
        }
        match f(&p) {
            Err(HelperErr::Sudo(e)) => last = e,
            r => return r.map_err(Into::into),
        }
    }
    Err(format!("sudo: {last}"))
}

pub struct Request {
    /// A disk, or (shared mode only) any directory.
    pub what: Result<Disk, String>,
    pub exclusive: bool,
    /// Exclusive: unmount it on the remote machine first (and mount it again later).
    pub unmount: bool,
    /// Exclusive, LUKS: pass it on still locked; the user unlocks it here.
    pub locked: bool,
    pub ro: bool,
    pub target: Option<PathBuf>,
    pub cache_ms: u64,
    pub grace: u64,
    pub window: u64,
    pub dirty: u64,
}
impl Request {
    pub fn new(what: Result<Disk, String>) -> Request {
        Request { what, exclusive: false, unmount: false, locked: false, ro: false, target: None, cache_ms: 1000, grace: 24 * 3600, window: 16, dirty: 64 }
    }
}

pub fn default_target(host: &str, what: &Result<Disk, String>) -> PathBuf {
    let host = host.rsplit('@').next().unwrap_or(host);
    let name = match what {
        Ok(d) if !d.label.is_empty() => d.label.clone(),
        Ok(d) => d.path.rsplit('/').next().unwrap_or("disk").into(),
        Err(p) => p.trim_end_matches('/').rsplit('/').next().unwrap_or("").into(),
    };
    let name = if name.is_empty() { host.to_string() } else { format!("{host}-{name}") };
    let name: String = name.chars().map(|c| if c == '/' || c.is_control() { '_' } else { c }).collect();
    PathBuf::from(std::env::var_os("HOME").unwrap_or("/".into())).join("remotedisk").join(name)
}

/// Returns (absolute path, created by us).
fn prepare_target(t: &Path) -> Res<(PathBuf, bool)> {
    let t = std::path::absolute(t).ctx("mount point")?;
    if let Ok(mut d) = fs::read_dir(&t) {
        let up = t.parent().and_then(|p| fs::metadata(p).ok());
        if up.is_some_and(|p| fs::metadata(&t).is_ok_and(|m| m.dev() != p.dev())) {
            return Err(format!("Something is already mounted at {}", t.display()));
        }
        if d.next().is_some() {
            return Err(format!("{} is not empty. Choose an empty or new directory.", t.display()));
        }
        return Ok((t, false));
    }
    fs::create_dir_all(&t).ctx(&format!("Could not create {}", t.display()))?;
    Ok((t, true))
}

pub struct Mounted {
    pub target: PathBuf,
    pub note: String,
}

/// Mount something. On failure everything is undone, on both machines.
pub fn mount(mut conn: Conn, q: &Request, ask: &dyn Ask) -> Res<Mounted> {
    if let Ok(d) = q.what.as_ref().map_err(|_| ()).and_then(|d| if d.raw() && !q.exclusive { Ok(d) } else { Err(()) }) {
        let h = &conn.ssh.target.host;
        return Err(format!("{} has no file system that {h} recognizes, so it can only be used exclusively (--exclusive). Or mount it on {h} first.", d.path));
    }
    if q.locked && !(q.exclusive && q.what.as_ref().is_ok_and(|d| d.luks)) {
        return Err("Only a locked encrypted (LUKS) disk can be passed on locked, and only exclusively".into());
    }
    if q.exclusive {
        match &q.what {
            Err(_) => return Err("Exclusive mode needs a disk, not a directory".into()),
            Ok(d) if !d.noexclusive.is_empty() => return Err(format!("{} cannot be used exclusively: {}.", d.path, d.noexclusive)),
            Ok(d) if !d.mounted.is_empty() && !q.unmount => {
                return Err(format!("{} is mounted at {} on the remote machine. It has to be unmounted there first (--unmount-remote).", d.path, d.mounted))
            }
            _ => {}
        }
    }
    let (target, made) = prepare_target(&q.target.clone().unwrap_or_else(|| default_target(&conn.ssh.target.host, &q.what)))?;
    let undo_target = || {
        if made {
            let _ = fs::remove_dir(&target);
            if let Some(p) = target.parent().filter(|p| p.ends_with("remotedisk")) {
                let _ = fs::remove_dir(p);
            }
        }
    };

    // 1. Remote side.
    let session = random_hex(16);
    let (uid, gid) = unsafe { (libc::getuid(), libc::getgid()) };
    let sq = |s: &str| crate::ssh::quote(s);
    let common = format!("--id {session} --local {uid}:{gid} --cache {} --grace {} --ro {}", q.cache_ms, q.grace, q.ro as u8);
    ask.step("Starting on the remote machine...");
    let started = match &q.what {
        // The device as it is: this computer gets it, still encrypted.
        Ok(d) if q.locked => conn.sudo(&format!("start --kind block --dev {} --unmount 0 --luks 0 {common}", sq(&d.path)), ask),
        Ok(d) if d.luks => {
            let kind = if q.exclusive { "block" } else { "device" };
            conn.sudo_luks(&format!("start --kind {kind} --dev {} --fstype crypto_LUKS --unmount 0 --luks 1 {common}", sq(&d.path)), ask, Some(&d.path))
        }
        Ok(d) if q.exclusive => conn.sudo(&format!("start --kind block --dev {} --unmount {} {common}", sq(&d.path), q.unmount as u8), ask),
        Ok(d) if d.mounted.is_empty() => conn.sudo(&format!("start --kind device --dev {} --fstype {} {common}", sq(&d.path), sq(&d.fstype)), ask),
        Ok(d) => conn.ssh.helper(&format!("start --kind path --path {} {common}", sq(&d.mounted)), None).map_err(Into::into),
        Err(p) => conn.ssh.helper(&format!("start --kind path --path {} {common}", sq(p)), None).map_err(Into::into),
    };
    let info = match started {
        Ok(l) => parse_kv(l.iter().find_map(|l| l.strip_prefix("RD-OK")).unwrap_or("")),
        Err(e) => {
            undo_target();
            return Err(e);
        }
    };

    // 2. Local background process.
    ask.step("Mounting...");
    let host = conn.ssh.target.host.clone();
    let source = q.what.as_ref().map(|d| d.path.clone()).unwrap_or_else(|p| p.clone());
    let mut conf = Conf::new();
    let mut set = |k: &str, v: String| drop(conf.insert(k.into(), v));
    set("mode", if q.exclusive { "exclusive" } else { "shared" }.into());
    set("host", host.clone());
    set("sshopts", conn.ssh.target.opts.join("\n"));
    set("helper", conn.ssh.helper_id());
    set("service", (conn.ssh.service as u8).to_string());
    set("session", session.clone());
    set("source", format!("{host}:{source}"));
    set("target", target.display().to_string());
    set("made_target", (made as u8).to_string());
    set("ro", (q.ro as u8).to_string());
    set("window", q.window.to_string());
    set("dirty", q.dirty.to_string());
    // To keep it across boots later, from the menu: what to mount, or why not.
    set("what", saved(conn.ssh.target.clone(), q, &target).what);
    set("cache_ms", q.cache_ms.to_string());
    set("nosave", conn.can_save(q).err().unwrap_or_default());
    let dir = conn.ssh.dir.clone();
    let daemon = daemon::write_conf(&dir, &conf).and_then(|_| spawn_daemon(&dir));
    if let Err(e) = daemon {
        let _ = conn.ssh.helper(&format!("stop --id {session}"), None);
        // Give it time to put the remote mounts back before we disconnect.
        std::thread::sleep(Duration::from_millis(500));
        undo_target();
        return Err(e);
    }
    conn.keep = true; // belongs to the daemon from here on
    let mut note = String::new();

    // 3. Exclusive: the kernel's block device needs root here, too.
    if let (true, Ok(d)) = (q.exclusive, &q.what) {
        let r = local_root(&dir, d, &info, q, &target, (uid, gid), &conn, &session, ask);
        match r {
            Ok(n) => note = n,
            Err(e) => {
                let _ = daemon::ask(&dir, "abort", Some(Duration::from_secs(60)));
                return Err(e);
            }
        }
    }
    Ok(Mounted { target, note })
}

#[allow(clippy::too_many_arguments)]
fn local_root(dir: &Path, d: &Disk, info: &Conf, q: &Request, target: &Path, me: (u32, u32), conn: &Conn, session: &str, ask: &dyn Ask) -> Res<String> {
    let ids = conn.ssh.helper("whoami", None)?;
    let remote = ids.iter().find_map(|l| l.strip_prefix("RD-ID ")).ok_or("no remote user id")?.to_string();
    let g = |k: &str| info.get(k).cloned().unwrap_or_default();
    let args: Vec<String> = [
        ("--sock", dir.join("nbd").display().to_string()), ("--size", g("size")), ("--bs", g("bs")), ("--rota", g("rota")),
        ("--discard", g("discard")), ("--ro", (q.ro as u8).to_string()), ("--fstype", info.get("fstype").cloned().unwrap_or(d.fstype.clone())),
        ("--target", target.display().to_string()), ("--remote", remote), ("--local", format!("{}:{}", me.0, me.1)),
        ("--host", conn.ssh.target.host.clone()), ("--session", session.to_string()),
    ].into_iter().flat_map(|(k, v)| [k.to_string(), v]).collect();
    let mut a = vec!["nbd-run".to_string()];
    a.extend(args);
    let l = local_helper(&a, true, ask)?;
    Ok(l.iter().find_map(|l| l.strip_prefix("RD-OK ")).and_then(|l| parse_kv(l).remove("note")).unwrap_or_default())
}

/// Run the helper on this computer, as root (`sudo`) or as ourselves.
fn local_helper(args: &[String], root: bool, ask: &dyn Ask) -> Res<Vec<String>> {
    let arch = Command::new("uname").arg("-m").output().ctx("uname")?;
    let helper = helper_path(String::from_utf8_lossy(&arch.stdout).trim())?;
    let me = unsafe { libc::getuid() } == 0;
    let sudo = root && !me;
    let free = !sudo || Command::new("sudo").args(["-n", "true"]).stdin(Stdio::null()).output().is_ok_and(|o| o.status.success());
    with_password("sudo password on THIS computer", ask, free, |p| {
        let mut c = if sudo { Command::new("sudo") } else { Command::new(&helper) };
        if sudo {
            c.args(if p.is_empty() { &["-n", "--"][..] } else { &["-S", "-p", "", "--"][..] }).arg(&helper);
        }
        let mut run = || -> Res<_> {
            let mut c = c.args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ctx("sudo")?;
            let _ = c.stdin.take().unwrap().write_all(format!("{p}\n").as_bytes());
            c.wait_with_output().ctx("sudo")
        };
        let o = run().map_err(HelperErr::Msg)?;
        parse_helper(o.status.code().unwrap_or(255), &String::from_utf8_lossy(&o.stdout), &String::from_utf8_lossy(&o.stderr), sudo)
    })
}

/// An nbd device that remotedisk left behind, broken.
pub struct Leftover {
    pub dev: String,
    /// Known from remotedisk's record, not only by its looks.
    pub known: bool,
    pub host: String,
    pub session: String,
    pub target: String,
    /// What sits on it, the top first, and where that is mounted.
    pub stack: String,
    /// Its mount still runs, but the remote session is gone for good.
    pub lost: Option<Active>,
}

/// Every broken nbd device of remotedisk's here. Needs no root.
pub fn leftovers(ask: &dyn Ask) -> Res<Vec<Leftover>> {
    let me = unsafe { libc::getuid() }.to_string();
    let active = active()?;
    let mut v = Vec::new();
    for l in local_helper(&["nbd-list".into()], false, ask)? {
        let Some(l) = l.strip_prefix("RD-NBD ") else { continue };
        let m = parse_kv(l);
        let g = |k: &str| m.get(k).cloned().unwrap_or_default();
        // Another user's is theirs to deal with.
        if !g("user").is_empty() && g("user").split(':').next() != Some(&me) && me != "0" {
            continue;
        }
        let lost = active.iter().find(|a| !g("session").is_empty() && a.get("session") == g("session") && a.get("state") == "lost").cloned();
        if g("state") == "working" && lost.is_none() {
            continue; // fine, or on its way back
        }
        v.push(Leftover { dev: g("dev"), known: g("known") == "1", host: g("host"), session: g("session"), target: g("target"), stack: g("stack"), lost });
    }
    Ok(v)
}

/// Take a leftover apart here, and end its session on the remote computer,
/// which otherwise keeps the disk for a day. Returns what happened.
pub fn recover(l: &Leftover, ask: &dyn Ask) -> Res<String> {
    if let Some(a) = &l.lost {
        let _ = unmount(a, true);
    }
    let r = local_helper(&["nbd-recover".into(), "--dev".into(), l.dev.clone()], true, ask)?;
    let mut note = r.iter().find_map(|l| l.strip_prefix("RD-OK ")).and_then(|l| parse_kv(l).remove("note")).unwrap_or_default();
    let _ = active(); // clears what dead mounts left in the runtime directory
    if !l.host.is_empty() && !l.session.is_empty() {
        let done = connect(crate::store::complete(Target { host: l.host.clone(), opts: vec![] }), ask).and_then(|c| {
            match sessions(&c)?.iter().any(|(id, _)| *id == l.session) {
                true => stop_session(&c, &l.session).map(|_| true),
                false => Ok(false),
            }
        });
        match done {
            Ok(true) => note.push_str(&format!("; ended its session on {}", l.host)),
            Ok(false) => {}
            Err(e) => note.push_str(&format!("; could not reach {h} ({e}). Its session there may still hold the disk: remotedisk sessions {h} --stop {}", l.session, h = l.host)),
        }
    }
    Ok(note.trim_start_matches("; ").to_string())
}

fn spawn_daemon(dir: &Path) -> Res<()> {
    let log = fs::File::create(dir.join("daemon.log")).ctx("log")?;
    let exe = std::env::current_exe().ctx("own path")?;
    let mut c = Command::new(exe).arg("__daemon").arg(dir).current_dir("/").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(log).spawn().ctx("daemon")?;
    fs::write(dir.join("pid"), c.id().to_string()).ctx("pid")?;
    let mut o = String::new();
    c.stdout.take().unwrap().read_to_string(&mut o).ctx("daemon")?;
    if o.starts_with("RD-OK") {
        return Ok(());
    }
    let _ = c.wait();
    let l = fs::read_to_string(dir.join("daemon.log")).unwrap_or_default();
    Err(o.strip_prefix("RD-ERR ").map(|s| s.trim().to_string()).unwrap_or(format!("The background process failed: {}", l.trim())))
}

// ---- existing mounts ----

#[derive(Clone, Debug)]
pub struct Active {
    pub id: String,
    pub dir: PathBuf,
    pub conf: Conf,
    pub status: Conf,
}
impl Active {
    pub fn get(&self, k: &str) -> &str {
        self.conf.get(k).or_else(|| self.status.get(k)).map(|s| s.as_str()).unwrap_or("")
    }
    pub fn num(&self, k: &str) -> u64 {
        self.get(k).parse().unwrap_or(0)
    }
    pub fn refresh(&mut self) -> Res<()> {
        self.status = parse_kv(&daemon::ask(&self.dir, "status", Some(Duration::from_secs(5)))?);
        Ok(())
    }
}

/// All mounts of this user. Cleans up after crashed ones.
pub fn active() -> Res<Vec<Active>> {
    let mut v = Vec::new();
    for e in fs::read_dir(base()?).ctx("runtime directory")?.flatten() {
        let dir = e.path();
        let pid = fs::read_to_string(dir.join("pid")).unwrap_or_default();
        let exe = |p: String| fs::read_link(p).ok().map(|p| p.file_name().unwrap_or_default().to_string_lossy().trim_end_matches(" (deleted)").to_string());
        let alive = !pid.is_empty() && exe(format!("/proc/{pid}/exe")).is_some() && exe(format!("/proc/{pid}/exe")) == exe("/proc/self/exe".into());
        let conf = daemon::read_conf(&dir).unwrap_or_default();
        if !alive {
            if conf.get("mode").is_some_and(|m| m == "shared") {
                let _ = Command::new("fusermount3").args(["-uz", "--"]).arg(&conf["target"]).output();
            }
            if conf.get("made_target").is_some_and(|m| m == "1") {
                let _ = fs::remove_dir(&conf["target"]);
            }
            let old = Ssh::new(Target { host: conf.get("host").cloned().unwrap_or("none".into()), opts: vec![] }, dir.clone());
            old.close();
            let _ = fs::remove_dir_all(&dir);
            continue;
        }
        let mut a = Active { id: e.file_name().to_string_lossy().into(), dir, conf, status: Conf::new() };
        if !a.conf.is_empty() && a.refresh().is_ok() {
            v.push(a);
        }
    }
    v.sort_by(|a, b| a.get("target").cmp(b.get("target")));
    Ok(v)
}

/// Returns a warning if not everything went well although it is unmounted.
pub fn unmount(a: &Active, force: bool) -> Res<Option<String>> {
    let r = daemon::ask(&a.dir, if force { "force" } else { "unmount" }, None)?;
    match r.as_str() {
        "ok" => Ok(None),
        // Still mounted if the daemon is; otherwise only a warning.
        _ if !a.dir.exists() => Ok(Some(r.trim_start_matches("error: ").to_string())),
        _ => Err(r.trim_start_matches("error: ").to_string()),
    }
}

/// How to remember a mount for the client service.
pub fn saved(host: Target, q: &Request, target: &Path) -> crate::store::Saved {
    let what = match &q.what {
        Ok(d) if !d.uuid.is_empty() => format!("UUID={}", d.uuid), // device names change
        Ok(d) => d.path.clone(),
        Err(p) => p.clone(),
    };
    crate::store::Saved { host, what, target: target.into(), ro: q.ro, cache_ms: q.cache_ms }
}

/// Is this mount kept across logins and boots?
pub fn kept(a: &Active) -> bool {
    crate::store::mounts().iter().any(|s| s.target.display().to_string() == a.get("target"))
}

/// Keep a mount across logins and boots, or stop doing so. The client
/// service mounts kept disks whenever the user logs in.
pub fn keep(a: &Active, on: bool) -> Res<()> {
    if !on {
        crate::store::forget_mount(a.get("target"))?;
        return Ok(());
    }
    if !a.get("nosave").is_empty() {
        return Err(a.get("nosave").into());
    }
    if a.get("what").is_empty() {
        return Err("An older remotedisk mounted this disk. Mount it again, and then keep it".into());
    }
    let opts = a.get("sshopts").split('\n').filter(|s| !s.is_empty()).map(String::from).collect();
    crate::store::save_mount(&crate::store::Saved {
        host: Target { host: a.get("host").into(), opts },
        what: a.get("what").into(),
        target: a.get("target").into(),
        ro: a.get("ro") == "1",
        cache_ms: a.get("cache_ms").parse().unwrap_or(1000),
    })?;
    service_on()
}

/// Make sure the client service runs, now and at every login.
pub fn service_on() -> Res<()> {
    let q = |a: &[&str]| Command::new("systemctl").arg("--user").args(a).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if q(&["is-enabled", "-q", "remotedisk.service"]) && q(&["is-active", "-q", "remotedisk.service"]) || q(&["enable", "--now", "-q", "remotedisk.service"]) {
        return Ok(());
    }
    Err("It is saved, but the client service (remotedisk.service) could not be started, so nothing mounts it at login. Install it with: install.sh client".into())
}

/// Log in again for a mount that cannot do so by itself.
pub fn reconnect(a: &Active, ask: &dyn Ask) -> Res<()> {
    let opts = a.get("sshopts").split('\n').filter(|s| !s.is_empty()).map(String::from).collect();
    let ssh = Ssh::new(Target { host: a.get("host").into(), opts }, a.dir.clone());
    if ssh.alive(Duration::from_secs(4)) {
        return Ok(());
    }
    ssh.close();
    ask.terminal(&mut || ssh.open(true))
}

/// Sessions still running on a remote machine, e.g. after this one crashed.
pub fn sessions(c: &Conn) -> Res<Vec<(String, String)>> {
    let l = c.ssh.helper("sessions", None)?;
    Ok(l.iter().filter_map(|l| l.strip_prefix("RD-SESSION ")).map(parse_kv).map(|mut m| (m.remove("id").unwrap_or_default(), m.remove("desc").unwrap_or_default())).collect())
}
pub fn stop_session(c: &Conn, id: &str) -> Res<()> {
    c.ssh.helper(&format!("stop --id {}", crate::ssh::quote(id)), None).map(|_| ()).map_err(Into::into)
}
