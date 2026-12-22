//! The optional server service (`install.sh server`).
//!
//! `serve` runs as root and listens on a unix socket only the `remotedisk`
//! account may use. `gateway` is the forced command of the ssh keys of that
//! account: it hands its stdio and the requested command to the service.
//!
//! What a key can do is therefore decided here: list disks, start and use
//! sessions. File access happens as the user in the configuration, whatever
//! the client asks for, and device names must be ones we found ourselves.
use rd_common::sys::*;
use std::collections::HashMap;
use std::ffi::CString;
use std::fs;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::disks;

const SOCKET: &str = "/run/remotedisk/server.sock";
const CONFIG: &str = "/etc/remotedisk/server.conf";
const ACCOUNT: &str = "remotedisk";
/// Exit code for "try again later", as opposed to "that session is gone".
const UNAVAILABLE: i32 = 75;

struct User {
    uid: u32,
    gid: u32,
    groups: String,
}

/// Ask the system's own `id`, as a static program cannot use NSS.
fn user(name: &str) -> Res<User> {
    let id = |f: &str| {
        let o = Command::new("id").args([f, "--", name]).output().ctx("id")?;
        if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).trim().to_string()) } else { Err(format!("there is no user “{name}”")) }
    };
    Ok(User { uid: id("-u")?.parse().ctx("uid")?, gid: id("-g")?.parse().ctx("gid")?, groups: id("-G")?.replace(' ', ",") })
}

fn configured_user() -> Res<User> {
    let c = fs::read_to_string(CONFIG).ctx(CONFIG)?;
    let name = c.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == "user").map(|(_, v)| v.trim().to_string());
    user(&name.ok_or(format!("{CONFIG} has no user= line"))?)
}

/// Split a command line the way the client quoted it.
fn split(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut some, mut quoted) = (Vec::new(), String::new(), false, false);
    let mut it = s.chars();
    while let Some(c) = it.next() {
        match c {
            '\'' => {
                quoted = !quoted;
                some = true;
            }
            '\\' if !quoted => {
                cur.extend(it.next());
                some = true;
            }
            c if c.is_whitespace() && !quoted => {
                if some {
                    out.push(std::mem::take(&mut cur));
                    some = false;
                }
            }
            c => {
                cur.push(c);
                some = true;
            }
        }
    }
    if some {
        out.push(cur);
    }
    out
}

/// Turn a request into helper arguments we vouch for.
fn plan(line: &str, u: &User, scan: impl Fn() -> Res<Vec<disks::Disk>>) -> Res<Vec<String>> {
    let w = split(line);
    let cmd = match (w.first().map(|s| s.as_str()), w.get(1)) {
        (Some("remotedisk"), Some(c)) => c.as_str(),
        _ => return Err("This key can only be used with remotedisk".into()),
    };
    let given: HashMap<&str, &str> = w[2..].chunks_exact(2).map(|p| (p[0].trim_start_matches("--"), p[1].as_str())).collect();
    let mut out = vec![cmd.to_string()];
    let mut add = |k: &str, v: String| out.extend([format!("--{k}"), v]);
    let get = |k: &str| given.get(k).copied().ok_or(format!("missing --{k}"));
    let id = || get("id").and_then(|v| if v.len() == 32 && v.bytes().all(|b| b.is_ascii_hexdigit()) { Ok(v.to_string()) } else { Err("bad session id".into()) });
    add("owner", format!("{}:{}", u.uid, u.gid));
    match cmd {
        "list" | "sessions" => {}
        "attach" | "stop" => add("id", id()?),
        "start" => {
            add("id", id()?);
            add("groups", u.groups.clone());
            for k in ["local", "cache", "grace", "ro"] {
                add(k, get(k)?.to_string());
            }
            let kind = get("kind")?;
            add("kind", kind.to_string());
            match kind {
                "path" => add("path", get("path")?.to_string()),
                "device" | "block" => {
                    let dev = get("dev")?;
                    let d = scan()?.into_iter().find(|d| d["path"] == dev).ok_or(format!("There is no disk {dev}"))?;
                    if kind == "block" && !d["noexclusive"].is_empty() {
                        return Err(format!("{dev} cannot be used exclusively: {}.", d["noexclusive"]));
                    }
                    let luks = d.get("luks").is_some_and(|l| l == "1");
                    if kind == "device" && d["fstype"].is_empty() && !luks {
                        return Err(format!("{dev} has no file system this computer recognizes. It can only be used exclusively."));
                    }
                    add("dev", dev.to_string());
                    add("fstype", d["fstype"].clone());
                    // The passphrase follows on stdin, which the helper gets.
                    // Exclusive mode may also pass it on locked.
                    let locked = kind == "block" && given.get("luks") == Some(&"0");
                    add("luks", if luks && !locked { "1" } else { "0" }.into());
                    add("unmount", if given.get("unmount") == Some(&"1") { "1" } else { "0" }.into());
                }
                _ => return Err("bad --kind".into()),
            }
        }
        _ => return Err("This key can only be used with remotedisk".into()),
    }
    Ok(out)
}

