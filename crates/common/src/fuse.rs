//! The parts of the kernel FUSE protocol (linux/fuse.h) we use. FUSE messages
//! are also what travels between the two machines in shared mode, with the
//! small extensions described at the bottom.

/// Plain-old-data structs: no padding, valid for any bit pattern.
///
/// # Safety
/// Only implement for `#[repr(C)]` integer structs without padding.
pub unsafe trait Pod: Copy {}

pub fn read<T: Pod>(b: &[u8]) -> Option<T> {
    (b.len() >= size_of::<T>()).then(|| unsafe { b.as_ptr().cast::<T>().read_unaligned() })
}
pub fn bytes<T: Pod>(t: &T) -> &[u8] {
    unsafe { std::slice::from_raw_parts((t as *const T).cast(), size_of::<T>()) }
}

macro_rules! pod {
    ($($(#[$m:meta])* $n:ident { $($f:ident : $t:ty),* $(,)? })*) => {$(
        $(#[$m])* #[repr(C)] #[derive(Clone, Copy, Debug, Default)]
        pub struct $n { $(pub $f: $t),* }
        unsafe impl Pod for $n {}
    )*};
}

pod! {
    InHeader { len: u32, opcode: u32, unique: u64, nodeid: u64, uid: u32, gid: u32, pid: u32, ext: u32 }
    OutHeader { len: u32, error: i32, unique: u64 }
    Attr { ino: u64, size: u64, blocks: u64, atime: u64, mtime: u64, ctime: u64,
           atimensec: u32, mtimensec: u32, ctimensec: u32, mode: u32, nlink: u32,
           uid: u32, gid: u32, rdev: u32, blksize: u32, flags: u32 }
    EntryOut { nodeid: u64, generation: u64, entry_valid: u64, attr_valid: u64,
               entry_valid_nsec: u32, attr_valid_nsec: u32, attr: Attr }
    AttrOut { attr_valid: u64, attr_valid_nsec: u32, dummy: u32, attr: Attr }
    GetattrIn { flags: u32, dummy: u32, fh: u64 }
    SetattrIn { valid: u32, padding: u32, fh: u64, size: u64, lock_owner: u64,
                atime: u64, mtime: u64, ctime: u64, atimensec: u32, mtimensec: u32, ctimensec: u32,
                mode: u32, unused4: u32, uid: u32, gid: u32, unused5: u32 }
    MknodIn { mode: u32, rdev: u32, umask: u32, padding: u32 }
    MkdirIn { mode: u32, umask: u32 }
    Rename2In { newdir: u64, flags: u32, padding: u32 }
    OpenIn { flags: u32, open_flags: u32 }
    CreateIn { flags: u32, mode: u32, umask: u32, open_flags: u32 }
    OpenOut { fh: u64, open_flags: u32, backing_id: i32 }
    ReleaseIn { fh: u64, flags: u32, release_flags: u32, lock_owner: u64 }
    ReadIn { fh: u64, offset: u64, size: u32, read_flags: u32, lock_owner: u64, flags: u32, padding: u32 }
    WriteIn { fh: u64, offset: u64, size: u32, write_flags: u32, lock_owner: u64, flags: u32, padding: u32 }
    WriteOut { size: u32, padding: u32 }
    FsyncIn { fh: u64, flags: u32, padding: u32 }
    SetxattrIn { size: u32, flags: u32 }
    GetxattrIn { size: u32, padding: u32 }
    StatfsOut { blocks: u64, bfree: u64, bavail: u64, files: u64, ffree: u64, bsize: u32, namelen: u32,
                frsize: u32, padding: u32, spare: [u32; 6] }
    AccessIn { mask: u32, padding: u32 }
    FallocateIn { fh: u64, offset: u64, length: u64, mode: u32, padding: u32 }
    LseekIn { fh: u64, offset: u64, whence: u32, padding: u32 }
    CopyIn { fh_in: u64, off_in: u64, nodeid_out: u64, fh_out: u64, off_out: u64, len: u64, flags: u64 }
    InitIn { major: u32, minor: u32, max_readahead: u32, flags: u32 }
    InitOut { major: u32, minor: u32, max_readahead: u32, flags: u32, max_background: u16,
              congestion_threshold: u16, max_write: u32, time_gran: u32, max_pages: u16,
              map_alignment: u16, flags2: u32, unused: [u32; 7] }
    BatchForgetIn { count: u32, dummy: u32 }
    ForgetOne { nodeid: u64, nlookup: u64 }
    Dirent { ino: u64, off: u64, namelen: u32, typ: u32 }
}

pub const IN_HDR: usize = size_of::<InHeader>();
pub const OUT_HDR: usize = size_of::<OutHeader>();
pub const ROOT: u64 = 1;

pub mod op {
    pub const LOOKUP: u32 = 1;
    pub const FORGET: u32 = 2;
    pub const GETATTR: u32 = 3;
    pub const SETATTR: u32 = 4;
    pub const READLINK: u32 = 5;
    pub const SYMLINK: u32 = 6;
    pub const MKNOD: u32 = 8;
    pub const MKDIR: u32 = 9;
    pub const UNLINK: u32 = 10;
    pub const RMDIR: u32 = 11;
    pub const RENAME: u32 = 12;
    pub const LINK: u32 = 13;
    pub const OPEN: u32 = 14;
    pub const READ: u32 = 15;
    pub const WRITE: u32 = 16;
    pub const STATFS: u32 = 17;
    pub const RELEASE: u32 = 18;
    pub const FSYNC: u32 = 20;
    pub const SETXATTR: u32 = 21;
    pub const GETXATTR: u32 = 22;
    pub const LISTXATTR: u32 = 23;
    pub const REMOVEXATTR: u32 = 24;
    pub const FLUSH: u32 = 25;
    pub const INIT: u32 = 26;
    pub const OPENDIR: u32 = 27;
    pub const RELEASEDIR: u32 = 29;
    pub const FSYNCDIR: u32 = 30;
    pub const ACCESS: u32 = 34;
    pub const CREATE: u32 = 35;
    pub const INTERRUPT: u32 = 36;
    pub const DESTROY: u32 = 38;
    pub const BATCH_FORGET: u32 = 42;
    pub const FALLOCATE: u32 = 43;
    pub const READDIRPLUS: u32 = 44;
    pub const RENAME2: u32 = 45;
    pub const LSEEK: u32 = 46;
    pub const COPY_FILE_RANGE: u32 = 47;
}

pub const FATTR_MODE: u32 = 1;
pub const FATTR_UID: u32 = 1 << 1;
pub const FATTR_GID: u32 = 1 << 2;
pub const FATTR_SIZE: u32 = 1 << 3;
pub const FATTR_ATIME: u32 = 1 << 4;
pub const FATTR_MTIME: u32 = 1 << 5;
pub const FATTR_FH: u32 = 1 << 6;
pub const FATTR_ATIME_NOW: u32 = 1 << 7;
pub const FATTR_MTIME_NOW: u32 = 1 << 8;

pub const FOPEN_KEEP_CACHE: u32 = 1 << 1;
pub const WRITE_CACHE: u32 = 1;

/// Largest READ/WRITE payload we negotiate with the kernel.
pub const MAX_IO: usize = 1 << 20;

/// Build a request.
pub fn request(opcode: u32, unique: u64, nodeid: u64, parts: &[&[u8]]) -> Vec<u8> {
    let len = IN_HDR + parts.iter().map(|p| p.len()).sum::<usize>();
    let h = InHeader { len: len as u32, opcode, unique, nodeid, ..Default::default() };
    let mut v = Vec::with_capacity(len);
    v.extend_from_slice(bytes(&h));
    parts.iter().for_each(|p| v.extend_from_slice(p));
    v
}

/// Build a reply. `err` is a positive errno, or 0.
pub fn reply(unique: u64, err: i32, body: &[u8]) -> Vec<u8> {
    let len = OUT_HDR + if err == 0 { body.len() } else { 0 };
    let mut v = Vec::with_capacity(len);
    v.extend_from_slice(bytes(&OutHeader { len: len as u32, error: -err, unique }));
    if err == 0 {
        v.extend_from_slice(body);
    }
    v
}

pub const fn align8(n: usize) -> usize {
    (n + 7) & !7
}

// ---- extensions used between the two machines ------------------------------
//
// * An OPEN reply may carry the first OPEN_DATA bytes of the file after
//   OpenOut (saves a round trip for small files). Shorter data means EOF.
// * OPENDIR replies carry OpenOut, then the first directory chunk.
// * A READDIRPLUS reply starts with a u64 that is 1 at the end of the
//   directory, followed by the entries. OPENDIR's chunk has the same layout.

// * Bit 31 of attr.flags in an entry means "has no extended attributes", so
//   that `ls -l` does not need a round trip per file. Never shown to the kernel.

pub const NO_XATTRS: u32 = 1 << 31;
/// Where attr.flags is inside EntryOut.
pub const ENTRY_FLAGS: usize = 124;
pub const OPEN_DATA: usize = 64 << 10;
pub const DIR_FIRST: usize = 128 << 10;
pub const DIR_CHUNK: usize = 1 << 20;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn struct_sizes_match_kernel() {
        assert_eq!(IN_HDR, 40);
        assert_eq!(OUT_HDR, 16);
        assert_eq!(size_of::<Attr>(), 88);
        assert_eq!(size_of::<EntryOut>(), 128);
        assert_eq!(size_of::<AttrOut>(), 104);
        assert_eq!(size_of::<SetattrIn>(), 88);
        assert_eq!(size_of::<InitOut>(), 64);
        assert_eq!(size_of::<StatfsOut>(), 80);
        assert_eq!(size_of::<ReadIn>(), 40);
        assert_eq!(size_of::<WriteIn>(), 40);
        assert_eq!(size_of::<CopyIn>(), 56);
    }
}
