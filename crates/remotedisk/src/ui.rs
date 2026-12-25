//! The menus, drawn with libgoodtui.
use crate::ops::{self, human, Active, Ask, Conn, Disk, Request};
use crate::ssh::Target;
use crate::store;
use goodtui::Tui;
use rd_common::sys::*;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

struct Ui<'a>(&'a Tui);

impl Ask for Ui<'_> {
    fn secret(&self, what: &str, wrong: bool) -> Option<String> {
        let t = if wrong { format!("That did not work, try again.\n\n{what}:") } else { format!("{what}:") };
        self.0.password("Password", &t)
    }
    fn step(&self, msg: &str) {
        self.0.infobox("Please wait", msg);
    }
    fn terminal(&self, f: &mut dyn FnMut() -> Res<()>) -> Res<()> {
        self.0.suspend(|| {
            // ssh asks its own questions here: passwords, host keys, codes.
            println!("\nssh needs your input:\n");
            f()
        })
    }
    fn warn(&self, msg: &str) {
        self.0.msgbox("Note", msg);
    }
}

/// Host names from ~/.ssh/config, without patterns.
fn ssh_hosts() -> Vec<String> {
    let f = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".ssh/config");
    let t = fs::read_to_string(f).unwrap_or_default();
    t.lines()
        .filter_map(|l| l.trim().split_once(char::is_whitespace))
        .filter(|(k, _)| k.eq_ignore_ascii_case("host"))
        .flat_map(|(_, v)| v.split_whitespace().map(String::from).collect::<Vec<_>>())
        .filter(|h| !h.contains(['*', '?', '!']))
        .collect()
}

/// `first`: start with the disks of this computer.
pub fn run(mut first: Option<Target>) -> Res<()> {
    let ui = Tui::new("remotedisk").map_err(|e| format!("{e}. See remotedisk --help for the command line."))?;
    let mut last = 0;
    loop {
        if let Some(t) = first.take() {
            report(&ui, browse(&ui, t));
        }
        let mounts = ops::active()?;
        let mut rows: Vec<(String, String)> = vec![("Connect".into(), "Use a disk of another computer".into())];
        for m in &mounts {
            let kept = if ops::kept(m) { " · kept" } else { "" };
            rows.push((m.get("target").into(), format!("{} ({}, {}){kept}", m.get("source"), m.get("mode"), m.get("state"))));
        }
        // Broken devices left behind: offered only when there are some.
        let left = ops::leftovers(&Ui(&ui)).unwrap_or_default();
        if !left.is_empty() {
            rows.push(("Recover".into(), format!("{} broken disk{} left behind: clean up", left.len(), if left.len() == 1 { "" } else { "s" })));
        }
        let text = if mounts.is_empty() { "Nothing is mounted." } else { "Select a mount to see details or unmount it." };
        let Some(i) = ui.buttons("Select", "Quit").menu("Remote Disks", text, &rows, last.min(rows.len() - 1)) else { return Ok(()) };
        last = i;
        if i == 0 {
            report(&ui, choose_host(&ui).and_then(|t| t.map_or(Ok(()), |t| browse(&ui, t))));
        } else if i > mounts.len() {
            recover(&ui, &left);
            last = 0;
        } else {
            details(&ui, mounts[i - 1].clone());
        }
    }
}

fn recover(ui: &Tui, left: &[ops::Leftover]) {
    let list: Vec<String> = left.iter().map(describe_leftover).collect();
    let t = format!("These were left behind when their connection ended, and no longer work:\n\n{}\n\nUnmount and close everything on them, and free them? Whatever was written to them after the connection ended is lost already.", list.join("\n\n"));
    if !ui.buttons("Recover", "Back").yesno("Recover", &t) {
        return;
    }
    let mut out = Vec::new();
    for l in left {
        ui.infobox("Please wait", &format!("Recovering /dev/{}...", l.dev));
        out.push(match ops::recover(l, &Ui(ui)) {
            Ok(n) if n.is_empty() => format!("/dev/{}: free again.", l.dev),
            Ok(n) => format!("/dev/{}: free again ({n}).", l.dev),
            Err(e) => format!("/dev/{}: {e}", l.dev),
        });
    }
    ui.msgbox("Recover", &out.join("\n\n"));
}

