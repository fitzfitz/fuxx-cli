//! The New Tab page's scenes (chore 2026-12-29): the whole page from a claude tab, and what it shows in panes of every kind of size,
//! driven by real keys and the pointer.

use std::rc::Rc;

use fuxx_browser_ui::history::{BrowserHistory, Visit};
use fuxx_browser_ui::settings::BrowserSettings;
use fuxx_term::ssh_target::SshTarget;
use gpui::{
    AnyView, AnyWindowHandle, App, Entity, Focusable, Modifiers, ScrollDelta, ScrollWheelEvent,
    TouchPhase, VisualTestAppContext, Window, point, prelude::*, px, size,
};

use super::harness::{adjust, keep_shot, press_keys};
use super::panes::new_tab_menu_build;
use super::processes::SCENE_CLOCK_MS;
use super::{
    Kind, Scene, Slot, Themes, install_sidebar_shot, render_with, settle, settle_frames,
    shoot_with, shot_theme, shot_themes, slotted,
};
use crate::agent_detect::Found;
use crate::agent_settings::PresetSettings;
use crate::agent_tab::tab_item::AgentData;
use crate::new_tab::page::NewTabPage;
use crate::new_tab::page::layout::{PageLayout, Spot};
use crate::new_tab::page::place;
use crate::new_tab::page::tab_item::{Origin, Whereabouts};
use crate::new_tab::{AgentRow, Choice, Lit, MenuModel, NewKind, NewTabPlan};
use crate::workspace::Workspace;

const DAY: i64 = 24 * 60 * 60;
pub(super) const MY_APP: &str = "/Users/me/code/my-app";

pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx/src/new_tab/",
    "crates/fuxx-ui/src/components/name_input/",
    "crates/fuxx/src/agent_sessions/",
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
        name: "new-tab-page-night",
        run: new_tab_page_night,
        themes: Themes::Both,
        serial: false,
        kind: Kind::Visual,
        sources: SOURCES,
    },
    Scene {
        name: "new-tab-page-continue",
        run: new_tab_page_continue,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    },
    Scene {
        name: "new-tab-page-told",
        run: new_tab_page_told,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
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
        cwd: MY_APP.into(),
        model: Some("opus".into()),
        effort: Some("high".into()),
    }
}

/// The scenes' clock at another hour of the day, until it is dropped.
struct AtHour;

impl AtHour {
    fn new(hour: i64) -> Self {
        let utc = (SCENE_CLOCK_MS / 1000) as i64 % DAY;
        fuxx_base::clock::freeze(SCENE_CLOCK_MS, hour * 60 * 60 - utc);
        Self
    }
}

impl Drop for AtHour {
    fn drop(&mut self) {
        fuxx_base::clock::freeze(SCENE_CLOCK_MS, 0);
    }
}

fn new_tab_page() {
    page_at("new-tab-page", 17);
}

fn new_tab_page_night() {
    page_at("new-tab-page-night", 22);
}

/// ⌘T from a claude tab at `hour`: the page, claude chosen, its box with the keyboard, the landscape behind it.
fn page_at(name: &'static str, hour: i64) {
    let _hour = AtHour::new(hour);
    for &(slug, theme_name) in shot_themes() {
        let theme = shot_theme(theme_name);
        let slot: Slot = Rc::default();
        let build = from_claude(theme, slot.clone());
        let dims = size(px(1100.0), px(760.0));
        let path = shoot_with(name, slug, &theme, dims, build, move |cx, window| {
            let ws = slotted(&slot);
            settle_frames(cx, window);
            press_keys(cx, window, "cmd-t");
            settle_frames(cx, window);
            let page = page_shown(cx, &ws).expect("⌘T shows the page");
            assert!(
                typing(cx, window, &page),
                "{slug}: the box has the keyboard"
            );
            let model = look(cx, &page).0;
            assert_eq!(model.lit, model.like, "{slug}: what ⌘T made before");
            assert!(matches!(model.lit, Some(Lit::Agent(_))), "{slug}: claude");
            assert_eq!(model.last.len(), 3, "{slug}: what you did last");
            assert!(has_scenery(cx, &page), "{slug}: the landscape");
        });
        println!("ui-shots: {}", path.display());
    }
}

