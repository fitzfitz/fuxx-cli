//! What the branch popup does beyond a switch (M11bp): a new branch, the files in the way, a worktree, the row's menu, a
//! new name, a branch that goes; and all of it on a real repository.

use std::cell::RefCell;
use std::rc::Rc;

use fuxx_git::branch_list::{FileState, Head, InWay};
use fuxx_workspace::model::split_tree::Axis;
use gpui::Bounds;

use super::branch::{branch_switcher_of, scratch_git, settle_until};
use super::branch_popup::{DIMS, Popup, Seen, plain, popup, scene, seeded};
use super::chrome::on_ws;
use super::new_worktree::repository;
use super::right_sidebar::right_panel_workspace;
use super::*;
use crate::agent_detect::Found;
use crate::agent_settings::PresetSettings;
use crate::agent_tab::tab_item::AgentData;
use crate::branch_switcher::BranchSwitcher;
use crate::workspace::At;
use crate::worktrees_panel::KEY;

/// This file, as `file!()` gives it (`registry::AREAS`).
pub(super) const FILE: &str = file!();

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    scene("branch-popup-new", new, Themes::Both),
    scene("branch-popup-new-bad", new_bad, Themes::Both),
    scene("branch-popup-way", way, Themes::Both),
    scene("branch-popup-way-long", way_long, Themes::Both),
    scene("branch-popup-tree", tree, Themes::Both),
    scene("branch-popup-tree-making", tree_making, Themes::Both),
    scene("branch-popup-menu", menu, Themes::Both),
    scene("branch-popup-rename", rename, Themes::Both),
    scene("branch-popup-delete", delete, Themes::Both),
    Scene {
        kind: Kind::State,
        ..scene("branch-popup-real", real, Themes::One)
    },
];

/// On feature/rows, the default branch another one.
fn on_rows(window: &mut Window, cx: &mut Context<BranchSwitcher>) -> BranchSwitcher {
    let mut snapshot = switcher_snapshot();
    snapshot.head = Head::Branch("feature/rows".into());
    seeded(snapshot, &[], window, cx).looked_round(Vec::new(), &[])
}

/// On main, spike all in it, feature/rows two commits ahead.
fn looked(window: &mut Window, cx: &mut Context<BranchSwitcher>) -> BranchSwitcher {
    plain(window, cx)
        .looked_round(Vec::new(), &["spike"])
        .lacking(&[("feature/rows", 2), ("feature/old", 1)])
}

fn texts(p: &mut Popup) -> Vec<String> {
    p.read(BranchSwitcher::confirm_texts).expect("a step")
}

fn items(p: &mut Popup) -> Vec<String> {
    p.read(BranchSwitcher::menu_texts).expect("the menu")
}

/// How much of `color` is on the row's second line.
fn on_line_two<T>(
    seen: &Seen<T>,
    row: Bounds<Pixels>,
    color: alacritty_terminal::vte::ansi::Rgb,
) -> usize {
    let (left, right) = (f32::from(row.left()), f32::from(row.right()));
    (30..44)
        .map(|y| f32::from(row.top()) + y as f32)
        .map(|y| seen.count(color, y, left + 36.0, right - 26.0))
        .sum()
}

/// `branch-popup-new`: a name no branch has: to make, from the default branch, or (⇥) from where you are.
fn new() {
    let act = |p: &mut Popup| {
        p.write("fix rows");
        assert_eq!(
            p.lines(),
            ["Create fix-rows", "Check out fix-rows from origin"]
        );
        assert_eq!(p.lit().as_deref(), Some("Create fix-rows"));
        let from = |p: &mut Popup| {
            p.press("enter");
            let asked = texts(p);
            assert_eq!(p.read(|sw| sw.buttons())[1], ("Create", true));
            p.press("escape");
            (asked[0].clone(), asked[1].clone())
        };
        let title = "feature/rows \u{2192} fix-rows".to_string();
        let main = (title.clone(), "A new branch, from main".to_string());
        assert_eq!(from(p), main);
        p.press("tab");
        let here = (title, "A new branch, from feature/rows".to_string());
        assert_eq!(from(p), here);
        p.press("tab");
        assert_eq!(from(p), main, "and back");
        p.row("Create fix-rows")
    };
    popup("branch-popup-new", DIMS, on_rows, act, |seen| {
        let row = seen.at;
        // The bar of the plus, a hair thin: somewhere near the row's middle.
        let (left, mid) = (f32::from(row.left()), f32::from(row.center().y));
        let plus: usize = (-4..=4)
            .map(|by| mid + by as f32 / 2.0)
            .map(|y| seen.count(seen.ui.accent, y, left + 8.0, left + 32.0))
            .sum();
        assert!(plus >= 4, "{}: its plus: {plus}", seen.n);
    });
}

