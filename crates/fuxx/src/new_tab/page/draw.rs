//! How the New Tab page looks: its parts, each placed from `PageLayout`, and the plate that glides to what is chosen. Must
//! not: decide where anything goes (`layout.rs`), or what a pick does.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use fuxx_ui::components::cursor_look::PLACEHOLDER_IN;
use fuxx_ui::components::easing::ease_out_cubic;
use fuxx_ui::components::tip::Tip;
use fuxx_ui::icons::{Icon, icon};
use fuxx_ui::theme::{ActiveTheme, UiColors, hsla};
use fuxx_ui::typeface::Typeface;
use gpui::{
    Animation, AnimationExt, AnyElement, AnyView, Bounds, BoxShadow, ClickEvent, Context, Div,
    FontWeight, HighlightStyle, Hsla, MouseButton, MouseMoveEvent, SharedString, StyledText,
    Window, div, point, prelude::*, px, size,
};

use super::layout::{self, PageLayout, Spot};
use super::words::words;
use super::{NewTabPage, NewTabPageEvent};
use crate::new_tab::agents::{agent_logo, provider_logo};
use crate::new_tab::last::LastThing;
use crate::new_tab::menu::{NOT_FOUND_TIP, PLACEHOLDER};
use crate::new_tab::model::Lit;
use crate::new_tab::results::Line;
use crate::new_tab::rows::{self, RowLook};

const SIGN: &str = "╭∩╮";
const GLIDE: Duration = Duration::from_millis(220);
/// How much of the plate's edge is the accent.
const EDGE: f32 = 0.55;
/// The search glyph.
const GLASS: f32 = 16.0;
/// Something you did last: its logo or globe, its title over its age, and the room between and beside them.
const LAST_ICON: f32 = 17.0;
const LAST_TITLE: f32 = 13.0;
const LAST_WEIGHT: FontWeight = FontWeight(450.0);
const LAST_WHEN: f32 = 11.5;
const LAST_BETWEEN: f32 = 11.0;
const LAST_PAD: f32 = 13.0;
/// The results: under the field, at most this high, this far off the pane's foot, at least this high.
const RESULTS: RowLook = RowLook {
    row: 38.0,
    heading: 30.0,
    icon: 16.0,
    gap: 12.0,
    pad: 12.0,
    radius: 10.0,
    text: 14.0,
    meta: 12.0,
    meta_max: 200.0,
};

/// The plate on its way: from where it was to the chosen one.
#[derive(Default)]
pub struct Glide {
    /// The pane's size it was last placed in: in another one it is just there.
    pane: (f32, f32),
    from: Bounds<f32>,
    to: Bounds<f32>,
    /// Where it was last drawn: a next glide starts there, also from half way.
    at: Rc<Cell<Bounds<f32>>>,
    turn: usize,
}

impl Glide {
    /// It goes to `to` in a pane of size `pane`.
    fn aim(&mut self, to: Bounds<f32>, pane: (f32, f32)) {
        if self.pane != pane {
            (self.pane, self.from, self.to) = (pane, to, to);
            self.at.set(to);
        } else if self.to != to {
            (self.from, self.to) = (self.at.get(), to);
            self.turn += 1;
        } else if self.at.get() == to {
            // It is there: drawn afresh (another tab was shown), it doesn't glide again.
            self.from = to;
        }
    }
}

/// `part` at `b`.
fn placed(part: Div, b: Bounds<f32>) -> Div {
    part.absolute()
        .left(px(b.origin.x))
        .top(px(b.origin.y))
        .w(px(b.size.width))
        .h(px(b.size.height))
}

fn mix(from: Bounds<f32>, to: Bounds<f32>, t: f32) -> Bounds<f32> {
    let at = |a: f32, b: f32| a + (b - a) * t;
    Bounds::new(
        point(
            at(from.origin.x, to.origin.x),
            at(from.origin.y, to.origin.y),
        ),
        size(
            at(from.size.width, to.size.width),
            at(from.size.height, to.size.height),
        ),
    )
}

