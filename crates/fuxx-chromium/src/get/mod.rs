//! `get`: Chrome for Testing, Google's own build for programs, into the plugin's folder. What came is kept when the
//! connection drops, and carried on from; it is there for a tab only once it is whole, unpacked, and has run.
//! Must not: touch anything outside that folder, or leave a part behind that can't be carried on from.

mod curl;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use fuxx_base::proc::{self, RunOptions};
use fuxx_browser::getting::{Failed, Line, Ready};

use crate::find::{CHROMES, OWN_PROGRAM, parts};
pub(crate) use curl::stop;
use curl::{Curl, End};

/// Google's list of the newest versions, and where each is.
const LIST: &str = "https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions-with-downloads.json";
const CURL: &str = "/usr/bin/curl";
/// Nothing arriving for this many seconds is a lost connection.
const SILENCE: u32 = 30;

/// Free before it starts (what came already counts), and before it is unpacked.
const ROOM: u64 = 1_000_000_000;
const ROOM_TO_UNPACK: u64 = 500_000_000;
/// With less than this left, what failed to unpack failed for want of room.
const FULL: u64 = 50_000_000;

/// A download's folder in the plugin's, and what is in it. fuxx removes the folder at its next launch (`fuxx-plugins`).
const GETTING: &str = "getting";
const PART: &str = "part.zip";
const PART_SAYS: &str = "part.json";
const UNPACKED: &str = "unpacked";

/// What the part is of: carried on from by this alone, so a newer version meanwhile can't be mixed into it.
#[derive(Debug, Serialize, Deserialize)]
struct Part {
    version: String,
    url: String,
    size: u64,
    md5: String,
}

struct Getting<'a> {
    to: &'a Path,
    list: &'a str,
    platform: &'a str,
    curl: &'a Path,
    silence: u32,
    /// How much is free where a folder is.
    room: &'a mut dyn FnMut(&Path) -> Option<u64>,
    say: &'a mut dyn FnMut(Line),
}

/// Download the newest one into `to`, each line said as it comes.
pub(crate) fn get(to: &Path, say: &mut dyn FnMut(Line)) {
    let got = Getting {
        to,
        list: LIST,
        platform: platform(),
        curl: Path::new(CURL),
        silence: SILENCE,
        room: &mut free,
        say,
    }
    .get();
    say(match got {
        Ok(ready) => Line::Ready { ready },
        Err(failed) => Line::Failed { failed },
    });
}

/// The version `get` would download now.
pub(crate) fn newest() -> Result<String, String> {
    newest_at(LIST, platform())
}

fn newest_at(list: &str, platform: &str) -> Result<String, String> {
    let curl = Curl {
        program: Path::new(CURL),
        silence: SILENCE,
        speaks: speaks(list),
    };
    let said = curl.text(list).map_err(|failed| failed.why())?;
    let newest = newest_in(&said, platform, list);
    let (version, _) = newest.ok_or("the list of versions isn't one")?;
    Ok(version)
}