/// A workspace whose pane shows a claude tab in my-app, with two chats there to go on with and a page.
pub(super) fn from_claude(
    theme: fuxx_ui::theme::Theme,
    slot: Slot,
) -> impl FnOnce(&mut Window, &mut App) -> AnyView {
    let now = fuxx_base::clock::now_unix();
    // Its agent's folder is there, or the record drops it.
    let home = fuxx_base::test_temp::dir("new-tab-page-claude");
    std::fs::create_dir_all(&home).expect("claude's folder");
    let chat = |agent: &str, id: &str, project: &str, title: &str, ago: u64| {
        serde_json::json!({
            "agent": agent, "home": home, "id": id, "project": project, "title": title,
            "started": now - ago, "seen": now - ago,
        })
    };
    super::agent_sessions::write_record(&[
        chat("claude", "review", MY_APP, "Browser 2 review", 12 * 60),
        chat(
            "codex",
            "tests",
            MY_APP,
            "Fix the failing tests",
            26 * 60 * 60,
        ),
        chat("claude", "other", "/Users/me/code/api", "Elsewhere", 60),
    ]);
    let build = new_tab_menu_build(theme, slot, |ws, window, cx| {
        cx.global_mut::<BrowserSettings>().keep_data = true;
        let found = [Found::Yes, Found::Yes, Found::Yes, Found::Yes, Found::Yes];
        ws.shot_agents_found(found.to_vec(), cx);
        let claude = AgentData {
            provider: "claude".into(),
            cwd: MY_APP.into(),
            conversation: None,
            mode: None,
            title: None,
            model: Some("opus".into()),
            effort: Some("high".into()),
            classic: None,
            account: None,
            handle: None,
            renamed: None,
            worked: None,
        };
        let pane = ws.model.focused_pane().expect("a pane");
        let opened = ws.model.add_tab(pane, claude.boxed()).expect("added");
        ws.sync();
        ws.select_tab(opened.tab, window, cx);
    });
    move |window: &mut Window, cx: &mut App| -> AnyView {
        crate::agent_sessions::init(cx);
        let visit = Visit {
            url: "https://docs.rs/gpui".into(),
            title: "gpui - Rust".into(),
            last_visit: now - 2 * 60 * 60,
            visits: 1,
        };
        BrowserHistory::set_for_shots(vec![visit], cx);
        build(window, cx)
    }
}

/// The New Tab page the focused pane shows.
pub(super) fn page_shown(
    cx: &mut VisualTestAppContext,
    ws: &Entity<Workspace>,
) -> Option<Entity<NewTabPage>> {
    cx.read(|cx| {
        let ws = ws.read(cx);
        ws.new_tab_page(ws.model.focused_tab()?).cloned()
    })
}

