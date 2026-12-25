//! remotedisk: use the disks of another Linux machine over ssh.
mod daemon;
mod fuse;
mod ops;
mod service;
mod ssh;
mod store;
mod ui;

use ops::{Active, Ask, Request};
use rd_common::sys::*;
use ssh::Target;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::AsRawFd;
use std::path::Path;

const HELP: &str = "\
remotedisk - use the disks of another Linux machine over ssh

  remotedisk                                  open the menu
  remotedisk connect HOST                     open the menu with the disks of HOST
  remotedisk add [--name NAME] HOST [-i KEYFILE]
                                              save a computer, and the key for it
  remotedisk servers                          the saved computers
  remotedisk remove NAME                      forget a saved computer
  remotedisk list HOST                        show the disks of HOST
  remotedisk mount [OPTIONS] HOST WHAT [DIR]  mount a disk on this computer
  remotedisk status                           show what is mounted
  remotedisk unmount [--force] DIR|ID|--all   unmount
  remotedisk saved                            what is mounted automatically
  remotedisk keep DIR|ID                      keep a mounted disk across boots:
                                              mount it whenever you log in
  remotedisk forget DIR                       stop mounting it automatically
  remotedisk reconnect DIR|ID                 log in again (password logins)
  remotedisk sessions HOST [--stop ID|all]    leftovers on HOST after a crash
  remotedisk recover [--yes]                  clean up broken disks left behind
                                              here, e.g. a still-locked disk
                                              whose connection ended

HOST is [user@]host[:port], the name of a saved computer, or a name from
~/.ssh/config. A saved computer brings its own key and port.
WHAT is a device (/dev/sdb1), a label, UUID=..., or a directory on HOST.
DIR defaults to ~/remotedisk/<host>-<disk>.

Mount options:
  --shared           (default) HOST keeps the disk and can go on using it
  --exclusive        take the disk over; fastest for many small files. HOST
                     cannot use it meanwhile. Needs sudo on both machines
  --unmount-remote   with --exclusive: unmount it on HOST first, and mount it
                     again when finished
  --locked           an encrypted (LUKS) disk: do not unlock it on HOST, but
                     pass it on exclusively, still locked. You unlock it here
                     yourself (file manager, or cryptsetup open /dev/nbdN)
  --save             shared: mount it automatically from now on, at every login
                     (needs the client service, see README)
  --read-only        do not change anything
  --cache SECONDS    shared: how long changes made on HOST may go unnoticed (1)
  --read-ahead MB    shared: read-ahead per file (16)
  --write-buffer MB  shared: written data that may be on its way (64)
  --grace HOURS      how long HOST waits for a lost connection to return (24)

ssh options (for all commands with HOST):
  -p PORT, -i KEYFILE, -J JUMPHOST, -o OPTION, -F CONFIG
";

struct Cli;

/// Read a line from the terminal without showing it.
fn read_secret(prompt: &str) -> Option<String> {
    let mut tty = std::fs::OpenOptions::new().read(true).write(true).open("/dev/tty").ok()?;
    let fd = tty.as_raw_fd();
    unsafe {
        let mut old: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(fd, &mut old) != 0 {
            return None;
        }
        let mut new = old;
        new.c_lflag &= !libc::ECHO;
        libc::tcsetattr(fd, libc::TCSAFLUSH, &new);
        let _ = write!(tty, "{prompt}: ");
        let mut s = String::new();
        let r = BufReader::new(&tty).read_line(&mut s);
        libc::tcsetattr(fd, libc::TCSAFLUSH, &old);
        let _ = writeln!(tty);
        r.ok().filter(|&n| n > 0).map(|_| s.trim_end_matches('\n').to_string())
    }
}

impl Ask for Cli {
    fn secret(&self, what: &str, wrong: bool) -> Option<String> {
        if wrong {
            eprintln!("That did not work, try again.");
        }
        read_secret(what)
    }
    fn step(&self, msg: &str) {
        eprintln!("{msg}");
    }
    fn terminal(&self, f: &mut dyn FnMut() -> Res<()>) -> Res<()> {
        f()
    }
    fn warn(&self, msg: &str) {
        eprintln!("Note: {msg}");
    }
}

