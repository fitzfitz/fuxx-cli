//! Rules for the feature crates (Arch 4a: `fuxx-browser-ui` is the first), checked by scanning the sources and the
//! manifests as `source_scan_tests` does. A feature crate is a crate named `fuxx-<feature>-ui`; `fuxx-ui` is the kit.
//!
//! - It depends on no other feature and not on the app: what two features share goes to the kit or a core.
//! - The app names it only where the two are joined (`NAMES_THE_BROWSER`), and that list only gets shorter.
//! - What needs the app's `Workspace` sits in one folder (`browser_host/`) until the shell leaves too (4d).
//! - What the features shared before they could leave is written once (`fuxx_base::shell`).

use crate::source_scan::{breaking, sources};

/// Whether `name` is a feature crate's.
fn is_feature(name: &str) -> bool {
    name.strip_prefix("fuxx-")
        .is_some_and(|rest| rest.ends_with("-ui"))
}

/// Each feature crate, and the fuxx crates its manifest lists (its tests' too).
fn feature_crates() -> Vec<(String, Vec<String>)> {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    for entry in std::fs::read_dir(crates).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !is_feature(&name) {
            continue;
        }
        let manifest = std::fs::read_to_string(entry.path().join("Cargo.toml")).unwrap();
        let uses = manifest
            .lines()
            .filter_map(|l| l.split(['=', '.']).next())
            .map(|l| l.trim().to_string())
            .filter(|l| l == "fuxx" || l.starts_with("fuxx-"))
            .collect();
        out.push((name, uses));
    }
    out
}

#[test]
fn no_feature_crate_uses_another() {
    let features = feature_crates();
    assert!(
        features.iter().any(|(name, _)| name == "fuxx-browser-ui"),
        "the browser's crate is one: {features:?}"
    );
    for (name, uses) in features {
        let stray: Vec<&String> = uses
            .iter()
            .filter(|used| *used == "fuxx" || is_feature(used))
            .collect();
        assert!(
            stray.is_empty(),
            "{name} depends on {stray:?}: share it through the kit or a core"
        );
    }
}

/// The app's files that may name `fuxx_browser_ui` (its tests and scenes aside): the host, start and the key bindings,
/// the settings and their page, the new-tab menu, the palette's page rows, the layout's test kit, the resources popover
/// and the window's state. No agent, file, terminal or git file may join them.
const NAMES_THE_BROWSER: &[&str] = &[
    "fuxx/src/browser_host/commands.rs",
    "fuxx/src/browser_host/links.rs",
    "fuxx/src/browser_host/pages.rs",
    "fuxx/src/browser_host/probe/mod.rs",
    "fuxx/src/browser_host/probe/steps.rs",
    "fuxx/src/browser_host/probe/view.rs",
    "fuxx/src/browser_host/tab_item.rs",
    "fuxx/src/layout_test_kit.rs",
    "fuxx/src/main.rs",
    "fuxx/src/new_tab_menu.rs",
    "fuxx/src/palette_items.rs",
    "fuxx/src/preferences/pages.rs",
    "fuxx/src/settings_file.rs",
    "fuxx/src/status_bar/resources_popover.rs",
    "fuxx/src/workspace.rs",
];

#[test]
fn only_these_name_the_browser_crate() {
    let lines = breaking(&[], |code| code.contains("fuxx_browser_ui"));
    let mut named: Vec<&str> = lines
        .iter()
        .filter_map(|l| l.rsplit_once(':'))
        .map(|(file, _)| file)
        .filter(|file| !file.starts_with("fuxx/src/ui_shots/"))
        .collect();
    named.sort_unstable();
    named.dedup();
    assert_eq!(
        named, NAMES_THE_BROWSER,
        "reach the browser through the workspace, or drop a file that no longer names it from the list"
    );
}

/// A line that ends a quoted word, puts an apostrophe and opens it again, as a string (the char `'\''` is something else).
fn quotes_for_a_shell(code: &str) -> bool {
    code.contains(r#""'\''""#) || code.contains(r#""'\\''""#)
}

#[test]
fn shell_quoting_is_written_once() {
    let stray = breaking(&["fuxx-base/src/shell.rs"], quotes_for_a_shell);
    assert!(
        stray.is_empty(),
        "quote a word for a shell with fuxx_base::shell::sh_quote: {stray:#?}"
    );
}

/// How the browser's files were named while they were spread over the app.
const BROWSER_NAMES: &[&str] = &[
    "browser",
    "workspace_browser",
    "pane_browser",
    "link_",
    "auto_open",
];

#[test]
fn no_browser_code_outside_its_host() {
    let stray: Vec<String> = sources()
        .into_iter()
        .map(|(rel, _)| rel)
        .filter_map(|rel| rel.strip_prefix("fuxx/src/").map(str::to_string))
        .filter(|rel| !rel.starts_with("browser_host/") && !rel.starts_with("ui_shots/"))
        .filter(|rel| {
            rel.split('/')
                .any(|part| BROWSER_NAMES.iter().any(|name| part.starts_with(name)))
        })
        .collect();
    assert!(
        stray.is_empty(),
        "the browser's code is `fuxx-browser-ui`'s, or `browser_host`'s if it needs the workspace: {stray:?}"
    );
}