/// `branch-popup-new-bad`: a name that can't be says why, and Enter does nothing.
fn new_bad() {
    let act = |p: &mut Popup| {
        p.write("feature");
        p.press("up up");
        assert_eq!(p.lit().as_deref(), Some("Create feature"));
        p.press("enter cmd-enter");
        assert_eq!(p.read(BranchSwitcher::confirm_texts), None);
        p.row("Create feature")
    };
    popup("branch-popup-new-bad", DIMS, on_rows, act, |seen| {
        let red = on_line_two(&seen, seen.at, seen.ui.menu_danger);
        assert!(red >= 20, "{}: why, in red: {red}", seen.n);
    });
}

/// `branch-popup-way`: Enter on a branch with files in its way shows them.
fn way() {
    let act = |p: &mut Popup| {
        p.press("down down enter");
        assert_eq!(
            texts(p),
            [
                "3 files are in the way of feature/old",
                "src/0.rs modified",
                "src/1.rs modified",
                "src/2.rs modified",
            ]
        );
        let both = [("Back", true), ("Open in a worktree", true)];
        assert_eq!(p.read(BranchSwitcher::buttons), both);
        p.press("escape");
        assert_eq!(p.lit().as_deref(), Some("feature/old"), "back on its row");
        p.press("enter");
    };
    popup("branch-popup-way", DIMS, plain, act, |_| {});
}

/// `branch-popup-way-long`: more files than are seen scroll with ↑ ↓; a long path keeps its end.
fn way_long() {
    fn make(window: &mut Window, cx: &mut Context<BranchSwitcher>) -> BranchSwitcher {
        let states = [
            FileState::Modified,
            FileState::Staged,
            FileState::Deleted,
            FileState::New,
        ];
        let deep = "components/".repeat(9);
        let files: InWay = (0..60)
            .map(|i| match i % 5 {
                2 => (format!("crates/app/src/{deep}row_{i:02}.rs"), i),
                _ => (format!("src/table/row_{i:02}.rs"), i),
            })
            .map(|(path, i)| (path.into(), states[i % 4]))
            .collect();
        BranchSwitcher::seeded(
            switcher_repo(),
            Vec::new(),
            switcher_snapshot(),
            [("feature/old".to_string(), files)].into(),
            None,
            window,
            cx,
        )
    }
    let act = |p: &mut Popup| {
        p.press("down down enter");
        assert_eq!(texts(p).len(), 61);
        let tall = f32::from(p.panel().size.height);
        assert!(tall < 420.0, "no taller than nine of them: {tall}");
        assert_eq!(p.read(BranchSwitcher::way_scrolled), 0.0);
        p.press("down down");
        let by = p.read(BranchSwitcher::way_scrolled);
        assert!(by > 0.0, "it scrolls: {by}");
        p.press("up up up");
        assert_eq!(p.read(BranchSwitcher::way_scrolled), 0.0, "and back");
        p.press("down");
    };
    popup("branch-popup-way-long", DIMS, make, act, |_| {});
}

/// The step for a new branch in a worktree.
fn new_tree(p: &mut Popup) {
    p.write("fix rows");
    p.press("cmd-enter");
}

