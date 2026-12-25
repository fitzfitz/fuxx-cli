// The self-updater's effects: asking GitHub for the latest release (at launch, daily, and from
// fuxx → Check for Updates…), what the app knows about it (`Updates`), and installing it
// (download, check, swap and reopen).
//
// The fetch and the download block (curl, shasum, ditto, plutil, codesign), so they run on the
// background executor; their outcomes are handled on the main thread. What to do with an answer
// is decided by the pure functions here and in `update_release`; `fetch_latest` and
// `download_and_check` are the only parts that touch the network.

use std::ffi::{CString, OsStr, OsString, c_char, c_int};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use gpui::{App, Global, PromptLevel, Window};

use crate::update_release::{self, CheckOutcome, Release, Unpacked, Version};
use crate::workspace::{Session, Workspace};
use crate::workspace_daemon::Service;

unsafe extern "C" {
    fn access(path: *const c_char, mode: c_int) -> c_int;
}

/// `access`'s "may write" mode.
const W_OK: c_int = 2;

/// GitHub's latest release of fuxx, as JSON. Public repo: no token.
pub const API_URL: &str = "https://api.github.com/repos/fitzfitz/fuxx-cli/releases/latest";
/// The latest release's page, for when the JSON gives none (or one that isn't fuxx's).
pub const RELEASES_PAGE: &str = "https://github.com/fitzfitz/fuxx-cli/releases/latest";
/// The first automatic check, after launch.
pub const FIRST_CHECK: Duration = Duration::from_secs(10);
/// Then one a day while fuxx runs.
pub const EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// What the app knows about updates.
#[derive(Clone, Debug, PartialEq)]
pub enum UpdateState {
    Idle,
    /// A check found this newer release.
    Available(Release),
    /// Downloading and checking this version (`install`), until fuxx quits for the swap or it
    /// fails.
    Downloading(Version),
}

/// What the status bar's update pill says (M11i; it was the sidebar's button).
#[derive(Clone, Debug, PartialEq)]
pub struct UpdateButton {
    /// In white, always shown.
    pub words: String,
    /// The version it will update to, after the words in fainter white (` · v0.3.2`).
    pub version: Option<String>,
    /// Whether a click opens the offer.
    pub clickable: bool,
}

impl UpdateButton {
    /// All of it, as one line.
    pub fn text(&self) -> String {
        format!("{}{}", self.words, self.version.as_deref().unwrap_or(""))
    }
}

/// The update pill for `state`, with the version it will update to when `fits_version`
/// (the status bar has room for it; the version is what goes first). None while nothing
/// newer is known.
pub fn button(state: &UpdateState, fits_version: bool) -> Option<UpdateButton> {
    let (words, version, clickable) = match state {
        UpdateState::Idle => return None,
        UpdateState::Available(release) => (
            "Update Available".to_string(),
            fits_version.then(|| format!(" \u{b7} v{}", release.version)),
            true,
        ),
        UpdateState::Downloading(version) if fits_version => {
            (format!("Downloading v{version}\u{2026}"), None, false)
        }
        UpdateState::Downloading(_) => ("Downloading\u{2026}".to_string(), None, false),
    };
    Some(UpdateButton {
        words,
        version,
        clickable,
    })
}

/// Where a release link fuxx opens goes: the release's own page only when it is one of fuxx's
/// on GitHub, else the latest release's (the JSON doesn't get to pick what the browser opens).
pub fn release_link(release: &Release) -> &str {
    if release
        .page_url
        .starts_with("https://github.com/fitzfitz/fuxx-cli/")
    {
        &release.page_url
    } else {
        RELEASES_PAGE
    }
}

/// The `fuxx.app` to swap, for the running binary `exe`: the app three levels up
/// (`fuxx.app/Contents/MacOS/fuxx`), unless it is on a disk image (`/Volumes/`), run from where
/// macOS moved it (`/AppTranslocation/`), or in a folder that isn't `writable` (where the swap
/// renames it). None means fuxx can't update itself.
pub fn self_update_target(exe: &Path, writable: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let app = contents.parent()?;
    let named = |p: &Path, name: &str| p.file_name().is_some_and(|n| n == name);
    if !(named(macos, "MacOS") && named(contents, "Contents") && named(app, "fuxx.app")) {
        return None;
    }
    let text = app.to_string_lossy();
    if text.starts_with("/Volumes/") || text.contains("/AppTranslocation/") {
        return None;
    }
    writable(app.parent()?).then(|| app.to_path_buf())
}

