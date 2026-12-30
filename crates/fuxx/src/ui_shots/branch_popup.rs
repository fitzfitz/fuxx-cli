//! The branch popup's look (M11bp): the list, every mark, the question, a fetch, nothing to list, a narrow window, over a
//! page, and with Reduce Motion. What it does is `branch.rs`'s.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use fuxx_git::branch_list::{LocalRef, Track};
use fuxx_git::branches::Snapshot;
use gpui::{Bounds, Entity, Modifiers};

use super::branch::{branch_switcher_of, in_way, open_switcher_with};
use super::over_page::{beside_a_page, drawn};
use super::*;
use crate::branch_switcher::{BranchSwitcher, Who};

/// This file, as `file!()` gives it (`registry::AREAS`).
pub(super) const FILE: &str = file!();

pub(super) const fn scene(name: &'static str, run: fn(), themes: Themes) -> Scene {
    Scene {
        name,
        run,
        themes,
        serial: false,
        kind: Kind::Visual,
        sources: &[
            "crates/fuxx/src/branch_switcher/",
            "crates/fuxx-git/src/branch_list.rs",
            "crates/fuxx-ui/src/components/overlay_panel.rs",
            "crates/fuxx-ui/src/components/panel_edge.rs",
            "crates/fuxx-ui/src/components/name_input/mod.rs",
        ],
    }
}

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    scene("branch-popup-list", list, Themes::Both),
    scene("branch-popup-marks", marks, Themes::Both),
    scene("branch-popup-ask", ask, Themes::Both),
    scene("branch-popup-fetching", fetching, Themes::Both),
    scene("branch-popup-empty", empty, Themes::Both),
    scene("branch-popup-narrow", narrow, Themes::One),
    scene("branch-popup-over-page", over_page, Themes::One),
    scene("branch-popup-still", still, Themes::One),
];

pub(super) const DIMS: Size<Pixels> = size(px(1000.0), px(640.0));
/// A row's height, and its name's middle from its top.
const ROW: f32 = 53.0;
const NAME_MID: f32 = 18.0;

/// The popup, open and with the keyboard.
pub(super) struct Popup<'a> {
    pub(super) cx: &'a mut VisualTestAppContext,
    window: AnyWindowHandle,
    pub(super) sw: Entity<BranchSwitcher>,
}

impl Popup<'_> {
    pub(super) fn read<R>(&mut self, look: impl FnOnce(&BranchSwitcher) -> R) -> R {
        self.cx.read(|cx| look(self.sw.read(cx)))
    }

    pub(super) fn press(&mut self, keys: &str) {
        press_keys(self.cx, self.window, keys);
    }

    pub(super) fn write(&mut self, text: &str) {
        self.cx.simulate_input(self.window, text);
        settle(self.cx, self.window);
    }

    pub(super) fn lines(&mut self) -> Vec<String> {
        self.read(BranchSwitcher::line_texts)
    }

    pub(super) fn lit(&mut self) -> Option<String> {
        self.read(BranchSwitcher::selected_label)
    }

    pub(super) fn row(&mut self, label: &str) -> Bounds<Pixels> {
        self.read(|sw| sw.row_bounds(label))
            .unwrap_or_else(|| panic!("no row {label}"))
    }

    /// Where it is, its edge too.
    pub(super) fn panel(&mut self) -> Bounds<Pixels> {
        let inside = self.read(BranchSwitcher::panel_bounds);
        inside.expect("the popup is drawn").dilate(px(1.0))
    }
}

/// What a picture is checked with.
pub(super) struct Seen<T> {
    shot: Shot,
    dims: Size<Pixels>,
    pub(super) ui: UiColors,
    pub(super) n: String,
    /// What `act` found.
    pub(super) at: T,
}

impl<T> Seen<T> {
    /// How many pixels are `color` at `y`, from `x0` to `x1`.
    pub(super) fn count(
        &self,
        color: alacritty_terminal::vte::ansi::Rgb,
        y: f32,
        x0: f32,
        x1: f32,
    ) -> usize {
        count_along(&self.shot, self.dims, color, y, x0, x1)
    }
}

