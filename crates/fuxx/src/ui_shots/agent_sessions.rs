//! M11az's scenes (note 99): Settings → Agents' "Sessions fuxx started" — Claude with one session open in a tab,
//! Gemini, and opencode (its size unknown: it deletes with its own command) — then Show sessions on Claude: two
//! projects, the open row, one from your setup, two ticked and the foot. The record and the agents' folders are the
//! scene's own, made up.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use gpui::{AnyView, AnyWindowHandle, App, VisualTestAppContext, Window, px, size};

use super::overlays::open_preferences_on;
use super::{
    Kind, Scene, Slot, Themes, palette_build, render_with, save_shot, shot_theme, shot_themes,
    slotted,
};

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/agent_sessions/views/group.rs",
    "crates/fuxx/src/agent_sessions/views/list.rs",
    "crates/fuxx/src/agent_sessions/tidy.rs",
];

pub(super) const SCENES: &[Scene] = &[
    shot("prefs-agent-sessions", prefs_agent_sessions),
    shot("prefs-agent-sessions-list", prefs_agent_sessions_list),
];

const fn shot(name: &'static str, run: fn()) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    }
}

/// Claude's sessions: open in a tab, from your setup, and two of fuxx's (the ones ticked).
pub(super) const OPEN: &str = "0b3f6d2a-5c1e-4a8b-9f2d-7e6a1c4b8d01";
pub(super) const SETUP: &str = "1c4e7a3b-6d2f-4b9c-8e3a-2f7b5d9c1e02";
pub(super) const TICKED: [&str; 2] = [
    "2d5f8b4c-7e3a-4c1d-9f4b-3a8c6e1d2f03",
    "3e6a9c5d-8f4b-4d2e-8a5c-4b9d7f2e3a04",
];
const GEMINI: [&str; 2] = [
    "4f7b1d6e-9a5c-4e3f-9b6d-5c1e8a3f4b05",
    "5a8c2e7f-1b6d-4f4a-8c7e-6d2f9b4a5c06",
];
const OPENCODE: &str = "ses_4c1d2e3f4a5b6c7d8e9f0a1b2c";

const HOUR: u64 = 60 * 60;
const DAY: u64 = 24 * HOUR;

/// A file `bytes` long, written out: sizes are space on disk since M11be, and a sparse file takes
/// none.
fn file(path: &Path, bytes: u64) {
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("its folder");
    let len = usize::try_from(bytes).expect("a scene's size");
    std::fs::write(path, vec![b' '; len]).expect("a file");
}

/// Writes the scene's agents' folders and the record (the right sidebar's scenes too).
pub(super) fn fill(root: &Path) {
    let _ = std::fs::remove_dir_all(root);
    let (fuxx, site) = (root.join("code/fuxx-cli"), root.join("code/fuxx-landing"));
    for project in [&fuxx, &site] {
        std::fs::create_dir_all(project).expect("a project");
    }
    let claude = root.join("claude");
    let claude_sizes = [
        (OPEN, 2_400_000),
        (SETUP, 860_000),
        (TICKED[0], 12_300_000),
        (TICKED[1], 4_100_000),
    ];
    for (id, bytes) in claude_sizes {
        file(&claude.join(format!("projects/scene/{id}.jsonl")), bytes);
    }
    let gemini = root.join("gemini/.gemini");
    for (i, id) in GEMINI.iter().enumerate() {
        let chat = gemini.join(format!(
            "tmp/scene/chats/session-2026-12-0{}T10-00-{}.jsonl",
            i + 1,
            &id[..8]
        ));
        file(&chat, 640_000);
        let head = format!("{{\"sessionId\":\"{id}\"}}\n");
        let mut text = head.into_bytes();
        text.resize(640_000, b' ');
        std::fs::write(&chat, text).expect("a chat");
    }
    let opencode = root.join("opencode");
    std::fs::create_dir_all(&opencode).expect("opencode's folder");
    let now = crate::agent_sessions::now();
    let entry = |agent: &str,
                 home: &Path,
                 id: &str,
                 project: &Path,
                 title: &str,
                 ago: u64,
                 setup: bool| {
        serde_json::json!({
            "agent": agent, "home": home, "env": [], "id": id, "project": project, "title": title,
            "started": now - ago, "seen": now - ago, "from_setup": setup,
        })
    };
    let sessions = [
        entry(
            "claude",
            &claude,
            OPEN,
            &fuxx,
            "Agent sessions in Settings",
            10 * 60,
            false,
        ),
        entry(
            "claude",
            &claude,
            SETUP,
            &fuxx,
            "Release notes for v0.14",
            DAY + 2 * HOUR,
            true,
        ),
        entry(
            "claude",
            &claude,
            TICKED[0],
            &fuxx,
            "Fix the wide composer",
            3 * DAY,
            false,
        ),
        entry(
            "claude",
            &claude,
            TICKED[1],
            &site,
            "Landing page copy",
            12 * DAY,
            false,
        ),
        entry(
            "gemini",
            &gemini,
            GEMINI[0],
            &site,
            "Hero image sizes",
            2 * DAY,
            false,
        ),
        entry(
            "gemini",
            &gemini,
            GEMINI[1],
            &fuxx,
            "Explain the sweep",
            5 * DAY,
            false,
        ),
        entry(
            "opencode",
            &opencode,
            OPENCODE,
            &fuxx,
            "Codex rollout names",
            4 * DAY,
            false,
        ),
    ];
    write_record(&sessions);
}

