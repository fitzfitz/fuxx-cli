//! What lies over the card view (M11ab): the welcome, the composer's pills, each card's buttons. Must not: paint the
//! cards (`paint`'s).

use super::TerminalView;
use super::chip::{BlockDragChip, drag_words};
use fuxx_term::blocks::BlockDrag;
use fuxx_ui::components::tip::Tip;
use fuxx_ui::theme::{UiColors, hsla};
use fuxx_ui::typeface::Typeface;
use gpui::{
    AnyView, App, Bounds, Context, MouseButton, MouseDownEvent, Pixels, SharedString, Window,
    canvas, div, point, prelude::*, px,
};
use std::cell::RefCell;
use std::rc::Rc;

impl TerminalView {
    /// The block an action applies to (M11l §4): the chosen one, else the newest finished
    /// one. A chosen block that is gone is dropped, and nothing is done. Reads every block:
    /// on a keypress only.
    /// ⇧⌘↑ / ⇧⌘↓ in card view (M11ab, as M11l's jump): the card before or after the chosen
    /// one (none chosen: up picks the newest), scrolled into view; past the newest, none chosen
    /// and the column at its bottom.
    pub(super) fn jump_card(&mut self, up: bool, cx: &mut Context<Self>) {
        let mut cards = self.cards.borrow_mut();
        let chosen = self
            .chosen_block
            .as_deref()
            .and_then(|id| cards.order.iter().position(|(c, ..)| c == id));
        let next = match (chosen, up) {
            (None, true) => cards.order.len().checked_sub(1),
            (None, false) => return,
            (Some(i), true) => i.checked_sub(1).or(Some(i)),
            (Some(i), false) if i + 1 < cards.order.len() => Some(i + 1),
            (Some(_), false) => None,
        };
        match next {
            Some(i) => {
                let (id, top, height) = cards.order[i].clone();
                cards.scroll = fuxx_terminal_ui::cards::reveal(
                    top,
                    height,
                    cards.total,
                    cards.view,
                    cards.scroll,
                );
                drop(cards);
                self.chosen_block = Some(id);
            }
            None => {
                cards.typed();
                drop(cards);
                self.chosen_block = None;
            }
        }
        cx.notify();
    }

