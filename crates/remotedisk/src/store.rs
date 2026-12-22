//! What is remembered between runs, in ~/.config/remotedisk:
//! `hosts` (computers and how to log in) and `mounts` (mounted automatically).
use crate::ssh::Target;
use rd_common::sys::*;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

type Rec = HashMap<String, String>;

fn dir() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or(home.join(".config")).join("remotedisk")
}
fn load(name: &str) -> Vec<Rec> {
    let t = fs::read_to_string(dir().join(name)).unwrap_or_default();
    t.lines().map(|l| if l.contains("=\"") { parse_kv(l) } else { Rec::from([("host".into(), l.trim().into())]) }).filter(|r| r.get("host").is_some_and(|h| !h.is_empty())).collect()
}
fn store(name: &str, v: &[Rec]) -> Res<()> {
    let d = dir();
    fs::create_dir_all(&d).ctx(&d.display().to_string())?;
    let t: String = v.iter().map(|r| {
        let mut f: Vec<_> = r.iter().map(|(k, v)| format!("{k}=\"{}\"", quote_kv(v))).collect();
        f.sort();
        f.join(" ") + "\n"
    }).collect();
    // Replace in one step, so that a crash cannot leave half a file.
    let tmp = d.join(format!(".{name}.{}", std::process::id()));
    fs::write(&tmp, t).and_then(|_| fs::rename(&tmp, d.join(name))).ctx(&d.join(name).display().to_string())
}

fn target(r: &Rec) -> Target {
    let opts = r.get("opts").map(|o| o.split('\n').filter(|s| !s.is_empty()).map(String::from).collect()).unwrap_or_default();
    Target { host: r["host"].clone(), opts }
}
fn record(t: &Target) -> Rec {
    Rec::from([("host".into(), t.host.clone()), ("opts".into(), t.opts.join("\n"))])
}

/// A saved computer: how to log in, under a short name of your choice.
#[derive(Clone, Debug, PartialEq)]
pub struct Server {
    pub name: String,
    pub target: Target,
}

impl Server {
    /// The key file, if one was chosen.
    pub fn key(&self) -> Option<&str> {
        let o = &self.target.opts;
        o.iter().position(|x| x == "-i").and_then(|i| o.get(i + 1)).map(|s| s.as_str())
    }
}

/// `remotedisk@desktop:2222` is called `desktop`.
fn default_name(host: &str) -> String {
    host.rsplit('@').next().unwrap_or(host).to_string()
}

fn check_name(n: &str) -> Res<()> {
    if n.is_empty() || n.starts_with('-') || n.contains(|c: char| c.is_whitespace() || c == '"' || c == '/') {
        return Err(format!("“{n}” cannot be a name: use letters, digits, - or _"));
    }
    Ok(())
}

/// Most recently used first.
pub fn servers() -> Vec<Server> {
    load("hosts").iter().map(|r| Server { name: r.get("name").cloned().unwrap_or_else(|| default_name(&r["host"])), target: target(r) }).collect()
}

/// Save a computer, or update it and move it to the top. Without a name,
/// it keeps the one it has.
pub fn add_server(name: Option<&str>, t: &Target) -> Res<Server> {
    if let Some(n) = name {
        check_name(n)?;
    }
    let mut v = servers();
    let old = v.iter().position(|s| s.target.host == t.host).map(|i| v.remove(i));
    let chosen = name.is_some();
    let mut name = name.map(String::from).or(old.map(|s| s.name)).unwrap_or_else(|| default_name(&t.host));
    if let Some(other) = v.iter().find(|s| s.name == name) {
        if chosen || name != default_name(&t.host) {
            return Err(format!("The name “{name}” is already used for {}. Choose another one with --name", other.target.host));
        }
        name = t.host.clone(); // two computers called desktop: use the address
    }
    let s = Server { name, target: t.clone() };
    v.insert(0, s.clone());
    write_servers(&v)?;
    Ok(s)
}

fn write_servers(v: &[Server]) -> Res<()> {
    let recs: Vec<Rec> = v.iter().map(|s| {
        let mut r = record(&s.target);
        r.insert("name".into(), s.name.clone());
        r
    }).collect();
    store("hosts", &recs)
}

/// By name or address.
pub fn find_server(w: &str) -> Option<Server> {
    let v = servers();
    v.iter().find(|s| s.name == w).or_else(|| v.iter().find(|s| s.target.host == w)).cloned()
}

pub fn remove_server(w: &str) -> Res<Server> {
    let s = find_server(w).ok_or(format!("No saved computer is called “{w}”. See: remotedisk servers"))?;
    let mut v = servers();
    v.retain(|x| x.target.host != s.target.host);
    write_servers(&v)?;
    Ok(s)
}

/// A saved name stands for its address, key and port. Options given on the
/// command line win.
pub fn complete(t: Target) -> Target {
    match find_server(&t.host) {
        Some(s) if t.opts.is_empty() => s.target,
        Some(s) => Target { host: s.target.host, opts: t.opts },
        None => t,
    }
}

/// A mount that the client service keeps up.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub host: Target,
    /// `UUID=...`, a device, or a directory.
    pub what: String,
    pub target: PathBuf,
    pub ro: bool,
    pub cache_ms: u64,
}

pub fn mounts() -> Vec<Saved> {
    load("mounts").iter().map(|r| {
        let g = |k: &str| r.get(k).cloned().unwrap_or_default();
        Saved { host: target(r), what: g("what"), target: g("target").into(), ro: g("ro") == "1", cache_ms: g("cache").parse().unwrap_or(1000) }
    }).collect()
}
pub fn save_mount(s: &Saved) -> Res<()> {
    let mut v = load("mounts");
    let t = s.target.display().to_string();
    v.retain(|r| r.get("target") != Some(&t));
    let mut r = record(&s.host);
    r.extend([("what".into(), s.what.clone()), ("target".into(), t), ("ro".into(), (s.ro as u8).to_string()), ("cache".into(), s.cache_ms.to_string())]);
    v.push(r);
    store("mounts", &v)
}
/// Returns whether it was saved.
pub fn forget_mount(target: &str) -> Res<bool> {
    let mut v = load("mounts");
    let n = v.len();
    v.retain(|r| r.get("target").is_none_or(|t| t != target));
    if v.len() < n {
        store("mounts", &v)?;
    }
    Ok(v.len() < n)
}
