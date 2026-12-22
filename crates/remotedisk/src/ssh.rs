//! Everything that talks to the remote machine goes through one ssh
//! connection (a ControlMaster), using the user's own ssh and its config.
use rd_common::sys::*;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub host: String,
    /// Extra ssh options, e.g. `-p 2222`.
    pub opts: Vec<String>,
}

impl Target {
    /// `[user@]host[:port]`, or an alias from ~/.ssh/config.
    pub fn parse(s: &str, opts: Vec<String>) -> Res<Target> {
        let s = s.trim();
        let (mut host, mut opts) = (s.to_string(), opts);
        if let Some((h, p)) = s.rsplit_once(':') {
            if !h.contains(':') && p.parse::<u16>().is_ok() {
                host = h.into();
                opts.extend(["-p".into(), p.into()]);
            }
        }
        if host.is_empty() || host.starts_with('-') || host.contains(char::is_whitespace) {
            return Err(format!("“{s}” is not a valid host. Use user@host or user@host:port."));
        }
        Ok(Target { host, opts })
    }
}

pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[derive(Debug)]
pub enum HelperErr {
    /// sudo did not accept the password (or needs one).
    Sudo(String),
    Msg(String),
}
impl From<HelperErr> for String {
    fn from(e: HelperErr) -> String {
        match e {
            HelperErr::Sudo(m) | HelperErr::Msg(m) => m,
        }
    }
}

pub struct Ssh {
    pub target: Target,
    pub dir: PathBuf,
    ciphers: Option<String>,
    helper: (PathBuf, String),
    /// The other side runs the server service: no helper to copy, no sudo.
    pub service: bool,
    /// What the service said about itself: arch and build.
    hello: String,
}

/// Where the helper binaries are, for the given `uname -m`.
pub fn helper_path(arch: &str) -> Res<PathBuf> {
    let exe = std::env::current_exe().ctx("own path")?;
    let dir = exe.parent().unwrap_or(Path::new("/"));
    let name = format!("helper-{arch}");
    let mut c = vec![dir.join(&name), dir.join("../lib/remotedisk").join(&name)];
    if let Some(d) = std::env::var_os("REMOTEDISK_HELPER_DIR") {
        c.insert(0, Path::new(&d).join(&name));
    }
    c.into_iter().find(|p| p.is_file()).ok_or_else(|| {
        format!("There is no remotedisk helper for {arch} machines here ({name}).\nBuild one with: make helper TARGET={arch}-unknown-linux-gnu")
    })
}

fn fnv(b: &[u8]) -> String {
    let h = |seed: u64| b.iter().fold(seed, |h, &x| (h ^ x as u64).wrapping_mul(0x100000001b3));
    format!("{:016x}{:016x}", h(0xcbf29ce484222325), h(0x9ae16a3b2f90404f))
}

impl Ssh {
    pub fn new(target: Target, dir: PathBuf) -> Ssh {
        let mut s = Ssh { target, dir, ciphers: None, helper: Default::default(), service: false, hello: String::new() };
        // AES-GCM is several times faster than the default on any CPU with
        // AES instructions. Only prefer it if the user did not choose.
        if fs::read_to_string("/proc/cpuinfo").is_ok_and(|c| c.contains(" aes ")) {
            let get = |extra: &[&str]| {
                let o = Command::new("ssh").args(extra).arg("-G").args(&s.target.opts).arg("--").arg(&s.target.host).stdin(Stdio::null()).output().ok()?;
                String::from_utf8_lossy(&o.stdout).lines().find_map(|l| l.strip_prefix("ciphers ").map(String::from))
            };
            let mine = get(&[]);
            if mine.is_some() && mine == get(&["-F", "none"]) {
                s.ciphers = Some("^aes128-gcm@openssh.com".into());
            }
        }
        s
    }

