//! What fuxx draws over a browser tab's page: every popup, tooltip and resize strip says where it is, so the page lets
//! go there. No page is made off-screen, so what is checked is what a page would be told; that a real one then lets go
//! is the browser's self-test's (`fuxx __pane-browser-probe`, `over`).

use gpui::{Bounds, Entity, Modifiers, MouseButton};

use super::agent_box::feed;
use super::chrome::settle_frames;
use super::tab_calls::stage;
use super::*;
use crate::agent_box::BoxMenu;
use fuxx_browser_ui::showing::page_hidden;
use fuxx_browser_ui::tab::BrowserTabEvent;
use fuxx_ui::components::over_page::{Area, Gives, areas};

/// This file, as `file!()` gives it (`registry::AREAS`).
pub(super) const FILE: &str = file!();

const SOURCES: &[&str] = &[
    "crates/fuxx-ui/src/components/over_page.rs",
    "crates/fuxx-ui/src/components/popup/placement.rs",
    "crates/fuxx-ui/src/components/overlay_panel.rs",
    "crates/fuxx-ui/src/components/tip.rs",
    "crates/fuxx/src/browser_host/pages.rs",
    "crates/fuxx/src/panes.rs",
    "crates/fuxx/src/agent_box/menus.rs",
    "crates/fuxx/src/status_bar/usage_popover.rs",
];

const fn scene(name: &'static str, run: fn()) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::One,
        serial: false,
        kind: Kind::State,
        sources: SOURCES,
    }
}

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[
    scene("over-page-popover", popover),
    scene("over-page-tooltip", tooltip),
    scene("over-page-divider", divider),
    scene("over-page-agent-menu", agent_menu),
    scene("over-page-right-sidebar", right_sidebar),
];

/// What is drawn over the pages: each area's place and its corners' radius.
pub(super) fn drawn() -> Vec<(Bounds<Pixels>, f32)> {
    let look = |a: Area| match a.gives {
        Gives::All { radius } => Some((a.bounds, f32::from(radius))),
        Gives::Presses => None,
    };
    areas().into_iter().filter_map(look).collect()
}

/// The areas whose presses alone are fuxx's.
fn pressed() -> Vec<Bounds<Pixels>> {
    let mouse = |a: &Area| a.gives == Gives::Presses;
    areas()
        .iter()
        .filter(|a| mouse(a))
        .map(|a| a.bounds)
        .collect()
}

/// A terminal, and beside it a browser tab, focused; `set` done to the workspace first.
pub(super) fn beside_a_page(
    name: &'static str,
    set: impl Fn(&mut Workspace, &mut Context<Workspace>) + 'static,
    act: impl Fn(&mut VisualTestAppContext, AnyWindowHandle, &Entity<Workspace>) + 'static,
) {
    let &(slug, theme) = &shot_themes()[0];
    let theme = shot_theme(theme);
    let slot: Slot = Default::default();
    let keep = slot.clone();
    let build = move |window: &mut Window, cx: &mut App| -> AnyView {
        install_shot(theme, cx);
        cx.set_global(super::status_bar::usage_catalogs());
        let ws = cx.new(|cx| {
            let mut ws = browser_workspace(false, window, cx);
            set(&mut ws, cx);
            ws
        });
        *keep.borrow_mut() = Some(ws.clone());
        ws.into()
    };
    let dims = size(px(1100.0), px(640.0));
    let path = shoot_with(name, slug, &theme, dims, build, move |cx, window| {
        let ws = slotted(&slot);
        slot.borrow_mut().take();
        settle_frames(cx, window);
        act(cx, window, &ws);
    });
    println!("ui-shots: {}", path.display());
}

/// The field of the browser tab on screen: its page starts under it and is as wide as its pane.
fn field(cx: &mut VisualTestAppContext, ws: &Entity<Workspace>) -> Bounds<Pixels> {
    cx.read(|cx| {
        let view = ws.read(cx).focused_browser_tab().expect("a browser tab");
        view.read(cx).field_bounds().expect("its field")
    })
}

/// The usage popover's two panels, of different heights, each for itself; the page isn't hidden for them.
fn popover() {
    let open = |ws: &mut Workspace, _: &mut Context<Workspace>| {
        ws.usage_item.show_for_shots(Some("claude"));
    };
    beside_a_page("over-page-popover", open, |cx, window, ws| {
        let panels = drawn();
        assert_eq!(panels.len(), 2, "the list and Claude's limits: {panels:?}");
        let (a, b) = (panels[0], panels[1]);
        assert!(!a.0.intersects(&b.0), "side by side: {panels:?}");
        assert_eq!((a.1, b.1), (10.0, 10.0));
        let field = field(cx, ws);
        assert!(
            panels
                .iter()
                .any(|(at, _)| at.left() < field.right() && at.right() > field.left()),
            "over the browser tab: {panels:?}, its field {field:?}"
        );
        assert!(
            !cx.read(|cx| ws.read(cx).overlays(cx).any()),
            "the page stays"
        );
        cx.update(|cx| {
            ws.update(cx, |ws, cx| {
                ws.usage_item.show_for_shots(None);
                cx.notify();
            })
        });
        settle_frames(cx, window);
        assert_eq!(drawn(), [], "closed, the page has it all back");
    });
}