/// Scene `name`: the popup `make` builds, after `act`, in each theme; `check` reads its picture.
pub(super) fn popup<T: 'static>(
    name: &'static str,
    dims: Size<Pixels>,
    make: fn(&mut Window, &mut Context<BranchSwitcher>) -> BranchSwitcher,
    act: impl Fn(&mut Popup) -> T + Copy + 'static,
    check: impl Fn(Seen<T>),
) {
    for &(slug, theme) in shot_themes() {
        let theme = shot_theme(theme);
        let slot: Slot = Default::default();
        let build = palette_build(theme, slot.clone());
        let found: Rc<RefCell<Option<T>>> = Rc::default();
        let keep = found.clone();
        let shot = render_with(&theme, dims, build, move |cx, window| {
            let ws = slotted(&slot);
            open_switcher_with(cx, window, &ws, make);
            let sw = branch_switcher_of(cx, &ws).expect("the popup is open");
            *keep.borrow_mut() = Some(act(&mut Popup { cx, window, sw }));
            slot.borrow_mut().take();
        });
        save_shot(name, slug, &shot);
        let at = found.borrow_mut().take().expect("it was looked at");
        check(Seen {
            shot,
            dims,
            ui: theme.ui(),
            n: format!("{name}-{slug}"),
            at,
        });
        println!("ui-shots: {name}-{slug} ok");
    }
}

pub(super) fn local(name: &str, hours: i64, subject: &str) -> LocalRef {
    LocalRef {
        name: name.into(),
        upstream: None,
        track: Track::None,
        date: hours_ago(hours),
        subject: subject.into(),
        commit: name.into(),
        worktree: None,
        linked: false,
    }
}

pub(super) fn folder(name: &str) -> PathBuf {
    PathBuf::from("/Users/me/code/api.worktrees").join(name)
}

/// `snapshot`, seeded, fetched four minutes ago; feature/old has 3 files in the way.
pub(super) fn seeded(
    snapshot: Snapshot,
    programs: &[&str],
    window: &mut Window,
    cx: &mut Context<BranchSwitcher>,
) -> BranchSwitcher {
    let programs = programs.iter().map(|p| p.to_string()).collect();
    let counted = [
        ("feature/old".to_string(), in_way(3)),
        ("feature/rows".to_string(), in_way(0)),
    ];
    let repo = switcher_repo();
    BranchSwitcher::seeded(repo, programs, snapshot, counted.into(), None, window, cx)
        .fetched_ago(Duration::from_secs(4 * 60 + 30))
}

pub(super) fn plain(window: &mut Window, cx: &mut Context<BranchSwitcher>) -> BranchSwitcher {
    seeded(switcher_snapshot(), &[], window, cx)
}

/// More branches than the list is tall.
fn many(window: &mut Window, cx: &mut Context<BranchSwitcher>) -> BranchSwitcher {
    let mut snapshot = switcher_snapshot();
    let more = [
        ("chore/deps", "Newer dependencies"),
        ("docs/install", "How to install it"),
        ("fix/scroll-jump", "Keep the place when a line is added"),
        ("release/0.9", "Version 0.9"),
    ];
    let older = (900..).step_by(300).zip(more);
    let older = older.map(|(hours, (name, subject))| local(name, hours, subject));
    snapshot.local.extend(older);
    seeded(snapshot, &[], window, cx)
}

