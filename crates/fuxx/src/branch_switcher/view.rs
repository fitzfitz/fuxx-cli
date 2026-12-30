//! Drawing the popup: its search row, the card, the list, the foot; a step in their place.
//!
//! Must not: run git, or decide what a row does.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use fuxx_git::branches::FetchMode;
use fuxx_ui::components::cursor_look::PLACEHOLDER_IN;
use fuxx_ui::components::overlay_panel::shell_edged;
use fuxx_ui::components::panel_edge::{Edge, washes};
use fuxx_ui::components::pick_rows::PANEL_WIDTH;
use fuxx_ui::components::tip::Tip;
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::tokens::text;
use fuxx_ui::theme::{ActiveTheme, UiColors, hsla};
use fuxx_ui::typeface::Typeface;
use gpui::{
    Animation, AnimationExt, AnyElement, App, Bounds, ClickEvent, Context, Div, Hsla, IntoElement,
    MouseButton, MouseDownEvent, Pixels, Transformation, Window, canvas, div, linear_color_stop,
    linear_gradient, percentage, prelude::*, px,
};

use super::foot::{Lit, Said, hints};
use super::measure::{ROW, list_most};
use super::motion::{ASIDE, Follow, GLIDE, STEP};
use super::row_view::{self, RADIUS, name_text};
use super::{
    BranchSwitcher, BranchSwitcherEvent, FetchState, Flip, InWorktree, Left, Line, Right,
    SelectNext, SelectPrev, Step,
};

const PLACEHOLDER: &str = "Search, or name a new branch";
const EMPTY: &str = "No other branch";
const NO_MATCH: &str = "No branch matches";
/// Narrower, the popup leaves out what it can.
const NARROW: f32 = 480.0;
/// What stays free at either side of the popup.
const BESIDE: f32 = 16.0;
const FIND: f32 = 54.0;
const FADE_ABOVE: f32 = 22.0;
const FADE_BELOW: f32 = 40.0;
/// The light doesn't glide further than this: it would cross the whole list.
const NEAR: f32 = 130.0;

/// An unseen child that tells where its parent is drawn (the screenshots read it).
pub(super) fn bounds_of(cell: Rc<Cell<Option<Bounds<Pixels>>>>) -> impl IntoElement {
    canvas(move |b, _, _| cell.set(Some(b)), |_, _, _, _| {})
        .absolute()
        .top_0()
        .left_0()
        .size_full()
}

/// One line that takes the room there is, cut at its end.
pub(super) fn headline(words: String) -> Div {
    div().flex_1().min_w(px(0.0)).truncate().child(words)
}

impl BranchSwitcher {
    fn find_row(&self, narrow: bool, ui: &UiColors, cx: &mut Context<Self>) -> Div {
        let empty = self.input.read(cx).text().is_empty();
        let has_origin = self.snapshot.as_ref().is_some_and(|s| s.has_origin);
        let placeholder = div()
            .absolute()
            .top_0()
            .left(px(PLACEHOLDER_IN))
            .right_0()
            .truncate()
            .text_color(hsla(ui.text_faint))
            .child(PLACEHOLDER);
        let field = div()
            .relative()
            .flex()
            .flex_1()
            .min_w(px(0.0))
            .text_size(px(16.0))
            .child(self.input.clone())
            .when(empty, |d| d.child(placeholder));
        let folder = div()
            .flex_initial()
            .min_w(px(0.0))
            .max_w(px(PANEL_WIDTH / 2.0))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_ellipsis_start()
            .text_size(px(text::META))
            .text_color(hsla(ui.text_dim))
            .child(self.repo.label.clone());
        div()
            .flex_none()
            .flex()
            .items_center()
            .h(px(FIND))
            .gap(px(12.0))
            .pl(px(20.0))
            .pr(px(if has_origin { 7.0 } else { 20.0 }))
            .border_b_1()
            .border_color(washes(ui).rule)
            .child(icon(Icon::Search, px(16.0), hsla(ui.text_faint)))
            .child(field)
            .when(!narrow, |d| d.child(folder))
            .when(has_origin, |d| d.child(self.fetch_button(ui, cx)))
    }

