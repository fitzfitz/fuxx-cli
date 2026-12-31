//! The app's own sources make test and scene folders through `fuxx_base::test_temp::dir`
//! (moved out of test_temp's tests in Arch 1: it scans this crate, not fuxx-base), and so does the
//! terminal core (`crates/fuxx-term`, Arch 2b).

/// Test scratch goes through `dir` so it is removed with the run; these are the only
/// places that may name the system temp folder.
#[test]
fn tests_make_their_folders_in_the_run_folder() {
    const ALLOWED: &[&str] = &[
        // This scan itself names `temp_dir()` (moved here from fuxx-base's test_temp in Arch 1).
        "src/test_temp_scan.rs", // (its `_tests.rs` file is checked as this name)
        // A screenshot's default spot, and its parse test.
        "src/browser_host/commands/run.rs",
        "fuxx-browser/src/command.rs",
        // The browser self-test's pictures, kept for a person to look at, and its page on disk.
        "fuxx-browser-ui/src/window/probe/mod.rs",
        "fuxx-browser-ui/src/window/probe/bar.rs",
        // The pane browser's self-test's folders, removed at once.
        "src/browser_host/probe/chromium.rs",
        "src/browser_host/probe/pick.rs",
        // An updater runs there, away from any project's settings.
        "src/agent_updates/host.rs",
        // Paths only: nothing is made there.
        "src/edit_ledger.rs",
        "src/workspace_api.rs",
        "src/workspace.rs",
        "src/ui_shots/agent.rs",
    ];
    let mut stray = Vec::new();
    for (label, src) in roots() {
        let mut stack = vec![src.clone()];
        while let Some(d) = stack.pop() {
            for entry in std::fs::read_dir(&d).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let rel = format!("{label}/{}", path.strip_prefix(&src).unwrap().display());
                // A file's tests moved beside it (`x_tests.rs`, Arch 1) are allowed with it.
                let base = rel
                    .strip_suffix("_tests.rs")
                    .map_or_else(|| rel.clone(), |stem| format!("{stem}.rs"));
                if !rel.ends_with(".rs") || ALLOWED.contains(&base.as_str()) {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                for (i, line) in text.lines().enumerate() {
                    // The app's own pasted-image folder (a scene checks a paste lands there).
                    let pasted = line.contains("PASTED_DIR") || line.contains("\"fuxx-images\"");
                    if line.contains("temp_dir()") && !pasted {
                        stray.push(format!("{rel}:{}", i + 1));
                    }
                }
            }
        }
    }
    assert!(
        stray.is_empty(),
        "use fuxx_base::test_temp::dir: {stray:#?}"
    );
}

/// The source folders scanned, each with the label its paths start with: the app's (`src/…`, as
/// `ALLOWED` names them), the terminal core's (Arch 2b), the agent core's (Arch 2c) and the browser's
/// (Arch 4a): their tests moved there.
fn roots() -> Vec<(&'static str, std::path::PathBuf)> {
    let app = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    vec![
        ("src", app.join("src")),
        ("fuxx-term/src", app.join("../fuxx-term/src")),
        ("fuxx-agent/src", app.join("../fuxx-agent/src")),
        ("fuxx-browser/src", app.join("../fuxx-browser/src")),
        ("fuxx-browser-ui/src", app.join("../fuxx-browser-ui/src")),
    ]
}

/// Arch 2b: the terminal core's tests left the app for `crates/fuxx-term`; the scan follows them.
#[test]
fn the_scan_covers_the_terminal_core() {
    let roots = roots();
    let term = roots
        .iter()
        .find(|(label, _)| *label == "fuxx-term/src")
        .map(|(_, path)| path.join("pty.rs"));
    assert!(term.is_some_and(|p| p.is_file()), "{roots:?}");
}

/// Arch 2c: the agent core's tests left the app for `crates/fuxx-agent`; the scan follows them too.
#[test]
fn the_scan_covers_the_agent_core() {
    let roots = roots();
    let agent = roots
        .iter()
        .find(|(label, _)| *label == "fuxx-agent/src")
        .map(|(_, path)| path.join("agent_process.rs"));
    assert!(agent.is_some_and(|p| p.is_file()), "{roots:?}");
}

/// Arch 4a: the browser's tests left the app for its two crates; the scan follows them too.
#[test]
fn the_scan_covers_the_browser() {
    let roots = roots();
    for (label, file) in [
        ("fuxx-browser/src", "command.rs"),
        ("fuxx-browser-ui/src", "window/mod.rs"),
    ] {
        let found = roots.iter().find(|(l, _)| *l == label);
        assert!(
            found.is_some_and(|(_, path)| path.join(file).is_file()),
            "{label}: {roots:?}"
        );
    }
}
