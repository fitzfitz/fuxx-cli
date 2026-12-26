//! A box whose subject goes under it (Arch 3c's review): it falls, and its keyboard goes to the focused tab.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{AnyView, AnyWindowHandle, App, AppContext, VisualTestAppContext, Window, px, size};

use super::menus::frames;
use super::{
    Kind, Scene, Slot, Themes, install_shot, render_with, shot_theme, sidebar_appearance, slotted,
    switcher_workspace,
};
use crate::rename_box::RenameBox;

/// This file, as `registry::AREAS` pairs it with `SCENES`.
pub(super) const FILE: &str = file!();

pub(super) const SCENES: &[Scene] = &[Scene {
    name: "overlay-falls",
    run: overlay_falls,
    themes: Themes::One,
    serial: false,
    kind: Kind::State,
    sources: &[
        "crates/fuxx/src/workspace.rs",
        "crates/fuxx/src/rename_box.rs",
        "crates/fuxx/src/browser_tab_item.rs",
        "crates/fuxx-workspace/src/overlay/mod.rs",
        "crates/fuxx-workspace/src/overlay/slot.rs",
    ],
}];

/// An agent closes the only tab (a page) of a workspace while the person renames it. Panics unless the box went with
/// its workspace and the focused tab has the keyboard (with nobody holding it, keys go nowhere).
fn overlay_falls() {
    let theme = shot_theme("Catppuccin Mocha");
    let slot: Slot = Rc::new(RefCell::new(None));
    let keep = slot.clone();
    let build = move |window: &mut Window, cx: &mut App| -> AnyView {
        install_shot(theme, sidebar_appearance(cx), cx);
        let ws = cx.new(|cx| switcher_workspace(window, cx));
        *keep.borrow_mut() = Some(ws.clone());
        ws.into()
    };
    let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
        let ws = slotted(&slot);
        let page = cx
            .update_window(window, |_, window, cx| {
                ws.update(cx, |ws, cx| {
                    let focused = ws.model.focused_tab().expect("a focused tab");
                    let page = crate::browser_tab_item::BrowserData::new(None).boxed();
                    let opened = (ws.model.new_workspace(1, page)).expect("a page's workspace");
                    ws.model.select_tab(focused);
                    ws.sync();
                    ws.activate(window, cx);
                    ws.start_rename(opened.workspace, window, cx);
                    opened.tab
                })
            })
            .expect("rename the page's workspace");
        frames(cx, window);
        cx.update_window(window, |_, window, cx| {
            let open = ws.read(cx).overlay.get::<RenameBox>().expect("the box");
            assert!(
                gpui::Focusable::focus_handle(open.input.read(cx), cx).is_focused(window),
                "overlay-falls: the box has the keyboard"
            );
            ws.update(cx, |ws, cx| ws.close_browser_tab(page, window, cx));
        })
        .expect("an agent's close");
        frames(cx, window);
        cx.update_window(window, |_, window, cx| {
            let ws = ws.read(cx);
            assert!(
                !ws.overlay.is_open(),
                "overlay-falls: the box went with its workspace"
            );
            let tab = ws.focused_item_view().expect("the focused tab");
            assert!(
                tab.focus_handle(cx).contains_focused(window, cx),
                "overlay-falls: the keyboard goes to the focused tab"
            );
        })
        .expect("read the focus");
    };
    render_with(&theme, size(px(960.0), px(600.0)), build, act);
}
