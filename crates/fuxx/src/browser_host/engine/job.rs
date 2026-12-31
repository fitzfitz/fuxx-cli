//! The Chromium plugin's helper as fuxx runs it to find a Chrome or download one (`fuxx_browser::getting` is what it says).
//! Nothing here waits on the main thread. Must not: decide what is downloaded, or keep what was said.

use std::io::{BufRead, BufReader};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};

use fuxx_base::proc;
use fuxx_browser::getting::{Failed, Finds, Found, Line, Newest};

/// It reads a few files.
const FIND_CAP: Duration = Duration::from_secs(20);
const NEWEST_CAP: Duration = Duration::from_secs(60);

/// The Chromes this Mac has, with the one downloaded into `data`; none if `helper` can't say.
pub(super) fn find(helper: &Path, data: &Path) -> Option<Vec<Found>> {
    let mut find = Command::new(helper);
    find.args(["find", "--own"]).arg(data);
    let said: Finds = answer(find, FIND_CAP)?;
    Some(said.found)
}

/// The version a download would be of.
pub(super) fn newest(helper: &Path) -> Option<String> {
    let mut newest = Command::new(helper);
    newest.arg("newest");
    let said: Newest = answer(newest, NEWEST_CAP)?;
    Some(said.version)
}

fn answer<T: serde::de::DeserializeOwned>(mut command: Command, cap: Duration) -> Option<T> {
    let (ran, said) = proc::run_plain(&mut command, cap)?;
    ran.then(|| serde_json::from_str(&said).ok())?
}

/// A download under way: over when this is dropped, and with fuxx.
pub(super) struct Job {
    /// The helper's stdin, which it stops at the end of.
    _ours: UnixStream,
}

impl Job {
    /// Download one into `data`, once `before` has closed. What it says, the last line always `Ready` or `Failed`; and what
    /// closes when it has ended.
    #[allow(clippy::type_complexity)]
    pub(super) fn start(
        helper: PathBuf,
        data: PathBuf,
        before: Option<Receiver<()>>,
    ) -> Option<(Job, UnboundedReceiver<Line>, Receiver<()>)> {
        let (ours, theirs) = UnixStream::pair().ok()?;
        let (tell, heard) = unbounded();
        let (ending, ended) = mpsc::channel::<()>();
        std::thread::spawn(move || {
            if let Some(before) = before {
                // Nobody sends: this ends when that has.
                let _ = before.recv();
            }
            if !says_all(&helper, &data, theirs, &tell) {
                let failed = Failed::WontStart;
                let _ = tell.unbounded_send(Line::Failed { failed });
            }
            drop(ending);
        });
        Some((Job { _ours: ours }, heard, ended))
    }
}

/// Whether it said how it went.
fn says_all(helper: &Path, data: &Path, stdin: UnixStream, tell: &UnboundedSender<Line>) -> bool {
    let started = Command::new(helper)
        .args(["get", "--to"])
        .arg(data)
        .stdin(Stdio::from(OwnedFd::from(stdin)))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn();
    let mut child = match started {
        Ok(child) => child,
        Err(e) => {
            eprintln!("[fuxx] browser: the Chromium plugin's helper didn't start: {e}");
            return false;
        }
    };
    let mut over = false;
    let out = child.stdout.take().map(BufReader::new);
    for line in out
        .into_iter()
        .flat_map(|out| out.lines().map_while(Result::ok))
    {
        let Ok(line) = serde_json::from_str::<Line>(&line) else {
            continue;
        };
        over |= !matches!(line, Line::At { .. });
        let _ = tell.unbounded_send(line);
    }
    let _ = child.wait();
    over
}

/// Remove what a download into `data` has so far, once it has ended. Closed when that is done.
pub(super) fn forget_part(data: PathBuf, before: Option<Receiver<()>>) -> Receiver<()> {
    let (ending, ended) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        if let Some(before) = before {
            let _ = before.recv();
        }
        fuxx_plugins::store::forget_engine_part(&data);
        drop(ending);
    });
    ended
}