fn tooltip() {
    beside_a_page(
        "over-page-tooltip",
        |_, _| {},
        |cx, window, ws| {
            assert_eq!(drawn(), []);
            // The button left of the address field.
            let field = field(cx, ws);
            let at = point(field.left() - px(16.0), field.center().y);
            cx.simulate_mouse_move(window, at, None, Modifiers::none());
            cx.advance_clock(std::time::Duration::from_secs(1));
            settle_frames(cx, window);
            let _ = frame_fresh(cx, window);
            let tips = drawn();
            assert_eq!(tips.len(), 1, "{tips:?}");
            assert_eq!(tips[0].1, 6.0);
            assert!(
                tips[0].0.bottom() > field.bottom(),
                "down over the page: {tips:?}"
            );
            // Away: gone, and so is its area.
            cx.simulate_mouse_move(window, point(px(300.0), px(400.0)), None, Modifiers::none());
            settle_frames(cx, window);
            let _ = frame_fresh(cx, window);
            assert_eq!(drawn(), []);
        },
    );
}

/// The divider's strip reaches over the page beside it: a press on that side drags it too.
fn divider() {
    beside_a_page(
        "over-page-divider",
        |_, _| {},
        |cx, window, ws| {
            let left = field(cx, ws).left();
            let strips = pressed();
            let near =
                |b: &&Bounds<Pixels>| (left - b.right()).abs() < px(140.0) && b.right() < left;
            let strip = *strips.iter().find(near).expect("the divider's strip");
            assert_eq!(
                f32::from(strip.size.width),
                crate::panes::GRAB,
                "{strips:?}"
            );
            let on_page = point(strip.right() - px(1.0), strip.center().y);
            cx.simulate_mouse_move(window, on_page, None, Modifiers::none());
            cx.simulate_mouse_down(window, on_page, MouseButton::Left, Modifiers::none());
            assert!(cx.read(|cx| ws.read(cx).dragging.is_some()), "it is held");
            let to = on_page - point(px(80.0), px(0.0));
            cx.simulate_mouse_move(window, to, Some(MouseButton::Left), Modifiers::none());
            settle_frames(cx, window);
            cx.simulate_mouse_up(window, to, MouseButton::Left, Modifiers::none());
            settle_frames(cx, window);
            let moved = field(cx, ws).left() - left;
            assert!(
                (moved + px(80.0)).abs() < px(3.0),
                "the page's pane grew by {moved}"
            );
            assert!(cx.read(|cx| ws.read(cx).dragging.is_none()), "and let go");
        },
    );
}

/// An agent box's menu over the page beside it, and a press on that page closes it.
fn agent_menu() {
    stage("over-page-agent-menu", &["claude"], false, |s| {
        let ws = s.ws.clone();
        let split = |ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>| {
            let pane = ws.model.focused_pane().expect("a pane");
            let page = fuxx_browser_ui::tab::BrowserData::new(Some(PAGE_URL.into())).boxed();
            ws.model.split(pane, Axis::Row, page).expect("split");
            ws.sync();
            ws.make_missing_views(window, cx);
            cx.notify();
        };
        (s.cx)
            .update_window(s.window, |_, window, cx| {
                ws.update(cx, |ws, cx| split(ws, window, cx))
            })
            .expect("the window");
        settle_frames(s.cx, s.window);
        assert_eq!(drawn(), []);
        let agent = s.view(0);
        feed(s.cx, &agent, |t, cx| {
            t.open_menu(BoxMenu::Model { efforts_of: None }, cx)
        });
        settle_frames(s.cx, s.window);
        let _ = frame_fresh(s.cx, s.window);
        let menu = drawn();
        assert!(
            !menu.is_empty() && menu.iter().all(|m| m.1 == 13.0),
            "{menu:?}"
        );
        let on_page = point(px(880.0), px(300.0));
        assert!(
            !menu.iter().any(|(at, _)| at.contains(&on_page)),
            "{menu:?}"
        );
        // A click there is the page's, which tells of it.
        let page = s.cx.read(|cx| ws.read(cx).focused_browser_tab().cloned());
        let page = page.expect("the browser tab");
        s.cx.update(|cx| page.update(cx, |_, cx| cx.emit(BrowserTabEvent::Clicked(Some(on_page)))));
        settle_frames(s.cx, s.window);
        assert_eq!(drawn(), [], "closed by a click in the page");
        assert!(s.cx.read(|cx| agent.read(cx).shot_menu().is_none()));
    });
}

/// The right sidebar slides over the panes: a page gives way for that long.
fn right_sidebar() {
    beside_a_page(
        "over-page-right-sidebar",
        |_, _| {},
        |cx, window, ws| {
            let hidden = |cx: &VisualTestAppContext| {
                cx.read(|cx| {
                    let page = ws.read(cx).focused_browser_tab().expect("a browser tab");
                    page_hidden(page.read(cx).showing())
                })
            };
            assert!(!hidden(cx));
            cx.update(|cx| {
                ws.update(cx, |ws, cx| {
                    let held = slide_held_at(true, std::time::Duration::from_millis(20));
                    ws.right_sidebar.slide = Some(held);
                    cx.notify();
                })
            });
            let _ = frame_fresh(cx, window);
            assert!(hidden(cx), "while it slides");
            cx.update(|cx| {
                ws.update(cx, |ws, cx| {
                    // Its time is over: the frame that ends it.
                    ws.right_sidebar.slide = Some(crate::sidebar_toggle::Slide {
                        showing: true,
                        since: Instant::now() - std::time::Duration::from_secs(5),
                        from: 0.5,
                    });
                    cx.notify();
                })
            });
            settle_frames(cx, window);
            assert!(!hidden(cx), "and is back when it is still");
        },
    );
}
