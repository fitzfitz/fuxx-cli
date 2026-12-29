//! The keyboard in the status bar's popovers (M11bo): an open one has it, so nothing typed reaches the tab behind it, and
//! gives it back when it closes; a cursor walks its rows. Must not: say what a key means (`popover::keys`) or what can be
//! stood on (`spots`), or draw.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use fuxx_term::resources::Owner;
use fuxx_ui::components::popup;
use fuxx_ui::theme::UiColors;
use gpui::{
    AnyElement, Bounds, Context, FocusHandle, KeyDownEvent, MouseDownEvent, Pixels, ScrollHandle,
    Window, prelude::*,
};

use super::network_rows::net_tree;
use super::network_state::View;
use super::popover::{Act, Fold, Frame, Hot, Spot, above_bar, act, does, frame, settle};
use super::ports_rows::port_groups;
use super::spots::{group_spots, port_spots};
use crate::workspace::Workspace;

/// Who has the keyboard, and where its cursor stands.
#[derive(Debug, Default)]
pub(crate) struct PopoverKeys {
    /// Made as the first one opens.
    focus: Option<FocusHandle>,
    /// It was taken for a popover and not given back.
    held: bool,
    cursor: Option<Spot>,
    /// What there was to stand on when the cursor last moved or was settled.
    spots: Vec<Spot>,
    scroll: ScrollHandle,
    /// The cursor moved: its row is brought into view when next drawn.
    follow: Rc<Cell<bool>>,
}

impl PopoverKeys {
    /// Another list is shown: from its top, no cursor.
    fn restart(&mut self) {
        self.cursor = None;
        self.spots.clear();
        self.scroll = ScrollHandle::new();
    }

    #[cfg(feature = "ui-shots")]
    pub fn cursor(&self) -> Option<Spot> {
        self.cursor
    }

    /// The list isn't at its top.
    #[cfg(feature = "ui-shots")]
    pub fn scrolled(&self) -> bool {
        self.scroll.offset().y < gpui::px(0.0)
    }
}

impl Workspace {
    /// A popover opens: its colours are given, its cells rise, and it has the keyboard.
    pub(super) fn popover_opens(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.colour_spaces();
        self.resources.seen.open(Instant::now());
        self.resources.keys.restart();
        self.resources.keys.held = true;
        let focus = self
            .resources
            .keys
            .focus
            .get_or_insert_with(|| cx.focus_handle());
        focus.clone().focus(window, cx);
    }

    /// The other of the resources popover's views is shown.
    pub(crate) fn show_view(&mut self, view: View) {
        if self.resources.network.view != view {
            self.resources.network.view = view;
            self.resources.seen.switch(Instant::now());
            self.resources.keys.restart();
        }
    }

    /// Close whichever is open; the tab has the keyboard again, unless something else took it.
    pub(super) fn close_popovers(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drop_popovers();
        let focus = self.resources.keys.focus.as_ref();
        if focus.is_some_and(|f| f.is_focused(window)) {
            self.focus_active(window, cx);
        }
        cx.notify();
    }