    fn cmd(&self) -> Command {
        let mut c = Command::new("ssh");
        c.arg("-S").arg(self.dir.join("ssh")).args(["-T", "-x", "-a", "-o", "ClearAllForwardings=yes", "-o", "RemoteCommand=none", "-o", "PermitLocalCommand=no",
            "-o", "ServerAliveInterval=5", "-o", "ServerAliveCountMax=4", "-o", "ConnectTimeout=15"]);
        if let Some(x) = &self.ciphers {
            c.args(["-o", &format!("Ciphers={x}")]);
        }
        c
    }

    /// Open the connection. If not `interactive`, fail instead of asking.
    pub fn open(&self, interactive: bool) -> Res<()> {
        let log = self.dir.join("ssh.log");
        let _ = fs::remove_file(&log);
        let mut c = self.cmd();
        c.args(&self.target.opts);
        c.args(["-M", "-N", "-f", "-o", "ControlPersist=no"]).arg("-E").arg(&log);
        if !interactive {
            c.args(["-o", "BatchMode=yes"]).stdin(Stdio::null());
        }
        c.arg("--").arg(&self.target.host).stdout(Stdio::null());
        if !interactive {
            c.stderr(Stdio::null());
        }
        let ok = c.status().ctx("Could not run ssh")?.success();
        if ok {
            return Ok(());
        }
        let l = fs::read_to_string(&log).unwrap_or_default();
        let l: Vec<&str> = l.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        Err(if l.is_empty() { format!("Could not connect to {}", self.target.host) } else { l[l.len().saturating_sub(4)..].join("\n") })
    }

    /// Would a new login work without any question?
    pub fn asks_nothing(&self) -> bool {
        let mut c = self.cmd();
        c.args(&self.target.opts).args(["-o", "ControlPath=none", "-o", "BatchMode=yes", "--"]).arg(&self.target.host).arg("true");
        // `-S` was given first and would win, so take it out again.
        let args: Vec<_> = c.get_args().skip(2).map(|a| a.to_owned()).collect();
        Command::new("ssh").args(args).stdin(Stdio::null()).output().is_ok_and(|o| o.status.success())
    }

    pub fn close(&self) {
        let _ = self.cmd().args(["-O", "exit", "--"]).arg(&self.target.host).stdin(Stdio::null()).output();
        let _ = fs::remove_file(self.dir.join("ssh"));
    }

