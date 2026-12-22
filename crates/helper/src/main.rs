//! remotedisk-helper: the part of remotedisk that runs on the remote machine
//! (as the login user, or through sudo), and as root on the local one for
//! exclusive mode. It is a static binary and stores nothing.
mod block;
mod disks;
mod fs;
mod nbd;
mod pool;
mod server;
mod session;

use rd_common::sys::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

struct Args(HashMap<String, String>);
impl Args {
    fn opt(&self, k: &str) -> Option<&str> {
        self.0.get(k).map(|s| s.as_str())
    }
    fn get(&self, k: &str) -> Res<&str> {
        self.opt(k).ok_or_else(|| format!("missing --{k}"))
    }
    fn num<T: std::str::FromStr>(&self, k: &str) -> Res<T> {
        self.get(k)?.parse().map_err(|_| format!("bad --{k}"))
    }
    fn on(&self, k: &str) -> bool {
        self.opt(k) == Some("1")
    }
    fn pair(&self, k: &str) -> Res<(u32, u32)> {
        let v = self.get(k)?.split_once(':').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)));
        v.ok_or_else(|| format!("bad --{k}"))
    }
}

/// The passphrase comes on stdin as `RD-KEY <hex>`, maybe after the line sudo
/// read its password from, or did not need after all.
fn read_key() -> Res<Vec<u8>> {
    let mut line = String::new();
    for _ in 0..4 {
        line.clear();
        if std::io::stdin().read_line(&mut line).ctx("passphrase")? == 0 {
            break;
        }
        if let Some(h) = line.trim_end().strip_prefix("RD-KEY ") {
            return (0..h.len()).step_by(2).map(|i| h.get(i..i + 2).and_then(|b| u8::from_str_radix(b, 16).ok())).collect::<Option<Vec<u8>>>().ok_or("bad passphrase encoding".into());
        }
    }
    Err("no passphrase given".into())
}

fn run(cmd: &str, a: Args) -> Res<()> {
    let owner = a.pair("owner").ok().map(|o| o.0);
    match cmd {
        "list" => disks::list(),
        "whoami" => {
            println!("RD-ID {}:{}", unsafe { libc::getuid() }, unsafe { libc::getgid() });
            Ok(())
        }
        "serve" => server::serve(),
        "attach" => session::attach(a.get("id")?, owner),
        "sessions" => {
            for (id, d) in session::sessions(owner) {
                println!("RD-SESSION id=\"{id}\" desc=\"{}\"", quote_kv(&d));
            }
            Ok(())
        }
        "stop" => session::stop(a.get("id")?, owner),
        "start" => {
            let dev = || a.get("dev").map(PathBuf::from);
            let what = match a.get("kind")? {
                "path" => session::What::Path(a.get("path")?.into()),
                "device" => session::What::Device { dev: dev()?, fstype: a.get("fstype")?.into() },
                "block" => session::What::Block { dev: dev()?, unmount: a.on("unmount") },
                _ => return Err("bad --kind".into()),
            };
            let o = session::Opts {
                id: a.get("id")?.into(),
                what,
                owner: a.pair("owner")?,
                groups: a.opt("groups").unwrap_or("").split(',').filter_map(|g| g.parse().ok()).collect(),
                local: a.pair("local")?,
                cache_ms: a.num("cache")?,
                ro: a.on("ro"),
                grace: Duration::from_secs(a.num("grace")?),
                luks: if a.on("luks") { Some(read_key()?) } else { None },
            };
            let info = session::start(o)?;
            println!("RD-OK {info}");
            Ok(())
        }
        "nbd-run" => {
            let o = nbd::Opts {
                sock: a.get("sock")?.into(),
                size: a.num("size")?,
                bs: a.num("bs")?,
                rota: a.on("rota"),
                discard: a.on("discard"),
                ro: a.on("ro"),
                fstype: a.get("fstype")?.into(),
                target: a.get("target")?.into(),
                remote: a.pair("remote")?,
                local: a.pair("local")?,
            };
            println!("RD-OK {}", nbd::run(o)?);
            Ok(())
        }
        _ => Err("this program is started by remotedisk".into()),
    }
}

fn main() {
    let mut it = std::env::args().skip(1);
    let cmd = it.next().unwrap_or_default();
    if cmd == "gateway" {
        std::process::exit(server::gateway());
    }
    let mut m = HashMap::new();
    while let (Some(k), Some(v)) = (it.next(), it.next()) {
        m.insert(k.trim_start_matches("--").to_string(), v);
    }
    if let Err(e) = run(&cmd, Args(m)) {
        println!("RD-ERR msg=\"{}\"", quote_kv(&e));
        std::process::exit(1);
    }
}