/// One leftover, in words.
pub fn describe_leftover(l: &ops::Leftover) -> String {
    let mut s = format!("/dev/{}", l.dev);
    if !l.host.is_empty() {
        s.push_str(&format!(" from {}", l.host));
    }
    if !l.target.is_empty() {
        s.push_str(&format!(", for {}", l.target));
    }
    if l.lost.is_some() {
        s.push_str(" (its session on the remote computer is gone)");
    } else if !l.known {
        s.push_str(" (no record of it, but it looks like one of remotedisk's)");
    }
    s.push_str(&format!("\n  on it: {}", l.stack));
    s
}

fn report(ui: &Tui, r: Res<()>) {
    if let Err(e) = r {
        if e != ops::CANCELLED {
            ui.msgbox("It did not work", &e);
        }
    }
}

fn choose_host(ui: &Tui) -> Res<Option<Target>> {
    let mut last = 0;
    loop {
        let saved = store::servers();
        let mut hosts: Vec<(String, Target)> = saved.iter().map(|s| (s.name.clone(), s.target.clone())).collect();
        for h in ssh_hosts() {
            if !saved.iter().any(|s| s.target.host == h || s.name == h) {
                hosts.push((h.clone(), Target { host: h, opts: vec![] }));
            }
        }
        if hosts.is_empty() {
            return new_host(ui);
        }
        let mut rows: Vec<(String, String)> = hosts.iter().enumerate().map(|(i, (n, t))| {
            let mut d = if *n == t.host { String::new() } else { t.host.clone() };
            match saved.get(i).and_then(|s| s.key()) {
                Some(k) => d = format!("{d}  key {}", k.rsplit('/').next().unwrap_or(k)),
                None if i >= saved.len() => d = "from ~/.ssh/config".into(),
                None => {}
            }
            (n.clone(), d.trim().to_string())
        }).collect();
        rows.push(("New...".into(), "Add another computer".into()));
        if !saved.is_empty() {
            rows.push(("Remove...".into(), "Forget a saved computer".into()));
        }
        let Some(i) = ui.menu("Computer", "Which computer has the disk?", &rows, last.min(rows.len() - 1)) else { return Ok(None) };
        last = i;
        if i < hosts.len() {
            return Ok(Some(hosts.swap_remove(i).1));
        }
        if i == hosts.len() {
            return new_host(ui);
        }
        let names: Vec<(String, String)> = saved.iter().map(|s| (s.name.clone(), s.target.host.clone())).collect();
        if let Some(j) = ui.menu("Remove", "Which computer should be forgotten?\nIts disks that are mounted now stay mounted.", &names, 0) {
            store::remove_server(&saved[j].target.host)?;
        }
    }
}

fn new_host(ui: &Tui) -> Res<Option<Target>> {
    let ask = "Address of the computer that has the disk, as user@host or user@host:port.\nIf it runs the remotedisk server, use remotedisk@host.";
    let Some(host) = ui.input("Computer", ask, "").filter(|s| !s.trim().is_empty()) else { return Ok(None) };
    let mut t = Target::parse(&host, vec![])?;
    let Some(key) = choose_key(ui)? else { return Ok(None) };
    t.opts.extend(key);
    let def = t.host.rsplit('@').next().unwrap_or(&t.host).to_string();
    let Some(name) = ui.input("Computer", "A short name for it:", &def) else { return Ok(None) };
    let name = name.trim();
    // Saved now, so that it is offered next time even if connecting fails.
    store::add_server(Some(if name.is_empty() { &def } else { name }), &t)?;
    Ok(Some(t))
}

/// The ssh options for a key, none for the default. None = went back.
fn choose_key(ui: &Tui) -> Res<Option<Vec<String>>> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    // Private keys are the files that have a .pub next to them.
    let mut keys: Vec<PathBuf> = fs::read_dir(home.join(".ssh")).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "pub")).map(|p| p.with_extension("")).filter(|p| p.is_file()).collect();
    keys.sort();
    let mut rows = vec![("Default".to_string(), "Whatever ssh uses by itself, or a password")];
    rows.extend(keys.iter().map(|k| (k.display().to_string(), "")));
    rows.push(("Other...".into(), "Enter the file name of a key"));
    let Some(i) = ui.menu("SSH key", "Which key should be used to log in?", &rows, 0) else { return Ok(None) };
    let key = match i {
        0 => return Ok(Some(vec![])),
        i if i <= keys.len() => keys[i - 1].clone(),
        _ => match ui.input("SSH key", "File name of the private key:", &home.join(".ssh/").display().to_string()) {
            Some(k) => k.trim().strip_prefix("~/").map(|r| home.join(r)).unwrap_or(k.trim().into()),
            None => return Ok(None),
        },
    };
    if !key.is_file() {
        return Err(format!("There is no file {}", key.display()));
    }
    Ok(Some(["-i", &key.display().to_string(), "-o", "IdentitiesOnly=yes"].map(String::from).to_vec()))
}