    /// Turns while a fetch runs; inert then, and while git works on a choice.
    fn fetch_button(&self, ui: &UiColors, cx: &mut Context<Self>) -> AnyElement {
        let running = self.fetch == FetchState::Running;
        let sign = icon(Icon::Reload, px(16.0), hsla(ui.text_dim));
        let sign: AnyElement = if running {
            let turn = Animation::new(Duration::from_millis(900)).repeat();
            sign.with_animation("branch-fetching", turn, |svg, t| {
                svg.with_transformation(Transformation::rotate(percentage(t)))
            })
            .into_any_element()
        } else {
            sign.into_any_element()
        };
        let pick = washes(ui).pick;
        div()
            .id("branch-fetch")
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .size(px(28.0))
            .rounded(px(7.0))
            .when(!running && self.busy.is_none(), |b| {
                b.cursor_pointer()
                    .hover(move |s| s.bg(pick))
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.start_fetch(FetchMode::Button, cx)
                    }))
                    .tooltip(|_, cx| cx.new(|_| Tip("Fetch".into())).into())
            })
            .child(sign)
            .child(bounds_of(self.fetch_bounds.clone()))
            .into_any_element()
    }

    /// Where the light is now; none: no row is lit.
    fn light(&mut self, still: bool, now: Instant) -> Option<f32> {
        let line = *self.selectable.get(self.selected)?;
        let to = self.heights.tops[line];
        let light = &mut self.moves.light;
        let same = self.moves.lit_for.as_ref() == Some(&self.query);
        let near = (light.at(now) - to).abs() < NEAR;
        light.aim(to, GLIDE, still || !same || !near, now);
        self.moves.lit_for = Some(self.query.clone());
        Some(light.at(now))
    }

    /// The rows, the light under the lit one, and the fades where more is above or below.
    fn list_view(
        &mut self,
        narrow: bool,
        still: bool,
        now: Instant,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> Div {
        let light = self.light(still, now).map(|top| {
            div()
                .absolute()
                .left(px(8.0))
                .right(px(8.0))
                .top(px(top))
                .h(px(ROW))
                .rounded(px(RADIUS))
                .bg(washes(ui).pick)
        });
        // Those in view alone, each where it is among all: a repository may have thousands.
        let seen = self.view();
        let first = self.heights.tops.get(*seen.start()).copied();
        let first = first.unwrap_or_default();
        let lines = self.lines.iter().enumerate().skip(*seen.start());
        let rows: Vec<AnyElement> = lines
            .take(seen.count())
            .map(|(at, line)| self.line_view(at, line, narrow, ui, cx))
            .collect();
        // A box that isn't drawn loses the keyboard: the row being renamed is there wherever the list is scrolled to.
        let named = self.rename.as_ref().and_then(|rename| {
            let of =
                |line: &Line| matches!(line, Line::Row(i) if self.rows[*i].target == rename.target);
            self.lines.iter().position(of)
        });
        let away = named.filter(|at| !self.view().contains(at)).map(|at| {
            let line = self.line_view(at, &self.lines[at], narrow, ui, cx);
            let place = div().absolute().left(px(8.0)).right(px(8.0));
            let place = place.top(px(self.heights.tops[at]));
            place.flex().flex_col().child(line)
        });
        let (by, view) = self.scrolled();
        let more = self.heights.all - by - view > 4.0;
        let panel = hsla(ui.panel);
        let clear = panel.opacity(0.0);
        let fade = |from: Hsla, to: Hsla| {
            let (from, to) = (linear_color_stop(from, 0.0), linear_color_stop(to, 1.0));
            linear_gradient(180.0, from, to)
        };
        let edge = |tall: f32| div().absolute().left_0().right_0().h(px(tall));
        let column = div()
            .relative()
            .flex()
            .flex_col()
            .h(px(self.heights.all))
            .pt(px(first))
            .px(px(8.0))
            .children(light)
            .children(rows)
            .children(away);
        let list = div()
            .id("branch-rows")
            .flex_initial()
            .min_h(px(0.0))
            .max_h(px(self.list_most))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(column);
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_initial()
            .min_h(px(0.0))
            .child(list)
            .when(by > 4.0, |d| {
                d.child(edge(FADE_ABOVE).top_0().bg(fade(panel, clear)))
            })
            .when(more, |d| {
                d.child(edge(FADE_BELOW).bottom_0().bg(fade(clear, panel)))
            })
    }

    fn foot_view(&self, now: Instant, ui: &UiColors) -> Div {
        let said = self.said(now);
        let refused = matches!(said, Some(Said::Refused(_)));
        let left = match said {
            Some(Said::Refused(why)) => headline(why).text_color(hsla(ui.menu_danger)),
            Some(Said::News(what)) => headline(what).text_color(hsla(ui.text)),
            Some(Said::Quiet(what)) => headline(what),
            None => headline(String::new()),
        };
        // A refusal takes the keys' room: it is git's own, and may be long.
        let keys = hints(self.lit()).into_iter().filter(|_| !refused);
        let keys = keys.map(|(key, word)| {
            let key = div().text_color(hsla(ui.text).opacity(0.8)).child(key);
            div().flex().gap(px(4.0)).child(key).child(word)
        });
        div()
            .flex_none()
            .flex()
            .gap(px(16.0))
            .px(px(20.0))
            .pt(px(8.0))
            .pb(px(13.0))
            .text_size(px(12.0))
            .line_height(px(16.0))
            .text_color(hsla(ui.text_faint))
            .child(left.relative().child(bounds_of(self.note_bounds.clone())))
            .child(div().flex_none().flex().gap(px(16.0)).children(keys))
    }

    /// The search row, the card, the list and the foot; before the first read only the search row.
    fn list_step(
        &mut self,
        narrow: bool,
        still: bool,
        now: Instant,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let mut parts = vec![self.find_row(narrow, ui, cx)];
        if self.snapshot.is_none() {
            return parts;
        }
        if let Some(row) = self.card.map(|i| &self.rows[i]) {
            let matched = fuxx_text::fuzzy::fuzzy(self.query.trim(), &row.label);
            let matched = matched.map(|m| m.positions).unwrap_or_default();
            let name = name_text(&row.label, &matched, ui);
            let (about, dirty) = (self.row_about(row), self.dirty.len());
            parts.push(row_view::card(name, about, dirty, narrow, ui));
        }
        if self.lines.is_empty() {
            let words = match self.query.trim() {
                "" => EMPTY,
                _ => NO_MATCH,
            };
            let none = div().flex_none().flex().justify_center().pt(px(22.0));
            parts.push(none.pb(px(14.0)).text_color(hsla(ui.text_dim)).child(words));
        } else {
            parts.push(self.list_view(narrow, still, now, ui, cx));
        }
        parts.push(self.foot_view(now, ui));
        parts
    }
}

