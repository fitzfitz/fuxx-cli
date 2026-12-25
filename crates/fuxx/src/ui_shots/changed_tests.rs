use super::*;

fn scenes() -> Vec<Scene> {
    super::super::registry::claiming()
}

#[test]
fn the_line_says_shared_and_unclaimed_and_counts_one_scene_in_the_singular() {
    let files = Ok(vec![
        "crates/fuxx-ui/src/theme/mod.rs".to_string(),
        "crates/fuxx/src/foo.rs".to_string(),
    ]);
    let (only, line) = decide(files, &scenes());
    assert_eq!(only, None);
    assert_eq!(
        line,
        "all (shared: crates/fuxx-ui/src/theme/mod.rs; unclaimed: crates/fuxx/src/foo.rs)"
    );
    let (only, line) = decide(
        Ok(vec!["crates/fuxx/src/ui_shots/branch.rs".into()]),
        &scenes(),
    );
    let n = only.expect("some").len();
    assert!(line.starts_with(&scenes_word(n)), "{line}");
    assert_eq!(scenes_word(1), "1 scene");
    assert_eq!(scenes_word(2), "2 scenes");
    let (only, line) = decide(Err("git failed".into()), &scenes());
    assert_eq!((only, line.as_str()), (None, "all (git failed)"));
}

#[test]
fn a_filter_narrows_the_line_to_the_true_intersection() {
    let all = scenes();
    let (only, line) = decide(Ok(vec!["crates/fuxx/src/file_tab/mod.rs".into()]), &all);
    let (kept, line) = with_filter(only, line, &all, Some("file-tab-md"));
    let kept = kept.expect("some");
    assert!(kept.iter().all(|n| n.contains("file-tab-md")) && !kept.is_empty());
    assert!(line.contains("filter \"file-tab-md\" keeps"), "{line}");
    let (none, _) = with_filter(Some(vec!["smoke"]), String::new(), &all, Some("zzz"));
    assert_eq!(none, Some(vec![]));
}

#[test]
fn a_filter_that_names_no_scene_is_told_apart_from_an_untouched_one() {
    let every = super::super::registry::scenes();
    assert_eq!(
        filter_matches_none(&every, Some("zzz-typo")),
        Some("zzz-typo")
    );
    assert_eq!(filter_matches_none(&every, Some("file-tab")), None);
    assert_eq!(filter_matches_none(&every, None), None);
    // "file-tab" matches scenes; a change to sidebar.rs alone touches none of them: that
    // stays "nothing to run" (exit 3 for `--plan`), not a typo.
    let all = scenes();
    let (only, line) = decide(Ok(vec!["crates/fuxx/src/ui_shots/sidebar.rs".into()]), &all);
    let (kept, _) = with_filter(only, line, &all, Some("file-tab"));
    assert_eq!(kept, Some(vec![]));
}

#[test]
fn nothing_says_when_only_runner_files_changed() {
    let all = scenes();
    let (only, line) = decide(Ok(vec!["docs/x.md".into()]), &all);
    assert_eq!(
        (only, line.as_str()),
        (Some(vec![]), "nothing (no src changes)")
    );
    let files = vec![
        "docs/x.md".into(),
        "crates/fuxx/src/ui_shots/registry.rs".into(),
    ];
    let (only, line) = decide(Ok(files), &all);
    assert_eq!(
        (only, line.as_str()),
        (
            Some(vec![]),
            "nothing (only runner files changed: crates/fuxx/src/ui_shots/registry.rs)"
        )
    );
}

/// A shared source ending in `/` (the UI kit) makes every file under it shared (Arch 3a).
#[test]
fn a_file_under_a_shared_folder_runs_everything() {
    let got = affected(
        &["crates/fuxx-ui/src/components/popup.rs"],
        &scenes(),
        SHARED,
    );
    assert_eq!(
        got,
        Affected::All {
            shared: vec!["crates/fuxx-ui/src/components/popup.rs".to_string()],
            unclaimed: vec![]
        }
    );
}