/// Whether `release` can be installed in place: it has the `fuxx-{version}.zip` with a digest
/// to check it by. Otherwise the offer sends you to GitHub.
pub fn installable(release: &Release) -> bool {
    release.zip.as_ref().is_some_and(|zip| zip.sha256.is_some())
}

/// Whether this process may write in `dir` (`access(2)`; one quick syscall).
fn writable(dir: &Path) -> bool {
    let Ok(path) = CString::new(dir.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `path` is a valid NUL-terminated string that outlives the call.
    unsafe { access(path.as_ptr(), W_OK) == 0 }
}

/// The app an update would swap, for the running binary `exe`: `self_update_target`, and only
/// when its path is UTF-8 (the swap script is handed it as text). The one condition both the
/// offer (`can_self_update`) and the install (`install`) use, so they can't disagree.
fn update_app_for(exe: &Path, writable: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    self_update_target(exe, writable).filter(|app| app.to_str().is_some())
}

/// `update_app_for` the running binary, by the real `writable`.
fn running_update_app() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|exe| update_app_for(&exe, writable))
}

/// Whether this fuxx can update itself to `release`: run from a `fuxx.app` it may swap
/// (`self_update_target`), and the release has a checked zip.
fn can_self_update(release: &Release) -> bool {
    fuxx_ui::platform::native_notify::is_bundled()
        && installable(release)
        && running_update_app().is_some()
}

/// How many sessions restarting ends: none while the background service holds them (the new
/// fuxx reattaches), else every terminal session running here, `local_sessions`. That covers
/// persistence off, a service that couldn't start or is still starting, and a lost one.
fn ending_sessions(service_on: bool, local_sessions: usize) -> usize {
    if service_on { 0 } else { local_sessions }
}

/// `ending_sessions` for `workspace`, by its live background service (not the persistence
/// asked for at startup). Its running sessions are counted as the Quit item counts them
/// (`sync_quit_title`): not lost, and not a held SSH session that has ended.
fn sessions_restart_ends(workspace: &Workspace) -> usize {
    let service_on = matches!(workspace.service, Service::On(_));
    let running = |s: &&Session| !s.lost && s.disconnected.is_none();
    let local = workspace.sessions.items().iter().filter(running).count();
    ending_sessions(service_on, local)
}

/// The app's update state (a global, set at launch).
pub struct Updates {
    pub state: UpdateState,
}

impl Global for Updates {}

/// The state after a check: a newer release becomes available, unless an update is already
/// under way. Up to date or failed changes nothing.
fn next_state(current: &UpdateState, outcome: &CheckOutcome) -> UpdateState {
    match (current, outcome) {
        (UpdateState::Downloading(v), _) => UpdateState::Downloading(*v),
        (_, CheckOutcome::Newer(release)) => UpdateState::Available(release.clone()),
        (state, _) => state.clone(),
    }
}

/// curl's arguments: fail on an HTTP error, quiet but for errors, follow redirects, 20 s at
/// most, GitHub's JSON, and the status code on a last line of its own.
fn curl_args() -> [&'static str; 8] {
    [
        "-fsSL",
        "--max-time",
        "20",
        "-H",
        "Accept: application/vnd.github+json",
        "-w",
        "\n%{http_code}",
        API_URL,
    ]
}

/// The body from curl's output (`body`, a newline, the status code), given whether curl
/// succeeded: GitHub's non-2xx status is an error naming it; no status (`000`) or a transfer
/// curl gave up on is "offline or unreachable".
fn curl_answer(succeeded: bool, stdout: &str) -> Result<String, String> {
    let offline = || "offline or unreachable".to_string();
    let (body, code) = stdout.rsplit_once('\n').ok_or_else(offline)?;
    let code: u16 = code.trim().parse().map_err(|_| offline())?;
    match code {
        200..=299 if succeeded => Ok(body.to_string()),
        100..=599 if !(200..=299).contains(&code) => Err(format!("GitHub answered {code}")),
        _ => Err(offline()),
    }
}

