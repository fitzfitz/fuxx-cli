use super::*;

/// A pid that just ended: a child that exited and was reaped.
fn dead_pid() -> i32 {
    let mut child = std::process::Command::new("/usr/bin/true").spawn().unwrap();
    child.wait().unwrap();
    child.id() as i32
}

#[test]
fn a_test_folder_is_inside_this_runs_folder() {
    let path = dir("fuxx-test-temp-here");
    let run = std::env::temp_dir()
        .join(PARENT)
        .join(std::process::id().to_string());
    assert_eq!(path, run.join("fuxx-test-temp-here"));
    assert!(run.is_dir(), "the run's folder is made on first use");
}

#[test]
fn a_dead_runs_folder_is_swept_and_a_live_ones_kept() {
    let parent = dir("fuxx-test-temp-sweep");
    let mut live = std::process::Command::new("/bin/sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let dead = parent.join(dead_pid().to_string());
    let kept = parent.join(live.id().to_string());
    let other = parent.join("not-a-pid");
    for d in [&dead, &kept, &other] {
        std::fs::create_dir_all(d.join("inside")).unwrap();
    }
    sweep(&parent);
    let _ = live.kill();
    let _ = live.wait();
    assert!(!dead.exists(), "a dead run's folder goes");
    assert!(kept.exists(), "a live run's folder stays");
    assert!(other.exists(), "a folder not named by a pid stays");
}

#[test]
fn a_scene_folder_is_the_same_each_time_made_empty_and_refused_while_held() {
    let shots = dir("fuxx-test-temp-shots");
    // A fixed value, not the process's: the same folder every run.
    let name = format!("{:08x}", fnv1a("scene"));
    assert_eq!(name, "2063cb13");
    assert_ne!(name, format!("{:08x}", fnv1a("scene-2")));
    // A killed run's leftover is cleared when the scene's folder is claimed.
    std::fs::create_dir_all(shots.join(&name).join("inside")).unwrap();
    let claimed = claim(&shots, "scene").expect("a free folder");
    assert_eq!(claimed.0, shots.join(&name));
    assert!(claimed.0.is_dir() && !claimed.0.join("inside").exists());
    // Held (by this claim's lock): refused, and the folder left alone.
    std::fs::create_dir_all(claimed.0.join("made")).unwrap();
    assert!(claim(&shots, "scene").is_none(), "held");
    assert!(claimed.0.join("made").exists());
    // Let go: removed, and free again.
    let folder = claimed.0.clone();
    release(Some(claimed));
    assert!(!folder.exists(), "removed when let go");
    // Free again, though not always at once: a child another test is spawning (a pty, a
    // `pre_exec` command) holds a copy of every open file, this lock's too, until it execs,
    // and the lock stays held by that copy (a flaky CI failure, 2026-11-25 and -26).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let again = loop {
        if let Some(again) = claim(&shots, "scene") {
            break again;
        }
        assert!(std::time::Instant::now() < deadline, "free again");
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    release(Some(again));
}

#[test]
fn only_the_process_that_made_a_run_folder_removes_it() {
    let root = dir("fuxx-test-temp-owner");
    std::fs::create_dir_all(root.join("inside")).unwrap();
    remove_if_owner(&root, 1, 2);
    assert!(root.exists(), "a forked child leaves it");
    remove_if_owner(&root, 2, 2);
    assert!(!root.exists(), "its own run removes it");
}

/// Test scratch goes through `dir` so it is removed with the run; these are the only
/// places that may name the system temp folder.
#[test]
fn tests_make_their_folders_in_the_run_folder() {
    const ALLOWED: &[&str] = &[
        "src/test_temp.rs",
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
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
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
    assert!(stray.is_empty(), "use crate::test_temp::dir: {stray:#?}");
}
