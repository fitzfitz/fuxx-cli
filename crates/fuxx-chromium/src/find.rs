//! `find`: the Chromes this Mac has that a tab can run on, the best first: one you installed (`/Applications`, then your
//! own), then the one fuxx downloaded. Must not: start any of them.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use fuxx_base::proc;
use fuxx_browser::getting::Found;

/// The first whose window-less mode is the whole browser ("Since Chrome 132 the old Headless mode is only available as a
/// standalone binary", developer.chrome.com, read 2026-12-31).
const OLDEST: u64 = 132;

/// Each app, and the program in it.
const BROWSERS: [(&str, &str); 4] = [
    ("Google Chrome", "Google Chrome"),
    ("Chromium", "Chromium"),
    ("Microsoft Edge", "Microsoft Edge"),
    ("Brave Browser", "Brave Browser"),
];

/// Where the downloaded ones are in the plugin's folder, one folder a version.
pub(crate) const CHROMES: &str = "chrome";
/// The program in one of them.
pub(crate) const OWN_PROGRAM: &str =
    "Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing";

/// Those in `folders`, then the newest downloaded into `own`.
pub(crate) fn find(folders: &[PathBuf], own: Option<&Path>) -> Vec<Found> {
    let each = BROWSERS
        .iter()
        .flat_map(|browser| folders.iter().map(move |folder| (browser, folder)));
    let mut found: Vec<Found> = each
        .filter_map(|((name, program), folder)| installed(folder, name, program))
        .collect();
    found.extend(own.and_then(downloaded));
    found
}

fn installed(folder: &Path, name: &str, program: &str) -> Option<Found> {
    let app = folder.join(format!("{name}.app/Contents"));
    let path = app.join("MacOS").join(program);
    if !can_run(&path) {
        return None;
    }
    let mut read = Command::new("/usr/bin/defaults");
    read.arg("read")
        .arg(app.join("Info.plist"))
        .arg("CFBundleShortVersionString");
    let (ran, version) = proc::run_plain(&mut read, Duration::from_secs(5))?;
    ran.then(|| of(name, &path, version.trim()))?
}

fn downloaded(own: &Path) -> Option<Found> {
    let versions = std::fs::read_dir(own.join(CHROMES)).ok()?.flatten();
    let named = versions.filter_map(|e| e.file_name().into_string().ok());
    let mut named: Vec<(Vec<u64>, String)> = named.filter_map(|v| Some((parts(&v)?, v))).collect();
    named.sort();
    named.iter().rev().find_map(|(_, version)| {
        let path = own.join(CHROMES).join(version).join(OWN_PROGRAM);
        can_run(&path)
            .then(|| of("Chrome for Testing", &path, version))
            .flatten()
    })
}

/// `chrome` is about to run: if fuxx downloaded it, the older ones beside it go. Not when a newer one comes: the old one
/// may still be running then.
pub(crate) fn drop_older(chrome: &Path) {
    let Some(version) = chrome.to_str().and_then(|c| c.strip_suffix(OWN_PROGRAM)) else {
        return;
    };
    let version = Path::new(version);
    let named = |path: &Path| parts(path.file_name()?.to_str()?);
    let (Some(this), Some(all)) = (named(version), version.parent()) else {
        return;
    };
    if !all.ends_with(CHROMES) {
        return;
    }
    for other in std::fs::read_dir(all).into_iter().flatten().flatten() {
        if named(&other.path()).is_some_and(|v| v < this) {
            let _ = std::fs::remove_dir_all(other.path());
        }
    }
}

fn of(name: &str, path: &Path, version: &str) -> Option<Found> {
    let major = *parts(version)?.first()?;
    Some(Found {
        name: name.to_string(),
        path: path.to_str()?.to_string(),
        version: version.to_string(),
        old: major < OLDEST,
    })
}

/// `159.0.8154.112` as numbers; none for anything else, which is no version (and no folder's name).
pub(crate) fn parts(version: &str) -> Option<Vec<u64>> {
    let numbers = version.split('.').map(|n| {
        let digits = !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
        digits.then(|| n.parse().ok()).flatten()
    });
    numbers.collect()
}

fn can_run(program: &Path) -> bool {
    std::fs::metadata(program).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
#[path = "find_tests.rs"]
mod tests;
