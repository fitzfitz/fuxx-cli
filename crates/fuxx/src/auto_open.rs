//! Auto-opens (a chore after M11ar): a program in a fuxx terminal or agent tab that opens a
//! browser by itself (`npm run dev` with auto-open, a mockup preview, `open URL`, Python's
//! `webbrowser`) lands where a clicked link would ("Open links in": a split on the right, a tab
//! in this pane, or your default browser), through `fuxx link open URL`.
//!
//! At startup fuxx writes three small POSIX `sh` scripts (the shims) to
//! `~/.local/share/fuxx/shims` (`~/.local/share/fuxx-dev/shims` for a debug build; a path with
//! no space, so tools that split `$BROWSER` can run it), each only when it changed: `open`, `xdg-open` and `fuxx-browser` (for `$BROWSER`). Every fuxx terminal and
//! agent process gets that folder first on `PATH` and `BROWSER=<folder>/fuxx-browser`. A shim
//! takes over only a lone `http://` or `https://` address, or (chore 35) a local page: an
//! existing `.html`/`.htm` file (made absolute; `fuxx link open` makes it a `file://` address)
//! or such a page's `file://` address (`auto_open_target`; also `-u`/`--url URL`, and
//! `-a <our fuxx-browser> URL`, which is how Vite's `open` package uses `$BROWSER`); anything
//! else (PDFs, folders, other files, flags), and any failure (fuxx not reachable, scripting
//! off, no calling tab), runs the real `/usr/bin/open` with the arguments untouched.
//!
//! Limits: macOS login shells run `path_helper` (`/etc/zprofile`), which moves the folder behind
//! `/usr/bin`; fuxx's zsh integration puts it first again at the first prompt (`.zshenv`, from
//! `FUXX_SHIMS`). Without it (bash, fish, integration off) only `$BROWSER` is sure to reach fuxx.
//! SSH sessions' remote shells get no shims. An earlier build's folder under "Application
//! Support" is removed at start when it holds only shims.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The `$BROWSER` shim's file name.
pub const BROWSER_SHIM: &str = "fuxx-browser";
/// Every shim, by file name; each is the same script.
pub const SHIMS: [&str; 3] = ["open", "xdg-open", BROWSER_SHIM];
/// The real `open` a shim runs for everything it doesn't take over (a test points it at a stub).
pub const REAL_OPEN_VAR: &str = "FUXX_REAL_OPEN";
/// The shim folder, for the zsh integration to put first on `PATH` again after `path_helper`.
pub const SHIMS_VAR: &str = "FUXX_SHIMS";
/// The agent tab (`aN`) an agent's process runs in: its `fuxx link open` opens beside it.
pub const AGENT_VAR: &str = "FUXX_AGENT_TAB";

/// Whether `url` is a web address a shim takes over: `http://` or `https://` (any case) and
/// something after it.
pub fn is_web(url: &str) -> bool {
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    let scheme = if lower.starts_with("http://") {
        7
    } else if lower.starts_with("https://") {
        8
    } else {
        return false;
    };
    url.len() > scheme
}

/// Whether `link open` takes `url` from a shim: a web address (`is_web`), or (chore 35) a local
/// page's (`browser_url::is_local_page`).
pub fn takes(url: &str) -> bool {
    is_web(url) || crate::browser_url::is_local_page(url)
}

/// What a shim given `args`, run in folder `cwd`, hands to fuxx, or none (the real `open` gets
/// them). Exactly one web address (`is_web`) or local page address (`file://…html`); or (chore
/// 35) one page on disk (`.html`/`.htm`, an existing file, not a flag), made absolute against
/// `cwd`; or either after `-u` / `--url`, or after `-a APP` where `APP` is fuxx's own `$BROWSER`
/// shim (`browser`, or its bare name). Any other flag or file, or more arguments: none. The
/// shims' `case` mirrors this (`the_script_mirrors_auto_open_target` runs both on the same
/// cases); only the tests call it, since the decision is the script's.
#[cfg(test)]
pub fn auto_open_target(args: &[String], browser: &str, cwd: &Path) -> Option<String> {
    let url = match args {
        [url] => url,
        [flag, url] if flag == "-u" || flag == "--url" => url,
        [flag, app, url] if flag == "-a" && (app == browser || app == BROWSER_SHIM) => url,
        _ => return None,
    };
    if takes(url) {
        return Some(url.clone());
    }
    let file = cwd.join(url);
    let page = !url.starts_with('-')
        && !url.contains("://")
        && crate::browser_url::is_page_name(url)
        && file.is_file();
    page.then(|| {
        if url.starts_with('/') {
            url.clone()
        } else {
            format!("{}/{url}", cwd.display())
        }
    })
}