/// The backstop for curl's own `--max-time 20`.
const CURL_CAP: std::time::Duration = std::time::Duration::from_secs(30);
/// How long a local tool the updater asks (`plutil`, `codesign`, …) may take.
const LOCAL_CAP: std::time::Duration = std::time::Duration::from_secs(10);
/// The backstop for the download's own `--max-time 600` (curl's retries run inside it): never shorter, or fuxx
/// kills curl mid-download (the 10 s `LOCAL_CAP` did, 0.15.0–0.16.1).
const DOWNLOAD_CAP: std::time::Duration = std::time::Duration::from_secs(630);

/// Ask GitHub for the latest release's JSON. Blocks for up to 20 s: call it off the UI thread.
pub fn fetch_latest() -> Result<String, String> {
    let mut curl = std::process::Command::new("/usr/bin/curl");
    curl.args(curl_args());
    let (ok, stdout) = fuxx_base::proc::run_plain(&mut curl, CURL_CAP)
        .ok_or_else(|| "offline or unreachable".to_string())?;
    curl_answer(ok, &stdout)
}

/// A sheet that only informs: its title, its text, and its buttons in order.
#[derive(Clone, Debug, PartialEq)]
struct Sheet {
    title: String,
    detail: Option<String>,
    buttons: Vec<&'static str>,
}

/// The manual check's sheet for what it found; None for a newer release, which gets the
/// update offer (`show_offer`) the button opens.
fn manual_sheet(outcome: &CheckOutcome) -> Option<Sheet> {
    match outcome {
        CheckOutcome::Newer(_) => None,
        CheckOutcome::UpToDate(v) => Some(Sheet {
            title: update_release::up_to_date_title(*v),
            detail: None,
            buttons: vec!["OK"],
        }),
        CheckOutcome::Failed(reason) => Some(Sheet {
            title: update_release::CHECK_FAILED.to_string(),
            detail: Some(reason.clone()),
            buttons: vec!["OK"],
        }),
    }
}

/// Check now: fetch and read the latest release off the UI thread, then on the main thread a
/// newer one becomes `Available` (and the windows redraw). A `manual` check always answers in a
/// sheet on the main fuxx window; an automatic one is silent but for a log line when it fails.
pub fn check(manual: bool, cx: &mut App) {
    let fetch = cx.background_executor().spawn(async {
        let result = fetch_latest().and_then(|json| update_release::parse_latest(&json));
        update_release::check_outcome(result, update_release::current())
    });
    cx.spawn(async move |cx| {
        let outcome = fetch.await;
        cx.update(|cx| found(outcome, manual, cx));
    })
    .detach();
}

/// Act on a check's outcome (main thread).
pub(crate) fn found(outcome: CheckOutcome, manual: bool, cx: &mut App) {
    match &outcome {
        CheckOutcome::Newer(r) => eprintln!("[fuxx] update check: {} is out", r.version),
        CheckOutcome::UpToDate(v) => eprintln!("[fuxx] update check: {v} is the newest"),
        CheckOutcome::Failed(reason) => eprintln!("[fuxx] update check failed: {reason}"),
    }
    let current = cx
        .try_global::<Updates>()
        .map_or(UpdateState::Idle, |u| u.state.clone());
    let next = next_state(&current, &outcome);
    if next != current {
        cx.set_global(Updates { state: next });
        cx.refresh_windows();
    }
    if manual {
        match manual_sheet(&outcome) {
            Some(sheet) => show_sheet(sheet, cx),
            None => crate::with_help_window(cx, |workspace, _, window, cx| {
                show_offer(workspace, window, cx)
            }),
        }
    }
}

/// `sheet` on the main fuxx window.
fn show_sheet(sheet: Sheet, cx: &mut App) {
    crate::with_help_window(cx, move |_, _, window, cx| {
        let answer = window.prompt(
            PromptLevel::Info,
            &sheet.title,
            sheet.detail.as_deref(),
            sheet.buttons.as_slice(),
            cx,
        );
        // Its only button closes it; the answer is waited for and dropped.
        cx.spawn(async move |_, _| {
            answer.await.ok();
        })
        .detach();
    });
}

