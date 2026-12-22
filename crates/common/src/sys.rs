//! Thin wrappers around the system calls both programs need.
use std::io::{self, Read};
use std::mem;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;

pub type Res<T> = Result<T, String>;

pub trait Ctx<T> {
    /// Turn any error into a message prefixed with what we were doing.
    fn ctx(self, what: &str) -> Res<T>;
}
impl<T, E: std::fmt::Display> Ctx<T> for Result<T, E> {
    fn ctx(self, what: &str) -> Res<T> {
        self.map_err(|e| format!("{what}: {e}"))
    }
}

pub fn cvt(r: libc::c_int) -> io::Result<libc::c_int> {
    if r < 0 { Err(io::Error::last_os_error()) } else { Ok(r) }
}
pub fn cvtl(r: isize) -> io::Result<usize> {
    if r < 0 { Err(io::Error::last_os_error()) } else { Ok(r as usize) }
}
pub fn errno() -> i32 {
    io::Error::last_os_error().raw_os_error().unwrap_or(libc::EIO)
}

/// Random lowercase hex string of `bytes` random bytes.
pub fn random_hex(bytes: usize) -> String {
    let mut b = vec![0u8; bytes];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut b)).expect("/dev/urandom");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn set_nonblock(fd: RawFd) -> io::Result<()> {
    unsafe {
        let fl = cvt(libc::fcntl(fd, libc::F_GETFL))?;
        cvt(libc::fcntl(fd, libc::F_SETFL, fl | libc::O_NONBLOCK))?;
    }
    Ok(())
}

/// Wait for `events`. Returns false on timeout.
pub fn poll_fd(fd: RawFd, events: i16, ms: i32) -> io::Result<bool> {
    let mut p = libc::pollfd { fd, events, revents: 0 };
    match unsafe { libc::poll(&mut p, 1, ms) } {
        0 => Ok(false),
        n if n > 0 => Ok(true),
        _ if errno() == libc::EINTR => Ok(false),
        _ => Err(io::Error::last_os_error()),
    }
}

/// Send one byte plus file descriptors over a unix socket.
pub fn send_fds(sock: RawFd, tag: u8, fds: &[RawFd]) -> io::Result<()> {
    unsafe {
        let mut b = [tag];
        let mut iov = libc::iovec { iov_base: b.as_mut_ptr().cast(), iov_len: 1 };
        let mut cbuf = [0u64; 16];
        let len = mem::size_of_val(fds) as u32;
        let mut m: libc::msghdr = mem::zeroed();
        m.msg_iov = &mut iov;
        m.msg_iovlen = 1;
        if !fds.is_empty() {
            m.msg_control = cbuf.as_mut_ptr().cast();
            m.msg_controllen = libc::CMSG_SPACE(len) as _;
            let c = libc::CMSG_FIRSTHDR(&m);
            (*c).cmsg_level = libc::SOL_SOCKET;
            (*c).cmsg_type = libc::SCM_RIGHTS;
            (*c).cmsg_len = libc::CMSG_LEN(len) as _;
            std::ptr::copy_nonoverlapping(fds.as_ptr(), libc::CMSG_DATA(c).cast(), fds.len());
        }
        cvtl(libc::sendmsg(sock, &m, libc::MSG_NOSIGNAL))?;
    }
    Ok(())
}

/// Receive one byte plus any descriptors sent with it.
pub fn recv_fds(sock: RawFd) -> io::Result<(u8, Vec<OwnedFd>)> {
    unsafe {
        let mut b = [0u8];
        let mut iov = libc::iovec { iov_base: b.as_mut_ptr().cast(), iov_len: 1 };
        let mut cbuf = [0u64; 16];
        let mut m: libc::msghdr = mem::zeroed();
        m.msg_iov = &mut iov;
        m.msg_iovlen = 1;
        m.msg_control = cbuf.as_mut_ptr().cast();
        m.msg_controllen = mem::size_of_val(&cbuf) as _;
        if cvtl(libc::recvmsg(sock, &mut m, libc::MSG_CMSG_CLOEXEC))? == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        let mut out = Vec::new();
        let mut c = libc::CMSG_FIRSTHDR(&m);
        while !c.is_null() {
            if (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_RIGHTS {
                let n = ((*c).cmsg_len as usize - libc::CMSG_LEN(0) as usize) / mem::size_of::<RawFd>();
                let p: *const RawFd = libc::CMSG_DATA(c).cast();
                for i in 0..n {
                    out.push(OwnedFd::from_raw_fd(p.add(i).read_unaligned()));
                }
            }
            c = libc::CMSG_NXTHDR(&m, c);
        }
        Ok((b[0], out))
    }
}

/// uid of the process on the other end of a unix socket.
pub fn peer_uid(s: &UnixStream) -> io::Result<u32> {
    unsafe {
        let mut c: libc::ucred = mem::zeroed();
        let mut l = mem::size_of::<libc::ucred>() as libc::socklen_t;
        cvt(libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&mut c as *mut libc::ucred).cast(), &mut l))?;
        Ok(c.uid)
    }
}

