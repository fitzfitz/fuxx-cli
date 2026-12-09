//! The app's own sources make test and scene folders through `fuxx_base::test_temp::dir`
//! (moved out of test_temp's tests in Arch 1: it scans this crate, not fuxx-base).

/// Test scratch goes through `dir` so it is removed with the run; these are the only
/// places that may name the system temp folder.
#[test]
fn tests_make_their_folders_in_the_run_folder() {
    const ALLOWED: &[&str] = &[
        // This scan itself names `temp_dir()` (moved here from fuxx-base's test_temp in Arch 1).
        "src/test_temp_scan.rs", // (its `_tests.rs` file is checked as this name)
        // A screenshot's default spot, and its parse test.
        "src/workspace_browser.rs",
        // The browser probe's screenshot, kept for a person to look at.
        "src/browser/probe.rs",
        // Paths only: nothing is made there.
        "src/edit_ledger.rs",
        "src/workspace_api.rs",
        "src/workspace.rs",
        "src/ui_shots/agent.rs",
    ];
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut stray = Vec::new();
    let mut stack = vec![src.clone()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let rel = format!("src/{}", path.strip_prefix(&src).unwrap().display());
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
    assert!(
        stray.is_empty(),
        "use fuxx_base::test_temp::dir: {stray:#?}"
    );
}