    /// The composer's context row (rework), over its outer box from the last frame: the running
    /// command (peach), the folder and the branch with the app's own icons, no ▾s (chores). The
    /// folder is a plain label (opening Finder from it was out of place, your call); a click on
    /// the branch opens the branch switcher. None when the box is out of view.
    /// An empty column (a new tab, or after `clear`): a welcome in its middle, as the agent
    /// tab's — the terminal's mark, "Run a command", and the folder it runs in (your words,
    /// 2026-11-22: "add sentences and icons on top on the middle like in claude/agy on empty").
    /// It takes no clicks (the column under it keeps them).
    pub(super) fn welcome(
        &self,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let ((ox, oy), (x, y, w, h)) = {
            let cards = self.cards.borrow();
            if !fuxx_terminal_ui::cards::is_empty_column(&cards.items) {
                return None;
            }
            (cards.origin, cards.view_rect)
        };
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        let home = fuxx_base::paths::home();
        let place = self
            .folder
            .as_deref()
            .map(|f| fuxx_base::paths::home_relative(f, home.as_deref()));
        let mono = Typeface::get(cx).font.family.clone();
        let mark = div()
            .size(px(40.0))
            .rounded(px(10.0))
            .bg(hsla(ui.side_field))
            .flex()
            .items_center()
            .justify_center()
            .child(fuxx_ui::icons::icon(
                fuxx_ui::icons::Icon::Terminal,
                px(20.0),
                hsla(ui.text_dim),
            ));
        Some(
            div()
                .absolute()
                .left(px(x - ox))
                .top(px(y - oy))
                .w(px(w))
                .h(px(h))
                .pb(px(48.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(mark)
                .child(
                    div()
                        .mt(px(16.0))
                        .text_size(px(15.0))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(hsla(ui.text))
                        .child("Run a command"),
                )
                .children(place.map(|place| {
                    div()
                        .mt(px(6.0))
                        .font_family(mono)
                        .text_size(px(12.5))
                        .text_color(hsla(ui.text_dim))
                        .child(gpui::SharedString::from(place))
                }))
                .into_any_element(),
        )
    }

    pub(super) fn context_row(
        &self,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        use fuxx_terminal_ui::cards::CTX_ROW;
        use fuxx_ui::components::folder_tab::{EDGE, PILL_GAP, PILL_H, PILL_MAX, TAB_PAD};
        use fuxx_ui::icons::{Icon, icon};
        let (composer, (ox, oy), view) = {
            let cards = self.cards.borrow();
            (cards.composer, cards.origin, cards.view_rect)
        };
        let (x, y, w) = composer?;
        if y < view.1 || y + CTX_ROW > view.1 + view.3 {
            return None;
        }
        let dim = hsla(ui.text_dim);
        // A pill (the designer's details): 22 tall, 8 in, round, on `composer_inner`.
        let pill = || {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(5.0))
                .h(px(PILL_H))
                .px(px(8.0))
                .rounded(px(PILL_H / 2.0))
            // No fill at rest (your words, 2026-11-22: "remove background for these pills as
            // well"); the branch's hover fill stays.
        };
        // The running command first: its dot the composer's one colour.
        let running = self.run.started().map(|at| {
            let short = self
                .run
                .running()
                .unwrap_or(fuxx_term::command_name::NO_SHORT);
            let words = fuxx_terminal_ui::cards::running_words(short, at.elapsed());
            let words = words.trim_start_matches("\u{25cf} ").to_string();
            pill()
                .child(
                    div()
                        .flex_none()
                        .size(px(6.0))
                        .rounded_full()
                        .bg(hsla(ui.ring_working)),
                )
                .child(words)
        });
        let folder_item = self.folder.clone().and_then(|path| {
            let name = path.file_name()?.to_string_lossy().to_string();
            // Its whole path on hover, as the app writes folders (`~/…`; chores: "on folder
            // information, give tooltip"). Its name gives way first when the row is too wide.
            let home = fuxx_base::paths::home();
            let tip = fuxx_base::paths::home_relative(&path, home.as_deref());
            Some(
                pill()
                    .flex_shrink(1.0)
                    .min_w(px(0.0))
                    .max_w(px(PILL_MAX))
                    .id("composer-folder")
                    .tooltip(move |_, cx| -> AnyView { cx.new(|_| Tip(tip.clone().into())).into() })
                    .child(icon(Icon::Folder, px(13.0), dim))
                    .child(div().min_w(px(0.0)).truncate().child(name)),
            )
        });
        let branch_item = self.branch.clone().map(|branch| {
            let hover = hsla(ui.composer_pill_hover);
            let ink = hsla(ui.text);
            // Its whole name on hover (it ends in "…" past `PILL_MAX`).
            let tip = branch.clone();
            pill()
                .flex_shrink(1.0)
                .min_w(px(0.0))
                .max_w(px(PILL_MAX))
                .id("composer-branch")
                .cursor_pointer()
                .hover(move |s| s.bg(hover).text_color(ink))
                .tooltip(move |_, cx| -> AnyView { cx.new(|_| Tip(tip.clone().into())).into() })
                .child(icon(Icon::Branch, px(13.0), dim))
                .child(div().min_w(px(0.0)).truncate().child(branch))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|_, _: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        window.dispatch_action(Box::new(fuxx_workspace::actions::SwitchBranch), cx);
                    }),
                )
        });
        // The row's laid-out width, for the tab painted round it next frame (`pills_w`).
        let cards = self.cards.clone();
        let measure = canvas(
            move |bounds, window, _| {
                let width = f32::from(bounds.size.width);
                let mut state = cards.borrow_mut();
                #[cfg(feature = "ui-shots")]
                {
                    state.pills_at = Some((f32::from(bounds.left()), f32::from(bounds.top())));
                }
                if (state.pills_w - width).abs() > 0.5 {
                    state.pills_w = width;
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let inset = EDGE + TAB_PAD;
        let row = Some(
            div()
                .absolute()
                .left(px(x - ox + inset))
                .top(px(y - oy + TAB_PAD))
                .max_w(px((w - 48.0 - 2.0 * inset).max(0.0)))
                .h(px(PILL_H))
                .flex()
                .items_center()
                .gap(px(PILL_GAP))
                .overflow_hidden()
                .text_size(px(12.0))
                .text_color(dim)
                .children(running)
                .children(folder_item)
                .children(branch_item)
                .child(measure)
                .into_any_element(),
        );
        // Placed where the box was when built, moved to where it is this frame as it is laid
        // out (`FollowComposer`).
        row.map(|child| {
            FollowComposer {
                child,
                base: (x, y),
                state: self.cards.clone(),
            }
            .into_any_element()
        })
    }

    /// A card's Rerun (M11ab): M11l's Rerun (types it, never runs it), and the column back at
    /// its bottom, where it types (final review).
    pub fn rerun_card(&mut self, id: &str, cx: &mut Context<Self>) {
        self.rerun_block(id, cx);
        self.cards.borrow_mut().typed();
        cx.notify();
    }

    /// A card's elements over its painted self (M11ab), from the last frame's geometry: Copy
    /// and Rerun at its header's right on hover, its command line as M11aa's drag handle onto
    /// an agent tab, its fold row a button.
    pub(super) fn card_overlay(
        &self,
        hit: fuxx_terminal_ui::cards::CardHit,
        (ox, oy): (f32, f32),
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        use fuxx_terminal_ui::cards::HEADER_H;
        let (x, y, w, h) = hit.card;
        let group = SharedString::from(format!("card-{}", hit.id));
        let button = |label: &'static str, key: &str| {
            div()
                .id(SharedString::from(format!("card-{label}-{key}")))
                .px(px(6.0))
                .rounded(px(5.0))
                .text_size(px(fuxx_ui::theme::tokens::text::META))
                .text_color(hsla(ui.text_dim))
                .cursor_pointer()
                .hover(|s| s.bg(hsla(ui.panel_hover)))
                .child(label)
        };
        let (copy_id, rerun_id) = (hit.id.clone(), hit.id.clone());
        let actions = div()
            .absolute()
            .top_0()
            .right_0()
            .h(px(HEADER_H))
            .flex()
            .items_center()
            .gap(px(4.0))
            .invisible()
            .group_hover(group.clone(), |s| s.visible())
            .child(button("Copy", &hit.id).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.copy_block(copy_id.clone(), false, cx);
                }),
            ))
            .child(button("Rerun", &hit.id).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.rerun_card(&rerun_id, cx);
                }),
            ));
        let (cx0, cy0, cw, ch) = hit.cmd;
        let drag = BlockDrag {
            id: hit.id.clone(),
            command: hit.command.clone(),
            outcome: hit.outcome,
            core: self.core.clone(),
        };
        let words: SharedString = drag_words(&drag).into();
        let handle = div()
            .id(SharedString::from(format!("card-cmd-{}", hit.id)))
            .absolute()
            .left(px(cx0 - x))
            .top(px(cy0 - y))
            .w(px(cw))
            .h(px(ch))
            .on_drag(drag, move |_, _, window, cx| {
                fuxx_ui::components::drag_cursor::hold_closed_hand(window, cx);
                let words = words.clone();
                cx.new(|_| BlockDragChip { words })
            });
        let fold = hit.fold.map(|(fx, fy, fw, fh)| {
            let id = hit.id.clone();
            div()
                .id(SharedString::from(format!("card-fold-{}", hit.id)))
                .absolute()
                .left(px(fx - x))
                .top(px(fy - y))
                .w(px(fw))
                .h(px(fh))
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        let mut cards = this.cards.borrow_mut();
                        if !cards.unfolded.remove(&id) {
                            cards.unfolded.insert(id.clone());
                        }
                        drop(cards);
                        cx.notify();
                    }),
                )
        });
        div()
            .absolute()
            .left(px(x - ox))
            .top(px(y - oy))
            .w(px(w))
            .h(px(h))
            .group(group)
            .child(actions)
            .child(handle)
            .children(fold)
            .into_any_element()
    }
}

/// The composer's pills, built where the box was last frame (`base`) and moved, as they are laid
/// out, to where it is this frame (`CardsState::composer`, noted by the cards' prepaint, which
/// runs first): they follow the box as it grows, in the same frame (your report, 2026-11-22).
pub(super) struct FollowComposer {
    pub(super) child: gpui::AnyElement,
    pub(super) base: (f32, f32),
    pub(super) state: Rc<RefCell<fuxx_terminal_ui::cards::CardsState>>,
}

impl IntoElement for FollowComposer {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for FollowComposer {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&gpui::GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&gpui::GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let moved = self
            .state
            .borrow()
            .composer
            .map_or(point(px(0.), px(0.)), |(x, y, _)| {
                point(px(x - self.base.0), px(y - self.base.1))
            });
        window.with_element_offset(moved, |window| {
            self.child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _id: Option<&gpui::GlobalElementId>,
        _inspector_id: Option<&gpui::InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut (),
        _prepaint: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