/// `branch-popup-list`: the lit row keeps clear of the list's ends all the way down and back; text lights its letters
/// and leaves the card out; the list fades only where more is.
fn list() {
    let act = |p: &mut Popup| {
        let panel = p.panel();
        assert_eq!(f32::from(panel.size.width), 600.0);
        assert_eq!(p.lit().as_deref(), Some("feature/rows"));
        let (by, tall) = p.read(BranchSwitcher::list_scrolled);
        assert_eq!(
            (by, tall),
            (0.0, 404.0),
            "at its top, and as tall as it gets"
        );
        let names = |p: &mut Popup| {
            let lit = p.lit().expect("a lit row");
            let row = p.row(&lit);
            let list = p.row("feature/rows").top();
            (lit, row, list)
        };
        let mut seen = vec![names(p).0];
        for _ in 0..8 {
            p.press("down");
            let (lit, row, first) = names(p);
            let (by, tall) = p.read(BranchSwitcher::list_scrolled);
            // The list's top on the screen: its first row is a heading under it.
            let top = f32::from(first) + by - 36.0;
            let (above, below) = (
                f32::from(row.top()) - top,
                top + tall - f32::from(row.bottom()),
            );
            assert!(above >= 0.0 && below >= 0.0, "{lit}: {above}, {below}");
            seen.push(lit);
        }
        assert_eq!(
            seen.last().map(String::as_str),
            Some("feature/rows"),
            "round: {seen:?}"
        );
        assert_eq!(
            p.read(BranchSwitcher::list_scrolled).0,
            0.0,
            "back at its top"
        );
        p.write("fix");
        assert_eq!(
            p.lines(),
            [
                "Local",
                "fix/scroll-jump · local only",
                "On origin",
                "fix-login",
                "New",
                "Create fix",
                "Check out fix from origin",
            ]
        );
        assert!(
            p.panel().size.height < panel.size.height,
            "as tall as its rows"
        );
        p.press("backspace backspace backspace");
        assert_eq!(p.panel(), panel, "as it was");
        (p.row("feature/rows"), p.row("spike"))
    };
    popup("branch-popup-list", DIMS, many, act, |seen| {
        let (lit, other) = seen.at;
        assert_eq!(f32::from(lit.size.height), ROW);
        let at = |row: Bounds<Pixels>| {
            let (x, y) = (f32::from(row.right()) - 40.0, f32::from(row.top()) + 5.0);
            pixel_at(&seen.shot, seen.dims, x, y)
        };
        let panel = seen.ui.panel;
        assert!(gap(at(other), panel) <= 3, "{}: a row has no fill", seen.n);
        assert!(
            gap(at(lit), panel) > 3,
            "{}: the lit row has the light",
            seen.n
        );
    });
}

/// `branch-popup-marks`: each row's one mark, a branch in each state.
fn marks() {
    fn make(window: &mut Window, cx: &mut Context<BranchSwitcher>) -> BranchSwitcher {
        let mut snapshot = switcher_snapshot();
        let held = |name: &str, hours| LocalRef {
            worktree: Some(folder(name)),
            linked: false,
            ..local(name, hours, "Work on it")
        };
        let gone = LocalRef {
            upstream: Some("origin/pushed".into()),
            track: Track::Gone,
            ..local("pushed", 1000, "Merged and deleted there")
        };
        snapshot.local.splice(
            1..1,
            [
                held("agent/rows", 1),
                held("agent/login", 1),
                held("by-hand", 2),
                held("elsewhere", 2),
                held("lost", 3),
                held("free", 3),
            ],
        );
        snapshot
            .local
            .extend([gone, local("merged", 1001, "All in main")]);
        let who = [
            ("agent/rows", Who::Agent("claude", Status::Working)),
            ("agent/login", Who::Agent("claude", Status::Waiting)),
            ("by-hand", Who::Terminal),
            ("elsewhere", Who::Outside),
            ("lost", Who::Missing),
            ("free", Who::Nobody),
        ];
        let who = who.map(|(name, who)| (folder(name), who));
        seeded(snapshot, &[], window, cx).looked_round(who.into(), &["merged"])
    }
    let act = |p: &mut Popup| {
        assert_eq!(
            p.lines(),
            [
                "main · You are here · 1 uncommitted",
                "Local",
                "agent/rows · Claude working",
                "agent/login · Claude waits for you",
                "by-hand · Terminal open",
                "elsewhere · In use outside fuxx",
                "lost · worktree folder missing",
                "free · Worktree",
                "feature/rows · ↑2 ↓1",
                "spike · local only",
                "feature/old · 3 files in the way",
                "pushed · gone from origin",
                "merged · in main",
                "On origin",
                "fix-login",
            ]
        );
        (p.row("agent/rows"), p.row("agent/login"), p.row("lost"))
    };
    popup("branch-popup-marks", DIMS, make, act, |seen| {
        let (works, waits, lost) = seen.at;
        let count = |row: Bounds<Pixels>, color| {
            let right = f32::from(row.right());
            seen.count(
                color,
                f32::from(row.center().y),
                right - 220.0,
                right - 26.0,
            )
        };
        let ui = &seen.ui;
        assert!(count(works, ui.ring_working) >= 4, "{}: its dot", seen.n);
        assert!(count(waits, ui.ring_waiting) >= 4, "{}: its dot", seen.n);
        assert!(count(lost, ui.menu_danger) >= 4, "{}: in red", seen.n);
    });
}

