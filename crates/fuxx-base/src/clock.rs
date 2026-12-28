//! The time as fuxx reads it (Arch 2c): the wall clock (`now`, `now_unix_ms`, `now_unix`) and the
//! machine's UTC offset (`utc_offset`), in one place (`source_scan` checks). The screenshot scenes
//! `freeze` it at one instant and offset, so a picture that shows a time (a command's start, a
//! session's age) is the same every run and on every machine. Must not: be frozen outside a scene.

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static FROZEN: AtomicBool = AtomicBool::new(false);
static FROZEN_MS: AtomicU64 = AtomicU64::new(0);
static FROZEN_OFFSET: AtomicI64 = AtomicI64::new(0);

/// Now, as a `SystemTime` (to compare with a file's times).
pub fn now() -> SystemTime {
    UNIX_EPOCH + Duration::from_millis(now_unix_ms())
}

/// Now, in milliseconds since 1970 (0 if the clock is before it).
pub fn now_unix_ms() -> u64 {
    if FROZEN.load(Ordering::Acquire) {
        return FROZEN_MS.load(Ordering::Acquire);
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Now, in seconds since 1970.
pub fn now_unix() -> u64 {
    now_unix_ms() / 1000
}

/// The machine's UTC offset at `unix_ms` (seconds east), 0 if it can't be read.
pub fn utc_offset(unix_ms: u64) -> i64 {
    if FROZEN.load(Ordering::Acquire) {
        return FROZEN_OFFSET.load(Ordering::Acquire);
    }
    local_offset(unix_ms)
}

/// The clock stopped at `unix_ms`, `utc_offset` seconds east of UTC: for screenshot scenes.
pub fn freeze(unix_ms: u64, utc_offset: i64) {
    FROZEN_MS.store(unix_ms, Ordering::Release);
    FROZEN_OFFSET.store(utc_offset, Ordering::Release);
    FROZEN.store(true, Ordering::Release);
}

/// The wall clock again.
pub fn thaw() {
    FROZEN.store(false, Ordering::Release);
}

/// macOS `struct tm` (<time.h>).
#[repr(C)]
struct Tm {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: i32,
    tm_wday: i32,
    tm_yday: i32,
    tm_isdst: i32,
    tm_gmtoff: std::ffi::c_long,
    tm_zone: *const std::ffi::c_char,
}

unsafe extern "C" {
    fn localtime_r(time: *const i64, out: *mut Tm) -> *mut Tm;
}

/// The machine's UTC offset at that moment (seconds east), from `localtime_r`.
fn local_offset(ms: u64) -> i64 {
    let t = (ms / 1000) as i64;
    let mut tm = std::mem::MaybeUninit::<Tm>::zeroed();
    // SAFETY: `t` and `tm` are valid for the call; localtime_r fills `tm` and returns it
    // (or null on failure, in which case we don't read it).
    unsafe {
        if localtime_r(&t, tm.as_mut_ptr()).is_null() {
            return 0;
        }
        tm.assume_init().tm_gmtoff
    }
}

/// `HH:MM`, 24-hour, at `utc_offset_secs` east of UTC.
pub fn clock_hm(unix_secs: i64, utc_offset_secs: i64) -> String {
    let day = (unix_secs + utc_offset_secs).rem_euclid(86_400);
    format!("{:02}:{:02}", day / 3600, day % 3600 / 60)
}

#[cfg(test)]
#[path = "clock_tests.rs"]
mod tests;
