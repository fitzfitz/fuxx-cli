//! M11be's scenes (note 112): Settings → Storage. Its places and sizes are the scene's own, made
//! up (set through the page's `shot`, as a finished measure); the sessions line reads M11az's
//! scene record (`agent_sessions::fill`).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{AnyView, AnyWindowHandle, App, VisualTestAppContext, Window, px, size};

use super::overlays::open_preferences_on;
use super::{
    Kind, Scene, Slot, Themes, near_by, palette_build, render_with, save_shot, shot_theme,
    shot_themes, slotted,
};
use crate::storage::{AgentPlaces, FuxxPlace, Measured, PlaceKey, Places, Project};
use fuxx_base::disk::{EVERYTHING_ELSE, Part};
use fuxx_git::worktrees::Worktree;

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/storage/page.rs",
    "crates/fuxx/src/storage/rows.rs",
    "crates/fuxx/src/storage/state.rs",
    "crates/fuxx/src/preferences.rs",
];

pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "prefs-storage",
        run: prefs_storage,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "prefs-storage-measuring",
        run: prefs_storage_measuring,
        themes: Themes::One,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "prefs-storage-manage",
        run: prefs_storage_manage,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    },
];

fn path(p: &str) -> PathBuf {
    PathBuf::from(format!("/scene/{p}"))
}

fn part(name: &str, bytes: u64) -> Part {
    let at = (name != EVERYTHING_ELSE).then(|| path(name));
    Part {
        name: name.into(),
        path: at,
        bytes,
    }
}

/// fuxx's six places, Claude, Codex and Gemini with Antigravity, and two projects.
fn places() -> Places {
    let agent = |name: &str, agents: &[&'static str], folder: &str| AgentPlaces {
        name: name.into(),
        agents: agents.to_vec(),
        places: vec![(folder.into(), path(folder))],
    };
    Places {
        fuxx: FuxxPlace::ALL
            .iter()
            .map(|&p| (p, vec![path(p.label())]))
            .collect(),
        agents: vec![
            agent("Claude", &["claude"], "~/.claude"),
            agent("Codex", &["codex"], "~/.codex"),
            agent("Gemini and Antigravity", &["gemini", "agy"], "~/.gemini"),
        ],
        projects: vec![
            Project {
                root: path("code/fuxx-cli"),
                claude: vec![path("claude/projects/-code-fuxx-cli")],
                claude_shared: false,
                worktrees: vec![Worktree {
                    path: path("code/fuxx-cli-wt"),
                    branch: Some("feature-x".into()),
                }],
            },
            Project {
                root: path("code/notes"),
                claude: Vec::new(),
                claude_shared: false,
                worktrees: Vec::new(),
            },
        ],
    }
}

/// A finished measure: sizes from this Mac's shape (2026-12-25), rounded.
fn measured() -> Vec<Measured> {
    let one = |key, parts: Vec<Part>, changes| Measured {
        key,
        bytes: parts.iter().map(|p| p.bytes).sum(),
        parts,
        changes,
    };
    let fuxx = [
        (FuxxPlace::TempFiles, 3_200_000_000),
        (FuxxPlace::Updates, 37_000_000),
        (FuxxPlace::Plugins, 1_100_000),
        (FuxxPlace::BrowserData, 900_000),
        (FuxxPlace::Logs, 3_000_000),
        (FuxxPlace::Other, 4_200_000),
    ];
    let mut all: Vec<Measured> = fuxx
        .iter()
        .map(|&(p, bytes)| one(PlaceKey::Fuxx(p), vec![part(p.label(), bytes)], Vec::new()))
        .collect();
    let claude = vec![
        part("projects", 4_300_000_000),
        part("plugins", 321_000_000),
        part("cost-tracker.log", 134_000_000),
        part("bash-commands.log", 131_000_000),
        part("file-history", 35_000_000),
        part("jobs", 27_000_000),
        part(EVERYTHING_ELSE, 19_000_000),
    ];
    all.push(one(PlaceKey::Agent(0), claude, Vec::new()));
    all.push(one(
        PlaceKey::Agent(1),
        vec![part("packages", 900_000_000)],
        Vec::new(),
    ));
    let gemini = vec![
        part("antigravity", 11_000_000_000),
        part("antigravity-ide", 950_000_000),
    ];
    all.push(one(PlaceKey::Agent(2), gemini, Vec::new()));
    let app = vec![
        part("Claude sessions", 210_000_000),
        part("Worktree feature-x", 1_200_000_000),
    ];
    all.push(one(PlaceKey::Project(0), app, vec![Some(true)]));
    all.push(one(PlaceKey::Project(1), Vec::new(), Vec::new()));
    all
}

