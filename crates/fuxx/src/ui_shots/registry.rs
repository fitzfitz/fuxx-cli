//! The scene registry: every area's scenes, their run order, and the startup check that they
//! agree.
//!
//! Adding a scene:
//! 1. write its function in its area file (`window.rs`, `terminal.rs`, ...);
//! 2. add a `Scene` row to that file's `SCENES`: its `themes` (`Both` if it checks colours or a
//!    theme's look), `serial` (`true` only for one of the reasons on `Scene::serial`, named in a
//!    comment beside it), its `kind` (`Visual` if its checks read pixels) and its `sources` (the
//!    app files its views come from);
//! 3. add its name to `ORDER` below.
//!
//! A new area file also goes in `AREAS` (with its `FILE`) and as a `mod` in `mod.rs`; a test
//! fails until it does. An edit to this file runs no scene by itself; the area file is what
//! `--changed` follows.

use super::{
    Scene, accounts, acp, acp_notices, agent, agent_activity, agent_ask, agent_box, agent_box_tall,
    agent_festive, agent_idle, agent_idle_wake, agent_lanes, agent_long, agent_notice,
    agent_permission, agent_rewind, agent_sessions, agent_shells, agent_subagents,
    agent_turn_clicks, agent_turn_edges, agent_turn_end, agent_turn_motion, ask, branch, changes,
    chrome, chrome_parts, command, compaction_usage, file_tab, file_tab_md, file_tab_md_reader,
    menus, naming, native_agents, notes, overlays, palette, panes, payoff, right_sidebar,
    shared_commands, sidebar, status_bar, temp_files, terminal, welcome, window,
};

/// Files that run or declare the suite but change no scene's picture: an edit to one of these
/// alone runs nothing under `--changed` (they are neither shared nor unclaimed). `mod.rs`
/// (the runner) and `harness.rs` stay in `SHARED`.
pub(super) const RUNNER_ONLY: &[&str] = &[
    "crates/fuxx/src/ui_shots/registry.rs",
    "crates/fuxx/src/ui_shots/args.rs",
    "crates/fuxx/src/ui_shots/changed.rs",
];

/// Each area's file (its `FILE`, from `file!()`, so it can't name another area's file) and
/// scenes. A new area is added here (and as a `mod` in `mod.rs`); its file is claimed by its own
/// scenes (`claiming`).
pub(super) const AREAS: &[(&str, &[Scene])] = &[
    (window::FILE, window::SCENES),
    (sidebar::FILE, sidebar::SCENES),
    (panes::FILE, panes::SCENES),
    (chrome_parts::FILE, chrome_parts::SCENES),
    (chrome::FILE, chrome::SCENES),
    (file_tab::FILE, file_tab::SCENES),
    (file_tab_md::FILE, file_tab_md::SCENES),
    (file_tab_md_reader::FILE, file_tab_md_reader::SCENES),
    (right_sidebar::FILE, right_sidebar::SCENES),
    (changes::FILE, changes::SCENES),
    (branch::FILE, branch::SCENES),
    (naming::FILE, naming::SCENES),
    (palette::FILE, palette::SCENES),
    (welcome::FILE, welcome::SCENES),
    (overlays::FILE, overlays::SCENES),
    (status_bar::FILE, status_bar::SCENES),
    (terminal::FILE, terminal::SCENES),
    (command::FILE, command::SCENES),
    (agent::FILE, agent::SCENES),
    (agent_box::FILE, agent_box::SCENES),
    (agent_box_tall::FILE, agent_box_tall::SCENES),
    (agent_lanes::FILE, agent_lanes::SCENES),
    (shared_commands::FILE, shared_commands::SCENES),
    (agent_activity::FILE, agent_activity::SCENES),
    (agent_permission::FILE, agent_permission::SCENES),
    (agent_shells::FILE, agent_shells::SCENES),
    (agent_turn_end::FILE, agent_turn_end::SCENES),
    (agent_turn_edges::FILE, agent_turn_edges::SCENES),
    (agent_turn_clicks::FILE, agent_turn_clicks::SCENES),
    (agent_turn_motion::FILE, agent_turn_motion::SCENES),
    (agent_subagents::FILE, agent_subagents::SCENES),
    (agent_long::FILE, agent_long::SCENES),
    (agent_notice::FILE, agent_notice::SCENES),
    (acp::FILE, acp::SCENES),
    (acp_notices::FILE, acp_notices::SCENES),
    (native_agents::FILE, native_agents::SCENES),
    (compaction_usage::FILE, compaction_usage::SCENES),
    (accounts::FILE, accounts::SCENES),
    (temp_files::FILE, temp_files::SCENES),
    (agent_sessions::FILE, agent_sessions::SCENES),
    (agent_idle::FILE, agent_idle::SCENES),
    (agent_idle_wake::FILE, agent_idle_wake::SCENES),
    (agent_festive::FILE, agent_festive::SCENES),
    (agent_rewind::FILE, agent_rewind::SCENES),
    (agent_ask::FILE, agent_ask::SCENES),
    (ask::FILE, ask::SCENES),
    (notes::FILE, notes::SCENES),
    (menus::FILE, menus::SCENES),
    (payoff::FILE, payoff::SCENES),
];

