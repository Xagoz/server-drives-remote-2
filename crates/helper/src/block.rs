//! Exclusive mode, remote side: serves the raw block device with the NBD
//! request/reply format, so the local kernel's requests pass through unchanged.
use rd_common::link::Link;
use rd_common::sys::{cvt, cvtl};
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::sync::{Arc, OnceLock};

use crate::pool::Pool;

const BLKDISCARD: libc::c_ulong = 0x1277;
const FUA: u32 = 1 << 16;

pub struct Block {
    dev: File,
    read_only: bool,
    link: OnceLock<Arc<Link>>,
    pool: OnceLock<Arc<Pool>>,
}

impl Block {
    pub fn new(dev: File, read_only: bool) -> Arc<Block> {
        Arc::new(Block { dev, read_only, link: OnceLock::new(), pool: OnceLock::new() })
    }
    pub fn start(self: &Arc<Self>, link: Arc<Link>) {
        let _ = self.link.set(link);
        let me = self.clone();
        let _ = self.pool.set(Pool::new("block", 16, move |m| me.handle(m)));
    }
    pub fn dispatch(&self, m: Vec<u8>) {
        self.pool.get().unwrap().push(m);
    }
    pub fn finish(&self) -> io::Result<()> {
        self.pool.get().unwrap().drain();
        if self.read_only { Ok(()) } else { self.dev.sync_all() }
    }

    fn handle(&self, m: Vec<u8>) {
        if m.len() < 28 {
            return;
        }
        let typ = u32::from_be_bytes(m[4..8].try_into().unwrap());
        let off = u64::from_be_bytes(m[16..24].try_into().unwrap());
        let len = u32::from_be_bytes(m[24..28].try_into().unwrap()) as usize;
        let mut out = Vec::with_capacity(17 + if typ & 0xffff == 0 { len } else { 0 });
        out.extend_from_slice(&0x67446698u32.to_be_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&m[8..16]);
        if let Err(e) = self.run(typ, off, len, &m[28..], &mut out) {
            out.truncate(16);
            out[4..8].copy_from_slice(&(e.raw_os_error().unwrap_or(libc::EIO) as u32).to_be_bytes());
        }
        let urgent = out.len() < 8192;
        out.push(0); // tag: reply to a disk request
        self.link.get().unwrap().send(out, urgent);
    }

    fn run(&self, typ: u32, mut off: u64, len: usize, mut data: &[u8], out: &mut Vec<u8>) -> io::Result<()> {
        let fd = self.dev.as_raw_fd();
        let eio = || io::Error::from_raw_os_error(libc::EIO);
        if self.read_only && matches!(typ & 0xffff, 1 | 4 | 6) {
            return Err(io::Error::from_raw_os_error(libc::EPERM));
        }
        match typ & 0xffff {
            0 => {
                while out.len() < 16 + len {
                    let left = 16 + len - out.len();
                    debug_assert!(out.capacity() > 16 + len);
                    let p = out.spare_capacity_mut().as_mut_ptr();
                    match cvtl(unsafe { libc::pread64(fd, p.cast(), left, off as i64) }) {
                        Ok(0) => return Err(eio()),
                        Ok(n) => {
                            unsafe { out.set_len(out.len() + n) };
                            off += n as u64;
                        }
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                        Err(e) => return Err(e),
                    }
                }
            }
            1 => {
                if data.len() != len {
                    return Err(eio());
                }
                while !data.is_empty() {
                    match cvtl(unsafe { libc::pwrite64(fd, data.as_ptr().cast(), data.len(), off as i64) }) {
                        Ok(0) => return Err(eio()),
                        Ok(n) => {
                            data = &data[n..];
                            off += n as u64;
                        }
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                        Err(e) => return Err(e),
                    }
                }
                if typ & FUA != 0 {
                    self.dev.sync_data()?;
                }
            }
            3 => self.dev.sync_data()?,
            4 => {
                let range = [off, len as u64];
                cvt(unsafe { libc::ioctl(fd, BLKDISCARD as _, range.as_ptr()) })?;
            }
            _ => return Err(io::Error::from_raw_os_error(libc::EINVAL)),
        }
        Ok(())
    }
}
