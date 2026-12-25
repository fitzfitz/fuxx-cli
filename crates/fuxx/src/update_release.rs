// Releases and versions for the self-updater: the version order, GitHub's "latest release" JSON,
// the checks a download must pass, and the swap script's text.
// Pure: no network, no UI. The check that fetches the JSON and the install are in `updater`.

use std::fmt;
use std::path::{Path, PathBuf};

/// A release number: major, minor, patch. Compares field by field, so 0.10.0 is newer than 0.9.0.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Version(pub u64, pub u64, pub u64);

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// Reads `0.3.0` or `v0.3.0`. Anything else (two parts, a suffix like `-beta`, junk) is None.
pub fn parse_version(s: &str) -> Option<Version> {
    let s = s.strip_prefix('v').unwrap_or(s);
    let mut parts = s.split('.');
    let mut next = || {
        let p = parts.next()?;
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        p.parse::<u64>().ok()
    };
    let v = Version(next()?, next()?, next()?);
    parts.next().is_none().then_some(v)
}

/// The version of the running app, from Cargo.toml.
pub fn current() -> Version {
    parse_version(env!("CARGO_PKG_VERSION")).expect("Cargo.toml version is MAJOR.MINOR.PATCH")
}

/// True when `release` is strictly newer than `running`.
pub fn is_newer(release: Version, running: Version) -> bool {
    release > running
}

/// A release asset we can download: its URL and, when GitHub gave one, its SHA-256 (lowercase hex).
#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub url: String,
    pub sha256: Option<String>,
}

/// GitHub's latest release, reduced to what the updater needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: Version,
    pub page_url: String,
    pub notes: String,
    /// The asset named exactly `fuxx-{version}.zip`, if the release has one.
    pub zip: Option<Asset>,
}

/// Reads GitHub's "latest release" JSON. A GitHub error answer (`{"message": …}`) becomes Err
/// carrying that message; so do invalid JSON and a tag that is not a version.
pub fn parse_latest(json: &str) -> Result<Release, String> {
    let v: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("invalid release JSON: {e}"))?;
    let Some(tag) = v.get("tag_name").and_then(|t| t.as_str()) else {
        return Err(match v.get("message").and_then(|m| m.as_str()) {
            Some(m) => m.to_string(),
            None => "release JSON has no tag_name".to_string(),
        });
    };
    let version = parse_version(tag).ok_or_else(|| format!("unrecognised version {tag:?}"))?;
    let text = |key: &str| {
        v.get(key)
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string()
    };
    let wanted = format!("fuxx-{version}.zip");
    let zip = v
        .get("assets")
        .and_then(|a| a.as_array())
        .into_iter()
        .flatten()
        .find(|a| a.get("name").and_then(|n| n.as_str()) == Some(wanted.as_str()))
        .and_then(|a| {
            let url = a.get("browser_download_url")?.as_str()?.to_string();
            let sha256 = a.get("digest").and_then(|d| d.as_str()).and_then(sha256_of);
            Some(Asset { url, sha256 })
        });
    Ok(Release {
        version,
        page_url: text("html_url"),
        notes: text("body"),
        zip,
    })
}

/// The hex of a `sha256:` digest, lowercase, when it is exactly 64 hex digits; else None.
fn sha256_of(digest: &str) -> Option<String> {
    let hex = digest.strip_prefix("sha256:")?;
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| hex.to_ascii_lowercase())
}

/// What a check found, for the running version.
#[derive(Clone, Debug, PartialEq)]
pub enum CheckOutcome {
    /// GitHub's latest release is newer than the running app.
    Newer(Release),
    /// The latest release is the running version or older; carries the running version.
    UpToDate(Version),
    /// Offline, GitHub's error, or JSON we can't read: the reason.
    Failed(String),
}

/// What a check found: the fetched-and-parsed release (or why there is none) against `running`.
pub fn check_outcome(result: Result<Release, String>, running: Version) -> CheckOutcome {
    match result {
        Ok(release) if is_newer(release.version, running) => CheckOutcome::Newer(release),
        Ok(_) => CheckOutcome::UpToDate(running),
        Err(reason) => CheckOutcome::Failed(reason),
    }
}