/// Connect, list the disks, let the user select one, and mount it.
fn browse(ui: &Tui, t: Target) -> Res<()> {
    let ask = Ui(ui);
    let conn = ops::connect(t.clone(), &ask)?;
    let _ = store::add_server(None, &t);
    let Some(q) = choose(ui, &conn, &t.host)? else { return Ok(()) };
    let can_save = conn.can_save(&q);
    let m = ops::mount(conn, &q, &ask)?;
    let note = if m.note.is_empty() { String::new() } else { format!("\n\n{}", m.note) };
    let text = format!("The disk is now at\n{}{note}", m.target.display());
    let rows = [("Only now", "Until you unmount it, log out or restart"), ("Keep mounted across boots", "Mount it again whenever you log in")];
    match can_save {
        Err(why) => ui.msgbox("Mounted", &format!("{text}\n\nIt cannot be kept across boots: {why}.")),
        Ok(()) if ui.menu("Mounted", &text, &rows, 0) == Some(1) => {
            store::save_mount(&ops::saved(t, &q, &m.target))?;
            ops::service_on()?;
        }
        Ok(()) => {}
    }
    Ok(())
}

fn describe(d: &Disk) -> String {
    let kind = if d.luks { "encrypted (LUKS)" } else if d.raw() { "no known file system" } else { &d.fstype };
    let mut p = vec![human(d.size), kind.to_string()];
    p.extend([&d.label, &d.model].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()));
    if !d.mounted.is_empty() {
        p.push(format!("at {}", d.mounted));
    }
    p.join(", ")
}

/// Ask what to mount and how. None = the user went back.
fn choose(ui: &Tui, conn: &Conn, host: &str) -> Res<Option<Request>> {
    let disks = conn.disks()?;
    let mut rows: Vec<(String, String)> = disks.iter().map(|d| (d.path.clone(), describe(d))).collect();
    rows.push(("Folder...".into(), "Any directory on that computer".into()));
    let Some(i) = ui.menu("Disk", &format!("Disks of {host}:"), &rows, 0) else { return Ok(None) };
    let what = match disks.get(i) {
        Some(d) => Ok(d.clone()),
        None => match ui.input("Folder", "Directory on the remote computer:", "/home") {
            Some(p) if p.starts_with('/') => Err(p),
            Some(_) => return Err("The directory must start with /".into()),
            None => return Ok(None),
        },
    };
    let mut q = Request::new(what);
    if let Ok(d) = &q.what {
        q.ro = d.ro;
        if d.raw() {
            if !d.noexclusive.is_empty() {
                return Err(format!("{} has no file system that {host} recognizes, and cannot be used exclusively either: {}.", d.path, d.noexclusive));
            }
            let t = format!("{} has no file system that {host} recognizes. It can only be used exclusively: this computer gets the whole disk, and mounts it if it recognizes the file system. Otherwise you get the disk itself, as a device.\n\nContinue?", d.path);
            if !ui.yesno("Exclusive only", &t) {
                return Ok(None);
            }
            q.exclusive = true;
        } else if d.noexclusive.is_empty() {
            let mut rows = vec![
                ("Shared", "The remote computer can keep using the disk"),
                ("Exclusive", "Take it over: faster, but only you can use it. Needs sudo here too"),
            ];
            if d.luks {
                rows[0].1 = "Unlocked on the remote computer, which can keep using it";
                rows[1].1 = "Unlocked on the remote computer, then taken over: faster. Needs sudo here too";
                rows.push(("Still locked", "Exclusive, but the remote computer does not unlock it: you unlock it here yourself"));
            }
            let Some(m) = ui.radiolist("Mode", "How do you want to use the disk?", &rows, 0) else { return Ok(None) };
            q.exclusive = m >= 1;
            q.locked = m == 2;
            if q.exclusive && !d.mounted.is_empty() {
                let t = format!("{} is mounted at {} on {host}.\n\nUnmount it there now? Programs there lose access to it. It is mounted again when you are finished.", d.path, d.mounted);
                if !ui.yesno("Unmount on the remote computer", &t) {
                    return Ok(None);
                }
                q.unmount = true;
            }
        }
    }
    let def = ops::default_target(&conn.ssh.target.host, &q.what).display().to_string();
    let Some(t) = ui.input("Mount point", "Where should it appear on this computer?", &def) else { return Ok(None) };
    let t = t.trim();
    let home = std::env::var("HOME").unwrap_or_default();
    q.target = Some(t.strip_prefix("~/").map(|r| PathBuf::from(&home).join(r)).unwrap_or(t.into()));
    Ok(Some(q))
}

