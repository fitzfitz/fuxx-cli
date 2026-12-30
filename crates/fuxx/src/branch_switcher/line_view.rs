//! One line of the list, as it is drawn: a heading, a branch's row (with the box for its new name), or the typed name's.
//!
//! Must not: run git, or decide what a row does.

use fuxx_base::clock::now_unix;
use fuxx_git::branch_list::Row;
use fuxx_ui::components::name_input::NameInput;
use fuxx_ui::components::panel_edge::{is_dark, washes};
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{UiColors, hsla};
use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, FontWeight, HighlightStyle, MouseButton,
    MouseDownEvent, MouseMoveEvent, StyledText, div, prelude::*, px,
};

use super::act::mark;
use super::measure::{HEADING, ROW};
use super::row_view::{Look, Tone, about, frame, mark_view, name_text};
use super::view::bounds_of;
use super::{BranchSwitcher, Group, Line};

impl Group {
    pub(super) fn words(self) -> &'static str {
        match self {
            Group::Local => "Local",
            Group::Origin => "On origin",
            Group::New => "New",
        }
    }
}

/// `before`, the name standing out, `after`.
fn named(before: &str, name: &str, after: &str) -> StyledText {
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::SEMIBOLD),
        ..Default::default()
    };
    let at = before.len()..before.len() + name.len();
    StyledText::new(format!("{before}{name}{after}")).with_highlights([(at, bold)])
}

/// The box a new name is typed in, over the row's name.
fn name_box(input: &Entity<NameInput>, ui: &UiColors) -> Div {
    div()
        .flex()
        .h(px(20.0))
        .ml(px(-7.0))
        .px(px(6.0))
        .items_center()
        .rounded(px(5.0))
        .border_1()
        .border_color(hsla(ui.accent))
        .bg(hsla(ui.panel))
        .font_weight(FontWeight::NORMAL)
        .child(input.clone())
}

impl BranchSwitcher {
    pub(super) fn row_about(&self, row: &Row) -> String {
        about(
            row.author.as_deref(),
            &row.subject,
            row.date,
            now_unix() as i64,
        )
    }

    pub(super) fn line_view(
        &self,
        at: usize,
        line: &Line,
        narrow: bool,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let place = self.places.get(at).copied().flatten();
        let lit = place == Some(self.selected);
        let tone = if lit { Tone::Lit } else { Tone::Plain };
        let row = match line {
            Line::Heading(group) => {
                return div()
                    .flex_none()
                    .h(px(HEADING))
                    .pt(px(14.0))
                    .pl(px(12.0))
                    .text_size(px(text::GROUP_HEADER))
                    .line_height(px(16.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(hsla(ui.text_faint))
                    .child(group.words())
                    .into_any_element();
            }
            Line::New(name) => self.new_row(name, tone, narrow, ui, cx),
            Line::Typed(name) => {
                let look = Look::new(
                    Icon::Cloud,
                    named("Check out ", name, " from origin"),
                    "If someone pushed it since the last fetch".into(),
                    tone,
                );
                frame(look, ui)
            }
            Line::Row(i) => self.branch_row(at, &self.rows[*i], tone, narrow, ui, cx),
        };
        let row = row.h(px(ROW));
        let Some(place) = place else {
            return row.into_any_element();
        };
        // The pointer lights it when it moves there, never a row drawn under a still one; a click does what Enter does.
        row.id(("branch-row", at))
            .debug_selector(|| at.to_string())
            .cursor_pointer()
            .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                this.point_at(place, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| this.open_menu_at(place, cx)),
            )
            .on_click(cx.listener(move |this, e: &ClickEvent, _, cx| {
                if this.on_list() {
                    this.selected = place;
                    this.choose(e.modifiers().platform, cx);
                }
            }))
            .into_any_element()
    }

    fn branch_row(
        &self,
        at: usize,
        row: &Row,
        tone: Tone,
        narrow: bool,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let icon = match (&row.worktree, row.origin_section) {
            (Some(_), _) => Icon::Fork,
            (None, true) => Icon::Cloud,
            (None, false) => Icon::Branch,
        };
        let renames = self.rename.as_ref().filter(|r| r.target == row.target);
        let mut look = match renames {
            Some(rename) => Look {
                editing: true,
                ..Look::new(icon, name_box(&rename.input, ui), String::new(), tone)
            },
            None => {
                let matched = self.matches.get(at).map_or(&[][..], Vec::as_slice);
                let name = name_text(&row.label, matched, ui);
                Look::new(icon, name, String::new(), tone)
            }
        };
        match renames.and_then(|r| r.why.clone()) {
            Some(why) => (look.about, look.refused) = (why, true),
            None => look.about = self.row_about(row),
        }
        let mark = mark(row, self.facts.as_ref(), &self.around.seats());
        let has_menu = tone == Tone::Lit && renames.is_none();
        frame(look, ui)
            .children(mark.map(|m| mark_view(&m, narrow, ui)))
            .when(has_menu, |d| d.child(self.dots(ui, cx)))
    }

    /// The lit row's ⋮, in the room at its right.
    fn dots(&self, ui: &UiColors, cx: &mut Context<Self>) -> Div {
        let pick = washes(ui).pick;
        let open = self.menu.is_some();
        let ink = if open { ui.text } else { ui.text_dim };
        let button = div()
            .id("branch-more")
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .w(px(18.0))
            .h(px(28.0))
            .rounded(px(6.0))
            .when(open, |d| d.bg(pick))
            .hover(move |s| s.bg(pick))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.open_menu(cx);
            }))
            .child(icon(Icon::More, px(16.0), hsla(ink)))
            .child(bounds_of(self.dots_bounds.clone()));
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .right(px(4.0))
            .flex()
            .items_center()
            .child(button)
    }

    /// The typed name as a new branch, and where it starts; a name that can't be: why.
    fn new_row(
        &self,
        name: &str,
        tone: Tone,
        narrow: bool,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let bad = self.bad_new(name);
        let refused = bad.is_some();
        let starts = "A new branch, starting from".to_string();
        let look = Look {
            fresh: true,
            refused,
            ..Look::new(
                Icon::Plus,
                named("Create ", name, ""),
                bad.unwrap_or(starts),
                tone,
            )
        };
        let from = (!refused).then(|| self.stem_picker(narrow, ui, cx));
        frame(look, ui).children(from)
    }

    /// The places it may start, the chosen one raised.
    fn stem_picker(&self, narrow: bool, ui: &UiColors, cx: &mut Context<Self>) -> Div {
        let chosen = self.stem();
        let dark = is_dark(ui);
        let most = if narrow { 84.0 } else { 150.0 };
        let all = self.stems().into_iter().enumerate();
        let two = self.stems().len() > 1;
        let choices = all.map(|(i, stem)| {
            let on = chosen.as_ref() == Some(&stem);
            let raised = if dark { ui.panel_border } else { ui.panel };
            div()
                .id(("branch-stem", i))
                .max_w(px(most))
                .px(px(8.0))
                .py(px(1.0))
                .rounded(px(6.0))
                .truncate()
                .text_color(hsla(if on { ui.text } else { ui.text_dim }))
                .when(on, |d| d.bg(hsla(raised)))
                .when(two, |d| {
                    d.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.start_at(i == 1, cx);
                    }))
                })
                .child(stem.name().to_string())
        });
        div()
            .flex_none()
            .flex()
            .p(px(2.0))
            .rounded(px(8.0))
            .bg(washes(ui).soft)
            .text_size(px(text::META))
            .line_height(px(18.0))
            .children(choices)
    }
}