impl BranchSwitcher {
    /// A step, and the box: it keeps the keyboard, unseen, and its keys answer the step.
    fn with_box(&self, step: Div) -> Vec<Div> {
        let unseen = div().absolute().size(px(1.0)).overflow_hidden();
        vec![unseen.opacity(0.0).child(self.input.clone()), step]
    }

    /// What the arrows and ⇥ are for now (`main.rs` binds them by these words); else they are the caret's.
    fn context(&self, cx: &App) -> &'static str {
        if self.menu.is_some() {
            return "BranchSwitcher menu";
        }
        if matches!(self.step, Step::Tree(_)) {
            return "BranchSwitcher tree";
        }
        if !self.on_list() {
            return "BranchSwitcher";
        }
        match self.lit() {
            Lit::New { both: true, .. } => "BranchSwitcher naming",
            Lit::Branch(_) if self.input.read(cx).at_end() => "BranchSwitcher atend",
            _ => "BranchSwitcher",
        }
    }
}

impl Render for BranchSwitcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = cx.theme().ui();
        let now = Instant::now();
        let seen = window.viewport_size();
        let width = (f32::from(seen.width) - 2.0 * BESIDE).clamp(BESIDE, PANEL_WIDTH);
        let narrow = width < NARROW;
        self.list_most = list_most(f32::from(seen.height));
        let still = cx.reduce_motion();
        // What isn't drawn this time is nowhere.
        for cell in [
            &self.fetch_bounds,
            &self.note_bounds,
            &self.cancel_bounds,
            &self.switch_bounds,
            &self.dots_bounds,
            &self.menu_bounds,
        ] {
            cell.set(None);
        }

        // A step comes in from the right, the list back from the left.
        let in_step = self.step != Step::List;
        if self.moves.in_step != in_step {
            self.moves.in_step = in_step;
            self.moves.aside.put(if in_step { ASIDE } else { -ASIDE });
        }
        self.moves.aside.aim(0.0, STEP, still, now);
        let aside = self.moves.aside.at(now);

        let step = self.step.clone();
        let parts = match &step {
            Step::List => self.list_step(narrow, still, now, &ui, cx),
            Step::Ask(ask) => self.with_box(self.ask_view(ask, &ui, cx)),
            Step::Way(way) => {
                let mono = Typeface::get(cx).font.family.clone();
                self.with_box(self.way_view(way, mono, &ui, cx))
            }
            Step::Tree(tree) => self.with_box(self.tree_view(tree, &ui, cx)),
            Step::Delete(ask) => self.with_box(self.delete_view(ask, &ui, cx)),
        };
        let context = self.context(cx);
        let menu = self.menu_view(&ui, window, cx);
        // Under the menu: a press closes it, and nothing else answers.
        let cover = menu.is_some().then(|| {
            let close = |this: &mut Self,
                         _: &MouseDownEvent,
                         _: &mut Window,
                         cx: &mut Context<Self>| { this.close_menu(cx) };
            div()
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(MouseButton::Left, cx.listener(close))
                .on_mouse_down(MouseButton::Right, cx.listener(close))
        });
        // After this frame is laid out (deferred past the draw), count the rows it shows.
        if step == Step::List && self.may_count() {
            cx.defer_in(window, |this, _, cx| this.count_conflicts(cx));
        }
        if self.moves.light.moving(now) || self.moves.aside.moving(now) {
            window.request_animation_frame();
        }
        let content = div()
            .relative()
            .left(px(aside))
            .opacity(1.0 - aside.abs() / ASIDE)
            .flex()
            .flex_col()
            .size_full()
            .children(parts);
        // The first list is just there: the popup opens no slower for it.
        let opened = std::mem::replace(&mut self.moves.open, self.snapshot.is_some());
        let height = self.moves.height.clone();

        shell_edged(&ui, width, Edge::soft(&ui))
            .p_0()
            .gap_0()
            .relative()
            .key_context(context)
            .on_action(cx.listener(|this, _: &SelectPrev, _, cx| this.select_by(-1, cx)))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.select_by(1, cx)))
            .on_action(cx.listener(|this, _: &Left, _, cx| match this.menu {
                Some(_) => this.close_menu(cx),
                None => this.turn(-1, cx),
            }))
            .on_action(cx.listener(|this, _: &Right, _, cx| match this.step {
                Step::Tree(_) => this.turn(1, cx),
                _ => this.open_menu(cx),
            }))
            .on_action(cx.listener(|this, _: &Flip, _, cx| this.flip(cx)))
            .on_action(cx.listener(|this, _: &InWorktree, window, cx| this.enter(true, window, cx)))
            // The terminal under the panel gets neither its clicks nor its hover.
            .occlude()
            // A click outside closes it, except while git works on a choice. Its menu may reach out of it.
            .on_mouse_down_out(cx.listener(|this, e: &MouseDownEvent, _, cx| {
                let menu = this.menu_bounds.get();
                let in_menu = menu.is_some_and(|menu| menu.contains(&e.position));
                if this.busy.is_none() && !in_menu {
                    cx.emit(BranchSwitcherEvent::Cancel)
                }
            }))
            .child(Follow::new(content, width - 2.0, height, still || !opened))
            .child(bounds_of(self.panel_bounds.clone()))
            .children(cover)
            .children(menu)
    }
}