/// Undo the octal (`\040`) and hex (`\x20`) escapes of /proc/mounts and lsblk.
pub fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() {
            let t = &s.get(i + 1..i + 4).unwrap_or("");
            let v = if let Some(h) = t.strip_prefix('x') { u8::from_str_radix(h, 16) } else { u8::from_str_radix(t, 8) };
            if let Ok(v) = v {
                out.push(v);
                i += 4;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Escape a value for the one-line `KEY="value"` records the helper prints.
pub fn quote_kv(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '"' | '\\' => o.push_str(&format!("\\x{:02x}", c as u32)),
            c if (c as u32) < 32 || c as u32 == 127 => o.push_str(&format!("\\x{:02x}", c as u32)),
            c => o.push(c),
        }
    }
    o
}

/// Parse `KEY="value" KEY2="value"` (the format of `lsblk -P`).
pub fn parse_kv(line: &str) -> std::collections::HashMap<String, String> {
    let mut m = std::collections::HashMap::new();
    let mut rest = line.trim();
    while let Some((k, r)) = rest.split_once("=\"") {
        let Some((v, r)) = r.split_once('"') else { break };
        m.insert(k.trim().replace('-', "_"), unescape(v));
        rest = r;
    }
    m
}

/// Raise the soft limit of open files to the hard one. Returns the limit.
pub fn raise_nofile() -> u64 {
    unsafe {
        let mut r: libc::rlimit = mem::zeroed();
        libc::getrlimit(libc::RLIMIT_NOFILE, &mut r);
        r.rlim_cur = r.rlim_max.min(1 << 20);
        libc::setrlimit(libc::RLIMIT_NOFILE, &r);
        libc::getrlimit(libc::RLIMIT_NOFILE, &mut r);
        r.rlim_cur
    }
}

/// Point stdin/stdout/stderr at /dev/null.
pub fn null_stdio() {
    unsafe {
        let n = libc::open(c"/dev/null".as_ptr(), libc::O_RDWR);
        for i in 0..3 {
            libc::dup2(n, i);
        }
        if n > 2 {
            libc::close(n);
        }
    }
}

/// Processes with files open below any of `dirs` (best effort, for messages).
pub fn users_of(dirs: &[String]) -> String {
    let below = |p: std::path::PathBuf| dirs.iter().any(|d| p.starts_with(d));
    let mut out = Vec::new();
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let p = e.path();
        if !e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let link = |n: &str| std::fs::read_link(p.join(n)).is_ok_and(below);
        let fds = || std::fs::read_dir(p.join("fd")).into_iter().flatten().flatten().any(|f| std::fs::read_link(f.path()).is_ok_and(below));
        if link("cwd") || link("root") || link("exe") || fds() {
            let comm = std::fs::read_to_string(p.join("comm")).unwrap_or_default();
            out.push(format!("{} (pid {})", comm.trim(), e.file_name().to_string_lossy()));
        }
    }
    out.truncate(8);
    out.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kv_roundtrip() {
        let v = "a \"b\" \\ \n é";
        let m = parse_kv(&format!("X=\"{}\" LOG-SEC=\"512\"", quote_kv(v)));
        assert_eq!(m["X"], v);
        assert_eq!(m["LOG_SEC"], "512");
    }

    #[test]
    fn unescape_mounts() {
        assert_eq!(unescape("/mnt/my\\040disk"), "/mnt/my disk");
        assert_eq!(unescape("My\\x20Disk"), "My Disk");
        assert_eq!(unescape("a\\"), "a\\");
    }
}
