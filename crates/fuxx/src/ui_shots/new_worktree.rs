//! The new worktree form (M11bn), over the Worktrees panel's made-up project (`worktrees`).

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::branch::scratch_git;
use super::chrome::on_ws;
use super::right_sidebar::right_panel_workspace;
use super::worktrees::{ALL, Look, PANEL, TALL, WIDE, asked, build, draw_again, picture, scene};
use super::*;
use crate::agent_detect::Found;
use crate::agent_settings::PresetSettings;
use crate::agent_tab::tab_item::AgentData;
use crate::worktrees_panel::KEY;
use crate::worktrees_panel::new_shots::Stage;
use crate::worktrees_panel::shots::{Asked, Demo};
use fuxx_ui::components::panel_kit::HEADER;
use fuxx_ui::theme::tokens::size::{HAIRLINE, TAB_BAR};
use gpui::Modifiers;

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    scene("worktrees-new", new, Themes::Both, Kind::Visual),
    scene("worktrees-new-taken", new_taken, Themes::One, Kind::Visual),
    scene(
        "worktrees-new-from-open",
        new_from,
        Themes::One,
        Kind::Visual,
    ),
    scene(
        "worktrees-new-creating",
        new_creating,
        Themes::One,
        Kind::Visual,
    ),
    scene(
        "worktrees-new-failed",
        new_failed,
        Themes::One,
        Kind::Visual,
    ),
    scene(
        "worktrees-new-narrow",
        new_narrow,
        Themes::One,
        Kind::Visual,
    ),
    scene("worktrees-new-clicks", new_clicks, Themes::One, Kind::State),
    scene("worktrees-new-made", new_made, Themes::One, Kind::State),
];

/// The form over the list.
fn new() {
    asked("worktrees-new", Asked::New(Stage::Named));
}

fn new_taken() {
    asked("worktrees-new-taken", Asked::New(Stage::Taken));
}

fn new_from() {
    asked("worktrees-new-from-open", Asked::New(Stage::From));
}

/// git is at it: nothing to change or to click.
fn new_creating() {
    asked("worktrees-new-creating", Asked::New(Stage::Creating));
}

/// Not all of it could be taken back: what is left, and the way there.
fn new_failed() {
    asked("worktrees-new-failed", Asked::New(Stage::Failed));
}

fn new_narrow() {
    let look = Look {
        asked: Asked::New(Stage::Failed),
        width: 240.0,
        ..ALL
    };
    picture("worktrees-new-narrow", look);
}

/// The + opens the form with the keyboard in Name; leaving the box keeps it, Escape closes an open list, then the form.
fn new_clicks() {
    let theme = shot_theme(shot_themes()[0].1);
    let slot: Slot = Rc::new(RefCell::new(None));
    let acting = slot.clone();
    let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
        let ws = slotted(&acting);
        let left = right_panel_left(WIDE, PANEL);
        let top = CARD_INSET + HAIRLINE + TAB_BAR;
        let form = |cx: &mut VisualTestAppContext| {
            cx.run_until_parked();
            draw_again(cx, window);
            cx.read(|cx| ws.read(cx).form_for_shots())
        };
        let click = |cx: &mut VisualTestAppContext, x: f32, y: f32| {
            draw_again(cx, window);
            cx.simulate_click(window, point(px(left + x), px(y)), Modifiers::none());
        };
        let plus = |cx: &mut VisualTestAppContext| click(cx, PANEL - 20.0, top + HEADER / 2.0);
        let named = |open: bool| Some(("fix".to_string(), open));
        plus(cx);
        cx.simulate_input(window, "fix");
        assert_eq!(form(cx), named(false), "worktrees-new-clicks: typed");
        // From's field: the second line under the form's edge.
        let from = top + HEADER + 4.0 + 12.0 + 28.0 + 10.0 + 14.0;
        click(cx, 200.0, from);
        assert_eq!(form(cx), named(true), "From unfolds");
        cx.simulate_keystrokes(window, "escape");
        assert_eq!(form(cx), named(false), "Escape folds it");
        click(cx, 200.0, from);
        click(cx, 200.0, from);
        assert_eq!(form(cx), named(false), "a second click folds it too");
        cx.update_window(window, |_, window, cx| {
            ws.update(cx, |ws, cx| ws.focus_active(window, cx))
        })
        .expect("focus");
        assert_eq!(form(cx), named(false), "leaving the box keeps the form");
        // Back in Name, Escape closes it.
        click(cx, 200.0, from - 38.0);
        cx.simulate_keystrokes(window, "escape");
        assert_eq!(form(cx), None, "Escape closes it");
        plus(cx);
        assert_eq!(form(cx), Some((String::new(), false)), "empty again");
        plus(cx);
        assert_eq!(form(cx), None, "the + closes it");
        acting.borrow_mut().take();
    };
    let dims = size(px(WIDE), px(TALL));
    render_with(&theme, dims, build(theme, slot, ALL), act);
}

