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

pub fn hosts() -> Vec<Target> {
    load("hosts").iter().map(target).collect()
}
pub fn remember_host(t: &Target) -> Res<()> {
    let mut v = load("hosts");
    v.retain(|r| r["host"] != t.host);
    v.insert(0, record(t));
    v.truncate(20);
    store("hosts", &v)
}
/// Fill in the key and port saved for a computer, unless given explicitly.
pub fn complete(t: Target) -> Target {
    if !t.opts.is_empty() {
        return t;
    }
    hosts().into_iter().find(|h| h.host == t.host).unwrap_or(t)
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