/// The shim folder under `home`: `~/.local/share/fuxx/shims`, `fuxx-dev` for a debug build
/// (`dev`), so its scripts, which name the `fuxx` program that wrote them, don't flip between
/// builds. No space in it (unlike "Application Support"): `$BROWSER` names a file in it, and
/// some tools (gh) split `$BROWSER` on spaces.
pub fn shims_path_for(home: &Path, dev: bool) -> PathBuf {
    let app = if dev { "fuxx-dev" } else { "fuxx" };
    home.join(".local/share").join(app).join("shims")
}

/// Where an earlier build wrote the shims (its path has a space, which broke `$BROWSER` for
/// tools that split it): both builds' folders, removed at start (`remove_old_shims`).
pub fn old_shims_paths_for(home: &Path) -> [PathBuf; 2] {
    let support = home.join("Library/Application Support/fuxx");
    [support.join("shims"), support.join("shims-dev")]
}

/// Remove `dir` if it holds nothing but shims (files named as `SHIMS`); `true` when it went.
/// Anything else in it, or a failure, leaves it.
pub fn remove_old_shims(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    let mut names = Vec::new();
    for entry in entries {
        let Ok(entry) = entry else {
            return false;
        };
        let name = entry.file_name();
        let ours = SHIMS.iter().any(|s| OsStr::new(s) == name);
        if !ours || !entry.file_type().is_ok_and(|t| t.is_file()) {
            return false;
        }
        names.push(name);
    }
    names.iter().all(|n| fs::remove_file(dir.join(n)).is_ok()) && fs::remove_dir(dir).is_ok()
}

/// `s` in single quotes for `sh`, a `'` inside written `'\''`.
pub(crate) fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// The script every shim holds: `fuxx` is the program it calls, `browser` the `$BROWSER` shim's
/// path. POSIX `sh`, every expansion quoted.
pub fn script(fuxx: &Path, browser: &Path) -> String {
    let fuxx = sh_quote(&fuxx.display().to_string());
    let browser = sh_quote(&browser.display().to_string());
    format!(
        r#"#!/bin/sh
# fuxx: a program's own browser opening (open URL, xdg-open URL, $BROWSER URL) goes where a
# clicked link would. A lone http(s) address, a local page's file:// address, or a page on disk
# (an existing .html/.htm file, made absolute) (or any of them after -u/--url, or -a <this
# folder's fuxx-browser>) goes to `fuxx link open`; anything else, or any failure, to the real
# open, untouched. fuxx writes this file at startup; edits are replaced.
fuxx={fuxx}
browser={browser}
real="${{{REAL_OPEN_VAR}:-/usr/bin/open}}"
url=
case $# in
    1) url=$1 ;;
    2) case $1 in -u | --url) url=$2 ;; esac ;;
    3) if [ "$1" = -a ] && {{ [ "$2" = "$browser" ] || [ "$2" = {BROWSER_SHIM} ]; }}; then
        url=$3
    fi ;;