/// Writes `sessions` as the scenes' record (`agent_sessions::init` reads it).
pub(super) fn write_record(sessions: &[serde_json::Value]) {
    let record = serde_json::json!({ "sessions": sessions });
    let path = fuxx_base::test_temp::dir("agent-sessions").join("agent-sessions.json");
    std::fs::create_dir_all(path.parent().expect("a folder")).expect("the record's folder");
    std::fs::write(&path, record.to_string()).expect("the record");
}

/// Shoots `name` in both themes: Settings → Agents with the record loaded and Claude's first session open in a tab (as
/// the scene says: `ShotOpen`);
/// `list` then shows Claude's sessions with two ticked.
fn shoot(name: &'static str, list: bool) {
    use crate::preferences::Section;
    let dims = size(px(1400.0), px(900.0));
    for &(slug, theme_name) in shot_themes() {
        let theme = shot_theme(theme_name);
        let slot: Slot = Rc::new(RefCell::new(None));
        let inner = palette_build(theme, slot.clone());
        let root = fuxx_base::test_temp::dir(&format!("{name}-folders"));
        fill(&root);
        let build = move |window: &mut Window, cx: &mut App| -> AnyView {
            crate::agent_sessions::init(cx);
            cx.set_global(crate::agent_sessions::ShotOpen(vec![OPEN.into()]));
            inner(window, cx)
        };
        let n = format!("{name}-{slug}");
        let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
            let ws = slotted(&slot);
            let open = cx.read(crate::agent_sessions::open_ids);
            assert!(open.contains(OPEN), "{n}: the tab's session is open");
            open_preferences_on(cx, window, &ws, Section::Agents, true);
            let (panel, group) = cx.read(|cx| {
                let panel = ws
                    .read(cx)
                    .preferences_panel()
                    .cloned()
                    .expect("Preferences open");
                assert_eq!(panel.read(cx).section(), Section::Agents, "{n}");
                let group = panel.read(cx).agent_sessions.clone();
                (panel, group)
            });
            let count = cx.read(|cx| crate::agent_sessions::entries(cx).len());
            assert_eq!(
                count, 7,
                "{n}: every recorded session is kept (their files are there)"
            );
            if list {
                cx.update(|cx| {
                    group.update(cx, |g, cx| g.shot_list("claude", &TICKED, cx));
                });
                super::settle(cx, window);
                assert!(
                    cx.read(|cx| group.read(cx).listing()),
                    "{n}: the list shows"
                );
            } else {
                // The group follows Accounts: to the page's foot.
                let scroll = cx.read(|cx| panel.read(cx).scroll_for_shots());
                let max = f32::from(scroll.max_offset().y);
                scroll.set_offset(gpui::point(px(0.0), px(-max)));
                super::settle(cx, window);
            }
            slot.borrow_mut().take();
        };
        let shot = render_with(&theme, dims, build, act);
        save_shot(name, slug, &shot);
    }
}

fn prefs_agent_sessions() {
    shoot("prefs-agent-sessions", false);
}

fn prefs_agent_sessions_list() {
    shoot("prefs-agent-sessions-list", true);
}