/// The update offer (`update_release::offer`) as a sheet on `window`, for the release now
/// `Available`; nothing in any other state (so a click while downloading does nothing). Update
/// and Restart installs it; Download from GitHub… opens its page; Later just closes it. Both
/// the Update Available button and fuxx → Check for Updates… show it.
pub fn show_offer(workspace: &Workspace, window: &mut Window, cx: &mut App) {
    let UpdateState::Available(release) = cx
        .try_global::<Updates>()
        .map_or(UpdateState::Idle, |u| u.state.clone())
    else {
        return;
    };
    let offer = update_release::offer(
        &release,
        update_release::current(),
        sessions_restart_ends(workspace),
        can_self_update(&release),
    );
    let answer = window.prompt(
        PromptLevel::Info,
        &offer.title,
        Some(&offer.detail),
        offer.buttons.as_slice(),
        cx,
    );
    cx.spawn(async move |cx| {
        if answer.await.ok() != Some(0) {
            return; // Later, or the sheet went away
        }
        cx.update(|cx| {
            if offer.self_update {
                install(release, cx);
            } else {
                cx.open_url(release_link(&release));
            }
        });
    })
    .detach();
}

/// Whether the sheet's Update and Restart for `release` still applies: it is the release on offer
/// now (`state`). An answer can arrive after a second offer, or once an update is under way.
fn should_install(state: &UpdateState, release: &Release) -> bool {
    matches!(state, UpdateState::Available(offered) if offered.version == release.version)
}

/// The sheet for an update that couldn't be installed: the reason, Open Release Page and OK.
fn install_failed_sheet(reason: String) -> Sheet {
    Sheet {
        title: update_release::INSTALL_FAILED.to_string(),
        detail: Some(reason),
        buttons: vec!["Open Release Page", "OK"],
    }
}

/// The download folder, `~/Library/Caches/fuxx/update/` under `home`.
pub(crate) fn cache_dir(home: &Path) -> PathBuf {
    home.join("Library/Caches/fuxx/update")
}

/// curl's arguments for the download: fail on an HTTP error, follow redirects (GitHub's assets
/// redirect), 10 minutes at most, into `zip`. A failure is tried again up to 3 times, 2 s apart,
/// within those 10 minutes: GitHub's download server sometimes answers 504 for a while, and with
/// `-f` over HTTP/2 curl 8 reports that as error 56, which plain `--retry` doesn't count as
/// transient, hence `--retry-all-errors` (found 2026-11-08, when 0.3.2 → 0.4.0 failed). A
/// half-written zip from a failed try never gets past the checksum. The URL comes after `--url`,
/// so it is never read as an option.
fn download_args(url: &str, zip: &Path) -> [OsString; 12] {
    [
        "-fL".into(),
        "--max-time".into(),
        "600".into(),
        "--retry".into(),
        "3".into(),
        "--retry-delay".into(),
        "2".into(),
        "--retry-all-errors".into(),
        "-o".into(),
        zip.into(),
        "--url".into(),
        url.into(),
    ]
}

/// The digest from `shasum -a 256`'s output (`<hex>  <path>`); empty when it printed none.
fn digest_from_shasum(out: &str) -> String {
    out.split_whitespace().next().unwrap_or("").to_string()
}

/// The `*.app` folders directly in `dir` (not files, not links), sorted; none when `dir` can't
/// be read.
fn apps_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut apps: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "app"))
        .collect();
    apps.sort();
    apps
}

/// How long `program` may run: the download (curl) its own long cap, every local tool `LOCAL_CAP`.
fn cap_for(program: &str) -> std::time::Duration {
    if program == "/usr/bin/curl" {
        DOWNLOAD_CAP
    } else {
        LOCAL_CAP
    }
}

/// Run `program args…` and give its standard output, or None when it couldn't run or failed.
fn output_of(program: &str, args: &[&OsStr]) -> Option<String> {
    let mut command = Command::new(program);
    command.args(args);
    match fuxx_base::proc::run_plain(&mut command, cap_for(program))? {
        (true, out) => Some(out),
        (false, _) => None,
    }
}

/// `key` from `app`'s Info.plist (`plutil -extract <key> raw`), trimmed; empty when unreadable.
fn plist_value(app: &Path, key: &str) -> String {
    let plist = app.join("Contents/Info.plist");
    let args = [
        OsStr::new("-extract"),
        OsStr::new(key),
        OsStr::new("raw"),
        OsStr::new("-o"),
        OsStr::new("-"),
        plist.as_os_str(),
    ];
    output_of("/usr/bin/plutil", &args).map_or_else(String::new, |v| v.trim().to_string())
}

