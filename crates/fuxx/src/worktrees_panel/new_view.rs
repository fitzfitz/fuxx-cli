//! The new worktree form as drawn, the + that opens it, and what stands there while a project has only its main folder.
//!
//! Must not: make anything, or decide what is offered (`new`).

use std::path::PathBuf;

use fuxx_ui::components::panel_kit::{SMALL, TEXT, TITLE, header_button};
use fuxx_ui::components::select::{Select, SelectLook, SelectRow, select};
use fuxx_ui::icons::{Icon, glyph_sized};
use fuxx_ui::theme::{ActiveTheme, UiColors, hsla};
use gpui::{AnyElement, ClickEvent, Context, Div, FontWeight, Stateful, div, prelude::*, px};

use super::buttons::{button_shape, plain_button};
use super::new::{Form, Menu, hint};
use crate::workspace::Workspace;
use crate::workspace_agent::ask_agent;
use crate::worktrees::choices;

const NEW: &str = "New worktree";
/// The form's room beside it, and inside its edge.
const SIDE: f32 = 10.0;
const PAD: f32 = 12.0;
const GAP: f32 = 10.0;
/// A field's words before it, and the field.
const LABEL: f32 = 52.0;
const LABEL_GAP: f32 = 8.0;
const FIELD: f32 = 28.0;
const FIELD_RADIUS: f32 = 7.0;
const FIELD_PAD: f32 = 9.0;
/// What can't be clicked now.
const DIM: f32 = 0.5;
/// The picture over "One folder so far".
const TILE: f32 = 42.0;

impl Workspace {
    /// The header's +; none where a worktree can't be made.
    pub(super) fn new_worktree_button(
        &self,
        ui: &UiColors,
        cx: &Context<Self>,
    ) -> Option<Stateful<Div>> {
        self.panels.worktrees.makes_in()?;
        let being_made = self.panels.worktrees.being_made();
        let tip = being_made.map_or(NEW.into(), |name| format!("Creating {name}\u{2026}"));
        let button = header_button("worktrees-new", Icon::Plus, tip, *ui).ml_auto();
        let button =
            match being_made {
                Some(_) => button.opacity(DIM).cursor_default(),
                None => button.on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.toggle_new_worktree(window, cx)
                })),
            };
        Some(button)
    }

    /// The form, in a panel `width` wide.
    pub(super) fn worktree_form(&self, width: f32, cx: &Context<Self>) -> Option<Div> {
        let form = self.panels.worktrees.form_shown()?;
        let ui = cx.theme().ui();
        let field = (width - 2.0 * (SIDE + PAD) - LABEL - LABEL_GAP).max(0.0);
        let copies = form.offer.as_ref().map_or(&[][..], |o| &o.copies);
        let small = div()
            .text_size(px(SMALL))
            .text_color(hsla(ui.text_dim))
            .child(hint(&form.name, copies));
        let boxed = div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .mt(px(4.0))
            .mx(px(SIDE))
            .mb(px(10.0))
            .p(px(PAD))
            .rounded(px(10.0))
            .bg(hsla(ui.side_field))
            .text_size(px(TEXT))
            .text_color(hsla(ui.text))
            .child(labelled("Name", name_field(form, field, &ui), &ui))
            .child(labelled("From", self.start_field(form, field, ui, cx), &ui))
            .child(labelled("Open", self.open_field(form, field, ui, cx), &ui))
            .child(small)
            .children(form.says().map(|line| refusal(line, &ui)))
            .child(self.form_buttons(form, &ui, cx));
        Some(boxed)
    }

    fn start_field(&self, form: &Form, width: f32, ui: UiColors, cx: &Context<Self>) -> AnyElement {
        let starts = form.offer.as_ref().map_or(&[][..], |o| &o.starts);
        let chosen = starts.get(form.from).map_or("\u{2026}", |s| &s.name);
        let rows = || {
            let all = starts.iter().enumerate();
            all.map(|(i, s)| (row(&s.name), i == form.from)).collect()
        };
        let pick = cx.listener(|this, at: &usize, _, cx| this.pick_start(*at, cx));
        dropdown(
            "worktree-from",
            chosen,
            form,
            Menu::From,
            width,
            ui,
            rows,
            pick,
            cx,
        )
    }

    fn open_field(&self, form: &Form, width: f32, ui: UiColors, cx: &Context<Self>) -> AnyElement {
        let agents = self.agent_rows(cx);
        let opens = form.opens(&agents, ask_agent(None, self.agents.last_provider()));
        let all = choices(&agents);
        let chosen = all.iter().find(|(o, _)| *o == opens);
        let chosen = chosen.map_or("", |(_, name)| name.as_str());
        let rows = || {
            let each = all.iter();
            each.map(|(o, name)| (row(name), *o == opens)).collect()
        };
        let offered: Vec<_> = all.iter().map(|(o, _)| *o).collect();
        let pick = cx.listener(move |this, at: &usize, _, cx| {
            if let Some(opens) = offered.get(*at) {
                this.pick_opens(*opens, cx);
            }
        });
        dropdown(
            "worktree-open",
            chosen,
            form,
            Menu::Open,
            width,
            ui,
            rows,
            pick,
            cx,
        )
    }

    fn form_buttons(&self, form: &Form, ui: &UiColors, cx: &Context<Self>) -> Div {
        let left = form.said.as_ref().and_then(|(_, left)| left.clone());
        let show = left.map(|left: PathBuf| {
            let show = cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.reveal_in_finder(left.clone(), cx)
            });
            plain_button("worktree-left", ui)
                .on_click(show)
                .child("Show in Finder")
        });
        let text = ui.text;
        let cancel = button_shape("worktree-new-cancel")
            .border_color(gpui::transparent_black())
            .text_color(hsla(ui.text_dim))
            .hover(move |s| s.text_color(hsla(text)))
            .on_click(
                cx.listener(|this, _: &ClickEvent, window, cx| this.close_new_worktree(window, cx)),
            )
            .child("Cancel");
        let create =
            button_shape("worktree-new-create")
                .bg(hsla(ui.accent))
                .border_color(hsla(ui.accent))
                .text_color(hsla(ui.on_accent))
                .font_weight(FontWeight::SEMIBOLD)
                .map(|b| match self.panels.worktrees.can_create() {
                    true => b.hover(|s| s.opacity(0.85)).on_click(cx.listener(
                        |this, _: &ClickEvent, window, cx| this.create_worktree(window, cx),
                    )),
                    false => b.opacity(DIM).cursor_default(),
                })
                .child(if form.making {
                    "Creating\u{2026}"
                } else {
                    "Create"
                });
        div()
            .flex()
            .flex_wrap()
            .justify_end()
            .gap(px(6.0))
            .children(show)
            .children((!form.making).then_some(cancel))
            .child(create)
    }
}

