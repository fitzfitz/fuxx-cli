//! Chrome itself: started without a window, its DevTools on a pipe (its file descriptors 3 and 4, a NUL after each
//! message), so no other program can reach it. Must not: read what passes.

use std::ffi::c_int;
use std::io::{BufRead, BufReader, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use super::{Heard, Options, stream};

/// How long Chrome may take to close by itself (it writes its cookies and logins then).
const CLOSING: Duration = Duration::from_secs(3);

unsafe extern "C" {
    fn dup2(from: c_int, to: c_int) -> c_int;
    fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
}

/// `F_DUPFD`: a copy at the lowest free number from the given one.
const F_DUPFD: c_int = 0;

pub(super) struct Chrome {
    child: Mutex<Child>,
    lines: Sender<String>,
}

impl Chrome {
    pub(super) fn start(options: &Options, tell: Sender<Heard>) -> Result<Chrome, String> {
        let failed = |e: std::io::Error| format!("Chrome didn't start: {e}");
        let (chrome_reads, we_write) = std::io::pipe().map_err(failed)?;
        let (we_read, chrome_writes) = std::io::pipe().map_err(failed)?;
        let mut command = Command::new(&options.chrome);
        command
            .args([
                "--headless",
                "--remote-debugging-pipe",
                "--no-first-run",
                "--no-default-browser-check",
                "--hide-scrollbars",
                // Its cookies are in a profile of fuxx's own: no question about the person's keychain for them.
                "--use-mock-keychain",
                // A page gone back to loads again: one brought back whole tells DevTools nothing of itself.
                "--disable-features=BackForwardCache",
            ])
            .arg(format!("--force-device-scale-factor={}", options.scale))
            .arg({
                let mut arg = std::ffi::OsString::from("--user-data-dir=");
                arg.push(&options.profile);
                arg
            })
            .arg("about:blank")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let (reads, writes) = (chrome_reads.as_raw_fd(), chrome_writes.as_raw_fd());
        // SAFETY: between fork and exec only `fcntl` and `dup2` run, both async-signal-safe, on descriptors that are
        // open there. Copies above 9 first, so that neither pipe is closed by taking 3 or 4.
        unsafe {
            command.pre_exec(move || {
                let (reads, writes) = (fcntl(reads, F_DUPFD, 10), fcntl(writes, F_DUPFD, 10));
                if reads < 0 || writes < 0 || dup2(reads, 3) < 0 || dup2(writes, 4) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = command.spawn().map_err(failed)?;
        // Chrome's ends are Chrome's alone: only then does its going close them.
        drop((chrome_reads, chrome_writes));
        listen(we_read.into(), tell);
        Ok(Chrome {
            child: Mutex::new(child),
            lines: speak(we_write.into()),
        })
    }

    pub(super) fn say(&self, line: String) {
        // Gone: the loop hears of it from the other pipe.
        let _ = self.lines.send(line);
    }

    /// Ask it to close, and see that it does.
    pub(super) fn end(self) {
        // A number no call has: the answer is for nobody.
        self.say(r#"{"id":0,"method":"Browser.close"}"#.into());
        let mut child = self.child.into_inner().expect("nobody else holds Chrome");
        let start = Instant::now();
        while start.elapsed() < CLOSING {
            if !matches!(child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn listen(from: OwnedFd, tell: Sender<Heard>) {
    std::thread::spawn(move || {
        let mut from = BufReader::with_capacity(256 * 1024, stream(from));
        loop {
            let mut message = Vec::new();
            let read = from.read_until(0, &mut message);
            if !matches!(read, Ok(n) if n > 0) || message.pop() != Some(0) {
                break;
            }
            let Ok(line) = String::from_utf8(message) else {
                continue;
            };
            if tell.send(Heard::Chrome(line)).is_err() {
                return;
            }
        }
        let _ = tell.send(Heard::ChromeGone);
    });
}

fn speak(to: OwnedFd) -> Sender<String> {
    let (lines, rx) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut to = stream(to);
        for mut line in rx {
            line.push('\0');
            if to.write_all(line.as_bytes()).is_err() {
                return;
            }
        }
    });
    lines
}