/// What the unpacked zip in `dir` holds, for `update_release::verify`, and its one app if it
/// holds exactly one. The app is read (Info.plist, `codesign --verify --deep --strict`) only then.
fn read_unpacked(dir: &Path) -> (Unpacked, Option<PathBuf>) {
    match apps_in(dir).as_slice() {
        [app] => {
            let verify = ["--verify", "--deep", "--strict"].map(OsStr::new);
            let signature_ok = output_of(
                "/usr/bin/codesign",
                &[&verify[..], &[app.as_os_str()]].concat(),
            )
            .is_some();
            let unpacked = Unpacked {
                bundle_id: plist_value(app, "CFBundleIdentifier"),
                version: plist_value(app, "CFBundleShortVersionString"),
                signature_ok,
                apps: 1,
                app_name: app
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
            };
            (unpacked, Some(app.clone()))
        }
        apps => {
            let unpacked = Unpacked {
                bundle_id: String::new(),
                version: String::new(),
                signature_ok: false,
                apps: apps.len(),
                app_name: String::new(),
            };
            (unpacked, None)
        }
    }
}

/// Download the release `version`'s zip from `url` into `cache` (emptied first), and check it
/// against its digest `sha256` and `update_release::verify`. Ok is the unpacked app, ready to
/// swap in; Err is the reason for the error sheet. Nothing outside `cache` is touched. Blocks
/// (the download may take up to 10 minutes): call it off the UI thread.
fn download_and_check(
    version: Version,
    url: &str,
    sha256: &str,
    cache: &Path,
) -> Result<PathBuf, String> {
    // Emptied first, so nothing from an earlier try is checked or swapped in.
    if cache.exists() {
        std::fs::remove_dir_all(cache).map_err(|_| update_release::CACHE_FAILED)?;
    }
    std::fs::create_dir_all(cache).map_err(|_| update_release::CACHE_FAILED)?;
    let zip = cache.join(format!("fuxx-{version}.zip"));
    let args = download_args(url, &zip);
    let args: Vec<&OsStr> = args.iter().map(OsString::as_os_str).collect();
    output_of("/usr/bin/curl", &args).ok_or(update_release::DOWNLOAD_FAILED)?;
    let actual = output_of(
        "/usr/bin/shasum",
        &[OsStr::new("-a"), OsStr::new("256"), zip.as_os_str()],
    )
    .map_or_else(String::new, |out| digest_from_shasum(&out));
    // A damaged download isn't even unpacked.
    if !update_release::checksum_matches(sha256, &actual) {
        return Err("the download is damaged (checksum)".into());
    }
    let unpacked = cache.join("unpacked");
    let ditto = [
        OsStr::new("-x"),
        OsStr::new("-k"),
        zip.as_os_str(),
        unpacked.as_os_str(),
    ];
    let (facts, app) = match output_of("/usr/bin/ditto", &ditto) {
        Some(_) => read_unpacked(&unpacked),
        // It didn't unpack: count it as holding no app.
        None => (
            Unpacked {
                bundle_id: String::new(),
                version: String::new(),
                signature_ok: false,
                apps: 0,
                app_name: String::new(),
            },
            None,
        ),
    };
    update_release::verify(version, sha256, &actual, &facts)?;
    app.ok_or_else(|| format!("the zip holds {} apps", facts.apps))
}

/// Write the swap script (`update_release::swap_script`, for this process) into `cache`, and
/// start it detached with `/bin/sh`: its own session, stdin and output on `/dev/null`, no other
/// file descriptors. It does the swap once fuxx has quit.
fn start_swap(cache: &Path, app: &Path, new_app: &Path) -> Result<(), String> {
    let script = cache.join("swap.sh");
    let text = update_release::swap_script(std::process::id(), app, new_app, "/usr/bin/open");
    std::fs::write(&script, text).map_err(|_| update_release::SWAP_FAILED)?;
    let script = script.to_str().ok_or(update_release::SWAP_FAILED)?;
    fuxx_term::daemon_client::spawn_detached(
        Path::new("/bin/sh"),
        &[script],
        Path::new("/dev/null"),
        &[],
    )
    .map_err(|_| update_release::SWAP_FAILED)?;
    Ok(())
}

