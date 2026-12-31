//! A tab whose page GPUI draws (`PageView`): the view is made with the page, a press in it is the tab's, and the tab's keys
//! are the page's while the tab itself has the keyboard. Must not: know what a key does.

use std::rc::Rc;

use gpui::{Context, Div, Entity, KeyDownEvent, KeyUpEvent, ModifiersChangedEvent, prelude::*};

use super::{BrowserTab, BrowserTabEvent};
use crate::chromium::{PageClicked, PageView};

impl BrowserTab {
    /// Whether its page is on Chromium: GPUI draws it, and it can't leave the tab.
    pub fn on_chromium(&self) -> bool {
        self.surface.clone().and_then(|s| s.drawn()).is_some()
    }

    /// What draws the page, once GPUI has drawn the tab.
    pub fn view(&self) -> Option<&Entity<PageView>> {
        self.view.as_ref()
    }

    /// The view that draws the page, for one that GPUI draws.
    pub(super) fn page_view(&mut self, cx: &mut Context<Self>) -> Option<Entity<PageView>> {
        let page = self.surface.clone()?.drawn()?;
        if let Some(view) = &self.view
            && Rc::ptr_eq(view.read(cx).page(), &page)
        {
            return Some(view.clone());
        }
        let focus = self.focus.clone();
        let view = cx.new(|cx| PageView::new(page, focus, cx));
        cx.subscribe(&view, |_, _, _: &PageClicked, cx| {
            cx.emit(BrowserTabEvent::Clicked(None))
        })
        .detach();
        self.view = Some(view.clone());
        Some(view)
    }
}

/// `tab`'s keys go to the page `view` draws while it has the keyboard, but for those that are fuxx's.
pub(super) fn keys_to(tab: Div, view: Entity<PageView>, cx: &mut Context<BrowserTab>) -> Div {
    let (down, up, held) = (view.clone(), view.clone(), view);
    tab.on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
        if this.focus.is_focused(window) && down.update(cx, |view, cx| view.key_down(event, cx)) {
            cx.stop_propagation();
        }
    }))
    .on_key_up(cx.listener(move |this, event: &KeyUpEvent, window, cx| {
        if this.focus.is_focused(window) {
            up.update(cx, |view, _| view.key_up(event));
        }
    }))
    .on_modifiers_changed(cx.listener(
        move |this, event: &ModifiersChangedEvent, window, cx| {
            if this.focus.is_focused(window) {
                held.update(cx, |view, _| view.modifiers(event));
            }
        },
    ))
}