/// `branch-popup-ask`: the question; a key pressed while it still comes in is not lost.
fn ask() {
    fn make(window: &mut Window, cx: &mut Context<BranchSwitcher>) -> BranchSwitcher {
        seeded(switcher_snapshot(), &["Claude Code"], window, cx)
    }
    let act = |p: &mut Popup| {
        with_motion(p.cx);
        p.cx.simulate_keystrokes(p.window, "enter escape");
        assert_eq!(p.read(BranchSwitcher::confirm_texts), None, "Esc went back");
        p.cx.simulate_keystrokes(p.window, "down enter");
        let asked = p.read(BranchSwitcher::confirm_texts).expect("the question");
        assert_eq!(
            asked[0], "main → spike",
            "the keys went to the list at once"
        );
        p.cx.update(|cx| cx.set_reduce_motion(true));
        p.press("escape up enter");
        let asked = p.read(BranchSwitcher::confirm_texts);
        assert_eq!(
            asked.expect("the question"),
            [
                "main → feature/rows",
                "Claude Code is running in this folder",
                "1 uncommitted file comes along",
            ]
        );
        let (cancel, switch) = p.read(|sw| (sw.cancel_bounds(), sw.switch_bounds()));
        (p.panel(), cancel.expect("Cancel"), switch.expect("Switch"))
    };
    popup("branch-popup-ask", DIMS, make, act, |seen| {
        let (panel, cancel, switch) = seen.at;
        assert!(cancel.right() < switch.left());
        for (button, from) in [(cancel, "Cancel"), (switch, "Switch")] {
            assert_eq!(f32::from(button.size.height), 32.0, "{from}");
        }
        assert_eq!(f32::from(panel.right() - switch.right()), 25.0);
        let y = f32::from(switch.top()) + 3.0;
        let (left, right) = (f32::from(switch.left()), f32::from(switch.right()));
        let filled = seen.count(seen.ui.accent, y, left + 8.0, right - 8.0);
        assert!(filled as f32 >= right - left - 18.0, "{}: {filled}", seen.n);
    });
}

/// `branch-popup-fetching`: a click on the button; it turns, and the foot says so.
fn fetching() {
    let act = |p: &mut Popup| {
        let button = p.read(BranchSwitcher::fetch_bounds).expect("the button");
        assert_eq!(button.size, size(px(28.0), px(28.0)));
        p.cx.simulate_click(p.window, button.center(), Modifiers::none());
        settle(p.cx, p.window);
        let said = p.read(BranchSwitcher::fetch_status);
        assert_eq!(said.as_deref(), Some("Fetching\u{2026}"));
        // Off the button: no tooltip in the picture.
        let away = point(px(20.0), px(600.0));
        p.cx.simulate_mouse_move(p.window, away, None, Modifiers::none());
        settle(p.cx, p.window);
    };
    popup("branch-popup-fetching", DIMS, plain, act, |_| {});
}

/// `branch-popup-empty`: the branch you are on is the only one.
fn empty() {
    fn make(window: &mut Window, cx: &mut Context<BranchSwitcher>) -> BranchSwitcher {
        let mut snapshot = switcher_snapshot();
        snapshot.local.truncate(1);
        snapshot.origin.truncate(1);
        seeded(snapshot, &[], window, cx)
    }
    let act = |p: &mut Popup| {
        assert_eq!(p.lines(), ["main · You are here · 1 uncommitted"]);
        assert_eq!(p.lit(), None);
        p.press("down enter");
        assert_eq!(
            p.read(BranchSwitcher::confirm_texts),
            None,
            "nothing to choose"
        );
        let tall = f32::from(p.panel().size.height);
        assert!(tall < 230.0, "as tall as what it holds: {tall}");
    };
    popup("branch-popup-empty", DIMS, make, act, |_| {});
}

/// A name of 120 letters.
fn long_name() -> String {
    format!("feature/{}", "long-".repeat(23))
        .chars()
        .take(120)
        .collect()
}