/// Update and Restart: install `release` if it is still the one on offer (`should_install`;
/// else nothing). The button reads "Downloading v0.3.2…" while, off the UI thread, the zip is
/// downloaded and checked (`download_and_check`) and the swap script started; then fuxx quits
/// and the script reopens it. When anything fails the installed fuxx is untouched: the release
/// is on offer again and a sheet says why (`install_failed`).
pub fn install(release: Release, cx: &mut App) {
    let state = cx
        .try_global::<Updates>()
        .map_or(UpdateState::Idle, |u| u.state.clone());
    if !should_install(&state, &release) {
        return;
    }
    let app = running_update_app();
    let zip = release
        .zip
        .clone()
        .and_then(|zip| Some((zip.url, zip.sha256?)));
    let home = fuxx_base::paths::home();
    let (Some(app), Some((url, sha256)), Some(home)) = (app, zip, home) else {
        install_failed(release, update_release::CANT_UPDATE_HERE.into(), cx);
        return;
    };
    eprintln!("[fuxx] updating to {}", release.version);
    cx.set_global(Updates {
        state: UpdateState::Downloading(release.version),
    });
    cx.refresh_windows();
    let version = release.version;
    let work = cx.background_executor().spawn(async move {
        let cache = cache_dir(&home);
        let new_app = download_and_check(version, &url, &sha256, &cache)?;
        start_swap(&cache, &app, &new_app)
    });
    cx.spawn(async move |cx| {
        let result = work.await;
        cx.update(|cx| match result {
            Ok(()) => {
                eprintln!("[fuxx] update to {version} checked: quitting for the swap");
                cx.quit();
            }
            Err(reason) => install_failed(release, reason, cx),
        });
    })
    .detach();
}

/// The update didn't install (`reason`): `release` is on offer again (the button back to Update
/// Available), and the error sheet goes on the main fuxx window. Open Release Page opens its
/// page (`release_link`); OK closes it.
fn install_failed(release: Release, reason: String, cx: &mut App) {
    eprintln!("[fuxx] the update couldn't be installed: {reason}");
    cx.set_global(Updates {
        state: UpdateState::Available(release.clone()),
    });
    cx.refresh_windows();
    let sheet = install_failed_sheet(reason);
    crate::with_help_window(cx, move |_, _, window, cx| {
        let answer = window.prompt(
            PromptLevel::Warning,
            &sheet.title,
            sheet.detail.as_deref(),
            sheet.buttons.as_slice(),
            cx,
        );
        cx.spawn(async move |_, cx| {
            if answer.await.ok() == Some(0) {
                cx.update(|cx| cx.open_url(release_link(&release)));
            }
        })
        .detach();
    });
}

/// Once the window has opened, delete the app the last update replaced (`<app>.previous`, kept
/// beside `app` until the new fuxx has shown it starts). Nothing when there is none; a failure is only logged.
pub fn clean_previous(app: &Path) {
    let previous = update_release::previous_app(app);
    let Ok(meta) = previous.symlink_metadata() else {
        return;
    };
    let removed = if meta.is_dir() {
        std::fs::remove_dir_all(&previous)
    } else {
        std::fs::remove_file(&previous)
    };
    match removed {
        Ok(()) => eprintln!("[fuxx] removed {}", previous.display()),
        Err(err) => eprintln!("[fuxx] couldn't remove {}: {err}", previous.display()),
    }
}

/// The automatic checks, for a bundled fuxx only (never `cargo run`, the ui-shots or tests):
/// the first after `FIRST_CHECK`, then every `EVERY`, each only while `check-updates` is on
/// (read again each time, so turning it off in Preferences stops them).
pub fn start_schedule(cx: &mut App) {
    if !fuxx_ui::platform::native_notify::is_bundled() {
        return;
    }
    let executor = cx.background_executor().clone();
    cx.spawn(async move |cx| {
        executor.timer(FIRST_CHECK).await;
        loop {
            cx.update(|cx| {
                let on = cx
                    .try_global::<crate::appearance::Appearance>()
                    .is_some_and(|a| a.check_updates);
                if on {
                    check(false, cx);
                }
            });
            executor.timer(EVERY).await;
        }
    })
    .detach();
}

#[cfg(test)]
#[path = "updater_tests.rs"]
mod tests;