/// `branch-popup-tree`: ⌘Enter asks what opens in the worktree; ← → choose.
fn tree() {
    let act = |p: &mut Popup| {
        new_tree(p);
        let shown = texts(p);
        let at = ".fuxx/worktrees/fix-rows";
        assert_eq!(shown[..3], ["fix-rows", "from main", at]);
        // The agents there are, as the settings call them.
        let chosen = |p: &mut Popup| {
            let all = texts(p);
            let on = all.iter().position(|name| name.ends_with('*'));
            on.expect("one is chosen") - 3
        };
        let last = shown.len() - 4;
        assert_eq!((shown[3].as_str(), last > 1), ("claude*", true));
        p.press("right");
        assert_eq!(chosen(p), 1);
        p.press("left left");
        assert_eq!(chosen(p), last, "round, to Terminal");
        p.press("right");
        assert_eq!(chosen(p), 0);
    };
    popup("branch-popup-tree", DIMS, on_rows, act, |_| {});
}

/// `branch-popup-tree-making`: git is at it: nothing to choose, only to close.
fn tree_making() {
    let act = |p: &mut Popup| {
        new_tree(p);
        p.press("enter");
        let before = texts(p);
        p.press("right enter cmd-enter");
        assert_eq!(texts(p), before);
        p.read(BranchSwitcher::switch_bounds).expect("Open")
    };
    popup("branch-popup-tree-making", DIMS, on_rows, act, |seen| {
        let open = seen.at;
        let (left, right) = (f32::from(open.left()), f32::from(open.right()));
        let y = f32::from(open.top()) + 3.0;
        let filled = seen.count(seen.ui.accent, y, left + 8.0, right - 8.0);
        assert_eq!(filled, 0, "{}: Open can't be pressed", seen.n);
    });
}

/// `branch-popup-menu`: what can be done with a branch, and why the rest can't.
fn menu() {
    let act = |p: &mut Popup| {
        p.press("right");
        assert_eq!(
            items(p),
            [
                "Switch (\u{21b5})",
                "Open in a worktree\u{2026} (\u{2318}\u{21b5})",
                "-",
                "Copy name",
                "Rename: It is on origin too",
                "-",
                "Delete: 2 commits aren't in main",
            ]
        );
        p.press("escape down down right");
        let old = items(p);
        assert_eq!(old[0], "See what's in the way (\u{21b5})");
        assert_eq!(old[6], "Delete: 1 commit isn't in main");
        p.press("escape up right up");
        let spike = items(p);
        assert_eq!(spike[4..], ["Rename", "-", "Delete\u{2026}"]);
        let menu = p.read(BranchSwitcher::menu_bounds).expect("drawn");
        let row = p.row("spike");
        let under = f32::from(menu.top() - row.bottom());
        assert!((0.0..8.0).contains(&under), "under its row: {under}");
        menu
    };
    popup("branch-popup-menu", DIMS, looked, act, |seen| {
        let menu = seen.at;
        let (left, right) = (f32::from(menu.left()), f32::from(menu.right()));
        let last = f32::from(menu.bottom()) - 21.0;
        let red: usize = (0..8)
            .map(|y| seen.count(seen.ui.menu_danger, last + y as f32, left, right))
            .sum();
        assert!(red >= 10, "{}: Delete… is lit, in red: {red}", seen.n);
    });
}

/// `branch-popup-rename`: the name is typed in its row; one that can't be says why there.
fn rename() {
    let act = |p: &mut Popup| {
        p.press("down right down down down enter");
        assert_eq!(p.read(BranchSwitcher::menu_texts), None);
        p.write("feature");
        p.press("enter");
        assert_eq!(p.lit().as_deref(), Some("spike"), "still in its row");
        p.row("spike")
    };
    popup("branch-popup-rename", DIMS, looked, act, |seen| {
        let red = on_line_two(&seen, seen.at, seen.ui.menu_danger);
        assert!(red >= 20, "{}: why, in red: {red}", seen.n);
    });
}

/// `branch-popup-delete`: asked before a branch goes; Esc is back on its row.
fn delete() {
    let act = |p: &mut Popup| {
        p.press("down right up enter");
        assert_eq!(texts(p), ["Delete spike? All in main"]);
        assert_eq!(p.read(BranchSwitcher::buttons)[1], ("Delete", true));
        p.press("escape");
        assert_eq!(p.lit().as_deref(), Some("spike"));
        p.press("right up enter");
    };
    popup("branch-popup-delete", DIMS, looked, act, |_| {});
}

