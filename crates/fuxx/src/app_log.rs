// The window's own log (M11d): `~/Library/Logs/fuxx/fuxx.log`, written only when fuxx runs from
// fuxx.app with no terminal for its error output, so what it prints isn't lost.

use std::ffi::c_int;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::AsRawFd;
use std::path::Path;

use fuxx_term::daemon;
use fuxx_ui::platform::native_notify;

unsafe extern "C" {
    fn isatty(fd: c_int) -> c_int;
    fn dup2(oldfd: c_int, newfd: c_int) -> c_int;
}

/// A `fuxx.log` over this many bytes (1 MiB) is started fresh at launch.
pub const LOG_CAP: u64 = 1_048_576;

/// Whether the window's output goes to `fuxx.log`: from the app bundle, with stderr not a terminal.
pub fn should_redirect(bundled: bool, stderr_is_tty: bool) -> bool {
    bundled && !stderr_is_tty
}

/// How to open `fuxx.log`, given the length of the one already there.
#[derive(Debug, PartialEq, Eq)]
pub enum OpenMode {
    /// Keep the file and add to its end.
    Append,
    /// Start the file over.
    Fresh,
}

/// Append, unless the existing file is over `LOG_CAP`.
pub fn open_mode(existing_len: Option<u64>) -> OpenMode {
    match existing_len {
        Some(len) if len > LOG_CAP => OpenMode::Fresh,
        _ => OpenMode::Append,
    }
}

/// Open `path` per `open_mode` and write this run's first line, `fuxx <version> started (pid N)`.
pub fn open_log(path: &Path) -> io::Result<File> {
    let existing = std::fs::metadata(path).ok().map(|m| m.len());
    let mut options = OpenOptions::new();
    options.create(true);
    match open_mode(existing) {
        OpenMode::Append => options.append(true),
        OpenMode::Fresh => options.write(true).truncate(true),
    };
    let mut file = options.open(path)?;
    writeln!(
        file,
        "fuxx {} started (pid {})",
        env!("CARGO_PKG_VERSION"),
        std::process::id()
    )?;
    Ok(file)
}

/// Send the window's stdout and stderr to `fuxx.log` when `should_redirect` says so. Any failure
/// leaves them alone, silently: there is nowhere to say it.
pub fn start(home: &Path) {
    // SAFETY: `isatty` only reads the descriptor's kind.
    let stderr_is_tty = unsafe { isatty(2) } == 1;
    if !should_redirect(native_notify::is_bundled(), stderr_is_tty) {
        return;
    }
    let dir = daemon::logs_dir(home);
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let Ok(file) = open_log(&dir.join("fuxx.log")) else {
        return;
    };
    // SAFETY: `file` is open; `dup2` copies it onto fds 1 and 2, which then own their copies.
    // A failed `dup2` is deliberately ignored: stderr then stays where it was.
    unsafe {
        dup2(file.as_raw_fd(), 1);
        dup2(file.as_raw_fd(), 2);
    }
}

#[cfg(test)]
#[path = "app_log_tests.rs"]
mod tests;
