use std::fs;
use std::path::{Path, PathBuf};

use fuxx_git::worktrees::Worktree;

use super::*;

/// A fresh fake home for one test.
fn home(name: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(&format!("storage-places-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("home");
    dir
}

fn make(home: &Path, rel: &str) -> PathBuf {
    let path = home.join(rel);
    fs::create_dir_all(&path).expect("mkdir");
    path
}

fn paths_of(places: &[(FuxxPlace, Vec<PathBuf>)], place: FuxxPlace) -> Vec<PathBuf> {
    let found = places.iter().find(|(p, _)| *p == place);
    let mut paths = found.map(|(_, paths)| paths.clone()).unwrap_or_default();
    paths.sort();
    paths
}

#[test]
fn fuxx_places_name_each_folder() {
    let h = home("fuxx");
    let tmp = make(&h, "Library/Caches/fuxx/tmp");
    let tmp_dev = make(&h, "Library/Caches/fuxx/tmp-dev");
    let update = make(&h, "Library/Caches/fuxx/update");
    let webkit_cache = make(&h, "Library/Caches/fuxx/WebKit");
    let font = h.join("Library/Caches/fuxx/Font.ttf");
    fs::write(&font, "f").expect("font");
    let plugins = make(&h, "Library/Application Support/fuxx/plugins");
    let plugin_data = make(&h, "Library/Application Support/fuxx/plugin-data");
    let sessions = h.join("Library/Application Support/fuxx/sessions.json");
    fs::write(&sessions, "{}").expect("sessions");
    let webkit = make(&h, "Library/WebKit/io.github.fitzfitz.fuxx");
    let webkit_bare = make(&h, "Library/WebKit/fuxx");
    let bundle_cache = make(&h, "Library/Caches/io.github.fitzfitz.fuxx");
    make(&h, "Library/HTTPStorages");
    let cookies = h.join("Library/HTTPStorages/io.github.fitzfitz.fuxx.binarycookies");
    fs::write(&cookies, "c").expect("cookies");
    let bare_cookies = h.join("Library/HTTPStorages/fuxx.binarycookies");
    fs::write(&bare_cookies, "c").expect("cookies");
    fs::write(h.join("Library/HTTPStorages/fuxxother.binarycookies"), "c").expect("another app's");
    let logs = make(&h, "Library/Logs/fuxx");

    let places = fuxx_places(&h, false);
    let order: Vec<FuxxPlace> = places.iter().map(|(p, _)| *p).collect();
    assert_eq!(order, FuxxPlace::ALL);
    assert_eq!(
        paths_of(&places, FuxxPlace::TempFiles),
        std::slice::from_ref(&tmp)
    );
    assert_eq!(paths_of(&places, FuxxPlace::Updates), [update]);
    assert_eq!(
        paths_of(&places, FuxxPlace::Plugins),
        [plugin_data, plugins]
    );
    let mut browser = vec![
        webkit_cache,
        bundle_cache,
        cookies,
        bare_cookies,
        webkit_bare,
        webkit,
    ];
    browser.sort();
    assert_eq!(paths_of(&places, FuxxPlace::BrowserData), browser);
    assert_eq!(paths_of(&places, FuxxPlace::Logs), [logs]);
    let mut other = vec![font, sessions, tmp_dev.clone()];
    other.sort();
    assert_eq!(
        paths_of(&places, FuxxPlace::Other),
        other,
        "the other build's temp folder too"
    );

    let dev = fuxx_places(&h, true);
    assert_eq!(paths_of(&dev, FuxxPlace::TempFiles), [tmp_dev]);
    assert!(paths_of(&dev, FuxxPlace::Other).contains(&tmp));
}

#[test]
fn fuxx_places_labels() {
    let labels: Vec<&str> = FuxxPlace::ALL.iter().map(|p| p.label()).collect();
    assert_eq!(
        labels,
        [
            "Temp files",
            "Downloaded updates",
            "Plugins",
            "Browser data",
            "Logs",
            "Fonts and settings"
        ]
    );
}

#[test]
fn agent_places_only_existing() {
    let h = home("only");
    let claude = make(&h, ".claude");
    let rows = agent_places(&h, &[]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Claude");
    // Kept by its real path (the temp folder sits behind a link on macOS).
    let claude = std::fs::canonicalize(claude).unwrap();
    assert_eq!(rows[0].places, [("~/.claude".to_string(), claude)]);
}

#[test]
fn gemini_and_agy_share_one_row() {
    let h = home("gemini");
    make(&h, ".gemini");
    let rows = agent_places(&h, &[]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "Gemini and Antigravity");
    assert_eq!(rows[0].agents, ["gemini", "agy"]);
}

#[test]
fn opencode_three_folders() {
    let h = home("opencode");
    for rel in [
        ".local/share/opencode",
        ".config/opencode",
        ".cache/opencode",
    ] {
        make(&h, rel);
    }
    let rows = agent_places(&h, &[]);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].name, "opencode");
    assert_eq!(rows[0].places.len(), 3);
}

#[test]
fn an_account_joins_its_agent() {
    let h = home("account");
    make(&h, ".claude");
    let work = make(&h, ".config/fuxx/accounts/claude/work");
    let accounts = [("claude".to_string(), "Work".to_string(), work.clone())];
    let rows = agent_places(&h, &accounts);
    assert_eq!(rows.len(), 1);
    let work = std::fs::canonicalize(work).unwrap();
    assert_eq!(rows[0].places[1], ("Work".to_string(), work));
}

/// An account folder that is a link to the agent's own folder isn't counted twice.
#[test]
fn a_folder_is_counted_once() {
    let h = home("once");
    let claude = make(&h, ".claude");
    let link = h.join("link");
    std::os::unix::fs::symlink(&claude, &link).expect("link");
    let accounts = [("claude".to_string(), "Linked".to_string(), link)];
    let rows = agent_places(&h, &accounts);
    assert_eq!(rows[0].places.len(), 1);
}

#[test]
fn projects_group_by_top_level() {
    let known = [
        PathBuf::from("/r/a"),
        PathBuf::from("/r/b"),
        PathBuf::from("/x"),
    ];
    let top_of = |p: &Path| p.starts_with("/r").then(|| PathBuf::from("/r"));
    let found = projects(&known, top_of, |_| Vec::new(), &[]);
    let roots: Vec<&Path> = found.iter().map(|p| p.root.as_path()).collect();
    assert_eq!(roots, [Path::new("/r"), Path::new("/x")]);
}

/// Claude's sessions are found by exact path: a sibling with a longer name isn't mixed in.
#[test]
fn claude_sessions_are_exact_paths() {
    let h = home("claude-exact");
    let claude = make(&h, ".claude");
    let r = h.join("r");
    let r_a = r.join("a");
    let wt = h.join("wt");
    let folder = |p: &Path| fuxx_agent::providers::claude::project_folder(&claude, p);
    for p in [&r, &r_a, &h.join("r-old"), &wt] {
        fs::create_dir_all(folder(p)).expect("claude folder");
    }
    let known = [r_a.clone()];
    let top = r.clone();
    let worktrees = |_: &Path| {
        vec![Worktree {
            path: wt.clone(),
            branch: Some("wt".into()),
        }]
    };
    let found = projects(
        &known,
        |_| Some(top.clone()),
        worktrees,
        std::slice::from_ref(&claude),
    );
    assert_eq!(found.len(), 1);
    let mut want = vec![folder(&r), folder(&r_a), folder(&wt)];
    want.sort();
    let mut got = found[0].claude.clone();
    got.sort();
    assert_eq!(got, want);
    assert_eq!(found[0].worktrees.len(), 1);
}

/// An agent folder that is a link (a dotfiles manager's) is measured where it points; its label
/// stays as you know it.
#[test]
fn a_linked_agent_folder_is_measured_where_it_points() {
    let h = home("linked");
    let real = make(&h, "dotfiles/claude");
    std::os::unix::fs::symlink(&real, h.join(".claude")).expect("link");
    let rows = agent_places(&h, &[]);
    assert_eq!(rows[0].places[0].0, "~/.claude");
    assert_eq!(rows[0].places[0].1, fs::canonicalize(&real).expect("real"));
}

/// `/w/b.c` and `/w/b-c` share Claude's folder name: it's counted once, under the first, and
/// marked shared.
#[test]
fn a_shared_claude_folder_is_counted_once() {
    let h = home("claude-shared");
    let claude = make(&h, ".claude");
    let (dot, dash) = (h.join("w/b.c"), h.join("w/b-c"));
    let folder = fuxx_agent::providers::claude::project_folder(&claude, &dot);
    fs::create_dir_all(&folder).expect("claude folder");
    let known = [dot.clone(), dash.clone()];
    let found = projects(
        &known,
        |_| None,
        |_| Vec::new(),
        std::slice::from_ref(&claude),
    );
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].claude, [folder]);
    assert!(found[0].claude_shared);
    assert!(found[1].claude.is_empty());
}
