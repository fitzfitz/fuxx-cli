//! The New Tab page's scenes (chore 2026-12-29): the whole page from a claude tab, and what it shows in panes of every kind of size,
//! driven by real keys and the pointer.

use std::rc::Rc;

use fuxx_term::ssh_target::SshTarget;
use gpui::{
    AnyView, AnyWindowHandle, App, Entity, Focusable, Modifiers, VisualTestAppContext, Window,
    point, prelude::*, px, size,
};

use super::harness::{keep_shot, press_keys};
use super::panes::new_tab_menu_build;
use super::{
    Kind, Scene, Slot, Themes, install_sidebar_shot, render_with, settle, settle_frames,
    shoot_with, shot_theme, shot_themes, slotted,
};
use crate::agent_detect::Found;
use crate::new_tab::page::NewTabPage;
use crate::new_tab::page::layout::{PageLayout, Spot};
use crate::new_tab::page::tab_item::{Origin, Whereabouts};
use crate::new_tab::{AgentRow, Lit, MenuModel, NewKind, NewTabPlan};

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/new_tab/",
    "crates/fuxx-ui/src/components/name_input/",
    "crates/fuxx/src/logos.rs",
    "crates/fuxx/src/tab_bar.rs",
];

pub(super) const SCENES: &[Scene] = &[
    Scene {
        name: "new-tab-page",
        run: new_tab_page,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "new-tab-page-fits",
        run: new_tab_page_fits,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    },
];

fn plan() -> NewTabPlan {
    NewTabPlan::Agent {
        provider: "claude",
        cwd: "/Users/me/code/my-app".into(),
        model: Some("opus".into()),
        effort: Some("high".into()),
    }
}

/// ⌘T from a claude tab: the page, claude chosen, its box with the keyboard.
fn new_tab_page() {
    let name = "new-tab-page";
    for &(slug, theme_name) in shot_themes() {
        let theme = shot_theme(theme_name);
        let slot: Slot = Rc::default();
        let build = new_tab_menu_build(theme, slot.clone(), |ws, window, cx| {
            let found = [Found::Yes, Found::Yes, Found::Yes, Found::Yes, Found::Yes];
            ws.shot_agents_found(found.to_vec(), cx);
            let claude = crate::agent_tab::tab_item::AgentData {
                provider: "claude".into(),
                cwd: "/Users/me/code/my-app".into(),
                conversation: None,
                mode: None,
                title: None,
                model: Some("opus".into()),
                effort: Some("high".into()),
                classic: None,
                account: None,
                handle: None,
                renamed: None,
            };
            let pane = ws.model.focused_pane().expect("a pane");
            let opened = ws.model.add_tab(pane, claude.boxed()).expect("added");
            ws.sync();
            ws.select_tab(opened.tab, window, cx);
        });
        let dims = size(px(1100.0), px(760.0));
        let path = shoot_with(name, slug, &theme, dims, build, move |cx, window| {
            let ws = slotted(&slot);
            settle_frames(cx, window);
            press_keys(cx, window, "cmd-t");
            settle_frames(cx, window);
            let page = cx
                .read(|cx| {
                    let ws = ws.read(cx);
                    ws.new_tab_page(ws.model.focused_tab()?).cloned()
                })
                .expect("⌘T shows the page");
            assert!(
                typing(cx, window, &page),
                "{slug}: the box has the keyboard"
            );
            let model = look(cx, &page).0;
            assert_eq!(model.lit, model.like, "{slug}: what ⌘T made before");
            assert!(matches!(model.lit, Some(Lit::Agent(_))), "{slug}: claude");
        });
        println!("ui-shots: {}", path.display());
    }
}

fn typing(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    page: &Entity<NewTabPage>,
) -> bool {
    cx.update_window(window, |_, window, cx| {
        page.read(cx).focus_handle(cx).is_focused(window)
    })
    .expect("the window")
}

fn look(cx: &mut VisualTestAppContext, page: &Entity<NewTabPage>) -> (MenuModel, PageLayout) {
    cx.read(|cx| {
        let page = page.read(cx);
        (page.model().clone(), page.shown().clone())
    })
}

/// `n` agents: the first five as fuxx has them, then made-up ones.
fn agents(n: usize, missing: Option<usize>) -> Vec<AgentRow> {
    let known = [
        ("claude", Some("claude")),
        ("agy", Some("agy")),
        ("opencode", Some("opencode")),
        ("codex", Some("codex")),
        ("gemini", Some("gemini")),
    ];
    let row = |at: usize| {
        let (name, provider) = known.get(at).copied().unwrap_or(("my-agent", None));
        AgentRow {
            preset: at,
            name: name.to_string(),
            provider,
            found: if missing == Some(at) {
                Found::No
            } else {
                Found::Yes
            },
        }
    };
    (0..n).map(row).collect()
}

type Page = Rc<std::cell::RefCell<Option<Entity<NewTabPage>>>>;