/// The manual check's sheet when there is nothing newer.
pub fn up_to_date_title(v: Version) -> String {
    format!("fuxx {v} is the newest version.")
}

/// The manual check's sheet when it couldn't ask (the reason is its text).
pub const CHECK_FAILED: &str = "Couldn't check for updates";

/// The update offer's sheet: its title, its text, and its buttons in order (the first updates,
/// or downloads from GitHub when `self_update` is false; the last is Later).
#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub title: String,
    pub detail: String,
    pub buttons: Vec<&'static str>,
    pub self_update: bool,
}

/// How many lines of the release notes the offer shows.
pub const OFFER_NOTE_LINES: usize = 6;

/// The offer of `release` to the `running` app: the version you have, the notes' first lines,
/// and how many sessions restarting ends (said only when some do). Update and Restart when fuxx
/// can update itself, else Download from GitHub….
pub fn offer(
    release: &Release,
    running: Version,
    ending_sessions: usize,
    can_self_update: bool,
) -> Offer {
    let mut parts = vec![format!("You have {running}.")];
    let notes = notes_excerpt(&release.notes, OFFER_NOTE_LINES);
    if !notes.is_empty() {
        parts.push(notes);
    }
    if ending_sessions > 0 {
        let s = if ending_sessions == 1 { "" } else { "s" };
        parts.push(format!("Restarting ends {ending_sessions} session{s}."));
    }
    let first = if can_self_update {
        "Update and Restart"
    } else {
        "Download from GitHub\u{2026}"
    };
    Offer {
        title: format!("fuxx {} is available", release.version),
        detail: parts.join("\n\n"),
        buttons: vec![first, "Later"],
        self_update: can_self_update,
    }
}

/// The first `lines` non-empty lines of the release notes, joined by newlines.
pub fn notes_excerpt(body: &str, lines: usize) -> String {
    body.lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .take(lines)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The error sheet's title when a download or a check fails (its text is the reason); its
/// buttons are Open Release Page and OK.
pub const INSTALL_FAILED: &str = "The update couldn't be installed";
/// Why: fuxx no longer runs from a `fuxx.app` it may swap (or has no home folder to download to).
pub const CANT_UPDATE_HERE: &str = "fuxx can't update itself here";
/// Why: the download folder couldn't be emptied or made.
pub const CACHE_FAILED: &str = "the download folder couldn't be emptied";
/// Why: curl failed (offline, an HTTP error, or the 10 minutes ran out).
pub const DOWNLOAD_FAILED: &str = "the download failed";
/// Why: the swap script couldn't be written or started.
pub const SWAP_FAILED: &str = "the swap couldn't be started";

/// What the downloaded zip unpacked to: how many `*.app` it held, the one app's folder name, its
/// bundle identifier and version (from its Info.plist; empty when unreadable), and whether
/// `codesign --verify --deep --strict` passed.
#[derive(Clone, Debug, PartialEq)]
pub struct Unpacked {
    pub bundle_id: String,
    pub version: String,
    pub signature_ok: bool,
    pub apps: usize,
    pub app_name: String,
}

/// Whether the download's digest, `actual` (from shasum), is the release's, `expected`: both
/// exactly 64 hex digits, and the same.
pub fn checksum_matches(expected: &str, actual: &str) -> bool {
    let hex = |s: &str| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
    hex(expected) && hex(actual) && expected.eq_ignore_ascii_case(actual)
}

/// Whether the download may replace the installed fuxx: its checksum, then exactly one app,
/// named `fuxx.app`, that is fuxx (`native_notify::BUNDLE_ID`), at the `expected` version, with
/// an intact signature. Err is the first check that failed, worded for the error sheet.
pub fn verify(
    expected: Version,
    sha256_expected: &str,
    sha256_actual: &str,
    u: &Unpacked,
) -> Result<(), String> {
    if !checksum_matches(sha256_expected, sha256_actual) {
        return Err("the download is damaged (checksum)".into());
    }
    if u.apps != 1 {
        return Err(format!("the zip holds {} apps", u.apps));
    }
    if u.app_name != "fuxx.app" {
        return Err("the zip holds no fuxx.app".into());
    }
    if u.bundle_id.is_empty() {
        return Err("not fuxx (no bundle id)".into());
    }
    if u.bundle_id != fuxx_ui::platform::native_notify::BUNDLE_ID {
        return Err(format!("not fuxx ({})", u.bundle_id));
    }
    if parse_version(&u.version) != Some(expected) {
        return Err(format!("version {} instead of {expected}", u.version));
    }
    if !u.signature_ok {
        return Err("the app's signature is broken".into());
    }
    Ok(())
}

/// Where the swap keeps the app it replaced: `<app>.previous`, beside it.
pub fn previous_app(app: &Path) -> PathBuf {
    let mut name = app.as_os_str().to_os_string();
    name.push(".previous");
    PathBuf::from(name)
}

/// `path` as one shell word: in single quotes, each `'` inside written `'\''`.
pub fn sh_quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', r"'\''"))
}