esac
case $url in
    [Hh][Tt][Tt][Pp]://?* | [Hh][Tt][Tt][Pp][Ss]://?*) ;;
    [Ff][Ii][Ll][Ee]://*.[Hh][Tt][Mm] | [Ff][Ii][Ll][Ee]://*.[Hh][Tt][Mm][Ll]) ;;
    [Ff][Ii][Ll][Ee]://*.[Hh][Tt][Mm][?#]* | [Ff][Ii][Ll][Ee]://*.[Hh][Tt][Mm][Ll][?#]*) ;;
    -* | *://*) exec "$real" "$@" ;;
    *.[Hh][Tt][Mm] | *.[Hh][Tt][Mm][Ll])
        [ -f "$url" ] || exec "$real" "$@"
        case $url in /*) ;; *) url=$PWD/$url ;; esac ;;
    *) exec "$real" "$@" ;;
esac
[ -n "${{FUXX_SOCKET:-}}" ] || exec "$real" "$@"
"$fuxx" link open "$url" >/dev/null 2>&1 || exec "$real" "$@"
"#
    )
}

/// Write every shim into `dir` (`0o755`) for program `fuxx`, each only when missing or
/// different; `Ok(true)` when something was written. Each is written beside its place and
/// renamed over it, so a program running one meanwhile reads the old script or the new one.
pub fn install(dir: &Path, fuxx: &Path) -> io::Result<bool> {
    fs::create_dir_all(dir)?;
    let text = script(fuxx, &dir.join(BROWSER_SHIM));
    let mut wrote = false;
    for name in SHIMS {
        let path = dir.join(name);
        let same = fs::read(&path).is_ok_and(|now| now == text.as_bytes());
        let runnable = fs::metadata(&path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0);
        if same && runnable {
            continue;
        }
        let tmp = dir.join(format!("{name}.{}.tmp", std::process::id()));
        let written = write_script(&tmp, &text).and_then(|()| fs::rename(&tmp, &path));
        if written.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        written?;
        wrote = true;
    }
    Ok(wrote)
}

/// `text` as a new file at `path`, `0o755` whatever the umask.
fn write_script(path: &Path, text: &str) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o755)
        .open(path)?;
    file.write_all(text.as_bytes())?;
    file.set_permissions(fs::Permissions::from_mode(0o755))
}

/// Set once by `setup`: the shim folder and the `fuxx` program its scripts call.
static INSTALLED: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();

/// At startup, before any terminal: write the shims for this program. On failure, one log line,
/// and terminals start without them (auto-opens go to your default browser, as before).
pub fn setup() {
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty());
    let (Some(home), Ok(exe)) = (home, std::env::current_exe()) else {
        eprintln!("[fuxx] auto-open: $HOME or this program's path is unknown; no shims");
        return;
    };
    // An earlier build's folders (under "Application Support"), if they hold only shims.
    for old in old_shims_paths_for(Path::new(&home)) {
        if remove_old_shims(&old) {
            eprintln!(
                "[fuxx] auto-open: removed the old shims in {}",
                old.display()
            );
        }
    }
    let dir = shims_path_for(Path::new(&home), cfg!(debug_assertions));
    match install(&dir, &exe) {
        Ok(_) => {
            let _ = INSTALLED.set((dir, exe));
        }
        Err(err) => eprintln!(
            "[fuxx] auto-open: could not write {}: {err}; no shims",
            dir.display()
        ),
    }
}

/// The shim folder for a new terminal or agent, checked at each spawn: every shim is there (a
/// stat), or writing them again worked. None before `setup`, or if it failed.
pub fn shims() -> Option<&'static Path> {
    let (dir, exe) = INSTALLED.get()?;
    if SHIMS.iter().all(|name| dir.join(name).is_file()) {
        return Some(dir);
    }
    match install(dir, exe) {
        Ok(_) => Some(dir),
        Err(err) => {
            eprintln!(
                "[fuxx] auto-open: {} is gone and could not be written again: {err}",
                dir.display()
            );
            None
        }
    }
}

/// `path` with `dir` first, and nowhere else (never twice).
pub fn with_shims(path: Option<&OsStr>, dir: &Path) -> String {
    let dir = dir.display().to_string();
    let path = path.map(OsStr::to_string_lossy).unwrap_or_default();
    let rest = path.split(':').filter(|p| !p.is_empty() && *p != dir);
    std::iter::once(dir.as_str())
        .chain(rest)
        .collect::<Vec<_>>()
        .join(":")
}

/// The variables besides `PATH` a terminal or agent with shims in `dir` gets: `BROWSER` (its
/// shim) and `FUXX_SHIMS` (the folder, for the zsh integration).
pub fn shim_vars(dir: &Path) -> Vec<(String, String)> {
    vec![
        (
            "BROWSER".to_string(),
            dir.join(BROWSER_SHIM).display().to_string(),
        ),
        (SHIMS_VAR.to_string(), dir.display().to_string()),
    ]
}

/// The environment fuxx adds to agent tab `aN`'s process while it serves `socket`: the socket,
/// the tab (`FUXX_AGENT_TAB`), an empty `FUXX_SESSION` (one inherited would name a terminal),
/// and with shims in `shims`, `PATH` (`path` with them first) and `shim_vars`. Nothing without
/// a socket: `fuxx` could reach no window.
pub fn agent_env(
    socket: Option<&Path>,
    agent: u64,
    shims: Option<&Path>,
    path: Option<&OsStr>,
) -> Vec<(String, String)> {
    let Some(socket) = socket else {
        return Vec::new();
    };
    let mut env = vec![
        ("FUXX_SOCKET".to_string(), socket.display().to_string()),
        (AGENT_VAR.to_string(), format!("a{agent}")),
        ("FUXX_SESSION".to_string(), String::new()),
    ];
    if let Some(dir) = shims {
        env.push(("PATH".to_string(), with_shims(path, dir)));
        env.extend(shim_vars(dir));
    }
    env
}

#[cfg(test)]
#[path = "auto_open_tests.rs"]
mod tests;
