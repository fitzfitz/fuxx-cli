use super::*;
use crate::update_release::{CheckOutcome, Release, Version};

fn release(v: Version, page: &str) -> Release {
    Release {
        version: v,
        page_url: page.into(),
        notes: String::new(),
        zip: None,
    }
}

#[test]
fn reads_curls_answer_by_its_status() {
    assert_eq!(curl_answer(true, "{\"a\":1}\n200"), Ok("{\"a\":1}".into()));
    assert_eq!(
        curl_answer(false, "\n403"),
        Err("GitHub answered 403".into())
    );
    assert_eq!(
        curl_answer(false, "\n404"),
        Err("GitHub answered 404".into())
    );
    // No answer at all: curl couldn't connect (or timed out first).
    for out in ["\n000", "", "junk"] {
        assert_eq!(
            curl_answer(false, out),
            Err("offline or unreachable".into()),
            "{out:?}"
        );
    }
    // A 200 that curl gave up on part-way (the 20 s limit) isn't an answer.
    assert_eq!(
        curl_answer(false, "{\"a\"\n200"),
        Err("offline or unreachable".into())
    );
}

#[test]
fn a_newer_release_becomes_available_unless_downloading() {
    let r = release(Version(9, 0, 0), "p");
    let newer = CheckOutcome::Newer(r.clone());
    assert_eq!(
        next_state(&UpdateState::Idle, &newer),
        UpdateState::Available(r.clone())
    );
    let older = release(Version(8, 0, 0), "p");
    assert_eq!(
        next_state(&UpdateState::Available(older), &newer),
        UpdateState::Available(r.clone())
    );
    let downloading = UpdateState::Downloading(Version(8, 0, 0));
    assert_eq!(next_state(&downloading, &newer), downloading);
    // Up to date or failed: what was known stays.
    for outcome in [
        CheckOutcome::UpToDate(Version(0, 3, 0)),
        CheckOutcome::Failed("offline or unreachable".into()),
    ] {
        assert_eq!(next_state(&UpdateState::Idle, &outcome), UpdateState::Idle);
        assert_eq!(
            next_state(&UpdateState::Available(r.clone()), &outcome),
            UpdateState::Available(r.clone())
        );
    }
}

#[test]
fn the_manual_checks_sheets() {
    // A newer release answers with the update offer (`show_offer`), not a sheet of its own.
    let page = "https://github.com/fitzfitz/fuxx-cli/releases/tag/v0.3.1";
    assert_eq!(
        manual_sheet(&CheckOutcome::Newer(release(Version(0, 3, 1), page))),
        None
    );
    assert_eq!(
        manual_sheet(&CheckOutcome::UpToDate(Version(0, 3, 0))),
        Some(Sheet {
            title: "fuxx 0.3.0 is the newest version.".into(),
            detail: None,
            buttons: vec!["OK"],
        })
    );
    assert_eq!(
        manual_sheet(&CheckOutcome::Failed("GitHub answered 403".into())),
        Some(Sheet {
            title: "Couldn't check for updates".into(),
            detail: Some("GitHub answered 403".into()),
            buttons: vec!["OK"],
        })
    );
}

#[test]
fn opens_only_fuxxs_own_release_pages() {
    let good = "https://github.com/fitzfitz/fuxx-cli/releases/tag/v0.3.1";
    assert_eq!(release_link(&release(Version(0, 3, 1), good)), good);
    for bad in [
        "",
        "javascript:alert(1)",
        "https://evil.example/fitzfitz/fuxx-cli/releases",
        "http://github.com/fitzfitz/fuxx-cli/releases/tag/v0.3.1",
        "https://github.com/fitzfitz/fuxx-cli-evil/releases",
        "https://github.com/other/fuxx-cli/releases/tag/v0.3.1",
    ] {
        assert_eq!(
            release_link(&release(Version(0, 3, 1), bad)),
            RELEASES_PAGE,
            "{bad:?}"
        );
    }
}

