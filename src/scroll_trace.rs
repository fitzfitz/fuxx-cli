//! Chore 50: a trace of the agent chat's scrolling, for a stutter seen only on a real trackpad
//! (a scene streaming a reply during a flick stays at the end). Off unless `FUXX_SCROLL_TRACE`
//! names a file: then each scroll event, each frame's list position and each row sync is a line
//! there, after the milliseconds since the trace began. No chat text is written.

use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

/// A frame's line: the list's top (row and offset), whether it follows the end, its rows, and
/// how far the last row's bottom is from the view's (positive: below it).
pub fn frame_line(ms: u128, top: (usize, f32), following: bool, rows: usize, gap: f32) -> String {
    format!(
        "{ms} frame top={}+{:.1} follow={following} rows={rows} gap={gap:.1}",
        top.0, top.1
    )
}

/// A scroll event's line: its vertical delta in points and its phase.
pub fn wheel_line(ms: u128, dy: f32, phase: &str) -> String {
    format!("{ms} wheel dy={dy:.1} phase={phase}")
}

/// A row sync's line: how many rows changed, of how many.
pub fn sync_line(ms: u128, dirty: usize, rows: usize) -> String {
    format!("{ms} sync dirty={dirty} rows={rows}")
}

struct Trace {
    file: Mutex<std::fs::File>,
    start: Instant,
}

fn trace() -> Option<&'static Trace> {
    static TRACE: OnceLock<Option<Trace>> = OnceLock::new();
    TRACE
        .get_or_init(|| {
            let path = std::env::var_os("FUXX_SCROLL_TRACE")?;
            let file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)
                .ok()?;
            Some(Trace {
                file: Mutex::new(file),
                start: Instant::now(),
            })
        })
        .as_ref()
}

/// Whether the trace is on (so callers skip working out what they'd write).
pub fn on() -> bool {
    trace().is_some()
}

/// The milliseconds since the trace began (0 when off).
pub fn now_ms() -> u128 {
    trace().map_or(0, |t| t.start.elapsed().as_millis())
}

/// Write `line` (nothing when off).
pub fn write(line: &str) {
    if let Some(t) = trace()
        && let Ok(mut f) = t.file.lock()
    {
        let _ = writeln!(f, "{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_read_as_time_then_what_happened() {
        assert_eq!(
            frame_line(1520, (118, 12.5), true, 125, 0.0),
            "1520 frame top=118+12.5 follow=true rows=125 gap=0.0"
        );
        assert_eq!(
            wheel_line(1523, -42.0, "Moved"),
            "1523 wheel dy=-42.0 phase=Moved"
        );
        assert_eq!(sync_line(1530, 1, 125), "1530 sync dirty=1 rows=125");
    }

    #[test]
    fn off_without_the_variable() {
        // The test process doesn't set FUXX_SCROLL_TRACE.
        if std::env::var_os("FUXX_SCROLL_TRACE").is_none() {
            assert!(!on());
            assert_eq!(now_ms(), 0);
        }
    }
}