impl Getting<'_> {
    fn get(mut self) -> Result<Ready, Failed> {
        let got = self.gets();
        if !got.as_ref().is_err_and(Failed::keeps_part) {
            remove(&self.folder());
        }
        got
    }

    fn folder(&self) -> PathBuf {
        self.to.join(GETTING)
    }

    fn gets(&mut self) -> Result<Ready, Failed> {
        let begun = std::fs::read(self.folder().join(PART_SAYS)).ok();
        let begun = begun.and_then(|says| serde_json::from_slice::<Part>(&says).ok());
        let part = match begun {
            Some(part) => match self.fetches(&part) {
                // That version is no longer there.
                Err(Failed::Server(404 | 410)) => None,
                fetched => fetched.map(|()| Some(part))?,
            },
            None => None,
        };
        let part = match part {
            Some(part) => part,
            None => {
                let part = self.begins()?;
                self.fetches(&part)?;
                part
            }
        };
        self.unpacks(&part)
    }

    fn curl(&self) -> Curl<'_> {
        Curl {
            program: self.curl,
            silence: self.silence,
            speaks: speaks(self.list),
        }
    }

    /// The newest there is, asked for anew.
    fn begins(&mut self) -> Result<Part, Failed> {
        let folder = self.folder();
        remove(&folder);
        std::fs::create_dir_all(&folder).map_err(|_| Failed::DiskFull)?;
        let list = self.curl().text(self.list)?;
        let newest = newest_in(&list, self.platform, self.list);
        let (version, url) = newest.ok_or(Failed::Lost { at: 0, of: None })?;
        let (size, md5) = self.curl().size_and_md5(&url)?;
        let part = Part {
            version,
            url,
            size,
            md5,
        };
        let says = serde_json::to_vec(&part).unwrap_or_default();
        std::fs::write(folder.join(PART_SAYS), says).map_err(|_| Failed::DiskFull)?;
        Ok(part)
    }

    /// The rest of `part`, whole and as the server said it is.
    fn fetches(&mut self, part: &Part) -> Result<(), Failed> {
        let zip = self.folder().join(PART);
        let has = || std::fs::metadata(&zip).map_or(0, |m| m.len());
        self.needs(ROOM.saturating_sub(has()))?;
        // Twice: a server that can't carry on starts over.
        for _ in 0..2 {
            if has() == part.size {
                break;
            }
            let mut said = None;
            let say = &mut *self.say;
            let mut came = |at: u64| {
                if said != Some(at) && at > 0 {
                    said = Some(at);
                    let of = part.size;
                    say(Line::At { at: at.min(of), of });
                }
                at <= part.size
            };
            let curl = Curl {
                program: self.curl,
                silence: self.silence,
                speaks: speaks(self.list),
            };
            match curl.file(&part.url, &zip, &mut came) {
                End::Done => break,
                End::NoRange => remove(&zip),
                End::Server(code) => return Err(Failed::Server(code)),
                End::Full => return Err(Failed::DiskFull),
                End::Lost if has() > part.size => break,
                End::Lost => {
                    return Err(Failed::Lost {
                        at: has(),
                        of: Some(part.size),
                    });
                }
            }
        }
        if has() != part.size {
            // Something else answered in its place.
            remove(&zip);
            return Err(Failed::Lost {
                at: 0,
                of: Some(part.size),
            });
        }
        (self.say)(Line::At {
            at: part.size,
            of: part.size,
        });
        let whole = md5(&zip).is_some_and(|md5| md5 == part.md5);
        whole.then_some(()).ok_or(Failed::Damaged)
    }

    fn needs(&mut self, room: u64) -> Result<(), Failed> {
        match (self.room)(self.to) {
            Some(free) if free < room => Err(Failed::NoRoom { free }),
            _ => Ok(()),
        }
    }

    /// Unpack it beside, run it once, and only then put it where a tab looks.
    fn unpacks(&mut self, part: &Part) -> Result<Ready, Failed> {
        self.needs(ROOM_TO_UNPACK)?;
        let folder = self.folder();
        let unpacked = folder.join(UNPACKED);
        remove(&unpacked);
        let mut ditto = Command::new("/usr/bin/ditto");
        ditto
            .args(["-x", "-k"])
            .arg(folder.join(PART))
            .arg(&unpacked);
        let app = unpacked.join(format!("chrome-{}", self.platform));
        if !proc::run_ok(ditto, Duration::from_secs(300)) || !app.join(OWN_PROGRAM).is_file() {
            let full = (self.room)(self.to).is_some_and(|free| free < FULL);
            return Err(if full {
                Failed::DiskFull
            } else {
                Failed::Damaged
            });
        }
        let mut starts = Command::new(app.join(OWN_PROGRAM));
        starts.arg("--version");
        let ran = proc::run(starts, None, &RunOptions::plain(Duration::from_secs(60)));
        let (says, _) = ran.success().ok_or(Failed::WontStart)?;
        if !String::from_utf8_lossy(&says).contains(&part.version) {
            return Err(Failed::WontStart);
        }
        let there = self.to.join(CHROMES).join(&part.version);
        remove(&there);
        std::fs::create_dir_all(self.to.join(CHROMES)).map_err(|_| Failed::DiskFull)?;
        std::fs::rename(&app, &there).map_err(|_| Failed::DiskFull)?;
        Ok(Ready {
            path: there.join(OWN_PROGRAM).to_string_lossy().into_owned(),
            version: part.version.clone(),
        })
    }
}

/// The version and address for `platform` in Google's `list`, which came from `from`. The version becomes a folder's name
/// and the address is asked for, so both must be what they should.
fn newest_in(list: &str, platform: &str, from: &str) -> Option<(String, String)> {
    let list: Value = serde_json::from_str(list).ok()?;
    let stable = &list["channels"]["Stable"];
    let version = stable["version"].as_str()?;
    parts(version)?;
    let chromes = stable["downloads"]["chrome"].as_array()?;
    let url = chromes.iter().find(|c| c["platform"] == platform)?["url"].as_str()?;
    let safe = match speaks(from) {
        HTTPS => url.starts_with("https://"),
        _ => url.starts_with("http://127.0.0.1:"),
    };
    safe.then(|| (version.to_string(), url.to_string()))
}

const HTTPS: &str = "=https";

/// What may be spoken for a list from `from`: TLS, but for a test's own server.
fn speaks(from: &str) -> &'static str {
    if from.starts_with("http://127.0.0.1:") {
        "=http"
    } else {
        HTTPS
    }
}

/// This Mac's real chip, whatever this program runs as.
fn platform() -> &'static str {
    let mut asks = Command::new("/usr/sbin/sysctl");
    asks.args(["-n", "hw.optional.arm64"]);
    match proc::run_plain(&mut asks, Duration::from_secs(5)) {
        Some((true, arm)) if arm.trim() == "1" => "mac-arm64",
        _ => "mac-x64",
    }
}

/// As `df` counts it.
fn free(folder: &Path) -> Option<u64> {
    // The nearest that is there.
    let there = folder.ancestors().find(|f| f.exists())?;
    let mut df = Command::new("/bin/df");
    df.arg("-kP").arg(there);
    let (_, said) = proc::run_plain(&mut df, Duration::from_secs(10)).filter(|(ran, _)| *ran)?;
    let blocks: u64 = said
        .lines()
        .last()?
        .split_whitespace()
        .nth(3)?
        .parse()
        .ok()?;
    Some(blocks * 1024)
}

/// `file`'s MD5, in base64.
fn md5(file: &Path) -> Option<String> {
    let mut sum = Command::new("/usr/bin/openssl");
    sum.args(["dgst", "-md5", "-binary"]).arg(file);
    let ran = proc::run(sum, None, &RunOptions::plain(Duration::from_secs(120)));
    let (bytes, _) = ran.success()?;
    Some(fuxx_base::text::base64(&bytes))
}

fn remove(path: &Path) {
    if std::fs::remove_file(path).is_err() {
        let _ = std::fs::remove_dir_all(path);
    }
}

#[cfg(test)]
#[path = "get_tests.rs"]
mod tests;