/// "One folder so far", with the way to a second one; `waits`: not while another is made.
pub(super) fn no_worktrees(waits: bool, ui: &UiColors, cx: &Context<Workspace>) -> Div {
    let tile = div()
        .flex()
        .items_center()
        .justify_center()
        .size(px(TILE))
        .mb(px(4.0))
        .rounded(px(11.0))
        .bg(hsla(ui.side_field))
        .child(glyph_sized(Icon::Fork, ui.text_dim, 20.0));
    let title = div()
        .text_size(px(TITLE - 1.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(hsla(ui.text))
        .child("One folder so far");
    let new = plain_button("worktrees-first", ui)
        .mt(px(8.0))
        .when(waits, |b| b.opacity(DIM).cursor_default())
        .on_click(
            cx.listener(|this, _: &ClickEvent, window, cx| this.toggle_new_worktree(window, cx)),
        )
        .child(glyph_sized(Icon::Plus, ui.text, 13.0))
        .child(NEW);
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .px(px(24.0))
        .pt(px(24.0))
        .pb(px(40.0))
        .text_center()
        .text_size(px(TEXT))
        .text_color(hsla(ui.text_dim))
        .child(tile)
        .child(title)
        .child(
            "A worktree is a second folder of this project on its own branch, so two agents don't \
             edit the same files.",
        )
        .child(new)
}

fn row(name: &str) -> SelectRow {
    SelectRow {
        label: name.to_string().into(),
        face: None,
    }
}

fn labelled(label: &'static str, field: AnyElement, ui: &UiColors) -> Div {
    let words = div()
        .flex_none()
        .w(px(LABEL))
        .text_color(hsla(ui.text_dim))
        .child(label);
    div()
        .flex()
        .items_center()
        .gap(px(LABEL_GAP))
        .child(words)
        .child(field)
}

/// The name's box; its words alone while git is at it.
fn name_field(form: &Form, width: f32, ui: &UiColors) -> AnyElement {
    let input = form.input.as_ref().filter(|_| !form.making);
    div()
        .flex_none()
        .flex()
        .items_center()
        .w(px(width))
        .h(px(FIELD))
        .px(px(FIELD_PAD))
        .rounded(px(FIELD_RADIUS))
        .border_1()
        .border_color(hsla(ui.panel_border))
        .bg(hsla(ui.side))
        .map(|d| match input {
            Some(name) => d.child(name.input.clone()),
            None => d.child(div().truncate().child(form.name.clone())),
        })
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn dropdown(
    id: &'static str,
    chosen: &str,
    form: &Form,
    menu: Menu,
    width: f32,
    ui: UiColors,
    rows: impl FnOnce() -> Vec<(SelectRow, bool)>,
    pick: impl Fn(&usize, &mut gpui::Window, &mut gpui::App) + 'static,
    cx: &Context<Workspace>,
) -> AnyElement {
    let s = Select {
        id,
        chosen: row(chosen),
        open: form.menu == Some(menu) && !form.making,
        look: SelectLook {
            width,
            height: FIELD,
            radius: FIELD_RADIUS,
            pad: FIELD_PAD,
            text: TEXT,
            field: true,
            list_width: width,
        },
    };
    let unfold = cx.listener(move |this, open: &bool, _, cx| {
        this.unfold_new_worktree(open.then_some(menu), cx)
    });
    select(s, ui, rows, unfold, pick).into_any_element()
}

/// What went wrong, a line each.
fn refusal(text: &str, ui: &UiColors) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .text_color(hsla(ui.menu_danger))
        .children(text.lines().map(|line| div().child(line.to_string())))
}
