//! What `get` asks of a server, all of it by macOS's own curl. Must not: decide what an answer means for the download.

use std::os::unix::process::ExitStatusExt;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::time::Duration;

use fuxx_base::proc::{self, RunOptions, Signal};
use fuxx_browser::getting::Failed;

/// How long a short answer may take, all told.
const SHORT: Duration = Duration::from_secs(60);
/// How often it is looked at how much has come.
const LOOK: Duration = Duration::from_millis(200);

const NO_ANSWER: Failed = Failed::Lost { at: 0, of: None };

/// The download that runs, for whoever stops it.
static RUNNING: Mutex<Option<u32>> = Mutex::new(None);

/// Stops the download that runs.
pub(crate) fn stop() {
    let running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(pid) = *running {
        proc::signal_group(pid, Signal::Kill);
    }
}

pub(super) struct Curl<'a> {
    pub(super) program: &'a Path,
    /// It has failed after this many seconds with nothing arriving.
    pub(super) silence: u32,
    /// The protocols it may speak, as curl writes them.
    pub(super) speaks: &'static str,
}

/// How a file's download ended.
#[derive(Debug, PartialEq)]
pub(super) enum End {
    Done,
    Server(u16),
    /// The server can't carry on from where it was.
    NoRange,
    Full,
    Lost,
}

impl Curl<'_> {
    /// curl, without what the person set it up to do.
    fn command(&self) -> Command {
        let mut curl = Command::new(self.program);
        let silence = self.silence.to_string();
        curl.args(["-q", "-sS", "-L", "--proto", self.speaks])
            .args(["--proto-redir", self.speaks])
            .args(["--connect-timeout", &silence])
            .args(["--speed-limit", "1", "--speed-time", &silence]);
        curl
    }

    fn says(&self, args: &[&str], url: &str) -> Result<String, Failed> {
        let mut curl = self.command();
        curl.args(args).args(["--url", url]);
        let ran = proc::run(curl, None, &RunOptions::plain(SHORT));
        let (out, _) = ran.success().ok_or(NO_ANSWER)?;
        Ok(String::from_utf8_lossy(&out).into_owned())
    }

    /// What `url` holds.
    pub(super) fn text(&self, url: &str) -> Result<String, Failed> {
        let said = self.says(&["-w", "\n%{http_code}"], url)?;
        let (text, code) = said.rsplit_once('\n').ok_or(NO_ANSWER)?;
        match code.parse() {
            Ok(200..=299) => Ok(text.to_string()),
            Ok(code @ 400..=599) => Err(Failed::Server(code)),
            _ => Err(NO_ANSWER),
        }
    }

    /// How large the file at `url` is, and its MD5 (base64), as Google's storage says them. One that says neither is
    /// something else in the way: a hotel's login page.
    pub(super) fn size_and_md5(&self, url: &str) -> Result<(u64, String), Failed> {
        let said = self.says(&["-I"], url)?;
        if let Some(code @ 400..=599) = status(&said) {
            return Err(Failed::Server(code));
        }
        // After a redirect the last answer counts.
        let last = |name: &str, begins: &str| {
            let lines = said.lines().rev().filter_map(|line| line.split_once(':'));
            let mut values = lines.filter_map(|(n, value)| {
                let is = n.eq_ignore_ascii_case(name);
                is.then(|| value.trim().strip_prefix(begins)).flatten()
            });
            values.next().map(str::to_string)
        };
        let size = last("content-length", "").and_then(|n| n.parse().ok());
        let md5 = last("x-goog-hash", "md5=");
        Ok((size.ok_or(NO_ANSWER)?, md5.ok_or(NO_ANSWER)?))
    }

    /// Fetch `url` into `to`, on from what is there. `came` hears how much there is; false stops it.
    pub(super) fn file(&self, url: &str, to: &Path, came: &mut dyn FnMut(u64) -> bool) -> End {
        let heads = to.with_extension("heads");
        let _ = std::fs::remove_file(&heads);
        let mut curl = self.command();
        curl.args(["-f", "-C", "-", "-D"]).arg(&heads);
        curl.arg("-o").arg(to).args(["--url", url]);
        let Some(mut child) = proc::spawn_held(curl) else {
            return End::Lost;
        };
        let runs = |pid| *RUNNING.lock().unwrap_or_else(|e| e.into_inner()) = pid;
        runs(Some(child.id()));
        let ended = loop {
            match child.try_wait() {
                Ok(None) => {}
                ended => break ended.ok().flatten(),
            }
            let size = std::fs::metadata(to).map_or(0, |m| m.len());
            if !came(size) {
                let _ = child.kill();
            }
            std::thread::sleep(LOOK);
        };
        runs(None);
        let answered = std::fs::read_to_string(&heads).unwrap_or_default();
        let _ = std::fs::remove_file(&heads);
        let Some(ended) = ended.filter(|e| e.signal().is_none()) else {
            return End::Lost;
        };
        match (ended.code(), status(&answered)) {
            (Some(0), _) => End::Done,
            (Some(22), Some(code)) => End::Server(code),
            (Some(23), _) => End::Full,
            (Some(33), _) => End::NoRange,
            _ => End::Lost,
        }
    }
}

/// The status of the last answer in `heads`.
fn status(heads: &str) -> Option<u16> {
    let lines = heads.lines().rev();
    let mut answers = lines.filter(|line| line.starts_with("HTTP/"));
    answers.next()?.split(' ').nth(1)?.parse().ok()
}