/// The page alone, its pane `pane` big, then `act`.
fn in_pane(
    case: &str,
    pane: (f32, f32),
    agents: Vec<AgentRow>,
    origin: Origin,
    act: impl FnOnce(&mut VisualTestAppContext, AnyWindowHandle, &Entity<NewTabPage>) + 'static,
) {
    let theme = shot_theme("Catppuccin Mocha");
    let keep: Page = Rc::default();
    let page = keep.clone();
    let build = move |window: &mut Window, cx: &mut App| -> AnyView {
        install_sidebar_shot(theme, cx);
        cx.bind_keys(crate::new_bindings());
        cx.bind_keys(crate::key_bindings());
        let view = cx.new(|cx| NewTabPage::new(origin, agents, Vec::new(), Vec::new(), window, cx));
        view.focus_handle(cx).focus(window, cx);
        *keep.borrow_mut() = Some(view.clone());
        view.into()
    };
    let dims = size(px(pane.0), px(pane.1));
    let shot = render_with(&theme, dims, build, move |cx, window| {
        let page = page.borrow().clone().expect("the page");
        settle_frames(cx, window);
        act(cx, window, &page);
        settle(cx, window);
    });
    keep_shot(&format!("new-tab-page-fits-{case}"), &shot);
    println!("ui-shots: new-tab-page-fits {case} ok");
}

fn here() -> Origin {
    let mut origin = Origin::at(None, Whereabouts::default(), true);
    origin.plan = plan();
    origin.folder = Some("/Users/me/code/my-app".into());
    origin
}

fn shown(l: &PageLayout) -> Vec<&Spot> {
    l.spots.iter().filter(|s| s.shown).collect()
}

fn new_tab_page_fits() {
    in_pane(
        "full",
        (860.0, 700.0),
        agents(5, None),
        here(),
        |cx, w, page| {
            // ← → along the row, ↑ ↓ to the next row (there is one row: as ← →), round its ends.
            for (key, want) in [
                ("right", Lit::Agent(1)),
                ("left", Lit::Agent(0)),
                ("left", Lit::Icon(NewKind::File)),
                ("down", Lit::Agent(0)),
                ("up", Lit::Icon(NewKind::File)),
            ] {
                press_keys(cx, w, key);
                assert_eq!(look(cx, page).0.lit, Some(want), "{key}");
            }
            // The pointer lights what it moves on.
            let l = look(cx, page).1;
            let gemini = l
                .spots
                .iter()
                .find(|s| s.lit == Lit::Agent(4))
                .expect("gemini");
            let at = gemini.plate.center();
            cx.simulate_mouse_move(w, point(px(at.x), px(at.y)), None, Modifiers::none());
            settle(cx, w);
            assert_eq!(
                look(cx, page).0.lit,
                Some(Lit::Agent(4)),
                "under the pointer"
            );
        },
    );
    in_pane(
        "typed",
        (860.0, 700.0),
        agents(5, None),
        here(),
        |cx, w, page| {
            let blank = look(cx, page).1;
            press_keys(cx, w, "c o");
            let (model, l) = look(cx, page);
            assert_eq!(model.query, "co");
            assert_eq!(l.field, blank.field, "the box stays where it is");
            press_keys(cx, w, "escape");
            let (model, l) = look(cx, page);
            assert_eq!((model.query.as_str(), &l.field), ("", &blank.field));
            assert_eq!(model.lit, model.like, "cleared: ⌘T's again");
            press_keys(cx, w, "c o");
        },
    );
    in_pane(
        "split-420",
        (420.0, 700.0),
        agents(5, None),
        here(),
        |cx, w, page| {
            // Agents under the kinds: ↓ goes to them.
            press_keys(cx, w, "right right");
            let from = look(cx, page).0.lit;
            press_keys(cx, w, "up");
            assert!(matches!(look(cx, page).0.lit, Some(Lit::Icon(_))));
            press_keys(cx, w, "down");
            assert!(
                matches!(look(cx, page).0.lit, Some(Lit::Agent(_))),
                "{from:?}"
            );
        },
    );
    in_pane(
        "split-330",
        (330.0, 700.0),
        agents(5, None),
        here(),
        |cx, _, page| {
            assert!(!look(cx, page).1.names);
        },
    );
    in_pane(
        "high-300",
        (860.0, 300.0),
        agents(5, None),
        here(),
        |cx, _, page| {
            let l = look(cx, page).1;
            assert!(!l.names && l.words.size.height > 0.0);
        },
    );
    in_pane(
        "high-200",
        (420.0, 200.0),
        agents(5, None),
        here(),
        |cx, _, page| {
            assert_eq!(look(cx, page).1.words.size.height, 0.0);
        },
    );
    in_pane(
        "twelve",
        (240.0, 180.0),
        agents(12, None),
        here(),
        |cx, w, page| {
            assert!(shown(&look(cx, page).1).len() < 15, "some aren't shown");
            // The keys reach every one, and it shows.
            for _ in 0..15 {
                press_keys(cx, w, "right");
                let (model, l) = look(cx, page);
                assert!(shown(&l).iter().any(|s| Some(&s.lit) == model.lit.as_ref()));
            }
            press_keys(cx, w, "left");
        },
    );
    in_pane(
        "missing",
        (860.0, 700.0),
        agents(5, Some(0)),
        here(),
        |cx, w, page| {
            assert_eq!(look(cx, page).0.lit, Some(Lit::Icon(NewKind::Terminal)));
            press_keys(cx, w, "left left left left left");
            assert_ne!(look(cx, page).0.lit, Some(Lit::Agent(0)), "never lit");
        },
    );
    let far = Whereabouts {
        ssh: Some(SshTarget {
            host: "devbox".into(),
            tmux: false,
            tmux_name: None,
        }),
        ..Default::default()
    };
    let far = Origin::at(None, far, false);
    in_pane("ssh", (860.0, 700.0), Vec::new(), far, |cx, _, page| {
        let (model, l) = look(cx, page);
        assert_eq!(l.spots.len(), 3, "terminal, browser, file");
        assert_eq!(model.lit, Some(Lit::Icon(NewKind::Terminal)));
    });
}
