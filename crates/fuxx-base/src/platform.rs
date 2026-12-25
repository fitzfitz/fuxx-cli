//! macOS pieces that need no GPUI (Arch 3a, design 2026-12-25): the run loop a thread without an
//! app pumps itself (the background service, where macOS reports clicks on its banners). GPUI's
//! platform pieces live in `fuxx-ui`. Must not: depend on GPUI or on any other fuxx crate.

use std::time::{Duration, Instant};

use objc2_foundation::{NSDate, NSRunLoop};

/// When the run loop has nothing to run yet and returns at once, the wait rests this long at
/// most before running it again, instead of spinning.
const REST: Duration = Duration::from_millis(50);

/// Run this thread's run loop for up to `slice`. With nothing to run yet it returns at once;
/// then rest (at most `REST`) instead of spinning.
pub fn run_loop_slice(slice: Duration) {
    let started = Instant::now();
    objc2::rc::autoreleasepool(|_| {
        let until = NSDate::dateWithTimeIntervalSinceNow(slice.as_secs_f64());
        NSRunLoop::currentRunLoop().runUntilDate(&until);
    });
    let left = slice.saturating_sub(started.elapsed());
    if !left.is_zero() {
        std::thread::sleep(left.min(REST));
    }
}

#[cfg(test)]
#[path = "platform_tests.rs"]
mod tests;
