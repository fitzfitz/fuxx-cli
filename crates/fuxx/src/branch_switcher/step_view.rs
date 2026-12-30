//! A step of the popup, which stands in the list's place: the question before a switch.
//!
//! Must not: run git, or decide what an answer does.

use std::cell::Cell;
use std::rc::Rc;

use fuxx_ui::components::panel_edge::washes;
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{Bounds, ClickEvent, Context, Div, FontWeight, Pixels, Stateful, div, prelude::*, px};

use super::switch::Fact;
use super::view::{bounds_of, headline};
use super::{Ask, BranchSwitcher};

pub(super) const CANCEL: &str = "Cancel";
pub(super) const SWITCH: &str = "Switch";
const TITLE: f32 = 17.0;
const TITLE_LINE: f32 = 24.0;
const BUTTON: f32 = 32.0;

/// What a button says and does.
struct Button {
    label: &'static str,
    keys: &'static str,
    /// The one Enter presses.
    main: bool,
    enabled: bool,
    bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
}

fn button(button: Button, ui: &UiColors) -> Stateful<Div> {
    let w = washes(ui);
    let Button { main, enabled, .. } = button;
    div()
        .id(button.label)
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(7.0))
        .h(px(BUTTON))
        .px(px(14.0))
        .rounded(px(8.0))
        .text_size(px(text::UI))
        .map(|b| match (main, enabled) {
            (true, true) => b
                .bg(hsla(ui.accent))
                .font_weight(FontWeight::MEDIUM)
                .text_color(hsla(ui.on_accent)),
            (false, true) => b
                .bg(w.soft)
                .text_color(hsla(ui.text))
                .hover(move |s| s.bg(w.pick)),
            (_, false) => b.bg(w.soft).text_color(hsla(ui.text_faint)),
        })
        .when(enabled, |b| b.cursor_pointer())
        .child(button.label)
        .child(div().opacity(0.75).child(button.keys))
        .child(bounds_of(button.bounds))
}

/// A line of the question with its icon.
fn fact_line(fact: &Fact, ui: &UiColors) -> Div {
    let hot = matches!(fact, Fact::Runs(_) | Fact::InWay(_));
    let (sign, sign_ink) = match fact {
        Fact::Runs(_) | Fact::InWay(_) => (Icon::Alert, ui.ring_working),
        Fact::Carried(_) => (Icon::File, ui.text_dim),
        Fact::Orphans(_) => (Icon::Clock, ui.text_dim),
    };
    let sign = icon(sign, px(16.0), hsla(sign_ink));
    div()
        .flex()
        .gap(px(10.0))
        .text_color(hsla(if hot { ui.text } else { ui.text_dim }))
        .child(div().flex_none().mt(px(2.0)).child(sign))
        .child(div().flex_1().min_w(px(0.0)).child(fact.words()))
}

impl BranchSwitcher {
    /// From the branch you are on to the one asked about, what that means, and the two answers.
    pub(super) fn ask_view(&self, ask: &Ask, ui: &UiColors, cx: &mut Context<Self>) -> Div {
        let from = self.rows.first().map(|row| row.label.clone());
        let idle = self.busy.is_none();
        let name = |words: String| div().min_w(px(0.0)).truncate().child(words);
        let title = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .text_size(px(TITLE))
            .line_height(px(TITLE_LINE))
            .child(name(from.unwrap_or_default()).text_color(hsla(ui.text_dim)))
            .child(icon(Icon::ArrowRight, px(18.0), hsla(ui.accent)))
            .child(name(ask.target.name().to_string()).font_weight(FontWeight::SEMIBOLD));
        let facts = ask.facts.iter().map(|fact| fact_line(fact, ui));
        let facts = div()
            .flex()
            .flex_col()
            .gap(px(9.0))
            .mt(px(16.0))
            .children(facts);
        let cancel = Button {
            label: CANCEL,
            keys: "esc",
            main: false,
            enabled: idle,
            bounds: self.cancel_bounds.clone(),
        };
        let cancel = button(cancel, ui).when(idle, |b| {
            b.on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.escape(false, cx)))
        });
        let enabled = idle && ask.can_switch;
        let switch = Button {
            label: SWITCH,
            keys: "\u{21b5}",
            main: true,
            enabled,
            bounds: self.switch_bounds.clone(),
        };
        let switch = button(switch, ui).when(enabled, |b| {
            b.on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.start_switch(cx)))
        });
        div()
            .flex()
            .flex_col()
            .px(px(24.0))
            .pt(px(24.0))
            .pb(px(20.0))
            .child(title)
            .when(!ask.facts.is_empty(), |d| d.child(facts))
            .child(self.answers(ui).child(cancel).child(switch))
    }

    /// The row the answers go in: what git is doing at its left.
    fn answers(&self, ui: &UiColors) -> Div {
        let doing = self.busy.clone().unwrap_or_default();
        let doing = headline(doing).text_color(hsla(ui.text_faint));
        div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .mt(px(22.0))
            .child(doing)
    }
}