#[test]
fn updates_itself_only_in_a_writable_fuxx_app() {
    use std::path::{Path, PathBuf};
    let yes = |_: &Path| true;
    let no = |_: &Path| false;
    let exe = Path::new("/Users/me/Applications/fuxx.app/Contents/MacOS/fuxx");
    assert_eq!(
        self_update_target(exe, yes),
        Some(PathBuf::from("/Users/me/Applications/fuxx.app"))
    );
    // It is the app's folder (where `fuxx.app.previous` goes) that must be writable.
    let asked = std::cell::RefCell::new(Vec::new());
    self_update_target(exe, |p: &Path| {
        asked.borrow_mut().push(p.to_path_buf());
        true
    });
    assert_eq!(*asked.borrow(), [PathBuf::from("/Users/me/Applications")]);
    assert_eq!(self_update_target(exe, no), None);
    for exe in [
        "/Volumes/fuxx 0.3.0/fuxx.app/Contents/MacOS/fuxx",
        "/private/var/folders/x1/T/AppTranslocation/ABCD-1234/d/fuxx.app/Contents/MacOS/fuxx",
        "/Users/me/code/fuxx-cli/target/debug/fuxx",
        "/Applications/Other.app/Contents/MacOS/fuxx",
        "/Applications/fuxx.app/Contents/Resources/fuxx",
        "fuxx",
    ] {
        assert_eq!(self_update_target(Path::new(exe), yes), None, "{exe}");
    }
}

#[test]
fn offer_and_install_share_the_utf8_app_condition() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    let yes = |_: &Path| true;
    let ok = Path::new("/Users/me/Applications/fuxx.app/Contents/MacOS/fuxx");
    assert_eq!(
        update_app_for(ok, yes),
        Some(PathBuf::from("/Users/me/Applications/fuxx.app"))
    );
    let mut bytes = b"/Users/m\xFFe/fuxx.app/Contents/MacOS/fuxx".to_vec();
    bytes.shrink_to_fit();
    let bad = Path::new(OsStr::from_bytes(&bytes));
    assert!(self_update_target(bad, yes).is_some());
    assert_eq!(update_app_for(bad, yes), None);
}

#[test]
fn installs_only_a_release_with_a_checked_zip() {
    let mut r = release(Version(0, 3, 1), "p");
    assert!(!installable(&r), "no zip");
    r.zip = Some(update_release::Asset {
        url: "https://x/fuxx-0.3.1.zip".into(),
        sha256: None,
    });
    assert!(!installable(&r), "no digest");
    r.zip = Some(update_release::Asset {
        url: "https://x/fuxx-0.3.1.zip".into(),
        sha256: Some("ab".repeat(32)),
    });
    assert!(installable(&r));
}

#[test]
fn restarting_ends_the_sessions_the_background_service_doesnt_hold() {
    // The service holds them: the new fuxx reattaches.
    assert_eq!(ending_sessions(true, 4), 0);
    // Off (persistence off, or the service failed to start), still starting, or lost: the
    // sessions running here end.
    assert_eq!(ending_sessions(false, 4), 4);
    assert_eq!(ending_sessions(false, 0), 0);
}

#[test]
fn installs_only_the_release_still_on_offer() {
    let r = release(Version(0, 3, 1), "p");
    assert!(should_install(&UpdateState::Available(r.clone()), &r));
    // A second offer of another version came first: this answer is stale.
    let other = release(Version(0, 3, 2), "p");
    assert!(!should_install(&UpdateState::Available(other), &r));
    // Already downloading (a second sheet answered), or nothing on offer.
    assert!(!should_install(&UpdateState::Downloading(r.version), &r));
    assert!(!should_install(&UpdateState::Idle, &r));
}

#[test]
fn the_install_failed_sheet() {
    assert_eq!(
        install_failed_sheet("the zip holds 2 apps".into()),
        Sheet {
            title: "The update couldn't be installed".into(),
            detail: Some("the zip holds 2 apps".into()),
            buttons: vec!["Open Release Page", "OK"],
        }
    );
}

#[test]
fn downloads_into_the_cache_with_curl() {
    use std::path::Path;
    assert_eq!(
        cache_dir(Path::new("/Users/me")),
        Path::new("/Users/me/Library/Caches/fuxx/update")
    );
    let zip = Path::new("/c/fuxx-0.3.1.zip");
    assert_eq!(
        download_args("https://x/fuxx-0.3.1.zip", zip),
        [
            "-fL",
            "--max-time",
            "600",
            "--retry",
            "3",
            "--retry-delay",
            "2",
            "--retry-all-errors",
            "-o",
            "/c/fuxx-0.3.1.zip",
            "--url",
            "https://x/fuxx-0.3.1.zip",
        ]
        .map(std::ffi::OsString::from)
    );
}

#[test]
fn reads_the_digest_shasum_prints() {
    let hex = "ab".repeat(32);
    assert_eq!(digest_from_shasum(&format!("{hex}  /c/My Zip.zip\n")), hex);
    assert_eq!(digest_from_shasum(""), "");
}