/// The scenes with their own area file added to `sources`, as `--changed` reads them, so an edit
/// to a scene's file runs that area's scenes. Built once per run (the extended lists live for the
/// rest of it).
pub(super) fn claiming() -> Vec<Scene> {
    AREAS
        .iter()
        .flat_map(|(file, area)| {
            area.iter().map(move |scene| {
                let mut sources = vec![*file];
                sources.extend_from_slice(scene.sources);
                Scene {
                    sources: Box::leak(sources.into_boxed_slice()),
                    ..*scene
                }
            })
        })
        .collect()
}

/// Every scene's name, in run order (the order of a plain run, of each shard and of the serial
/// run).
pub(super) const ORDER: &[&str] = &[
    "smoke",
    "tokens",
    "window",
    "marks",
    "sidebar-marks",
    "cached-panes",
    "chrome-breath-skips-parts",
    "chrome-notify-redraws-parts",
    "chrome-pane-churn",
    "chrome-kill-switch",
    "chrome-pixels-same",
    "chrome-ages-current",
    "chrome-working-marks",
    "chrome-folder-polled",
    "chrome-followed",
    "chrome-title-once",
    "chrome-rows-once",
    "chrome-status-elsewhere",
    "chrome-model-edits",
    "chrome-notifications",
    "chrome-places-programs-ports",
    "chrome-globals",
    "chrome-resize-title",
    "chrome-drag-cancel",
    "chrome-renaming",
    "chrome-agent-tabs",
    "chrome-agent-status",
    "chrome-agent-age",
    "chrome-new-bar-reveal",
    "chrome-session-facts",
    "chrome-bars-and-edges",
    "chrome-sidebar-scroll",
    "chrome-sidebar-header-mark",
    "chrome-row-sources",
    "chrome-file-tab-toolbar",
    "sidebar",
    "sidebar-rows",
    "sidebar-comfortable",
    "sidebar-band",
    "sidebar-quiet",
    "sidebar-selection",
    "sidebar-button",
    "title-area",
    "title-bar",
    "tabs",
    "splits",
    "cards",
    "cards-split",
    "cards-corners",
    "card",
    "card-split",
    "card-sidebar-hidden",
    "card-right-hidden",
    "card-narrow",
    "card-slide",
    "workspaces",
    "tab-bars",
    "new-tab-menu",
    "new-tab-menu-search",
    "new-tab-like-last",
    "tabs-minimal",
    "tab-drag",
    "browser-tab",
    "file-tab",
    "file-diff",
    "file-tab-md",
    "file-tab-md-mermaid",
    "file-tab-md-reader-column",
    "file-tab-md-reader-code",
    "file-tab-md-reader-callouts",
    "file-tab-md-reader-github",
    "file-tab-md-reader-anchors",
    "file-tab-md-reader-outline",
    "file-tab-md-reader-narrow",
    "file-tab-md-reader-progress",
    "file-tab-md-reader-reload",
    "file-tab-md-reader-big",
    "file-tab-scrollbar",
    "file-live-glow",
    "file-live-marks",
    "file-live-none",
    "file-live-tooltip",
    "file-live-modes",
    "file-follow-pill",
    "file-follow-scrolls",
    "file-follow-wheel-stops",
    "file-follow-mode",
    "ask-existing-tab",
    "ask-new-tab",
    "ask-bar",
    "ask-bar-above",
    "ask-bar-hides",
    "ask-bar-agy",
    "ask-bar-ssh",
    "ask-bar-too-long",
    "ask-diff",
    "notes-follow-edit",
    "notes-light",
    "notes-late",
    "notes-row",
    "notes-open",
    "notes-under-fold",
    "notes-diff",
    "notes-follow-scroll",
    "notes-pill",
    "notes-hidden",
    "file-code-nav",
    "file-code-calm",
    "file-code-guides",
    "file-code-bars",
    "file-code-fold",
    "file-code-fold-keys",
    "file-code-sticky",
    "file-code-breadcrumb",
    "file-code-lane",
    "file-diff-cards",
    "file-diff-cards-fold",
    "file-diff-words",
    "file-diff-side",
    "file-diff-side-narrow",
    "right-sidebar",
    "files",
    "files-follow",
    "right-panels",
    "right-panel-comfortable",
    "changes",
    "changes-bar",
    "changes-staging",
    "changes-commit",
    "changes-graph",
    "changes-graph-cost",
    "changes-sticky",
    "activity",
    "api-background",
    "banner-click",
    "default-name",
    "names",
    "renames",
    "rename-box",
    "palette",
    "palette-workspaces",
    "palette-actions",
    "palette-keys",
    "palette-run",
    "palette-refresh",
    "palette-recent",
    "palette-files",
    "palette-relist",
    "palette-settings",
    "palette-narrow",
    "palette-motion",
    "branch-switcher",
    "branch-switcher-confirm",
    "branch-switcher-real",
    "branch-switcher-open",
    "welcome",
    "welcome-checking",
    "welcome-keys",
    "welcome-narrow",
    "welcome-start",
    "welcome-folder",
    "welcome-first-run",
    "welcome-nudges",
    "welcome-reopen",
    "overlays",
    "help",
    "panels",
    "preferences",
    "status-bar",
    "status-bar-usage",
    "status-bar-hidden",
    "status-bar-ports",
    "status-bar-narrow",
    "update-button",
    "cursor",
    "cursor-flood",
    "command-blocks",
    "command-blocks-alt-screen",
    "shell-cards",
    "shell-cards-select",
    "selection-colors",
    "context-menu-terminal",
    "context-menu-file-tab",
    "context-menu-chat",
    "context-menu-composer",
    "files-drag-pill",
    "agent-box-finder-drop",
    "terminal-drop-paths",
    "agent-queued-cancel",
    "link-auto-open",
    "link-opens-split",
    "files-menu",
    "shell-cards-wrap",
    "shell-cards-prompt",
    "shell-cards-placeholder",
    "shell-cards-empty",
    "shell-cards-running-full",
    "shell-cards-alt-screen",
    "shell-cards-off",
    "shell-cards-toggle",
    "command-blocks-narrow",
    "command-blocks-rprompt",
    "command-blocks-small-font",
    "command-blocks-off",
    "command-blocks-jump",
    "command-blocks-copy",
    "command-blocks-rerun",
    "command-reaches-workspace",
    "command-settles",
    "command-name",
    "command-banner",
    "command-bell-failed",
    "agent-tab-empty",
    "agent-tab-working",
    "agent-tab-permission",
    "agent-tab-plan",
    "agent-tab-plan-long",
    "agent-tab-question",
    "agent-tab-question-multi",
    "agent-tab-question-preview",
    "agent-tab-question-review",
    "agent-tab-question-answered",
    "agent-tab-question-other",
    "agent-tab-question-keys",
    "agent-tab-question-skip",
    "agent-tab-question-typing-guard",
    "agent-tab-question-lane",
    "agent-tab-question-restored",
    "agent-tab-question-dock",
    "agent-tab-question-lane-main",
    "agent-tab-question-queued",
    "agent-tab-question-narrow",
    "agent-tab-question-anyway",
    "agent-tab-question-armed",
    "agent-tab-question-dock-tiny",
    "agent-tab-question-dock-long",
    "agent-tab-question-answered-line",
    "agent-tab-question-head-clear",
    "agent-tab-question-agy",
    "agent-tab-agy-mode-refused",
    "agent-question-agy-anywhere",
    "agent-question-anywhere",
    "agent-tab-done",
    "agent-tab-wide",
    "agent-lanes-strip",
    "agent-lanes-view",
    "agent-lanes-ask",
    "agent-lanes-narrow",
    "agent-lanes-agy",
    "agent-lanes-background",
    "agent-lanes-states",
    "agent-lanes-resumed",
    "agent-lanes-relay",
    "agent-lanes-relay-narrow",
    "agent-lanes-closing-bar",
    "agent-lanes-closing-bar-failed",
    "agent-lanes-closing-bar-stopped",
    "agent-lanes-closing-bar-ended",
    "agent-lanes-closing-bar-foreground",
    "agent-lanes-bar-narrow",
    "agent-lanes-bar-typing",
    "agent-lanes-bar-about",
    "agent-lanes-finish-mid-draft",
    "agent-lanes-relay-history",
    "agent-lanes-row",
    "agent-lanes-row-tip",
    "agent-tool-row-long",
    "agent-run-fold",
    "agent-turn-fold",
    "agent-tracks-busy",
    "agent-tracks-running",
    "agent-tracks-failure",
    "agent-tracks-planned",
    "agent-tracks-more-files",
    "agent-tracks-earlier",
    "agent-tracks-narrow",
    "agent-tracks-unknown",
    "agent-steps-rows",
    "agent-ledger-running",
    "agent-ledger-done",
    "agent-ledger-trimmed",
    "agent-ledger-popover",
    "agent-ledger-files",
    "agent-ledger-checks",
    "agent-done-card",
    "agent-turn-box",
    "agent-turn-reveal",
    "agent-done-card-open",
    "agent-turn-box-short",
    "agent-done-card-run",
    "agent-done-card-pair",
    "agent-turn-box-clip",
    "agent-plan-tab",
    "agent-plan-tab-narrow",
    "agent-plan-waiting",
    "agent-plan-reading",
    "agent-plan-approved",
    "agent-plan-approved-auto",
    "agent-plan-approved-folded",
    "agent-plan-long-command",
    "agent-plan-waiting-narrow",
    "agent-permission-short",
    "agent-permission-heredoc",
    "agent-permission-input",
    "agent-permission-narrow",
    "agent-shells-with-plan",
    "agent-shells-alone",
    "agent-shells-done",
    "agent-shells-failed",
    "agent-shells-popover",
    "agent-shells-cleared",
    "agent-subagents-tab",
    "agent-subagents-popover",
    "agent-subagents-waiting",
    "agent-subagents-many",
    "agent-corner-tabs-running",
    "agent-corner-tabs-some-done",
    "agent-corner-tabs-all-done",
    "agent-corner-tabs-needs-you",
    "agent-notice-long",
    "acp-question-card",
    "acp-agy-question-card",
    "acp-subagent-lane",
    "acp-resume-notice",
    "acp-install-missing",
    "codex-turn",
    "native-compacting",
    "native-compacted",
    "codex-usage",
    "opencode-usage",
    "gemini-no-usage",
    "opencode-turn",
    "gemini-turn",
    "welcome-agents",
    "prefs-agents-accounts",
    "prefs-temp-files",
    "prefs-agent-sessions",
    "prefs-agent-sessions-list",
    "usage-popover-accounts",
    "welcome-logins",
    "agent-tab-log-in",
    "agent-tab-log-in-retry",
    "agent-long-chat",
    "agent-scroll-streaming",
    "agent-rewind",
    "agent-fork",
    "agent-rewind-agy",
    "agent-tab-failed",
    "agent-tab-bad-resume",
    "agent-tab-long",
    "agent-chat-latest-prompt",
    "agent-tab-markdown",
    "agent-select",
    "agent-select-code",
    "agent-tab-modal",
    "agent-box-sweep",
    "agent-tab-modal-open",
    "agent-tab-modal-guard",
    "agent-tab-bar",
    "agent-tab-thinking",
    "agent-tab-cached-current",
    "agent-tab-at-files",
    "agent-tab-close",
    "agent-tab-keys",
    "agent-tab-review",
    "agent-tab-held",
    "agent-tab-runs",
    "agent-tab-agy",
    "agent-edit-reason-live-only",
    "agent-workspace-split",
    "agent-sidebar-waiting",
    "payoff-1-working",
    "payoff-2-waiting",
    "payoff-3-jump",
    "payoff-4-back",
    "agent-tab-composer-wrap",
    "agent-box-tall",
    "agent-tab-attachment",
    "agent-box-change-waits",
    "agent-idle",
    "agent-idle-held",
    "agent-idle-wake",
    "agent-idle-new",
    "agent-idle-gone",
    "agent-festive-snow",
    "agent-festive-off",
    "agent-box-mode-waits",
    "agent-box-shell-keys",
    "agent-box-terminal-text",
    "agent-box-code-pill",
    "agent-box-send-notch",
    "agent-box-change-restart",
    "agent-box-restart-keeps-queued-text",
    "agent-box-empty",
    "agent-box-working",
    "agent-box-bottom-row",
    "agent-box-suggestion",
    "agent-box-suggestion-tab-takes",
    "agent-box-suggestion-stale",
    "agent-box-suggestion-flags",
    "agent-box-history",
    "agent-box-history-folder",
    "agent-box-attachment",
    "agent-box-attach-menu",
    "agent-box-file-chip",
    "agent-box-code-chip",
    "agent-box-image-chip",
    "agent-box-image-view",
    "agent-box-image-agy",
    "agent-box-image-too-big",
    "agent-box-paste",
    "agent-box-long-text",
    "agent-box-folder-picker",
    "agent-box-folder-search",
    "agent-box-folder-locked",
    "agent-box-folder-before-first",
    "agent-box-branch",
    "agent-box-branch-opens-switcher",
    "agent-box-model-menu",
    "agent-box-mode-menu",
    "agent-box-mode-agy-after-message",
    "agent-box-mode-reported",
    "agent-box-mode-follows-claude",
    "agent-box-effort-list",
    "agent-box-model-agy",
    "agent-box-model-loading",
    "agent-box-model-failed",
    "agent-box-model-fallback",
    "agent-box-model-choose-sends-nothing",
    "agent-box-model-effort-composes",
    "agent-box-usage-claude",
    "agent-box-usage-agy",
    "agent-box-usage-checking",
    "agent-box-usage-text-line",
    "agent-box-usage-limit-close",
    "agent-box-usage-cached",
    "agent-box-model-waiting-no-efforts",
    "agent-box-slash",
    "agent-box-slash-failed-return-sends",
    "agent-box-slash-filtered",
    "agent-box-slash-tab-completes",
    "agent-box-slash-usage-opens-menu",
    "agent-box-at-sections",
    "agent-slash-shared-claude",
    "agent-slash-shared-agy",
    "agent-slash-shared-claude-native",
    "agent-slash-shared-codex",
    "agent-slash-shared-opencode",
    "agent-slash-shared-gemini",
    "agent-slash-shared-filter",
    "agent-slash-lane",
    "agent-at-skills-codex",
    "agent-box-card",
];

/// Every scene, in `ORDER`. Panics, naming the scene, if one is in no area or in two, or if
/// `ORDER` misses or repeats one.
pub(super) fn scenes() -> Vec<&'static Scene> {
    let all: Vec<&'static Scene> = AREAS.iter().flat_map(|(_, area)| area.iter()).collect();
    for scene in &all {
        let declared = all.iter().filter(|s| s.name == scene.name).count();
        assert!(
            declared == 1,
            "ui-shots: scene {} is declared {declared} times",
            scene.name
        );
        let listed = ORDER.iter().filter(|&&n| n == scene.name).count();
        assert!(
            listed == 1,
            "ui-shots: scene {} is in ORDER {listed} times",
            scene.name
        );
    }
    ORDER
        .iter()
        .map(|&name| {
            *all.iter()
                .find(|s| s.name == name)
                .unwrap_or_else(|| panic!("ui-shots: ORDER names {name}, which no area declares"))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `src/ui_shots/` files that hold no scenes: the runner and its parts.
    const NOT_AREAS: &[&str] = &["mod", "harness", "teardown", "registry", "args", "changed"];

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
            if NOT_AREAS.contains(&stem) {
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
}