fn table(rows: &[Vec<String>]) {
    let n = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let w: Vec<usize> = (0..n).map(|i| rows.iter().filter_map(|r| r.get(i)).map(|c| c.chars().count()).max().unwrap_or(0)).collect();
    for r in rows {
        let l: Vec<String> = r.iter().zip(&w).map(|(c, w)| format!("{c:w$}")).collect();
        println!("{}", l.join("  ").trim_end());
    }
}

fn find(v: Vec<Active>, key: &str) -> Res<Active> {
    let abs = std::path::absolute(key).unwrap_or_default().display().to_string();
    v.into_iter().find(|a| a.id == key || a.get("target") == abs).ok_or(format!("Nothing of remotedisk is mounted at {key}"))
}

struct Args {
    pos: Vec<String>,
    ssh: Vec<String>,
    flags: Vec<(String, String)>,
}
impl Args {
    fn parse(a: Vec<String>) -> Res<Args> {
        let mut r = Args { pos: vec![], ssh: vec![], flags: vec![] };
        let mut it = a.into_iter();
        while let Some(x) = it.next() {
            let mut val = |x: &str| it.next().ok_or(format!("{x} needs a value"));
            match x.as_str() {
                "-i" | "-F" => {
                    // Reconnecting happens in another directory.
                    let f = std::path::absolute(val(&x)?).ctx(&x)?;
                    if !f.is_file() {
                        return Err(format!("There is no file {}", f.display()));
                    }
                    r.ssh.extend([x.clone(), f.display().to_string()]);
                    if x == "-i" {
                        r.ssh.extend(["-o".into(), "IdentitiesOnly=yes".into()]);
                    }
                }
                "-p" | "-J" | "-o" => r.ssh.extend([x.clone(), val(&x)?]),
                "--cache" | "--read-ahead" | "--write-buffer" | "--grace" | "--stop" | "--name" => r.flags.push((x.clone(), val(&x)?)),
                "--shared" | "--exclusive" | "--unmount-remote" | "--locked" | "--read-only" | "--force" | "--all" | "--save" | "--yes" => r.flags.push((x, String::new())),
                _ if x.starts_with('-') => return Err(format!("Unknown option {x}. See remotedisk --help")),
                _ => r.pos.push(x),
            }
        }
        Ok(r)
    }
    fn has(&self, f: &str) -> bool {
        self.flags.iter().any(|x| x.0 == f)
    }
    fn get(&self, f: &str) -> Option<&str> {
        self.flags.iter().find(|x| x.0 == f).map(|x| x.1.as_str())
    }
    fn num(&self, f: &str, d: f64) -> Res<f64> {
        self.get(f).map_or(Ok(d), |v| v.parse().ok().filter(|v| (0.0..1e6).contains(v)).ok_or(format!("{f}: “{v}” is not a valid number")))
    }
    fn only(&self, allowed: &[&str], min: usize, max: usize) -> Res<()> {
        if let Some(f) = self.flags.iter().find(|f| !allowed.contains(&f.0.as_str())) {
            return Err(format!("{} does not belong to this command", f.0));
        }
        if self.pos.len() < min || self.pos.len() > max {
            return Err(format!("Wrong number of arguments.\n\n{HELP}"));
        }
        Ok(())
    }
}

