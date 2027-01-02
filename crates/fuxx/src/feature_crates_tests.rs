//! Rules for the feature crates (Arch 4a on), checked by scanning the sources and the manifests as `source_scan_tests`
//! does. A feature crate is a crate named `fuxx-<feature>-ui`; `fuxx-ui` is the kit. Each has its entry in `FEATURES`.
//!
//! - It depends on no other feature and not on the app: what two features share goes to the kit or a core.
//! - The app names it only where the two are joined (`Feature::named_in`), and that list only gets shorter.
//! - What needs the app's `Workspace` sits in one folder (`Feature::host`) until the shell leaves too (4e).
//! - What the features shared before they could leave is written once (`fuxx_base::shell`).

use crate::source_scan::{breaking, sources};

/// Whether `name` is a feature crate's.
fn is_feature(name: &str) -> bool {
    name.strip_prefix("fuxx-")
        .is_some_and(|rest| rest.ends_with("-ui"))
}

/// The fuxx crates a manifest's dependencies name: as a key, as a table of their own, or as another name's `package`.
fn fuxx_crates(manifest: &str) -> Vec<String> {
    let named = |line: &str| {
        let line = line.split('#').next().unwrap_or("").trim();
        let name = if let Some((_, package)) = line.split_once("package =") {
            package.trim().trim_start_matches('"').split('"').next()
        } else if let Some(table) = line.strip_prefix('[') {
            table.trim_end_matches(']').rsplit('.').next()
        } else {
            line.split(['=', '.']).next()
        };
        name.map(|name| name.trim().trim_matches('"').to_string())
    };
    manifest
        .lines()
        .filter_map(named)
        .filter(|name| name == "fuxx" || name.starts_with("fuxx-"))
        .collect()
}

#[test]
fn a_manifest_s_fuxx_crates_are_found_however_written() {
    for line in [
        "fuxx-git-ui = { workspace = true }",
        "fuxx-git-ui.workspace = true",
        "[dependencies.fuxx-git-ui]",
        "[target.'cfg(unix)'.dependencies.fuxx-git-ui]",
        "git = { package = \"fuxx-git-ui\", path = \"../fuxx-git-ui\" }",
        "\"fuxx-git-ui\" = { workspace = true }",
    ] {
        assert_eq!(fuxx_crates(line), ["fuxx-git-ui"], "{line}");
    }
    let own = "[package]\nname = \"fuxx-git-ui\"\n[dependencies]\n# fuxx-files-ui\nserde = \"1\"\n";
    assert!(
        fuxx_crates(own).is_empty(),
        "its own name isn't a dependency"
    );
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
        out.push((name, fuxx_crates(&manifest)));
    }
    out
}

#[test]
fn no_feature_crate_uses_another() {
    let mut found: Vec<String> = Vec::new();
    for (name, uses) in feature_crates() {
        let stray: Vec<&String> = uses
            .iter()
            .filter(|used| *used == "fuxx" || is_feature(used))
            .collect();
        assert!(
            stray.is_empty(),
            "{name} depends on {stray:?}: share it through the kit or a core"
        );
        found.push(name);
    }
    found.sort_unstable();
    let ruled: Vec<&str> = FEATURES.iter().map(|feature| feature.name).collect();
    assert_eq!(found, ruled, "each feature crate has its entry in FEATURES");
}

/// What the rules know of a feature that has its crate.
struct Feature {
    /// Its crate.
    name: &'static str,
    /// The app's files that may name that crate (tests and scenes aside), sorted.
    named_in: &'static [&'static str],
    /// The app's folder for what joins it to the workspace.
    host: &'static str,
    /// How its files were named (their first words) while they were spread over the app.
    files: &'static [&'static str],
}

impl Feature {
    /// Its crate as code names it.
    fn path(&self) -> String {
        self.name.replace('-', "_")
    }
}