/// Going on with what you did last: ↓ Enter opens the chat in the page's place; one being deleted by then keeps the page,
/// which takes the next pick; and there is nothing to go on with in a workspace on another host.
fn new_tab_page_continue() {
    let theme = shot_theme("Catppuccin Mocha");
    let slot: Slot = Rc::default();
    let build = from_claude(theme, slot.clone());
    let dims = size(px(1100.0), px(760.0));
    render_with(&theme, dims, build, move |cx, window| {
        let ws = slotted(&slot);
        settle_frames(cx, window);
        // The pane's tabs, and which is shown.
        let bar = |cx: &mut VisualTestAppContext| {
            cx.read(|cx| {
                let model = &ws.read(cx).model;
                let pane = model.focused_pane().and_then(|p| model.pane(p));
                let pane = pane.expect("a pane");
                (
                    pane.tabs.len(),
                    pane.tabs.iter().position(|t| t.id == pane.active),
                )
            })
        };
        let resumed = |cx: &mut VisualTestAppContext| {
            cx.read(|cx| {
                let model = &ws.read(cx).model;
                let data = model.data_of::<AgentData>(model.focused_tab()?)?;
                Some((data.provider.clone(), data.conversation.clone()?))
            })
        };
        press_keys(cx, window, "cmd-t");
        settle_frames(cx, window);
        let page = page_shown(cx, &ws).expect("the page");
        let with_page = bar(cx);
        // Being deleted by the time you press Enter: it refuses, and the page stays.
        press_keys(cx, window, "down");
        let lit = look(cx, &page).0.lit;
        assert!(matches!(lit, Some(Lit::Last(_))), "{lit:?}");
        while look(cx, &page).0.lit != Some(Lit::Last(0)) {
            press_keys(cx, window, "left");
        }
        let review = ["review".to_string()];
        cx.update(|cx| crate::agent_sessions::mark_deleting(&review, true, cx));
        press_keys(cx, window, "enter");
        settle_frames(cx, window);
        assert_eq!(bar(cx), with_page, "nothing opened");
        assert!(page_shown(cx, &ws).is_some(), "the page stays");
        cx.update(|cx| crate::agent_sessions::mark_deleting(&review, false, cx));
        // On another host there is nothing to go on with.
        let tab = cx.read(|cx| ws.read(cx).model.focused_tab()).expect("it");
        let told = |cx: &mut VisualTestAppContext, local: bool| {
            cx.update(|cx| {
                ws.update(cx, |ws, cx| {
                    let mut origin = ws.origin_of(ws.model.focused_pane().expect("a pane"));
                    origin.local = local;
                    place::retarget(&mut ws.model, tab, origin);
                    ws.tell_new_tab_page(tab, cx);
                })
            });
            settle_frames(cx, window);
        };
        let lasts = |cx: &mut VisualTestAppContext| {
            let spots = look(cx, &page).1.spots;
            spots
                .iter()
                .filter(|s| matches!(s.lit, Lit::Last(_)))
                .count()
        };
        assert_eq!(lasts(cx), 3);
        told(cx, false);
        assert_eq!(lasts(cx), 0, "on another host: no row");
        assert_eq!(look(cx, &page).0.lit, look(cx, &page).0.like);
        told(cx, true);
        assert_eq!(lasts(cx), 3);
        // ↓ Enter: the chat, where the page was.
        press_keys(cx, window, "down");
        while look(cx, &page).0.lit != Some(Lit::Last(0)) {
            press_keys(cx, window, "left");
        }
        press_keys(cx, window, "enter");
        settle_frames(cx, window);
        assert_eq!(resumed(cx), Some(("claude".into(), "review".into())));
        assert_eq!(bar(cx), with_page, "in the page's place");
        // It is open now: not offered again.
        press_keys(cx, window, "cmd-t");
        settle_frames(cx, window);
        let page = page_shown(cx, &ws).expect("the page again");
        let last = look(cx, &page).0.last;
        let titles: Vec<&str> = last.iter().map(|l| l.thing.title()).collect();
        assert_eq!(titles, ["gpui - Rust", "Fix the failing tests"]);
    });
    println!("ui-shots: new-tab-page-continue ok");
}

