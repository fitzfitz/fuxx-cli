//! One process's footprint and CPU time, from the kernel (`proc_pid_rusage`, libproc in
//! libSystem): what Activity Monitor shows as its Memory, and the time its CPU % is worked from.
//!
//! The times come in Mach absolute units (nanoseconds on Intel, 1/24 µs ticks on Apple
//! silicon): `mach_timebase_info` turns them into nanoseconds.

use std::ffi::{c_int, c_void};
use std::sync::OnceLock;

use super::Usage;

/// `RUSAGE_INFO_V2` (`<sys/resource.h>`).
const RUSAGE_INFO_V2: c_int = 2;

/// `struct rusage_info_v2` (160 bytes; the SDK's offsets checked in `check_layout`). Only the
/// times, the footprint and the start are read; the rest is kept as padding.
#[repr(C)]
pub(super) struct RusageInfoV2 {
    uuid: [u8; 16],
    user_time: u64,
    system_time: u64,
    /// `ri_pkg_idle_wkups` … `ri_resident_size`.
    _wakeups_to_resident: [u64; 5],
    phys_footprint: u64,
    proc_start_abstime: u64,
    _proc_exit_abstime: u64,
    child_user_time: u64,
    child_system_time: u64,
    /// `ri_child_pkg_idle_wkups` … `ri_diskio_byteswritten`.
    _rest: [u64; 6],
}

/// `struct mach_timebase_info`.
#[repr(C)]
struct Timebase {
    numer: u32,
    denom: u32,
}

unsafe extern "C" {
    fn proc_pid_rusage(pid: c_int, flavor: c_int, buffer: *mut c_void) -> c_int;
    fn mach_timebase_info(info: *mut Timebase) -> c_int;
    fn mach_absolute_time() -> u64;
}

/// Now, on the clock `Usage::started` is told in.
pub(super) fn process_clock() -> u64 {
    // SAFETY: reads a clock.
    unsafe { mach_absolute_time() }
}

/// Process `pid`'s footprint and CPU time; none when it's gone or not ours to read.
pub fn read_usage(pid: u32) -> Option<Usage> {
    ask_usage(pid).ok()
}

/// Why there is no usage of a process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Untold {
    Gone,
    /// It runs, but as another user (root: `top`, `sudo`).
    Refused,
}

/// `EPERM` (`<sys/errno.h>`).
const EPERM: i32 = 1;

/// `read_usage`, with why there is none.
pub(super) fn ask_usage(pid: u32) -> Result<Usage, Untold> {
    let pid = c_int::try_from(pid).map_err(|_| Untold::Gone)?;
    let mut info = std::mem::MaybeUninit::<RusageInfoV2>::zeroed();
    // SAFETY: the buffer is a zeroed `rusage_info_v2` (layout checked in the tests); the
    // kernel writes at most that struct for this flavor.
    let failed = unsafe { proc_pid_rusage(pid, RUSAGE_INFO_V2, info.as_mut_ptr().cast()) };
    if failed != 0 {
        return match std::io::Error::last_os_error().raw_os_error() {
            Some(EPERM) => Err(Untold::Refused),
            _ => Err(Untold::Gone),
        };
    }
    // SAFETY: zeroed, then filled by the kernel: every field is plain data.
    let info = unsafe { info.assume_init() };
    let ticks = info.user_time.saturating_add(info.system_time);
    let children = (info.child_user_time).saturating_add(info.child_system_time);
    Ok(Usage {
        footprint: info.phys_footprint,
        cpu_ns: to_nanos(ticks),
        children_ns: to_nanos(children),
        started: info.proc_start_abstime,
    })
}

/// Mach absolute units in nanoseconds.
fn to_nanos(ticks: u64) -> u64 {
    static RATIO: OnceLock<(u64, u64)> = OnceLock::new();
    let (numer, denom) = *RATIO.get_or_init(|| {
        let mut tb = Timebase { numer: 0, denom: 0 };
        // SAFETY: `tb` is a valid `mach_timebase_info` for the call to fill.
        let ok = unsafe { mach_timebase_info(&mut tb) } == 0;
        match ok && tb.numer > 0 && tb.denom > 0 {
            true => (u64::from(tb.numer), u64::from(tb.denom)),
            false => (1, 1),
        }
    });
    (u128::from(ticks) * u128::from(numer) / u128::from(denom)) as u64
}

/// The struct's size and offsets against the SDK's (measured from `<libproc.h>` on
/// 2026-12-24: 160 bytes; `ri_user_time` 16, `ri_system_time` 24, `ri_phys_footprint` 72,
/// `ri_proc_start_abstime` 80, `ri_child_user_time` 96, `ri_child_system_time` 104).
#[cfg(test)]
pub(super) fn check_layout() {
    use std::mem::{offset_of, size_of};
    assert_eq!(size_of::<RusageInfoV2>(), 160);
    assert_eq!(offset_of!(RusageInfoV2, uuid), 0);
    assert_eq!(offset_of!(RusageInfoV2, user_time), 16);
    assert_eq!(offset_of!(RusageInfoV2, system_time), 24);
    assert_eq!(offset_of!(RusageInfoV2, phys_footprint), 72);
    assert_eq!(offset_of!(RusageInfoV2, proc_start_abstime), 80);
    assert_eq!(offset_of!(RusageInfoV2, child_user_time), 96);
    assert_eq!(offset_of!(RusageInfoV2, child_system_time), 104);
}