/// `branch-popup-real`, on a real repository: a new branch in a worktree opens its agent there, `.env` and all; a
/// terminal opens on a branch that was there, its popup closed and its pane gone meanwhile; the branch of that worktree
/// leads to its tab; a branch that is all in main is renamed, then goes; files in the way stay as they are while their
/// branch opens elsewhere; one only origin has tracks origin's; and a worktree moved away is told of.
fn real() {
    let n = "branch-popup-real";
    let Some(repo) = repository("fuxx-ui-shots-branch-popup") else {
        println!("ui-shots: {n} skipped (no git on this Mac)");
        return;
    };
    let git = fuxx_git::run::find_git().expect("it made the repository");
    for name in ["feat", "old"] {
        scratch_git(&git, &repo, &["branch", name]);
    }
    let theme = shot_theme(shot_themes()[0].1);
    let slot: Slot = Rc::new(RefCell::new(None));
    let (acting, root) = (slot.clone(), repo.clone());
    let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
        let ws = slotted(&acting);
        let at = |name: &str| root.join(".fuxx/worktrees").join(name);
        let branches = || {
            let all = ["for-each-ref", "--format=%(refname:lstrip=2)", "refs/heads"];
            scratch_git(&git, &root, &all)
        };
        cx.update(|cx| {
            adjust(cx, |p: &mut PresetSettings| {
                p.presets = fuxx_agent::presets::builtins();
                p.presets.truncate(1);
            })
        });
        on_ws(cx, window, &ws, |ws, _, cx| {
            ws.shot_agents_found(vec![Found::Yes], cx)
        });
        // The popup, open and read.
        let open = |cx: &mut VisualTestAppContext| {
            let folder = root.clone();
            on_ws(cx, window, &ws, |ws, window, cx| {
                ws.open_branch_switcher_in(folder, window, cx)
            });
            let sw = branch_switcher_of(cx, &ws).expect("the popup is open");
            let read = settle_until(cx, window, 10, |cx| {
                cx.read(|cx| sw.read(cx).repo_name().is_some())
            });
            assert!(read, "{n}: it is read");
            sw
        };
        let step = |cx: &mut VisualTestAppContext, sw: &gpui::Entity<BranchSwitcher>| {
            let shown = settle_until(cx, window, 10, |cx| {
                cx.read(|cx| sw.read(cx).confirm_texts().is_some())
            });
            assert!(shown, "{n}: the step");
            cx.read(|cx| sw.read(cx).confirm_texts()).expect("the step")
        };
        let tabs = |cx: &mut VisualTestAppContext| cx.read(|cx| ws.read(cx).model.tabs().count());
        let pane = cx.read(|cx| ws.read(cx).model.focused_pane());

        // A new branch, an agent on it.
        let sw = open(cx);
        cx.simulate_input(window, "my fix");
        press_keys(cx, window, "cmd-enter");
        let shown = step(cx, &sw);
        assert_eq!(
            shown[..3],
            ["my-fix", "from main", ".fuxx/worktrees/my-fix"]
        );
        press_keys(cx, window, "enter");
        let closed = settle_until(cx, window, 10, |cx| branch_switcher_of(cx, &ws).is_none());
        assert!(closed, "{n}: made, the popup closed");
        cx.read(|cx| {
            let ws = ws.read(cx);
            let tab = ws.model.focused_tab().expect("a tab");
            let agent = ws.model.data_of::<AgentData>(tab).expect("an agent's");
            assert_eq!(agent.cwd, at("my-fix"), "{n}: it starts there");
            let its = ws.model.locate(tab).map(|(_, pane)| pane);
            assert_eq!(its, pane, "{n}: in the pane that had the focus");
        });
        assert!(at("my-fix").join(".env").exists(), "{n}: .env came along");
        assert_eq!(branches(), "feat\nmain\nmy-fix\nold");

        // A terminal on feat, from a second pane; pane and popup are closed while git is at it.
        on_ws(cx, window, &ws, |ws, window, cx| {
            ws.split_pane(pane.expect("a pane"), Axis::Row, window, cx)
        });
        settle(cx, window);
        let before = tabs(cx);
        let sw = open(cx);
        cx.simulate_input(window, "feat");
        press_keys(cx, window, "cmd-enter");
        assert_eq!(step(cx, &sw)[0], "feat");
        press_keys(cx, window, "left");
        cx.update_window(window, |_, window, cx| {
            sw.update(cx, |sw, cx| sw.press_enter(window, cx))
        })
        .expect("Enter");
        on_ws(cx, window, &ws, |ws, window, cx| {
            ws.overlay.close();
            let beside = ws.model.focused_tab().expect("the split's");
            ws.close_tab(beside, window, cx);
        });
        assert!(!at("feat").exists(), "{n}: git is still at it");
        let opened = settle_until(cx, window, 10, |cx| tabs(cx) == before);
        assert!(opened, "{n}: one closed, one opened");
        cx.read(|cx| {
            let ws = ws.read(cx);
            assert_eq!(ws.model.focused_pane(), pane, "{n}: the pane left");
            let session = &ws.sessions.items()[ws.sessions.active_index().expect("a terminal")];
            assert_eq!(session.project, Some(at("feat")), "{n}: a terminal there");
        });
        assert!(branch_switcher_of(cx, &ws).is_none(), "{n}: still closed");

        // old is all in main: it gets a new name, then goes.
        let sw = open(cx);
        cx.simulate_input(window, "old");
        let merged = settle_until(cx, window, 10, |cx| {
            let lines = cx.read(|cx| sw.read(cx).line_texts());
            lines.contains(&"old \u{b7} in main".to_string())
        });
        assert!(merged, "{n}: looked round");
        press_keys(cx, window, "right down down down enter");
        cx.simulate_input(window, "older");
        press_keys(cx, window, "enter");
        let named = settle_until(cx, window, 10, |cx| {
            cx.read(|cx| sw.read(cx).selected_label().as_deref() == Some("older"))
        });
        assert!(named, "{n}: its row, by its new name");
        assert_eq!(branches(), "feat\nmain\nmy-fix\nolder");
        let foot = cx.read(|cx| sw.read(cx).foot());
        assert_eq!(foot.as_deref(), Some("Renamed to older"));
        settle(cx, window);
        press_keys(cx, window, "right up enter");
        assert_eq!(step(cx, &sw), ["Delete older? All in main"]);
        press_keys(cx, window, "enter");
        let gone = settle_until(cx, window, 10, |cx| {
            cx.read(|cx| sw.read(cx).foot().as_deref() == Some("Deleted older"))
        });
        assert!(gone, "{n}: {:?}", cx.read(|cx| sw.read(cx).foot()));
        assert_eq!(branches(), "feat\nmain\nmy-fix");
        press_keys(cx, window, "escape");

        // feat's worktree has a tab: Enter on feat goes there. A scene's own terminals stand in your home folder, so this
        // one is started in the worktree.
        on_ws(cx, window, &ws, |ws, window, cx| {
            let cat = vec!["/bin/cat".to_string()];
            let tab = At::Tab(ws.model.focused_pane().expect("a pane"));
            ws.open_shot_program(None, None, cat, Some(&at("feat")), "", tab, window, cx);
        });
        let line =
            |cx: &mut VisualTestAppContext, sw: &gpui::Entity<BranchSwitcher>, name: &str| {
                let mark = |cx: &mut VisualTestAppContext| {
                    let lines = cx.read(|cx| sw.read(cx).line_texts());
                    let start = format!("{name} \u{b7} ");
                    lines.into_iter().find(|line| line.starts_with(&start))
                };
                settle_until(cx, window, 5, |cx| {
                    cx.read(|cx| sw.read(cx).looked_for_shots()) && mark(cx).is_some()
                });
                mark(cx)
            };
        let theirs = cx
            .read(|cx| ws.read(cx).model.focused_tab())
            .expect("feat's");
        let first = cx.read(|cx| ws.read(cx).model.tabs().map(|t| t.id).next());
        on_ws(cx, window, &ws, |ws, window, cx| {
            ws.select_tab(first.expect("a tab"), window, cx)
        });
        let sw = open(cx);
        cx.simulate_input(window, "feat");
        let there = line(cx, &sw, "feat");
        assert_eq!(there.as_deref(), Some("feat \u{b7} Terminal open"), "{n}");
        press_keys(cx, window, "enter");
        assert!(branch_switcher_of(cx, &ws).is_none(), "{n}: it went there");
        let now = cx.read(|cx| ws.read(cx).model.focused_tab());
        assert_eq!(now, Some(theirs), "{n}: feat's tab");

        // Files in the way: the branch opens in a folder of its own, and yours stay as they are.
        scratch_git(&git, &root, &["switch", "-q", "-c", "clash"]);
        std::fs::write(root.join("src/a.rs"), "theirs\n").expect("write");
        scratch_git(&git, &root, &["commit", "-q", "-am", "theirs"]);
        scratch_git(&git, &root, &["switch", "-q", "main"]);
        std::fs::write(root.join("src/a.rs"), "mine\n").expect("write");
        let sw = open(cx);
        cx.simulate_input(window, "clash");
        line(cx, &sw, "clash");
        press_keys(cx, window, "enter");
        assert_eq!(
            step(cx, &sw),
            ["1 file is in the way of clash", "src/a.rs modified"]
        );
        press_keys(cx, window, "cmd-enter");
        let asked = settle_until(cx, window, 10, |cx| {
            cx.read(|cx| sw.read(cx).confirm_texts().is_some_and(|t| t[0] == "clash"))
        });
        assert!(asked, "{n}: what opens in it");
        press_keys(cx, window, "left enter");
        let closed = settle_until(cx, window, 10, |cx| branch_switcher_of(cx, &ws).is_none());
        assert!(closed, "{n}: made");
        let read = |at: PathBuf| std::fs::read_to_string(at.join("src/a.rs")).expect("read");
        assert_eq!(
            (read(at("clash")), read(root.clone())),
            ("theirs\n".into(), "mine\n".into())
        );
        let here = scratch_git(&git, &root, &["branch", "--show-current"]);
        assert_eq!(here, "main", "{n}: this folder stays");

        // A branch only origin has: here, on its own folder, it tracks origin's.
        let bare = root.join(".git/other.git");
        let bare = bare.to_str().expect("a path");
        scratch_git(&git, &root, &["init", "-q", "--bare", bare]);
        scratch_git(&git, &root, &["remote", "add", "origin", bare]);
        scratch_git(&git, &root, &["push", "-q", "origin", "main:shared"]);
        scratch_git(&git, &root, &["fetch", "-q", "origin"]);
        let sw = open(cx);
        cx.simulate_input(window, "shared");
        press_keys(cx, window, "cmd-enter");
        assert_eq!(step(cx, &sw)[0], "shared");
        press_keys(cx, window, "left enter");
        let closed = settle_until(cx, window, 10, |cx| branch_switcher_of(cx, &ws).is_none());
        assert!(closed, "{n}: made");
        let up = ["rev-parse", "--abbrev-ref", "shared@{upstream}"];
        assert_eq!(scratch_git(&git, &root, &up), "origin/shared", "{n}");

        // Its folder is moved away: the row says so, and Enter where it was.
        std::fs::rename(at("shared"), root.join(".git/moved")).expect("move it");
        let sw = open(cx);
        cx.simulate_input(window, "shared");
        let gone = line(cx, &sw, "shared");
        assert_eq!(
            gone.as_deref(),
            Some("shared \u{b7} worktree folder missing"),
            "{n}"
        );
        press_keys(cx, window, "enter");
        let why = cx.read(|cx| sw.read(cx).note()).unwrap_or_default();
        assert!(why.ends_with("shared isn't on this disk"), "{n}: {why}");
        press_keys(cx, window, "escape");
        acting.borrow_mut().take();
    };
    let build = right_panel_workspace(theme, repo.clone(), 300.0, KEY, slot, |_| {});
    render_with(&theme, DIMS, build, act);
    let _ = std::fs::remove_dir_all(&repo);
}