/// A real repository in a folder of its `name`, its `.env` ignored and to be copied into every worktree; none: no git
/// on this Mac.
pub(super) fn repository(name: &str) -> Option<PathBuf> {
    let git = fuxx_git::run::find_git()?;
    let repo = fuxx_base::test_temp::dir(name);
    let _ = std::fs::remove_dir_all(&repo);
    std::fs::create_dir_all(repo.join("src")).expect("make the repo");
    let repo = std::fs::canonicalize(&repo).expect("just made");
    let files = [
        (".gitignore", ".env\n"),
        (".worktreeinclude", ".env\n"),
        (".env", "KEY=1\n"),
        ("src/a.rs", "\n"),
    ];
    for (file, text) in files {
        std::fs::write(repo.join(file), text).expect("the repo's files");
    }
    scratch_git(&git, &repo, &["init", "-q", "-b", "main"]);
    scratch_git(&git, &repo, &["add", "."]);
    scratch_git(&git, &repo, &["commit", "-q", "-m", "one"]);
    Some(repo)
}

/// Create, on a real repository: Enter in Name makes the worktree with its `.env`, and the agent starts there, in the
/// pane that had the focus and in its project's group; a taken name comes back under the field, its text kept; an
/// agent without tabs of its own runs in a terminal there; a pane closed meanwhile gives way to the focused one;
/// Nothing opens the new row, and no tab.
fn new_made() {
    use fuxx_workspace::model::groups::GroupKey;
    use fuxx_workspace::model::split_tree::Axis;

    let n = "worktrees-new-made";
    let Some(repo) = repository("fuxx-ui-shots-new-worktree") else {
        println!("ui-shots: {n} skipped (no git on this Mac)");
        return;
    };
    let theme = shot_theme(shot_themes()[0].1);
    let slot: Slot = Rc::new(RefCell::new(None));
    let acting = slot.clone();
    let (main, at) = (repo.clone(), repo.clone());
    let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
        let ws = slotted(&acting);
        let at = |name: &str| at.join(".fuxx/worktrees").join(name);
        cx.update(|cx| {
            adjust(cx, |p: &mut PresetSettings| {
                p.presets = fuxx_agent::presets::builtins();
                p.presets.truncate(1);
                p.presets.push(fuxx_agent::presets::Preset {
                    name: "mine".into(),
                    command: "mine --go".into(),
                });
            })
        });
        on_ws(cx, window, &ws, |ws, _, cx| {
            ws.shot_agents_found(vec![Found::Yes, Found::Yes], cx)
        });
        let settled = |cx: &mut VisualTestAppContext| {
            cx.run_until_parked();
            draw_again(cx, window);
        };
        // The form open, its branches read.
        let open = |cx: &mut VisualTestAppContext| {
            draw_again(cx, window);
            let plus = point(
                px(right_panel_left(WIDE, PANEL) + PANEL - 20.0),
                px(CARD_INSET + HAIRLINE + TAB_BAR + HEADER / 2.0),
            );
            cx.simulate_click(window, plus, Modifiers::none());
            settled(cx);
        };
        let tabs = |cx: &mut VisualTestAppContext| cx.read(|cx| ws.read(cx).model.tabs().count());
        let pane = cx.read(|cx| ws.read(cx).model.focused_pane());
        assert_eq!(tabs(cx), 1, "{n}: the shell");

        open(cx);
        cx.simulate_input(window, "fix");
        cx.simulate_keystrokes(window, "enter");
        settled(cx);
        let env = std::fs::read_to_string(at("fix").join(".env"));
        assert_eq!(
            env.ok().as_deref(),
            Some("KEY=1\n"),
            "{n}: made, .env in it"
        );
        cx.read(|cx| {
            let ws = ws.read(cx);
            assert_eq!(ws.form_for_shots(), None, "{n}: the form closed");
            let tab = ws.model.focused_tab().expect("a tab");
            let agent = ws.model.data_of::<AgentData>(tab).expect("an agent's");
            assert_eq!(agent.cwd, at("fix"), "{n}: it starts there");
            assert_eq!(
                ws.model.locate(tab).map(|(_, pane)| pane),
                pane,
                "{n}: its pane"
            );
            let group = ws.places.project_key(GroupKey::Folder(at("fix")));
            assert_eq!(
                group,
                GroupKey::Folder(main.clone()),
                "{n}: its project's group"
            );
        });

        open(cx);
        cx.simulate_input(window, "fix");
        cx.simulate_keystrokes(window, "enter");
        settled(cx);
        let refused = cx
            .update_window(window, |_, window, cx| {
                ws.read(cx).refused_for_shots(window, cx)
            })
            .expect("the window");
        assert_eq!(
            refused,
            Some(("A branch has this name".into(), true)),
            "{n}"
        );
        let form = cx.read(|cx| ws.read(cx).form_for_shots());
        assert_eq!(form, Some(("fix".into(), false)), "{n}: the text is kept");

        // Asked for in a second pane, which is closed while git is at it.
        on_ws(cx, window, &ws, |ws, window, cx| {
            ws.split_pane(pane.expect("a pane"), Axis::Row, window, cx)
        });
        settled(cx);
        let before = tabs(cx);
        on_ws(cx, window, &ws, |ws, window, cx| {
            ws.create_for_shots("second", "mine", window, cx);
            assert_eq!(
                ws.being_made_for_shots(),
                Some("second"),
                "{n}: git is at it"
            );
            let beside = ws.model.focused_tab().expect("the split's");
            ws.close_tab(beside, window, cx);
        });
        settled(cx);
        assert_eq!(tabs(cx), before, "{n}: one closed, one opened");
        cx.read(|cx| {
            let ws = ws.read(cx);
            assert_eq!(ws.model.focused_pane(), pane, "{n}: the pane left");
            let session = &ws.sessions.items()[ws.sessions.active_index().expect("a terminal")];
            assert_eq!(
                session.project,
                Some(at("second")),
                "{n}: in a terminal there"
            );
            let preset = session.preset.as_ref().map(|p| p.command.as_str());
            assert_eq!(preset, Some("mine --go"), "{n}: which runs it");
        });

        // git said nothing of the branches: the first Create only reads them again.
        open(cx);
        on_ws(cx, window, &ws, |ws, window, cx| {
            ws.silent_for_shots();
            ws.create_for_shots("third", "Nothing", window, cx);
            assert_eq!(ws.being_made_for_shots(), None, "{n}: read again first");
        });
        settled(cx);
        assert!(!at("third").exists(), "{n}: not made yet");
        on_ws(cx, window, &ws, |ws, window, cx| {
            ws.create_for_shots("third", "Nothing", window, cx)
        });
        settled(cx);
        assert_eq!(tabs(cx), before, "{n}: no tab");
        let (folded, row) = cx.read(|cx| {
            let (folded, row) = ws.read(cx).panels.worktrees.state_for_shots();
            (folded, row.map(Path::to_path_buf))
        });
        assert_eq!((folded[1], row), (false, Some(at("third"))), "{n}: its row");
        acting.borrow_mut().take();
    };
    let shown = repo.clone();
    let build = right_panel_workspace(theme, repo.clone(), PANEL, KEY, slot, move |ws| {
        ws.panels.changes.show_for_shots(shown.clone(), true, None);
        let panel = &mut ws.panels.worktrees;
        panel.show_for_shots(&shown, Demo::MainOnly, None, [false, true]);
    });
    render_with(&theme, size(px(WIDE), px(TALL)), build, act);
    let _ = std::fs::remove_dir_all(&repo);
}