/// A soft shadow `down` under a part, and a thin one at its edge.
fn shadow(ui: &UiColors, down: f32, blur: f32, spread: f32) -> Vec<BoxShadow> {
    let cast = |alpha, down, blur, spread| BoxShadow {
        color: Hsla {
            a: alpha,
            ..hsla(ui.shadow)
        },
        offset: point(px(0.0), px(down)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    };
    vec![cast(0.10, 1.0, 2.0, 0.0), cast(0.16, down, blur, spread)]
}

impl NewTabPage {
    /// The page in a pane `width` × `height`.
    pub(super) fn draw(
        &mut self,
        width: f32,
        height: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let ui = cx.theme().ui();
        let last = self.last_widths(window);
        let presets: Vec<usize> = self
            .choosing
            .model
            .agents
            .iter()
            .map(|a| a.preset)
            .collect();
        let l = layout::layout(&layout::Input {
            width,
            height,
            agents: &presets,
            last: &last,
            lit: self.choosing.model.lit.as_ref(),
        });
        self.scenery.update(cx, |scenery, cx| {
            scenery.fit(l.scenery, l.bottom, window.scale_factor(), cx);
        });
        let typed = !self.choosing.model.query.is_empty();
        let mut parts: Vec<AnyElement> = vec![self.scenery.clone().into_any_element()];
        parts.extend(l.sign.then(|| self.sign(&l, width, &ui, cx)));
        if typed {
            // Hidden, not gone from the layout: the box stays where it is.
            self.glide = Glide::default();
        } else {
            parts.extend(l.divider.map(|b| {
                let line = placed(div(), b).bg(hsla(ui.panel_border));
                line.into_any_element()
            }));
            parts.extend(self.plate(&l, (width, height), &ui));
            let shown = l.spots.iter().filter(|s| s.shown);
            parts.extend(shown.filter_map(|s| self.spot(s, &l, &ui, cx)));
            parts.extend(self.words_line(&l, &ui));
        }
        parts.push(self.field(&l, &ui, cx));
        if typed {
            parts.push(self.results(&l, height, &ui, cx));
        }
        self.shown = l;
        div().relative().size_full().children(parts)
    }

    fn sign(
        &self,
        l: &PageLayout,
        width: f32,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let top = l.field.origin.y - layout::SIGN_GAP - layout::SIGN;
        let line = Bounds::new(point(0.0, top), size(width, layout::SIGN));
        placed(div(), line)
            .flex()
            .justify_center()
            .font_family(Typeface::get(cx).font.family.clone())
            .text_size(px(layout::SIGN))
            .line_height(px(layout::SIGN))
            .text_color(hsla(ui.accent))
            .child(SIGN)
            .into_any_element()
    }

    fn field(&self, l: &PageLayout, ui: &UiColors, cx: &mut Context<Self>) -> AnyElement {
        let small = l.field.size.height < 50.0;
        let empty = self.choosing.input.read(cx).text().is_empty();
        let (pad, gap, words) = if small {
            (14.0, 10.0, 14.0)
        } else {
            (18.0, 13.0, 16.0)
        };
        placed(div(), l.field)
            .flex()
            .items_center()
            .px(px(pad))
            .gap(px(gap))
            .bg(hsla(ui.panel))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .rounded(px(l.field_corner))
            .shadow(shadow(ui, 16.0, 36.0, -16.0))
            .text_size(px(words))
            .text_color(hsla(ui.text))
            .child(icon(Icon::Search, px(GLASS), hsla(ui.text_dim)))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_w(px(0.0))
                    .child(self.choosing.input.clone())
                    .when(empty, |d| {
                        d.child(
                            div()
                                .absolute()
                                .top_0()
                                .left(px(PLACEHOLDER_IN))
                                .right_0()
                                .truncate()
                                .text_color(hsla(ui.text_dim))
                                .child(PLACEHOLDER),
                        )
                    }),
            )
            .into_any_element()
    }

    /// The plate under the chosen one, or on its way there.
    fn plate(&mut self, l: &PageLayout, pane: (f32, f32), ui: &UiColors) -> Option<AnyElement> {
        let lit = self.choosing.model.lit.as_ref()?;
        let to = l.spots.iter().find(|s| s.lit == *lit && s.shown)?.plate;
        self.glide.aim(to, pane);
        let accent = hsla(ui.accent).opacity(EDGE);
        let plate = div()
            .bg(hsla(ui.panel))
            .border_1()
            .border_color(hsla(ui.panel_border).blend(accent))
            .rounded(px(l.corner))
            .shadow(shadow(ui, 12.0, 24.0, -10.0));
        let (from, at) = (self.glide.from, self.glide.at.clone());
        if from == to {
            return Some(placed(plate, to).into_any_element());
        }
        let ease = Animation::new(GLIDE).with_easing(ease_out_cubic);
        let gliding =
            plate.with_animation(("new-tab-plate", self.glide.turn), ease, move |d, t| {
                let now = if t >= 1.0 { to } else { mix(from, to, t) };
                at.set(now);
                placed(d, now)
            });
        Some(gliding.into_any_element())
    }

    /// An icon and its name (nothing for one that is gone).
    fn spot(
        &self,
        spot: &Spot,
        l: &PageLayout,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let model = &self.choosing.model;
        let lit = model.lit.as_ref() == Some(&spot.lit);
        let ink = if lit { ui.text } else { ui.text_dim };
        let (id, name, mark, enabled) = match &spot.lit {
            Lit::Icon(k) => (
                ("new-tab-kind", *k as usize),
                k.name().to_string(),
                icon(k.icon(), px(l.icon), hsla(ink)).into_any_element(),
                true,
            ),
            Lit::Agent(p) => {
                let a = model.agents.iter().find(|a| a.preset == *p)?;
                let logo = agent_logo(a, l.icon, cx);
                (("new-tab-agent", *p), a.name.clone(), logo, a.enabled())
            }
            Lit::Last(at) => return self.last_spot(spot, *at, ui, cx),
            Lit::Line(_) => return None,
        };
        let ink = if enabled { ink } else { ui.text_faint };
        let what = spot.lit.clone();
        let column = placed(div(), spot.bounds)
            .id(id)
            .flex()
            .flex_col()
            .items_center()
            .gap(px(layout::NAME_GAP))
            .child(
                div()
                    .flex_none()
                    .size(px(spot.plate.size.width))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(mark),
            )
            .when(l.names, |d| {
                d.child(
                    div()
                        .flex_none()
                        .max_w_full()
                        .h(px(layout::NAME))
                        .line_height(px(layout::NAME))
                        .truncate()
                        .text_size(px(12.0))
                        .text_color(hsla(ink))
                        .child(name),
                )
            });
        Some(if enabled {
            self.choosable(column, what, cx)
        } else {
            column
                .tooltip(|_, cx| -> AnyView { cx.new(|_| Tip(NOT_FOUND_TIP.into())).into() })
                .into_any_element()
        })
    }

    /// How wide each thing to go on with is by itself.
    fn last_widths(&self, window: &Window) -> Vec<f32> {
        let measure = |text: &str, size: f32, weight: FontWeight| {
            // A line's text can't hold a break (a page's title may).
            let text = text.replace(['\n', '\r'], " ");
            let mut run = window.text_style().to_run(text.len());
            run.font.weight = weight;
            let line = window
                .text_system()
                .shape_line(text.into(), px(size), &[run], None);
            f32::from(line.width()).ceil()
        };
        let last = self.choosing.model.last.iter();
        last.map(|row| {
            let title = measure(row.thing.title(), LAST_TITLE, LAST_WEIGHT);
            let when = measure(&row.when, LAST_WHEN, FontWeight::NORMAL);
            2.0 * LAST_PAD + LAST_ICON + LAST_BETWEEN + title.max(when) + 1.0
        })
        .collect()
    }

    /// Something you did last: its logo, its title and under it how long ago.
    fn last_spot(
        &self,
        spot: &Spot,
        at: usize,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let model = &self.choosing.model;
        let row = model.last.get(at)?;
        let lit = model.lit.as_ref() == Some(&spot.lit);
        let ink = if lit { ui.text } else { ui.text_dim };
        let mark = match &row.thing {
            LastThing::Chat { agent, .. } => provider_logo(agent, LAST_ICON, cx),
            LastThing::Page { .. } => {
                icon(Icon::Globe, px(LAST_ICON), hsla(ink)).into_any_element()
            }
        };
        let part = placed(div(), spot.bounds)
            .id(("new-tab-last", at))
            .flex()
            .items_center()
            .px(px(LAST_PAD))
            .gap(px(LAST_BETWEEN))
            .child(mark)
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .line_height(gpui::relative(1.32))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(LAST_TITLE))
                            .font_weight(LAST_WEIGHT)
                            .text_color(hsla(ui.text))
                            .child(SharedString::from(row.thing.title().to_string())),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(LAST_WHEN))
                            .text_color(hsla(ui.text_dim))
                            .child(row.when.clone()),
                    ),
            );
        Some(self.choosable(part, spot.lit.clone(), cx))
    }

    /// `part` lights `lit` when the pointer moves on it (never one drawn under a still pointer) and picks it when clicked.
    fn choosable(&self, part: gpui::Stateful<Div>, lit: Lit, cx: &mut Context<Self>) -> AnyElement {
        let over = lit.clone();
        part.cursor_pointer()
            .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                if this.choosing.model.hover(over.clone()) {
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, _| {
                    this.choosing.model.hover(lit.clone());
                    this.pressed = this.choosing.model.choice_of(&lit);
                }),
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                if let Some(choice) = this.pressed.take() {
                    cx.emit(NewTabPageEvent::Pick(choice));
                }
            }))
            .into_any_element()
    }

    /// What Enter does.
    fn words_line(&self, l: &PageLayout, ui: &UiColors) -> Option<AnyElement> {
        let model = &self.choosing.model;
        let parts = words(model.lit.as_ref(), model, &self.origin);
        if l.words.size.height == 0.0 || parts.is_empty() {
            return None;
        }
        let bold = HighlightStyle {
            color: Some(hsla(ui.text)),
            font_weight: Some(FontWeight::MEDIUM),
            ..Default::default()
        };
        let mut text = String::new();
        let mut marked = Vec::new();
        for (part, strong) in parts {
            let from = text.len();
            text.push_str(&part);
            if strong {
                marked.push((from..text.len(), bold));
            }
        }
        let key = div()
            .flex_none()
            .w(px(26.0))
            .h(px(22.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.0))
            .bg(hsla(ui.panel))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .text_size(px(12.0))
            .text_color(hsla(ui.text))
            .child("↩");
        let words = StyledText::new(SharedString::from(text)).with_highlights(marked);
        let line = placed(div(), l.words)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(10.0))
            .text_size(px(if l.names { 13.5 } else { 12.5 }))
            .text_color(hsla(ui.text_dim))
            .child(key)
            .child(div().min_w(px(0.0)).truncate().child(words));
        Some(line.into_any_element())
    }

    /// What is typed finds, over the icons, in a box of its own that scrolls.
    fn results(
        &self,
        l: &PageLayout,
        height: f32,
        ui: &UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let model = &self.choosing.model;
        let (top, most) = l.results(height);
        let lines: Vec<AnyElement> = if model.lines.is_empty() {
            vec![rows::no_matches(&model.query, &RESULTS, ui).into_any_element()]
        } else {
            let lines = model.lines.iter().enumerate();
            lines
                .map(|(at, line)| match line {
                    Line::Heading(h) => rows::heading(h, &RESULTS, ui).into_any_element(),
                    Line::Row(row) => {
                        let lit = Lit::Line(at);
                        let is_lit = row.enabled && model.lit.as_ref() == Some(&lit);
                        let drawn = rows::row(row, is_lit, &model.agents, &RESULTS, ui, cx)
                            .id(("new-tab-row", at));
                        if row.enabled {
                            self.choosable(drawn, lit, cx)
                        } else {
                            drawn.into_any_element()
                        }
                    }
                })
                .collect()
        };
        div()
            .absolute()
            .left(px(l.field.origin.x))
            .top(px(top))
            .w(px(l.field.size.width))
            .id("new-tab-results")
            .occlude()
            .flex()
            .flex_col()
            .max_h(px(most))
            .p(px(8.0))
            .overflow_y_scroll()
            .track_scroll(&self.results_scroll)
            .bg(hsla(ui.panel))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .rounded(px(l.field_corner))
            .shadow(shadow(ui, 18.0, 40.0, -16.0))
            .children(lines)
            .into_any_element()
    }
}