fn handle(mut c: UnixStream, allowed: u32) -> Res<()> {
    let uid = peer_uid(&c).ctx("peer")?;
    if uid != allowed && uid != 0 {
        return Err(format!("refused uid {uid}"));
    }
    c.set_read_timeout(Some(Duration::from_secs(10))).ctx("timeout")?;
    let (n, fds) = recv_fds(c.as_raw_fd()).ctx("request")?;
    let [i, o, e]: [OwnedFd; 3] = fds.try_into().map_err(|_| "bad request")?;
    if n != b'R' {
        return Err("bad request".into());
    }
    let mut len = [0u8; 2];
    c.read_exact(&mut len).ctx("request")?;
    let mut line = vec![0u8; u16::from_le_bytes(len) as usize];
    c.read_exact(&mut line).ctx("request")?;
    let line = String::from_utf8_lossy(&line).into_owned();
    let mut say = fs::File::from(o.try_clone().ctx("dup")?);
    let code = match (line.trim(), configured_user()) {
        ("true", _) => 0,
        (_, Err(e)) => {
            let _ = writeln!(say, "RD-ERR msg=\"{}\"", quote_kv(&format!("The remotedisk server is not set up correctly: {e}")));
            1
        }
        // Who the client acts as, which is not who runs this.
        ("hello" | "remotedisk whoami", Ok(u)) => {
            let _ = writeln!(say, "RD-SERVICE version=\"1\" arch=\"{}\" build=\"{}\"\nRD-ID {}:{}", std::env::consts::ARCH, build(), u.uid, u.gid);
            0
        }
        (l, Ok(u)) => match plan(l, &u, disks::scan) {
            Ok(args) => {
                if args[0] == "start" {
                    println!("{}", args.join(" "));
                }
                let exe = std::env::current_exe().ctx("own path")?;
                let mut ch = Command::new(exe).args(args).current_dir("/").stdin(i).stdout(o).stderr(Stdio::from(e)).spawn().ctx("helper")?;
                ch.wait().ctx("helper")?.code().unwrap_or(1)
            }
            Err(e) => {
                let _ = writeln!(say, "RD-ERR msg=\"{}\"", quote_kv(&e));
                1
            }
        },
    };
    c.write_all(&[code as u8]).ctx("reply")
}

pub fn serve() -> Res<()> {
    let allowed = user(ACCOUNT)?;
    configured_user()?; // fail at startup rather than at first use
    build();
    let _ = fs::create_dir("/run/remotedisk");
    let _ = fs::remove_file(SOCKET);
    let l = UnixListener::bind(SOCKET).ctx(SOCKET)?;
    let p = CString::new(SOCKET).unwrap();
    cvt(unsafe { libc::chown(p.as_ptr(), 0, allowed.gid) }).ctx(SOCKET)?;
    fs::set_permissions(SOCKET, fs::Permissions::from_mode(0o660)).ctx(SOCKET)?;
    println!("ready");
    for c in l.incoming().flatten() {
        std::thread::spawn(move || {
            if let Err(e) = handle(c, allowed.uid) {
                eprintln!("{e}");
            }
        });
    }
    Ok(())
}