    /// Is the connection really usable?
    pub fn alive(&self, max: Duration) -> bool {
        if !self.dir.join("ssh").exists() {
            return false;
        }
        let Ok(mut c) = self.sub("true").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false };
        wait_max(&mut c, max).is_some_and(|c| c == 0)
    }

    /// A command that uses the open connection and never asks anything.
    fn sub(&self, remote: &str) -> Command {
        let mut c = self.cmd();
        // Without a usable master, ssh would quietly make a connection of its
        // own. The proxy command is only used in that case, and fails.
        c.args(["-o", "ControlMaster=no", "-o", "BatchMode=yes", "-o", "ProxyCommand=false", "--"]).arg(&self.target.host);
        if self.service {
            c.arg(remote);
            return c;
        }
        // Whatever the login shell is, a POSIX shell runs the script.
        c.arg(format!("exec sh -c {}", quote(remote)));
        c
    }

    fn run(&self, remote: &str, input: &[u8]) -> Res<(i32, String, String)> {
        let mut c = self.sub(remote).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().ctx("ssh")?;
        let mut i = c.stdin.take().unwrap();
        let input = input.to_vec();
        let t = std::thread::spawn(move || {
            let _ = i.write_all(&input);
        });
        let o = c.wait_with_output().ctx("ssh")?;
        let _ = t.join();
        let s = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        Ok((o.status.code().unwrap_or(255), s(&o.stdout), s(&o.stderr)))
    }

    fn sub_raw(&mut self, cmd: &str) -> Res<(i32, String, String)> {
        let old = std::mem::replace(&mut self.service, true);
        let r = self.run(cmd, b"");
        self.service = old;
        r
    }

    /// Make sure the helper program is on the remote machine.
    pub fn install_helper(&mut self) -> Res<()> {
        if self.service {
            return Ok(());
        }
        if self.helper.1.is_empty() {
            let (code, out, err) = self.run("echo; echo RD-ARCH $(uname -sm)", b"")?;
            if code == 75 {
                return Err(err.trim().to_string());
            }
            if out.contains("RD-ERR") {
                // A key that is restricted to the service refuses this command.
                let (code, hello, err) = self.sub_raw("hello")?;
                if hello.contains("RD-SERVICE") {
                    self.service = true;
                    self.hello = hello;
                    return Ok(());
                }
                parse_helper(code, &hello, &err, false)?;
            }
            let line = out.lines().find_map(|l| l.strip_prefix("RD-ARCH ")).ok_or(format!("The remote machine did not answer ({code}): {}", err.trim()))?;
            let arch = line.strip_prefix("Linux ").ok_or(format!("The remote machine runs {line}, but only Linux is supported"))?;
            let p = helper_path(arch.trim())?;
            let hash = fnv(&fs::read(&p).ctx(&p.display().to_string())?);
            self.helper = (p, hash);
        }
        let f = self.helper_var();
        let (code, ..) = self.run(&format!("{f}; [ -x \"$f\" ]"), b"")?;
        if code == 0 {
            return Ok(());
        }
        let bin = fs::read(&self.helper.0).ctx("helper")?;
        let sh = format!("{f}; umask 077; mkdir -p \"${{f%/*}}\" && cat > \"$f.$$\" && chmod 700 \"$f.$$\" && mv -f \"$f.$$\" \"$f\"");
        match self.run(&sh, &bin)? {
            (0, ..) => Ok(()),
            (_, _, e) => Err(format!("Could not copy the helper to the remote machine: {}", e.trim())),
        }
    }
    /// The server service runs another build of the helper than the one
    /// here: one of the two computers was updated, the other not.
    pub fn version_warning(&self) -> Option<String> {
        let field = |k: &str| {
            let l = self.hello.lines().find(|l| l.starts_with("RD-SERVICE"))?;
            let i = l.find(&format!("{k}=\""))? + k.len() + 2;
            Some(l[i..].split('"').next()?.to_string())
        };
        if !self.service {
            return None;
        }
        let host = &self.target.host;
        let host = host.rsplit('@').next().unwrap_or(host);
        let advice = format!("Things may not work until both are the same. Update it: ./update.sh --on you@{host}");
        let (Some(arch), Some(build)) = (field("arch"), field("build")) else {
            return Some(format!("The remotedisk server on {host} is older than remotedisk here. {advice}"));
        };
        let mine = fs::read(helper_path(&arch).ok()?).ok()?;
        (fnv(&mine) != build).then(|| format!("The remotedisk server on {host} is a different version than remotedisk here. {advice}"))
    }
    fn helper_var(&self) -> String {
        format!("f=\"$HOME/.cache/remotedisk/helper-{}\"", self.helper.1)
    }
    pub fn helper_id(&self) -> String {
        format!("{}\n{}", self.helper.0.display(), self.helper.1)
    }
    pub fn set_helper_id(&mut self, s: &str) {
        let (a, b) = s.split_once('\n').unwrap_or_default();
        self.helper = (a.into(), b.into());
    }

    /// Leave nothing behind. Running sessions are not affected.
    pub fn remove_helper(&self) {
        if !self.helper.1.is_empty() {
            let _ = self.run(&format!("{}; rm -f \"$f\"; rmdir \"${{f%/*}}\" 2>/dev/null; true", self.helper_var()), b"");
        }
    }

    /// Run the helper. `sudo`: None = as the login user, Some(password) = as
    /// root ("" if sudo does not need one). Returns its `RD-` lines.
    pub fn helper(&self, args: &str, sudo: Option<&str>) -> Result<Vec<String>, HelperErr> {
        self.helper_with(args, sudo, "")
    }
    /// `extra`: more input for the helper, after the sudo password if any.
    pub fn helper_with(&self, args: &str, sudo: Option<&str>, extra: &str) -> Result<Vec<String>, HelperErr> {
        if self.service {
            let (code, out, err) = self.run(&format!("remotedisk {args}"), extra.as_bytes()).map_err(HelperErr::Msg)?;
            return parse_helper(code, &out, &err, false);
        }
        let who = "ids=\"--owner $(id -u):$(id -g) --groups $(id -G | tr ' ' ',')\"";
        let run = match sudo {
            None => "exec".to_string(),
            Some("") => "exec sudo -n --".to_string(),
            Some(_) => "exec sudo -S -p '' --".to_string(),
        };
        let ids = if args.starts_with("start") { "$ids" } else { "" };
        let sh = format!("{}; {who}; {run} \"$f\" {args} {ids}", self.helper_var());
        let input = sudo.filter(|p| !p.is_empty()).map(|p| format!("{p}\n")).unwrap_or_default() + extra;
        let (code, out, err) = self.run(&sh, input.as_bytes()).map_err(HelperErr::Msg)?;
        parse_helper(code, &out, &err, sudo.is_some())
    }

    /// Does sudo work on the remote machine without a password?
    pub fn sudo_free(&self) -> bool {
        self.service || self.run("sudo -n true", b"").is_ok_and(|r| r.0 == 0)
    }

    /// Start the command that carries the disk traffic.
    pub fn attach(&self, id: &str) -> Res<Child> {
        let log = fs::OpenOptions::new().create(true).append(true).open(self.dir.join("helper.log")).ctx("log")?;
        let sh = match self.service {
            true => format!("remotedisk attach --id {id}"),
            false => format!("{}; [ -x \"$f\" ] || exit 99; exec \"$f\" attach --id {id}", self.helper_var()),
        };
        self.sub(&sh).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(log).spawn().ctx("ssh")
    }
}