fn run(cmd: &str, a: Args) -> Res<()> {
    let ask = &Cli;
    let host = || Target::parse(&a.pos[0], a.ssh.clone()).map(store::complete);
    match cmd {
        "connect" => {
            a.only(&[], 1, 1)?;
            ui::run(Some(host()?))
        }
        "add" => {
            a.only(&["--name"], 1, 1)?;
            let s = store::add_server(a.get("--name"), &Target::parse(&a.pos[0], a.ssh.clone())?)?;
            println!("Saved as “{}”. Use it with: remotedisk connect {}", s.name, s.name);
            Ok(())
        }
        "servers" => {
            a.only(&[], 0, 0)?;
            let v = store::servers();
            if v.is_empty() {
                println!("No computers are saved. Add one with: remotedisk add HOST -i KEYFILE");
            }
            table(&v.iter().map(|s| vec![s.name.clone(), s.target.host.clone(), s.key().map_or(String::new(), |k| format!("key {k}"))]).collect::<Vec<_>>());
            Ok(())
        }
        "remove" => {
            a.only(&[], 1, 1)?;
            let s = store::remove_server(&a.pos[0])?;
            let n = store::mounts().iter().filter(|m| m.host.host == s.target.host).count();
            if n > 0 {
                println!("Note: {n} disk(s) of {} are still mounted automatically. See: remotedisk saved", s.target.host);
            }
            Ok(())
        }
        "saved" => {
            a.only(&[], 0, 0)?;
            let v = store::mounts();
            if v.is_empty() {
                println!("Nothing is mounted automatically.");
            }
            table(&v.iter().map(|s| vec![s.target.display().to_string(), s.host.host.clone(), s.what.clone()]).collect::<Vec<_>>());
            Ok(())
        }
        "forget" => {
            a.only(&[], 1, 1)?;
            let t = std::path::absolute(&a.pos[0]).ctx("path")?.display().to_string();
            if store::forget_mount(&t)? { Ok(()) } else { Err(format!("{t} is not mounted automatically")) }
        }
        "keep" => {
            a.only(&[], 1, 1)?;
            ops::keep(&find(ops::active()?, &a.pos[0])?, true)
        }
        "service" => {
            a.only(&[], 0, 0)?;
            service::run()
        }
        "list" => {
            a.only(&[], 1, 1)?;
            let mut rows = vec![["DEVICE", "SIZE", "TYPE", "LABEL", "MODEL", "MOUNTED ON REMOTE"].map(String::from).to_vec()];
            for d in ops::connect(host()?, ask)?.disks()? {
                let kind = if d.luks { "LUKS".into() } else if d.raw() { "unknown".into() } else { d.fstype.clone() };
                rows.push(vec![d.path, ops::human(d.size), kind, d.label, d.model, if d.mounted.is_empty() { "-".into() } else { d.mounted }]);
            }
            table(&rows);
            Ok(())
        }
        "mount" => {
            a.only(&["--shared", "--exclusive", "--unmount-remote", "--locked", "--read-only", "--cache", "--read-ahead", "--write-buffer", "--grace", "--save"], 2, 3)?;
            if a.has("--shared") && a.has("--exclusive") {
                return Err("Choose either --shared or --exclusive".into());
            }
            let mut q = Request::new(Err(String::new()));
            if a.has("--shared") && a.has("--locked") {
                return Err("--locked is exclusive: this computer gets the whole disk".into());
            }
            q.locked = a.has("--locked");
            q.exclusive = a.has("--exclusive") || q.locked;
            q.unmount = a.has("--unmount-remote");
            q.ro = a.has("--read-only");
            q.cache_ms = (a.num("--cache", 1.0)? * 1000.0) as u64;
            q.window = a.num("--read-ahead", 16.0)?.clamp(1.0, 1024.0) as u64;
            q.dirty = a.num("--write-buffer", 64.0)?.min(4096.0) as u64;
            q.grace = (a.num("--grace", 24.0)? * 3600.0) as u64;
            q.target = a.pos.get(2).map(Into::into);
            let conn = ops::connect(host()?, ask)?;
            q.what = conn.find(&a.pos[1])?;
            if a.has("--save") {
                conn.can_save(&q)?;
            }
            let m = ops::mount(conn, &q, ask)?;
            if a.has("--save") {
                store::save_mount(&ops::saved(host()?, &q, &m.target))?;
                ops::service_on()?;
            }
            if !m.note.is_empty() {
                eprintln!("Note: {}", m.note);
            }
            println!("{}", m.target.display());
            Ok(())
        }
        "status" => {
            a.only(&[], 0, 0)?;
            let v = ops::active()?;
            if v.is_empty() {
                println!("Nothing is mounted.");
                return Ok(());
            }
            let mut rows = vec![["ID", "MOUNTED AT", "FROM", "MODE", "STATE", "LATENCY", "UNSENT"].map(String::from).to_vec()];
            for a in &v {
                rows.push(vec![a.id.clone(), a.get("target").into(), a.get("source").into(), a.get("mode").into(), a.get("state").into(),
                    format!("{:.1}ms", a.num("rtt") as f64 / 1000.0), ops::human(a.num("dirty"))]);
            }
            table(&rows);
            Ok(())
        }
        "unmount" | "umount" => {
            a.only(&["--force", "--all"], 0, 1)?;
            let v = ops::active()?;
            let list = match a.pos.first() {
                Some(k) => vec![find(v, k)?],
                None if a.has("--all") => v,
                None => return Err("Say what to unmount, or --all".into()),
            };
            let mut bad = Vec::new();
            for x in list {
                match ops::unmount(&x, a.has("--force")) {
                    Ok(None) => {}
                    Ok(Some(w)) => bad.push(format!("{} is unmounted, but: {w}", x.get("target"))),
                    Err(e) => bad.push(e),
                }
            }
            if bad.is_empty() { Ok(()) } else { Err(bad.join("\n")) }
        }
        "reconnect" => {
            a.only(&[], 1, 1)?;
            ops::reconnect(&find(ops::active()?, &a.pos[0])?, ask)
        }
        "sessions" => {
            a.only(&["--stop"], 1, 1)?;
            let c = ops::connect(host()?, ask)?;
            let v = ops::sessions(&c)?;
            match a.get("--stop") {
                None if v.is_empty() => println!("No sessions."),
                None => v.iter().for_each(|(id, d)| println!("{id}  {d}")),
                Some(s) => {
                    let hit: Vec<_> = v.iter().filter(|x| s == "all" || x.0 == s).collect();
                    if hit.is_empty() && s != "all" {
                        return Err(format!("No session {s}"));
                    }
                    for (id, _) in hit {
                        ops::stop_session(&c, id)?;
                    }
                }
            }
            Ok(())
        }
        "recover" => {
            a.only(&["--yes"], 0, 0)?;
            let left = ops::leftovers(ask)?;
            if left.is_empty() {
                println!("Nothing to recover: remotedisk left no broken disks here.");
                return Ok(());
            }
            println!("Left behind when their connection ended, and broken:\n");
            for l in &left {
                println!("{}\n", ui::describe_leftover(l));
            }
            if !a.has("--yes") {
                eprint!("Unmount and close everything on them, and free them? Whatever was written after the connection ended is lost already. [y/N] ");
                let mut s = String::new();
                let _ = std::io::stdin().read_line(&mut s);
                if !s.trim().eq_ignore_ascii_case("y") && !s.trim().eq_ignore_ascii_case("yes") {
                    return Err(ops::CANCELLED.into());
                }
            }
            let mut bad = 0;
            for l in &left {
                match ops::recover(l, ask) {
                    Ok(n) if n.is_empty() => println!("/dev/{}: free again.", l.dev),
                    Ok(n) => println!("/dev/{}: free again ({n}).", l.dev),
                    Err(e) => {
                        eprintln!("/dev/{}: {e}", l.dev);
                        bad += 1;
                    }
                }
            }
            if bad > 0 { Err(format!("{bad} could not be recovered")) } else { Ok(()) }
        }
        _ => Err(format!("Unknown command {cmd}.\n\n{HELP}")),
    }
}

fn main() {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    if a.is_empty() {
        if let Err(e) = ui::run(None) {
            eprintln!("remotedisk: {e}");
            std::process::exit(1);
        }
        return;
    }
    let cmd = a.remove(0);
    if cmd == "__daemon" {
        if let Err(e) = daemon::main(Path::new(a.first().map_or("", |s| s))) {
            println!("RD-ERR {e}");
            std::process::exit(1);
        }
        return;
    }
    if matches!(cmd.as_str(), "-h" | "--help" | "help") {
        print!("{HELP}");
        return;
    }
    if let Err(e) = Args::parse(a).and_then(|a| run(&cmd, a)) {
        eprintln!("remotedisk: {e}");
        std::process::exit(1);
    }
}