    /// A tab closed: the one in front now is the active one, as `activate` makes it, but a popover that has the keyboard
    /// keeps it and stays open (a program that ends takes nothing from under your hands).
    pub(crate) fn activate_after_close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = self.resources.keys.focus.as_ref();
        if !focus.is_some_and(|f| f.is_focused(window)) {
            self.activate(window, cx);
            return;
        }
        self.seen_focused_tab();
        self.note_active(cx);
        self.settle_cursor();
        cx.notify();
    }

    /// The keyboard goes elsewhere (a tab, a box, a menu): the popover that had it closes.
    pub(crate) fn drop_popovers(&mut self) {
        self.resources.set_open(false);
        self.ports.set_open(false);
        self.resources.keys.held = false;
    }

    /// Whether a popover went with the keyboard (the bar was turned off), once.
    pub(crate) fn popover_lost_keys(&mut self) -> bool {
        let open = self.resources.open() || self.ports.open();
        !open && std::mem::take(&mut self.resources.keys.held)
    }

    /// `f` over the bar, with the keyboard; a press outside it, and not on its item (`at`), closes it.
    pub(super) fn popover_panel(
        &self,
        f: Frame,
        at: Rc<Cell<Option<Bounds<Pixels>>>>,
        ui: UiColors,
        window_h: f32,
        cx: &Context<Self>,
    ) -> AnyElement {
        let outside = cx.listener(move |this, event: &MouseDownEvent, window, cx| {
            // A press on the item is its own (it closes it), not "outside".
            if popup::outside(event.position, &[at.get()]) {
                this.close_popovers(window, cx);
            }
        });
        let panel = frame(f, &self.resources.keys.scroll, ui, window_h)
            .when_some(self.resources.keys.focus.as_ref(), |d, f| d.track_focus(f))
            .on_key_down(cx.listener(Self::on_popover_key))
            .on_mouse_down_out(outside);
        above_bar(panel, gpui::Anchor::BottomLeft)
    }

    /// The cursor is on `spot`; none: it isn't.
    pub(super) fn hot(&self, spot: Spot) -> Option<Hot> {
        let keys = &self.resources.keys;
        (keys.cursor == Some(spot)).then(|| Hot {
            scroll: keys.scroll.clone(),
            follow: keys.follow.clone(),
        })
    }

    /// What there is to stand on in the open popover.
    fn popover_spots(&self) -> Vec<Spot> {
        let folds = &self.resources.folds;
        if self.ports.open() {
            let groups = port_groups(self.ports.rows().unwrap_or_default(), &self.model);
            return port_spots(&groups, &self.ports.folds);
        }
        match self.resources.network.view {
            View::Resources => (self.resources_tree())
                .map_or_else(Vec::new, |tree| group_spots(&tree.groups, folds)),
            View::Network => {
                let net = &self.resources.network;
                let mut spots = group_spots(&net_tree(net, &self.model).groups, folds);
                // Only the gauges are drawn over the empty picture.
                if net.nothing_yet() {
                    spots.retain(|s| matches!(s, Spot::Sort(_)));
                }
                spots
            }
        }
    }

    /// The rows changed (a read, a fold): the cursor stays on its own, or goes to the one next to it.
    pub(super) fn settle_cursor(&mut self) {
        if self.resources.keys.cursor.is_none() {
            return;
        }
        let now = self.popover_spots();
        let keys = &mut self.resources.keys;
        keys.cursor = settle(keys.cursor, &keys.spots, &now);
        keys.spots = now;
    }

    fn on_popover_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(does) = does(&event.keystroke) else {
            return;
        };
        cx.stop_propagation();
        self.settle_cursor();
        let spots = self.popover_spots();
        let folds = match self.ports.open() {
            true => &self.ports.folds,
            false => &self.resources.folds,
        };
        let Some(act) = act(does, self.resources.keys.cursor, &spots, folds) else {
            return;
        };
        self.resources.keys.spots = spots;
        self.resources.keys.follow.set(true);
        match act {
            Act::Stand(spot) => self.resources.keys.cursor = Some(spot),
            Act::Sort(sort) => match self.resources.network.view {
                View::Resources => self.resources.sort_by(sort),
                View::Network => self.resources.network.sort_by(sort),
            },
            Act::Toggle(fold) => {
                match self.ports.open() {
                    true => self.ports.folds.toggle(fold),
                    false => self.resources.folds.toggle(fold),
                }
                self.settle_cursor();
            }
            Act::OpenPort(port) => {
                if let Some(owner) = self.port_owner(port) {
                    self.open_port_for(port, owner, window, cx);
                }
            }
            Act::GoTo(spot) => {
                let tab = match spot {
                    Spot::Fold(Fold::Tab(tab)) => Some(tab),
                    Spot::Port(port) => match self.port_owner(port) {
                        Some(Owner::Tab(tab)) => Some(tab),
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(tab) = tab {
                    self.go_to_bar_tab(tab, window, cx);
                }
            }
        }
        cx.notify();
    }
}