/// While the page is open: presets changed in Settings are its agents at once, a tab closed since it was listed opens
/// nothing and keeps the page, and ⌘D and ⌘N start where you came from, its host too.
fn new_tab_page_told() {
    let theme = shot_theme("Catppuccin Mocha");
    let slot: Slot = Rc::default();
    let build = from_claude(theme, slot.clone());
    let dims = size(px(1100.0), px(760.0));
    render_with(&theme, dims, build, move |cx, window| {
        let ws = slotted(&slot);
        settle_frames(cx, window);
        press_keys(cx, window, "cmd-t");
        settle_frames(cx, window);
        let page = page_shown(cx, &ws).expect("the page");
        let names = |cx: &mut VisualTestAppContext| -> Vec<String> {
            let agents = look(cx, &page).0.agents;
            agents.into_iter().map(|a| a.name).collect()
        };
        let before = names(cx);
        cx.update(|cx| {
            adjust(cx, |p: &mut PresetSettings| {
                p.presets.retain(|p| p.name != "claude")
            })
        });
        settle_frames(cx, window);
        let now = names(cx);
        assert_eq!(now.len(), before.len() - 1, "{before:?} to {now:?}");
        assert!(!now.contains(&"claude".to_string()), "{now:?}");
        let model = look(cx, &page).0;
        assert_eq!((model.like, model.lit), (None, None), "claude has no row");
        // A tab the page still lists, closed by now.
        let (tab, pane, gone) = cx.update(|cx| {
            ws.update(cx, |ws, _| {
                let pane = ws.model.focused_pane().expect("a pane");
                let tab = ws.model.focused_tab().expect("the page");
                let mut tabs = ws.model.tabs();
                let claude = tabs.find_map(|t| ws.model.data_of::<AgentData>(t.id));
                let other = claude.expect("claude").clone();
                drop(tabs);
                let gone = ws.model.add_tab(pane, other.boxed()).expect("added").tab;
                ws.model.close_tab(gone);
                ws.model.select_tab(tab);
                (tab, pane, gone)
            })
        });
        for _ in 0..2 {
            cx.update_window(window, |_, window, cx| {
                ws.update(cx, |ws, cx| {
                    ws.run_new_tab_choice(pane, Choice::Tab(gone), Some(tab), window, cx)
                })
            })
            .expect("the window");
            settle_frames(cx, window);
            assert!(page_shown(cx, &ws).is_some(), "the page stays");
        }
        let devbox = SshTarget {
            host: "devbox".into(),
            tmux: false,
            tmux_name: None,
        };
        cx.update(|cx| {
            ws.update(cx, |ws, _| {
                assert!(place::begin(&mut ws.model, tab), "it takes picks again");
                let from = Whereabouts {
                    project: Some("/Users/me/code/api".into()),
                    folder: Some("/Users/me/code/api/src".into()),
                    ssh: Some(devbox.clone()),
                };
                let origin = Origin::at(None, from, true);
                place::retarget(&mut ws.model, tab, origin.clone());
                assert_eq!(ws.active_project(), origin.project);
                assert_eq!(ws.active_folder_now(), origin.folder);
                assert_eq!(ws.active_ssh(), origin.ssh);
            })
        });
    });
    println!("ui-shots: new-tab-page-told ok");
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

pub(super) fn look(
    cx: &mut VisualTestAppContext,
    page: &Entity<NewTabPage>,
) -> (MenuModel, PageLayout) {
    cx.read(|cx| {
        let page = page.read(cx);
        (page.model().clone(), page.shown().clone())
    })
}

fn has_scenery(cx: &mut VisualTestAppContext, page: &Entity<NewTabPage>) -> bool {
    cx.read(|cx| page.read(cx).has_scenery(cx))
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
        let view = cx.new(|cx| NewTabPage::new(origin, agents, Vec::new(), window, cx));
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
    origin.folder = Some(MY_APP.into());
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
        |cx, w, page| {
            let l = look(cx, page).1;
            assert_eq!(l.words.size.height, 0.0);
            // Nothing on it scrolls, however little room there is.
            cx.simulate_event(
                w,
                ScrollWheelEvent {
                    position: point(px(210.0), px(120.0)),
                    delta: ScrollDelta::Lines(point(0.0, -5.0)),
                    modifiers: Modifiers::none(),
                    touch_phase: TouchPhase::Moved,
                },
            );
            settle_frames(cx, w);
            assert_eq!(look(cx, page).1, l, "it stays where it is");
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