/// How many times the swap script looks for the old fuxx, 0.2 s apart: 60 s in all.
pub const SWAP_POLLS: u32 = 300;

/// The swap script (POSIX sh, run detached by `/bin/sh` once every check has passed). It waits
/// until fuxx's process `pid` has ended (at most 60 s; still running, it changes nothing), then
/// renames `app` to `<app>.previous` (removing a leftover one first, so the rename can't land
/// inside it) and moves `new_app` into its place, opening it with `opener` (a command:
/// `/usr/bin/open`, or `true` in tests). Something already at `app` before that move counts as
/// the move failing (it would land inside). When the move fails, whatever is at `app` is moved
/// aside and the previous app put back and opened; if it can't be put back, nothing is opened
/// (never a partial copy, whose launch would delete the previous app) and the previous app stays
/// beside it. Every path is quoted, every tool is called by its absolute path (PATH is
/// `/bin:/usr/bin` too), and the installed app is only ever renamed, never deleted.
pub fn swap_script(pid: u32, app: &Path, new_app: &Path, opener: &str) -> String {
    let mut incomplete = app.as_os_str().to_os_string();
    incomplete.push(".incomplete");
    format!(
        r#"#!/bin/sh
# fuxx's update: once fuxx (pid {pid}) has quit, swap the new fuxx.app in and open it.
PATH=/bin:/usr/bin
export PATH
app={app}
new={new}
previous={previous}
incomplete={incomplete}
polls=0
while kill -0 {pid} 2>/dev/null; do
  if [ "$polls" -ge {SWAP_POLLS} ]; then
    exit 1 # fuxx is still running after 60 s: change nothing
  fi
  /bin/sleep 0.2
  polls=$((polls + 1))
done
# A leftover previous app goes first: renaming onto a folder would land inside it.
/bin/rm -rf "$previous"
if [ -e "$previous" ] || [ -L "$previous" ] || ! /bin/mv "$app" "$previous"; then
  {opener} "$app"
  exit 1
fi
# Move the new app in. Something at its place already would take it inside: that's a failure.
if [ ! -e "$app" ] && [ ! -L "$app" ] && /bin/mv "$new" "$app"; then
  /usr/bin/xattr -dr com.apple.quarantine "$app" 2>/dev/null
  {opener} "$app"
  exit 0
fi
# It failed: move aside whatever is at the app's place (a half-moved copy), put the previous
# app back and open it. Not put back: open nothing, and the previous app stays beside it.
if [ -e "$app" ] || [ -L "$app" ]; then
  /bin/rm -rf "$incomplete"
  /bin/mv "$app" "$incomplete"
fi
if [ ! -e "$app" ] && [ ! -L "$app" ] && /bin/mv "$previous" "$app"; then
  {opener} "$app"
fi
exit 1
"#,
        app = sh_quote(app),
        new = sh_quote(new_app),
        previous = sh_quote(&previous_app(app)),
        incomplete = sh_quote(Path::new(&incomplete)),
    )
}

#[cfg(test)]
#[path = "update_release_tests.rs"]
mod tests;