/// A fresh folder for one test.
fn temp(name: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(&format!("fuxx-updater-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn counts_the_apps_the_zip_held() {
    let dir = temp("count");
    assert_eq!(apps_in(&dir), Vec::<PathBuf>::new());
    std::fs::create_dir(dir.join("fuxx.app")).unwrap();
    std::fs::write(dir.join("readme.txt"), "x").unwrap();
    std::fs::create_dir(dir.join("__MACOSX")).unwrap();
    assert_eq!(apps_in(&dir), vec![dir.join("fuxx.app")]);
    std::fs::create_dir(dir.join("Other.app")).unwrap();
    assert_eq!(apps_in(&dir).len(), 2);
    // A missing folder (the zip didn't unpack) holds none.
    assert!(apps_in(&dir.join("nope")).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn reads_the_one_apps_name() {
    let dir = temp("unpacked");
    let (u, app) = read_unpacked(&dir);
    assert_eq!((u.apps, u.app_name.as_str(), app), (0, "", None));
    // Not a real app: no Info.plist to read, no signature.
    std::fs::create_dir(dir.join("Other.app")).unwrap();
    let (u, app) = read_unpacked(&dir);
    assert_eq!(u.apps, 1);
    assert_eq!(u.app_name, "Other.app");
    assert_eq!(u.bundle_id, "");
    assert!(!u.signature_ok);
    assert_eq!(app, Some(dir.join("Other.app")));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn launch_removes_the_previous_app_only() {
    let dir = temp("previous");
    let app = dir.join("x.app");
    std::fs::create_dir_all(app.join("Contents")).unwrap();
    std::fs::create_dir_all(dir.join("x.app.previous").join("Contents")).unwrap();
    clean_previous(&app);
    assert!(app.join("Contents").is_dir());
    assert!(!dir.join("x.app.previous").exists());
    // Nothing to remove: nothing happens.
    clean_previous(&app);
    assert!(app.join("Contents").is_dir());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_button_reads_by_the_state() {
    let v = Version(0, 3, 2);
    let r = release(v, "p");
    assert_eq!(button(&UpdateState::Idle, true), None);
    assert_eq!(button(&UpdateState::Idle, false), None);
    // Room for it: the version it will update to, as its own (fainter) part.
    let wide = button(&UpdateState::Available(r.clone()), true).unwrap();
    assert_eq!(
        wide,
        UpdateButton {
            words: "Update Available".into(),
            version: Some(" \u{b7} v0.3.2".into()),
            clickable: true,
        }
    );
    assert_eq!(wide.text(), "Update Available \u{b7} v0.3.2");
    // Too narrow: the version goes first; "Update Available" always shows.
    let narrow = button(&UpdateState::Available(r), false).unwrap();
    assert_eq!(narrow.words, "Update Available");
    assert_eq!(narrow.version, None);
    assert_eq!(narrow.text(), "Update Available");
    assert!(narrow.clickable);
    // Downloading: the version in the words, no clicks.
    let down = button(&UpdateState::Downloading(v), true).unwrap();
    assert_eq!(down.text(), "Downloading v0.3.2\u{2026}");
    assert_eq!(down.version, None);
    assert!(!down.clickable);
    let down_narrow = button(&UpdateState::Downloading(v), false).unwrap();
    assert_eq!(down_narrow.text(), "Downloading\u{2026}");
    assert!(!down_narrow.clickable);
}

#[test]
fn asks_githubs_api_for_the_latest_release() {
    assert_eq!(
        API_URL,
        "https://api.github.com/repos/fitzfitz/fuxx-cli/releases/latest"
    );
    assert_eq!(
        RELEASES_PAGE,
        "https://github.com/fitzfitz/fuxx-cli/releases/latest"
    );
    assert_eq!(FIRST_CHECK, std::time::Duration::from_secs(10));
    assert_eq!(EVERY, std::time::Duration::from_secs(24 * 60 * 60));
    assert_eq!(
        curl_args(),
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
    );
}

/// The update download ran under the 10 s cap meant for local tools, so fuxx killed curl after 10 s and any zip
/// slower than that never arrived ("the download failed", 0.16.0 → 0.16.1, 2026-12-14). curl must outlive its own
/// `--max-time`, so its retries get their turn.
#[test]
fn the_download_outlives_curls_own_limit() {
    let args = download_args("https://x/fuxx.zip", std::path::Path::new("/c/fuxx.zip"));
    let at = args
        .iter()
        .position(|a| a == "--max-time")
        .expect("curl has a limit");
    let curl_limit: u64 = args[at + 1]
        .to_str()
        .and_then(|s| s.parse().ok())
        .expect("seconds");
    assert!(cap_for("/usr/bin/curl") > std::time::Duration::from_secs(curl_limit));
    assert_eq!(cap_for("/usr/bin/plutil"), LOCAL_CAP);
    assert_eq!(cap_for("/usr/bin/codesign"), LOCAL_CAP);
}