fn details(ui: &Tui, mut a: Active) {
    loop {
        let mut prev: Option<(Instant, u64, u64)> = None;
        if a.refresh().is_ok() && a.get("state") == "needs login" {
            if ui.buttons("Log in", "Back").menu("Connection lost", "The connection was lost, and ssh needs your input to log in again. Your files are waiting.", &[("Log in", "")], 0).is_none() {
                return;
            }
            if let Err(e) = ops::reconnect(&a, &Ui(ui)) {
                ui.msgbox("It did not work", &e);
            } else {
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
            continue;
        }
        let r = ui.buttons("Options", "Back").live("Mounted disk", 1000, || {
            a.refresh().ok()?;
            if a.get("state") == "needs login" {
                return None;
            }
            let (tx, rx, now) = (a.num("tx"), a.num("rx"), Instant::now());
            let rate = |new: u64, old: u64, t: Instant| human((new.saturating_sub(old) as f64 / now.duration_since(t).as_secs_f64().max(0.001)) as u64);
            let (up, down) = prev.map_or(("0B".into(), "0B".into()), |(t, x, r)| (rate(tx, x, t), rate(rx, r, t)));
            prev = Some((now, tx, rx));
            Some(format!(
                "Disk:      {}\nHere:      {}\nMode:      {}\nState:     {}\nLatency:   {:.1} ms\nReceiving: {down}/s\nSending:   {up}/s\nUnsent:    {}",
                a.get("source"), a.get("target"), a.get("mode"), a.get("state"), a.num("rtt") as f64 / 1000.0, human(a.num("dirty"))
            ))
        });
        match r {
            Some(true) => {}
            Some(false) => return,
            None if a.refresh().is_ok() => continue,
            None => return, // unmounted elsewhere
        }
        let target = a.get("target").to_string();
        let kept = ops::kept(&a);
        let keep = match (kept, a.get("nosave")) {
            (true, _) => "On: mounted again whenever you log in. Select to turn it off".to_string(),
            (false, "") => "Off: select to mount it again whenever you log in".to_string(),
            (false, why) => format!("Not possible: {why}"),
        };
        let rows = [("Unmount", "Save everything and unmount it".to_string()), ("Keep mounted across boots", keep)];
        match ui.buttons("Select", "Back").menu("Options", &target, &rows, 0) {
            Some(0) => {}
            Some(_) => {
                if let Err(e) = ops::keep(&a, !kept) {
                    ui.msgbox("It did not work", &e);
                }
                continue;
            }
            None => continue,
        }
        if store::mounts().iter().any(|s| s.target.display().to_string() == target)
            && ui.buttons("Stop", "Keep").yesno("Automatic mount", "This disk is mounted whenever you log in. Stop doing that, too?") {
            let _ = store::forget_mount(&target);
        }
        ui.infobox("Please wait", "Saving everything and unmounting...");
        match ops::unmount(&a, false) {
            Ok(None) => return,
            Ok(Some(w)) => return ui.msgbox("Unmounted, but", &w),
            // Unlocked or mounted here by hand: forcing would break that.
            Err(e) if e.contains("still unlocked here") || e.contains("still in use here") => {
                return ui.msgbox("Could not unmount", &format!("{e}\n\nThen unmount it here again. If it stopped working already, Recover in the main menu cleans up."));
            }
            Err(e) => {
                let t = format!("{e}\n\nForce it? Programs using the disk will get errors, and unsaved data may be lost.");
                if ui.buttons("Force", "Back").yesno("Could not unmount", &t) {
                    match ops::unmount(&a, true) {
                        Ok(None) => return,
                        Ok(Some(w)) => return ui.msgbox("Unmounted, but", &w),
                        Err(e) => ui.msgbox("It did not work", &e),
                    }
                }
            }
        }
    }
}