/// Every feature crate, by name.
const FEATURES: &[Feature] = &[
    // The host, start and the key bindings, the settings and their page, the new-tab menu, the palette's page rows, the
    // layout's test kit, the resources popover and the window's state. No agent, file, terminal or git file may join.
    Feature {
        name: "fuxx-browser-ui",
        named_in: &[
            "fuxx/src/browser_host/ask.rs",
            "fuxx/src/browser_host/commands/caller.rs",
            "fuxx/src/browser_host/commands/doing.rs",
            "fuxx/src/browser_host/commands/mod.rs",
            "fuxx/src/browser_host/commands/run.rs",
            "fuxx/src/browser_host/engine/browsers.rs",
            "fuxx/src/browser_host/engine/mod.rs",
            "fuxx/src/browser_host/guests.rs",
            "fuxx/src/browser_host/links.rs",
            "fuxx/src/browser_host/pages.rs",
            "fuxx/src/browser_host/probe/asks.rs",
            "fuxx/src/browser_host/probe/chromium.rs",
            "fuxx/src/browser_host/probe/comments.rs",
            "fuxx/src/browser_host/probe/cursor.rs",
            "fuxx/src/browser_host/probe/drawn.rs",
            "fuxx/src/browser_host/probe/drawn/gone.rs",
            "fuxx/src/browser_host/probe/drive.rs",
            "fuxx/src/browser_host/probe/hands.rs",
            "fuxx/src/browser_host/probe/hold.rs",
            "fuxx/src/browser_host/probe/mod.rs",
            "fuxx/src/browser_host/probe/only.rs",
            "fuxx/src/browser_host/probe/pick.rs",
            "fuxx/src/browser_host/probe/steps.rs",
            "fuxx/src/browser_host/probe/view.rs",
            "fuxx/src/browser_host/tab_item.rs",
            "fuxx/src/layout_test_kit.rs",
            "fuxx/src/main.rs",
            "fuxx/src/new_tab/agents.rs",
            "fuxx/src/new_tab/last.rs",
            "fuxx/src/new_tab/model.rs",
            "fuxx/src/new_tab/results.rs",
            "fuxx/src/palette_items.rs",
            "fuxx/src/preferences/engine_rows.rs",
            "fuxx/src/preferences/pages.rs",
            "fuxx/src/settings_file.rs",
            "fuxx/src/status_bar/resources_popover.rs",
            "fuxx/src/workspace.rs",
        ],
        host: "browser_host/",
        files: &[
            "browser",
            "workspace_browser",
            "pane_browser",
            "link_",
            "auto_open",
        ],
    },
    // The host, start and the key bindings, the settings, their page and its preview, the palette's rows, and the
    // shell's files that go from a session to its tab (`TerminalLayout`; the browser's host does too, for the terminal a
    // page was opened from). No file tab, agent tab, agent box or text box file may join.
    Feature {
        name: "fuxx-terminal-ui",
        named_in: &[
            "fuxx/src/adopt.rs",
            "fuxx/src/browser_host/commands/caller.rs",
            "fuxx/src/browser_host/commands/doing.rs",
            "fuxx/src/browser_host/links.rs",
            "fuxx/src/graph_panel.rs",
            "fuxx/src/layout_test_kit.rs",
            "fuxx/src/main.rs",
            "fuxx/src/palette_items.rs",
            "fuxx/src/preferences/pages.rs",
            "fuxx/src/preferences/preview.rs",
            "fuxx/src/rename_box.rs",
            "fuxx/src/right_sidebar/follow.rs",
            "fuxx/src/settings_file.rs",
            "fuxx/src/sidebar.rs",
            "fuxx/src/status_bar/groups.rs",
            "fuxx/src/status_bar/resources_watch.rs",
            "fuxx/src/status_change/mod.rs",
            "fuxx/src/tab_menu.rs",
            "fuxx/src/terminal_host/command.rs",
            "fuxx/src/terminal_host/restore.rs",
            "fuxx/src/terminal_host/seats.rs",
            "fuxx/src/terminal_host/ssh.rs",
            "fuxx/src/terminal_host/tab_item.rs",
            "fuxx/src/welcome.rs",
            "fuxx/src/workspace.rs",
            "fuxx/src/workspace_agent.rs",
            "fuxx/src/workspace_daemon.rs",
            "fuxx/src/workspace_git.rs",
            "fuxx/src/workspace_menu.rs",
        ],
        host: "terminal_host/",
        files: &[
            "terminal",
            "block_view",
            "card_view",
            "fonts",
            "host_picker",
            "workspace_command",
            "workspace_seats",
            "workspace_ssh",
        ],
    },
];

#[test]
fn only_these_name_a_feature_s_crate() {
    for feature in FEATURES {
        let path = feature.path();
        let lines = breaking(&[], |code| code.contains(&path));
        let mut named: Vec<&str> = lines
            .iter()
            .filter_map(|l| l.rsplit_once(':'))
            .map(|(file, _)| file)
            .filter(|file| !file.starts_with("fuxx/src/ui_shots/"))
            .collect();
        named.sort_unstable();
        named.dedup();
        assert_eq!(
            named, feature.named_in,
            "reach {} through the workspace, or drop a file that no longer names it from its list",
            feature.name
        );
    }
}

/// A line that ends a quoted word, puts an apostrophe and opens it again, as a string (the char `'\''` is something else).
fn quotes_for_a_shell(code: &str) -> bool {
    code.contains(r#""'\''""#) || code.contains(r#""'\\''""#)
}

/// A `use` other files could reach the crate at `path` through: one passed on (`pub use`, `pub(crate) use`), or any at
/// the top of `main.rs`, which every module sees as `crate::…`.
fn passes_on(path: &str, file: &str, line: &str) -> bool {
    line.contains(path)
        && line.contains("use ")
        && (line.trim_start().starts_with("pub")
            || (file == "fuxx/src/main.rs" && line.starts_with("use ")))
}

#[test]
fn nobody_passes_a_feature_s_crate_on() {
    let mut stray = Vec::new();
    for feature in FEATURES {
        let crate_path = feature.path();
        for file in feature.named_in {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("..")
                .join(file);
            let text = std::fs::read_to_string(path).unwrap();
            stray.extend(
                text.lines()
                    .filter(|line| passes_on(&crate_path, file, line))
                    .map(|line| format!("{file}: {line}")),
            );
        }
    }
    assert!(
        stray.is_empty(),
        "a file not on the list could reach the feature through these; import it where it is used: {stray:#?}"
    );
}

#[test]
fn shell_quoting_is_written_once() {
    let stray = breaking(&["fuxx-base/src/shell.rs"], quotes_for_a_shell);
    assert!(
        stray.is_empty(),
        "quote a word for a shell with fuxx_base::shell::sh_quote: {stray:#?}"
    );
}

#[test]
fn no_feature_code_outside_its_host() {
    let files: Vec<String> = sources()
        .into_iter()
        .filter_map(|(rel, _)| rel.strip_prefix("fuxx/src/").map(str::to_string))
        .filter(|rel| !rel.starts_with("ui_shots/"))
        .collect();
    for feature in FEATURES {
        let stray: Vec<&String> = files
            .iter()
            .filter(|rel| !rel.starts_with(feature.host))
            .filter(|rel| {
                rel.split('/')
                    .any(|part| feature.files.iter().any(|name| part.starts_with(name)))
            })
            .collect();
        assert!(
            stray.is_empty(),
            "this is `{}`'s, or `{}`'s if it needs the workspace: {stray:?}",
            feature.name,
            feature.host
        );
    }
}
