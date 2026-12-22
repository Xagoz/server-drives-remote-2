//! `remotedisk service`: run by systemd for each user. Mounts what was saved,
//! as soon as the other computer can be reached, and again after it rebooted.
use crate::ops::{self, Ask, Request};
use crate::store::{self, Saved};
use rd_common::sys::*;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

struct Quiet;
impl Ask for Quiet {
    fn secret(&self, _: &str, _: bool) -> Option<String> {
        None
    }
    fn step(&self, _: &str) {}
    fn warn(&self, msg: &str) {
        eprintln!("{msg}");
    }
    fn terminal(&self, _: &mut dyn FnMut() -> Res<()>) -> Res<()> {
        Err("ssh cannot log in without asking something. Use a key without a passphrase or an agent, and connect once by hand to accept the host key".into())
    }
}

fn mount(s: &Saved) -> Res<()> {
    let conn = ops::connect(s.host.clone(), &Quiet)?;
    let mut q = Request::new(conn.find(&s.what)?);
    q.ro = s.ro;
    q.cache_ms = s.cache_ms;
    q.target = Some(s.target.clone());
    ops::mount(conn, &q, &Quiet).map(|_| ()).map_err(|e| if e == ops::CANCELLED { "needs a sudo password there; install the server service to avoid that".into() } else { e })
}

pub fn run() -> Res<()> {
    raise_nofile();
    // Mounted by us or found mounted: if it goes away, somebody unmounted it
    // on purpose, so leave it alone until the next login.
    let mut done: HashSet<String> = HashSet::new();
    let mut retry: HashMap<String, (Instant, u64, String)> = HashMap::new();
    loop {
        let active = ops::active()?;
        for s in store::mounts() {
            let t = s.target.display().to_string();
            if let Some(a) = active.iter().find(|a| a.get("target") == t) {
                if a.get("state") != "lost" {
                    done.insert(t);
                    continue;
                }
                // The other computer restarted. Programs already got errors.
                println!("{t}: the session is gone, mounting again");
                let _ = ops::unmount(a, true);
                done.remove(&t);
            }
            if done.contains(&t) || retry.get(&t).is_some_and(|r| r.0 > Instant::now()) {
                continue;
            }
            match mount(&s) {
                Ok(()) => {
                    println!("{t}: mounted");
                    retry.remove(&t);
                    done.insert(t);
                }
                Err(e) => {
                    let (_, wait, last) = retry.remove(&t).unwrap_or((Instant::now(), 2, String::new()));
                    if last != e {
                        println!("{t}: {e}. Trying again");
                    }
                    retry.insert(t, (Instant::now() + Duration::from_secs(wait), (wait * 2).min(60), e));
                }
            }
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}
