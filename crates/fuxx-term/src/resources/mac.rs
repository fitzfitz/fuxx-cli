//! What the whole Mac uses (M11bo): its CPU time so far and its memory in use, one kernel call each (`host_statistics`,
//! libSystem), so the popover can say what fuxx's share is out of. Memory in use is counted as Activity Monitor does: app
//! memory (internal pages less the purgeable), wired and compressed.
//!
//! Must not: run a program, or know which processes are fuxx's.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::OnceLock;

/// The Mac's counters at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MacRead {
    pub cores: u32,
    /// CPU ticks of all cores since it started: user, system, idle, nice. They wrap.
    pub ticks: [u32; 4],
    /// Bytes.
    pub memory_used: u64,
    pub memory_total: u64,
}

/// What the Mac uses between two reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MacUse {
    pub cores: u32,
    /// % of one core, as `Cost::cpu`.
    pub cpu: f32,
    /// Bytes.
    pub memory_used: u64,
    pub memory_total: u64,
}

/// `HOST_CPU_LOAD_INFO`, its count, and `CPU_STATE_IDLE`'s place in it (`<mach/host_info.h>`, `<mach/machine.h>`).
const CPU_LOAD: c_int = 3;
const CPU_LOAD_COUNT: u32 = 4;
const IDLE: usize = 2;
/// `HOST_VM_INFO64` and the count this struct is known up to (`<mach/host_info.h>`).
const VM_INFO64: c_int = 4;
const VM_INFO64_COUNT: u32 = (size_of::<VmStatistics64>() / size_of::<c_int>()) as u32;
/// `_SC_PAGESIZE` (`<unistd.h>`).
const PAGESIZE: c_int = 29;

/// `struct vm_statistics64` up to `total_uncompressed_pages_in_compressor` (152 bytes; the kernel fills what it is asked for). Only the
/// counts read are named.
#[repr(C, align(8))]
#[derive(Default)]
struct VmStatistics64 {
    /// `free_count` … `inactive_count`.
    _free_to_inactive: [u32; 3],
    wire_count: u32,
    /// `zero_fill_count` … `purges`.
    _events: [u64; 9],
    purgeable_count: u32,
    _speculative_count: u32,
    /// `decompressions` … `swapouts`.
    _swaps: [u64; 4],
    compressor_page_count: u32,
    _throttled_count: u32,
    _external_page_count: u32,
    internal_page_count: u32,
    _uncompressed: u64,
}

unsafe extern "C" {
    fn mach_host_self() -> u32;
    fn host_statistics(host: u32, flavor: c_int, info: *mut c_int, count: *mut u32) -> c_int;
    fn host_statistics64(host: u32, flavor: c_int, info: *mut c_int, count: *mut u32) -> c_int;
    fn sysctlbyname(
        name: *const c_char,
        old: *mut c_void,
        old_len: *mut usize,
        new: *mut c_void,
        new_len: usize,
    ) -> c_int;
    fn sysconf(name: c_int) -> std::ffi::c_long;
}

/// The Mac's counters now; none when the kernel doesn't say.
pub fn read_mac() -> Option<MacRead> {
    static HOST: OnceLock<u32> = OnceLock::new();
    static TOTAL: OnceLock<Option<u64>> = OnceLock::new();
    // SAFETY: no arguments. Asked for once: each call takes another right on the same port.
    let host = *HOST.get_or_init(|| unsafe { mach_host_self() });
    let mut ticks = [0u32; 4];
    let mut count = CPU_LOAD_COUNT;
    // SAFETY: `ticks` is `count` 32-bit counters, what this flavor writes at most.
    let failed = unsafe { host_statistics(host, CPU_LOAD, ticks.as_mut_ptr().cast(), &mut count) };
    if failed != 0 || count != CPU_LOAD_COUNT {
        return None;
    }
    let mut vm = VmStatistics64::default();
    let mut count = VM_INFO64_COUNT;
    let info: *mut VmStatistics64 = &mut vm;
    // SAFETY: `vm` is `count` 32-bit words (its layout checked in the tests); the kernel writes at most that.
    let failed = unsafe { host_statistics64(host, VM_INFO64, info.cast(), &mut count) };
    if failed != 0 || count < VM_INFO64_COUNT {
        return None;
    }
    // SAFETY: a plain query.
    let page = u64::try_from(unsafe { sysconf(PAGESIZE) }).ok()?;
    let app = u64::from(vm.internal_page_count).saturating_sub(vm.purgeable_count.into());
    let pages = app + u64::from(vm.wire_count) + u64::from(vm.compressor_page_count);
    Some(MacRead {
        cores: std::thread::available_parallelism().ok()?.get() as u32,
        ticks,
        memory_used: pages * page,
        memory_total: (*TOTAL.get_or_init(memory_total))?,
    })
}

/// The memory this Mac has (`hw.memsize`), in bytes.
fn memory_total() -> Option<u64> {
    const NAME: &CStr = c"hw.memsize";
    let mut bytes = 0u64;
    let mut len = size_of::<u64>();
    let old: *mut u64 = &mut bytes;
    // SAFETY: `hw.memsize` is 64 bits, `len` says so, and nothing is set.
    let failed =
        unsafe { sysctlbyname(NAME.as_ptr(), old.cast(), &mut len, std::ptr::null_mut(), 0) };
    (failed == 0 && bytes > 0).then_some(bytes)
}

/// What the Mac used from `before` to `now`; its memory as it is `now`.
pub fn mac_use(now: &MacRead, before: &MacRead) -> MacUse {
    let mut grown = [0u64; 4];
    for (grown, (now, before)) in grown.iter_mut().zip(now.ticks.iter().zip(before.ticks)) {
        *grown = now.wrapping_sub(before).into();
    }
    let all: u64 = grown.iter().sum();
    let busy = all - grown[IDLE];
    let share = if all == 0 {
        0.0
    } else {
        busy as f64 / all as f64
    };
    MacUse {
        cores: now.cores,
        cpu: (share * 100.0 * f64::from(now.cores)) as f32,
        memory_used: now.memory_used,
        memory_total: now.memory_total,
    }
}

/// CPU (`cpu`, % of one core) as a part of a Mac with `cores`: `72%`, `<1%`, and `0%` for nothing at all.
pub fn cpu_text(cpu: f32, cores: u32) -> String {
    let part = cpu / cores.max(1) as f32;
    match part {
        p if p <= 0.0 => "0%".into(),
        p if p < 0.995 => "<1%".into(),
        p => format!("{p:.0}%"),
    }
}

/// The struct against the SDK's (measured from `<mach/vm_statistics.h>` on 2026-12-29: `wire_count` 12,
/// `purgeable_count` 88, `compressor_page_count` 128, `internal_page_count` 140).
#[cfg(test)]
pub(super) fn check_layout() {
    use std::mem::offset_of;
    assert_eq!(offset_of!(VmStatistics64, wire_count), 12);
    assert_eq!(offset_of!(VmStatistics64, purgeable_count), 88);
    assert_eq!(offset_of!(VmStatistics64, compressor_page_count), 128);
    assert_eq!(offset_of!(VmStatistics64, internal_page_count), 140);
    assert_eq!(size_of::<VmStatistics64>(), 152);
}

#[cfg(test)]
#[path = "mac_tests.rs"]
mod tests;