/// `branch-popup-narrow`: the name is cut, the mark never.
fn narrow() {
    fn make(window: &mut Window, cx: &mut Context<BranchSwitcher>) -> BranchSwitcher {
        let mut snapshot = switcher_snapshot();
        let long = LocalRef {
            worktree: Some(folder("long")),
            linked: false,
            ..local(
                &long_name(),
                2,
                "A commit whose first line goes on and on as well",
            )
        };
        snapshot.local.insert(1, long);
        let who = Who::Agent("claude", Status::Waiting);
        seeded(snapshot, &[], window, cx).looked_round(vec![(folder("long"), who)], &[])
    }
    let act = |p: &mut Popup| {
        assert_eq!(f32::from(p.panel().size.width), 408.0);
        (p.row(&long_name()), p.row("feature/old"))
    };
    let dims = size(px(440.0), px(640.0));
    popup("branch-popup-narrow", dims, make, act, |seen| {
        let (long, old) = seen.at;
        let right = f32::from(long.right()) - 26.0;
        let y = f32::from(long.center().y);
        let dot = seen.count(seen.ui.ring_waiting, y, right - 70.0, right);
        assert!(dot >= 4, "{}: the long name's mark: {dot}", seen.n);
        // Between the name and its mark there is a gap: no ink of the name reaches the mark.
        let name = f32::from(long.top()) + NAME_MID;
        let inked = seen.count(seen.ui.text, name - 4.0, right - 64.0, right);
        assert_eq!(inked, 0, "{}: the name ends before its mark", seen.n);
        let red = seen.count(
            seen.ui.menu_danger,
            f32::from(old.center().y),
            right - 90.0,
            right,
        );
        assert!(red >= 4, "{}: 3 in the way: {red}", seen.n);
    });
}

/// `branch-popup-over-page`: the page lets go exactly where the popup is, while its height changes too.
fn over_page() {
    let name = "branch-popup-over-page";
    beside_a_page(
        name,
        |_, _| {},
        |cx, window, ws| {
            cx.update(|cx| cx.bind_keys(crate::key_bindings()));
            open_switcher_with(cx, window, ws, plain);
            let sw = branch_switcher_of(cx, ws).expect("the popup is open");
            let mut p = Popup { cx, window, sw };
            let whole = p.panel();
            assert_eq!(drawn(), [(whole, 16.0)]);
            // Its menu reaches out of it, over the page too.
            p.press("up right");
            let menu = p.read(BranchSwitcher::menu_bounds).expect("the menu");
            assert!(menu.bottom() > whole.bottom(), "{menu:?}, {whole:?}");
            assert_eq!(drawn(), [(whole, 16.0), (menu.dilate(px(1.0)), 12.0)]);
            p.press("escape");
            assert_eq!(drawn(), [(whole, 16.0)]);
            p.write("zzz");
            let small = p.panel();
            assert!(small.size.height < whole.size.height);
            assert_eq!(drawn(), [(small, 16.0)]);
            with_motion(p.cx);
            p.cx.simulate_keystrokes(window, "backspace backspace backspace");
            for _ in 0..200 {
                assert_eq!(drawn(), [(p.panel(), 16.0)], "on the way");
                if p.panel() == whole {
                    break;
                }
                next_frame(p.cx, window);
                prof::sleep(Duration::from_millis(2));
            }
            assert_eq!(p.panel(), whole, "there");
            p.cx.update(|cx| cx.set_reduce_motion(true));
        },
    );
}

/// `branch-popup-still`: with Reduce Motion the light, the height and a step are there at once; without it the light is
/// on its way for a while.
fn still() {
    let act = |p: &mut Popup| {
        let first = p.read(BranchSwitcher::light_at);
        p.cx.simulate_keystrokes(p.window, "down");
        assert_eq!(p.read(BranchSwitcher::light_at), first + ROW, "at once");
        let whole = p.panel();
        p.cx.simulate_keystrokes(p.window, "enter");
        assert!(p.panel().size.height < whole.size.height, "at once");
        p.cx.simulate_keystrokes(p.window, "escape");
        assert_eq!(p.panel(), whole, "at once");

        with_motion(p.cx);
        p.cx.simulate_keystrokes(p.window, "up");
        let on_its_way = p.read(BranchSwitcher::light_at);
        assert!(on_its_way > first, "it glides: {on_its_way}");
        prof::sleep(Duration::from_millis(140));
        assert_eq!(p.read(BranchSwitcher::light_at), first, "and arrives");
        p.cx.update(|cx| cx.set_reduce_motion(true));
        p.press("down");
    };
    popup("branch-popup-still", DIMS, plain, act, |_| {});
}