/// Split helper output into its records, or find out what went wrong.
pub fn parse_helper(code: i32, out: &str, err: &str, sudo: bool) -> Result<Vec<String>, HelperErr> {
    let lines: Vec<String> = out.lines().filter(|l| l.starts_with("RD-")).map(String::from).collect();
    if let Some(e) = lines.iter().find_map(|l| l.strip_prefix("RD-ERR ")) {
        return Err(HelperErr::Msg(parse_kv(e).remove("msg").unwrap_or_default()));
    }
    if code == 0 {
        return Ok(lines);
    }
    let e = err.trim();
    // The helper reports its own errors, so this one came from sudo.
    if sudo && code == 1 {
        let not_allowed = e.contains("not in the sudoers") || e.contains("not allowed");
        let last = e.lines().last().unwrap_or("sudo failed").to_string();
        return Err(if not_allowed { HelperErr::Msg(last) } else { HelperErr::Sudo(last) });
    }
    Err(HelperErr::Msg(if e.is_empty() { format!("The command failed (exit code {code})") } else { e.to_string() }))
}

pub fn wait_max(c: &mut Child, max: Duration) -> Option<i32> {
    let end = Instant::now() + max;
    loop {
        match c.try_wait() {
            Ok(Some(s)) => return Some(s.code().unwrap_or(255)),
            Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = c.kill();
                let _ = c.wait();
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn targets() {
        let t = |s: &str| Target::parse(s, vec![]).map(|t| (t.host, t.opts.join(" ")));
        assert_eq!(t("me@box").unwrap(), ("me@box".into(), "".into()));
        assert_eq!(t("me@box:2222").unwrap(), ("me@box".into(), "-p 2222".into()));
        assert_eq!(t("fe80::1").unwrap(), ("fe80::1".into(), "".into()));
        assert!(t("-oProxyCommand=x").is_err());
        assert!(t("").is_err());
        assert_eq!(quote("it's"), "'it'\\''s'");
    }
    #[test]
    fn helper_errors() {
        assert!(matches!(parse_helper(1, "noise\nRD-ERR msg=\"no \\x22x\\x22\"", "", true), Err(HelperErr::Msg(m)) if m == "no \"x\""));
        assert!(matches!(parse_helper(1, "", "Sorry, try again.\nsudo: 1 incorrect password attempt", true), Err(HelperErr::Sudo(_))));
        assert_eq!(parse_helper(0, "hi\nRD-OK a=\"1\"", "", false).unwrap().len(), 1);
    }
}
