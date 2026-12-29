use super::*;

/// `src/ui_shots/` files that hold no scenes: the runner and its parts.
const NOT_AREAS: &[&str] = &[
    "mod",
    "harness",
    "teardown",
    "processes",
    "registry",
    "args",
    "changed",
    // The Agents panel scenes' reach steps (their scenes are `agent_sessions_sidebar`'s).
    "agent_sessions_reach",
    "status_spaces",
    "status_traffic",
];

#[test]
fn each_area_file_is_repo_relative_and_declares_its_own_scenes() {
    // `file!()` is what git's paths are compared with (`--changed`): it must be the
    // repo-relative path, and the file must be the one that declares these scenes.
    let root = crate::repo_root();
    for (file, area) in AREAS {
        assert!(
            file.starts_with("crates/fuxx/src/ui_shots/") && file.ends_with(".rs"),
            "{file} is not a repo-relative crates/fuxx/src/ui_shots/ path"
        );
        let text = std::fs::read_to_string(root.join(file))
            .unwrap_or_else(|e| panic!("{file} does not read: {e}"));
        let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        for scene in *area {
            // A `Scene { name: "…", … }` literal, or a call to one of the file's own scene
            // helpers with the name first (`visual("…", …)`, `state("…", …)`), however
            // rustfmt wraps it (whitespace ignored).
            let declared = compact.contains(&format!("name:\"{}\"", scene.name))
                || compact.contains(&format!("(\"{}\",", scene.name));
            assert!(declared, "{file} does not declare scene {}", scene.name);
        }
    }
}

#[test]
fn every_area_file_in_src_ui_shots_is_in_areas() {
    let dir = crate::repo_root().join("crates/fuxx/src/ui_shots");
    let mut missing: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("crates/fuxx/src/ui_shots/ reads") {
        let path = entry.expect("an entry").path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let stem = path.file_stem().and_then(|s| s.to_str()).expect("a name");
        if NOT_AREAS.contains(&stem) || stem == "tests" || stem.ends_with("_tests") {
            continue;
        }
        let file = format!("crates/fuxx/src/ui_shots/{stem}.rs");
        if !AREAS.iter().any(|(f, _)| *f == file) {
            missing.push(file);
        }
    }
    missing.sort();
    assert_eq!(
        missing,
        Vec::<String>::new(),
        "area files missing from AREAS"
    );
}
