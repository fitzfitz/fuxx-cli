//! A process's working folder, asked of the kernel (M11b; Arch 2a moved it out of `git_branch`):
//! `proc_pidinfo(PROC_PIDVNODEPATHINFO)` from libproc. The sidebar and the status bar use it when a
//! shell hasn't reported its folder (OSC 7).

use std::ffi::{OsStr, c_int, c_void};
use std::path::PathBuf;

/// `PROC_PIDVNODEPATHINFO` from `<sys/proc_info.h>`: a process's current and root folders.
const PROC_PIDVNODEPATHINFO: c_int = 9;
/// `MAXPATHLEN`.
const MAXPATHLEN: usize = 1024;

/// `struct vinfo_stat` (136 bytes).
#[repr(C)]
struct VinfoStat {
    dev: u32,
    mode: u16,
    nlink: u16,
    ino: u64,
    uid: u32,
    gid: u32,
    times: [i64; 8],
    size: i64,
    blocks: i64,
    blksize: i32,
    flags: u32,
    generation: u32,
    rdev: u32,
    qspare: [i64; 2],
}

/// `struct vnode_info` (152 bytes).
#[repr(C)]
struct VnodeInfo {
    stat: VinfoStat,
    kind: c_int,
    pad: c_int,
    fsid: [i32; 2],
}

/// `struct vnode_info_path` (1176 bytes): the vnode and its path.
#[repr(C)]
struct VnodeInfoPath {
    vnode: VnodeInfo,
    path: [u8; MAXPATHLEN],
}

/// `struct proc_vnodepathinfo` (2352 bytes): the current folder, then the root.
#[repr(C)]
struct ProcVnodePathInfo {
    cdir: VnodeInfoPath,
    rdir: VnodeInfoPath,
}

unsafe extern "C" {
    /// From libproc (in libSystem).
    fn proc_pidinfo(
        pid: c_int,
        flavor: c_int,
        arg: u64,
        buffer: *mut c_void,
        buffersize: c_int,
    ) -> c_int;
}

/// Process `pid`'s working folder, as the kernel knows it; none when it's gone or not ours.
pub fn process_cwd(pid: u32) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let pid = c_int::try_from(pid).ok()?;
    let mut info = std::mem::MaybeUninit::<ProcVnodePathInfo>::zeroed();
    let size = std::mem::size_of::<ProcVnodePathInfo>();
    // SAFETY: the buffer is a zeroed `proc_vnodepathinfo` (layout checked against the SDK in
    // the tests) of the size passed; the kernel writes at most that many bytes.
    let wrote = unsafe {
        proc_pidinfo(
            pid,
            PROC_PIDVNODEPATHINFO,
            0,
            info.as_mut_ptr().cast(),
            size as c_int,
        )
    };
    if usize::try_from(wrote).ok()? != size {
        return None;
    }
    // SAFETY: zeroed, then filled in full by the kernel: every field is plain data.
    let info = unsafe { info.assume_init() };
    let path = &info.cdir.path;
    let len = path.iter().position(|&b| b == 0).unwrap_or(path.len());
    (len > 0).then(|| PathBuf::from(OsStr::from_bytes(&path[..len])))
}

#[cfg(test)]
#[path = "process_cwd_tests.rs"]
mod tests;