pub fn gateway() -> i32 {
    let line = std::env::var("SSH_ORIGINAL_COMMAND").unwrap_or_default();
    let ask = || -> std::io::Result<i32> {
        let mut c = UnixStream::connect(SOCKET)?;
        send_fds(c.as_raw_fd(), b'R', &[0, 1, 2])?;
        let len = u16::try_from(line.len()).map_err(|_| std::io::Error::other("request too long"))?;
        c.write_all(&len.to_le_bytes())?;
        c.write_all(line.as_bytes())?;
        let mut r = [0u8];
        c.read_exact(&mut r)?;
        Ok(r[0] as i32)
    };
    ask().unwrap_or_else(|e| {
        eprintln!("The remotedisk server service is not available: {e}");
        UNAVAILABLE
    })
}

/// Which build of the helper this is, the same way the client names its
/// copy: the client compares the two. Read from the running program, which
/// an update may have replaced on disk already.
fn build() -> &'static str {
    static B: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    B.get_or_init(|| {
        let b = fs::read("/proc/self/exe").unwrap_or_default();
        let h = |seed: u64| b.iter().fold(seed, |h, &x| (h ^ x as u64).wrapping_mul(0x100000001b3));
        format!("{:016x}{:016x}", h(0xcbf29ce484222325), h(0x9ae16a3b2f90404f))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "0123456789abcdef0123456789abcdef";

    fn disks() -> Res<Vec<disks::Disk>> {
        let d = |p: &str, no: &str| [("path", p), ("fstype", "ext4"), ("noexclusive", no)].map(|(k, v)| (k, v.to_string())).into_iter().collect();
        let mut raw: disks::Disk = d("/dev/sdd", "");
        raw.insert("fstype", String::new());
        let mut luks: disks::Disk = d("/dev/sdc", "");
        luks.insert("luks", "1".into());
        Ok(vec![d("/dev/sdb1", ""), d("/dev/sda2", "the system runs from it"), luks, raw])
    }
    fn go(l: &str) -> Res<Vec<String>> {
        plan(l, &User { uid: 7, gid: 8, groups: "8,9".into() }, disks)
    }

    #[test]
    fn splits_like_the_client_quotes() {
        assert_eq!(split("a 'b c'  'it'\\''s' ''"), ["a", "b c", "it's", ""]);
    }

    #[test]
    fn clients_cannot_choose_identity_or_file_system() {
        let l = format!("remotedisk start --kind device --dev '/dev/sdb1' --fstype evil --id {ID} --local 1:1 --cache 1 --grace 1 --ro 0 --owner 0:0 --groups 0");
        let a = go(&l).unwrap();
        assert!(!a.iter().any(|x| x == "evil" || x == "0:0"), "{a:?}");
        assert!(a.windows(2).any(|w| w == ["--owner", "7:8"]) && a.windows(2).any(|w| w == ["--fstype", "ext4"]));
        assert_eq!(a.iter().filter(|x| *x == "--owner").count(), 1);
    }

    #[test]
    fn refuses_everything_else() {
        for l in ["", "sh", "remotedisk", "remotedisk serve", "remotedisk nbd-run --sock x", "remotedisk attach --id ../x", "remotedisk gateway"] {
            assert!(go(l).is_err(), "{l}");
        }
        let start = |k: &str, d: &str| go(&format!("remotedisk start --kind {k} --dev {d} --id {ID} --local 1:1 --cache 1 --grace 1 --ro 0"));
        assert!(start("block", "/dev/sda2").is_err());
        assert!(start("device", "/etc/shadow").is_err());
        assert!(start("block", "/dev/sdb1").is_ok());
        let a = start("device", "/dev/sdc").unwrap();
        assert!(a.windows(2).any(|w| w == ["--luks", "1"]), "{a:?}");
        assert!(start("device", "/dev/sdb1").unwrap().windows(2).any(|w| w == ["--luks", "0"]));
        assert!(start("device", "/dev/sdd").is_err_and(|e| e.contains("only be used exclusively")));
        assert!(start("block", "/dev/sdd").is_ok());
        // Exclusive may pass a LUKS disk on locked; shared always unlocks it.
        let luks = |k: &str, v: &str| go(&format!("remotedisk start --kind {k} --dev /dev/sdc --luks {v} --id {ID} --local 1:1 --cache 1 --grace 1 --ro 0")).unwrap();
        assert!(luks("block", "0").windows(2).any(|w| w == ["--luks", "0"]));
        assert!(luks("block", "1").windows(2).any(|w| w == ["--luks", "1"]));
        assert!(luks("device", "0").windows(2).any(|w| w == ["--luks", "1"]));
    }
}