/// Shoots `name`: Settings → Storage with `measured` (none: still measuring), Claude and the first
/// project opened; `bottom`: scrolled to the page's foot; `changes`: the worktree's "changes" tag
/// (`ring_waiting` ink) is on screen, or none is. The `check` runs on the opened panel.
fn shoot(
    name: &'static str,
    measured: fn() -> Vec<Measured>,
    bottom: bool,
    changes: bool,
    check: fn(
        &mut VisualTestAppContext,
        AnyWindowHandle,
        &gpui::Entity<crate::workspace::Workspace>,
        &str,
    ),
) {
    use crate::preferences::Section;
    let dims = size(px(1400.0), px(900.0));
    let themes: &[(&str, &str)] = match name {
        "prefs-storage" => shot_themes(),
        _ => &shot_themes()[..1],
    };
    for &(slug, theme_name) in themes {
        let theme = shot_theme(theme_name);
        let slot: Slot = Rc::new(RefCell::new(None));
        let inner = palette_build(theme, slot.clone());
        let root = fuxx_base::test_temp::dir(&format!("{name}-folders"));
        super::agent_sessions::fill(&root);
        let build = move |window: &mut Window, cx: &mut App| -> AnyView {
            crate::agent_sessions::init(cx);
            inner(window, cx)
        };
        let n = format!("{name}-{slug}");
        let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
            let ws = slotted(&slot);
            open_preferences_on(cx, window, &ws, Section::Storage, true);
            let (panel, page) = cx.read(|cx| {
                let panel = ws
                    .read(cx)
                    .preferences_panel()
                    .cloned()
                    .expect("Preferences open");
                assert_eq!(panel.read(cx).section(), Section::Storage, "{n}");
                let page = panel.read(cx).storage.clone();
                (panel, page)
            });
            let open = [PlaceKey::Agent(0), PlaceKey::Project(0)];
            cx.update(|cx| {
                page.update(cx, |p, cx| {
                    p.shot(places(), measured(), &open);
                    cx.notify();
                })
            });
            super::settle(cx, window);
            if bottom {
                let scroll = cx.read(|cx| panel.read(cx).scroll_for_shots());
                let max = f32::from(scroll.max_offset().y);
                scroll.set_offset(gpui::point(px(0.0), px(-max)));
                super::settle(cx, window);
            }
            check(cx, window, &ws, &n);
            slot.borrow_mut().take();
        };
        let shot = render_with(&theme, dims, build, act);
        let tag = theme.ui().ring_waiting;
        let inked = shot
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| near_by([p[0], p[1], p[2]], tag, 12))
            .count();
        assert_eq!(
            inked >= 20,
            changes,
            "{name}-{slug}: the \"changes\" tag's ink ({inked} pixels)"
        );
        save_shot(name, slug, &shot);
    }
}

fn nothing(
    _: &mut VisualTestAppContext,
    _: AnyWindowHandle,
    _: &gpui::Entity<crate::workspace::Workspace>,
    _: &str,
) {
}

/// Measured, scrolled to the agents and projects: Claude opened to its parts and the sessions
/// fuxx started, the fuxx-cli project to its Claude sessions and a worktree with changes.
fn prefs_storage() {
    shoot("prefs-storage", measured, true, true, nothing);
}

/// Before any result: the Temp files group, then "Measuring…" on every size.
fn prefs_storage_measuring() {
    shoot("prefs-storage-measuring", Vec::new, false, false, nothing);
}

/// "Manage →" on Claude's sessions line: Settings → Agents, Claude's sessions listed.
fn prefs_storage_manage() {
    shoot(
        "prefs-storage-manage",
        measured,
        true,
        false,
        |cx, window, ws, n| {
            use crate::preferences::Section;
            let page = cx.read(|cx| {
                let panel = ws
                    .read(cx)
                    .preferences_panel()
                    .cloned()
                    .expect("Preferences open");
                panel.read(cx).storage.clone()
            });
            cx.update(|cx| {
                page.update(cx, |_, cx| {
                    cx.emit(crate::storage::ManageSessions("claude".into()))
                });
            });
            super::settle(cx, window);
            let (section, listing) = cx.read(|cx| {
                let panel = ws
                    .read(cx)
                    .preferences_panel()
                    .cloned()
                    .expect("Preferences open");
                let panel = panel.read(cx);
                (panel.section(), panel.agent_sessions.read(cx).listing())
            });
            assert_eq!(section, Section::Agents, "{n}: Settings → Agents");
            assert!(listing, "{n}: Claude's sessions listed");
        },
    );
}
