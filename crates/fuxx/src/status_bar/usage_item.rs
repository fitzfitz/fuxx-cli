//! The usage strip in the status bar (M11ap): each agent's logo, its tightest limit's percent and when that resets; the
//! pointer resting on it opens the usage popover. Must not: read usage (`agent_catalog` keeps it).

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    Bounds, Context, FontWeight, MouseButton, MouseDownEvent, Pixels, Window, div, prelude::*, px,
};

use super::{CHIP, CHIP_PAD, CHIP_RADIUS, text_width};
use crate::sidebar::tabular;
use crate::usage_strip::StripAgent;
use crate::workspace::Workspace;
use fuxx_ui::components::hover_delay::HoverDelay;
use fuxx_ui::theme::{ActiveTheme, hsla};
use fuxx_workspace::status::{Form, Popover, Side, StatusItem, StatusPiece};

/// The usage strip (M11ap): an agent's logo, the gap between its parts, the gap between agents.
pub const USAGE_LOGO: f32 = 12.0;
pub const USAGE_GAP: f32 = 4.0;
pub const USAGE_AGENT_GAP: f32 = 10.0;
/// The usage popover opens after the pointer rests on the strip this long, and closes after it
/// has left the strip and the popover this long (Orca-style, 2026-11-22).
pub const USAGE_OPEN_DELAY: Duration = Duration::from_millis(150);
pub const USAGE_CLOSE_DELAY: Duration = Duration::from_millis(250);

/// Where each agent's row of the usage list was drawn, by agent name.
type RowsAt = Rc<RefCell<Vec<(&'static str, Bounds<Pixels>)>>>;

/// What the window keeps of the strip and its popover.
#[derive(Default)]
pub(crate) struct UsageItem {
    /// Where the strip was last drawn (a press there opens the popover, never counts as "outside").
    pub(crate) strip_at: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The agent whose detail shows beside the list (its row hovered).
    pub(crate) detail: Option<&'static str>,
    /// The scenes hover the rows there.
    pub(crate) rows_at: RowsAt,
    /// Whether the pointer is on the strip or the popover, and whether it is open.
    pub(crate) hover: HoverDelay,
}

/// Every agent with its reset (`full` wide), without (`short`), the tightest agent's percent alone (`one`), and gone.
pub(super) fn forms(full: f32, short: f32, one: f32) -> Vec<Form> {
    vec![
        Form::until(30, full),
        Form::until(50, short),
        Form::until(70, one),
        Form::gone(),
    ]
}

pub(super) fn item() -> StatusItem<Workspace> {
    StatusItem {
        piece,
        popover: Some(Popover {
            is_open: |w| w.usage_item.hover.is_open(),
            close: |w| w.usage_item.hover.close(),
        }),
    }
}

/// An agent as the strip says it: its percent, its reset and how much is used (none: still reading).
type Words = (String, Option<String>, Option<u8>);

fn piece(
    _: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Option<StatusPiece<Workspace>> {
    let now_unix = fuxx_base::clock::now_unix() as i64;
    let catalogs = cx.try_global::<crate::agent_catalog::Catalogs>();
    let agents = crate::usage_strip::strip_agents(catalogs, now_unix);
    let texts: Vec<Words> = agents
        .iter()
        .map(|a| match a.value {
            crate::usage_strip::StripValue::Used { used, reset_in } => (
                format!("{used}%"),
                reset_in.map(crate::usage_strip::short_reset),
                Some(used),
            ),
            crate::usage_strip::StripValue::Reading => ("\u{2026}".into(), None, None),
        })
        .collect();
    // The tightest agent: alone when there is no room for more (none: nothing read, no strip).
    let tightest = texts
        .iter()
        .enumerate()
        .max_by_key(|(_, t)| t.2.unwrap_or(0))
        .map(|(i, _)| i)?;
    let tab_w = |t: &str| text_width(t, FontWeight::NORMAL, true, window);
    let agent_w = |(pct, reset, _): &Words, resets: bool| {
        let reset = reset.as_deref().filter(|_| resets);
        USAGE_LOGO + USAGE_GAP + tab_w(pct) + reset.map_or(0.0, |r| USAGE_GAP + tab_w(r))
    };
    let strip_w = |resets: bool| {
        2.0 * CHIP_PAD
            + texts.iter().map(|t| agent_w(t, resets)).sum::<f32>()
            + USAGE_AGENT_GAP * (texts.len() - 1) as f32
    };
    let one = 2.0 * CHIP_PAD + agent_w(&texts[tightest], false);
    Some(StatusPiece {
        side: Side::Right,
        forms: forms(strip_w(true), strip_w(false), one),
        draw: Box::new(move |workspace, form, _, cx| {
            let mut shown: Vec<(StripAgent, Words)> = agents.into_iter().zip(texts).collect();
            if form > 0 {
                shown.iter_mut().for_each(|(_, words)| words.1 = None);
            }
            if form > 1 {
                shown = vec![shown.swap_remove(tightest)];
            }
            workspace.render_usage_strip(shown, cx).into_any_element()
        }),
    })
}

impl Workspace {
    /// The strip with the agents `shown`, and its popover while open.
    fn render_usage_strip(
        &self,
        shown: Vec<(StripAgent, Words)>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let ui = cx.theme().ui();
        let theme = *cx.theme();
        let on = [ui.sidebar_background, ui.row_hover, ui.row_active];
        let pct_ink = |used: Option<u8>| match used.map(crate::agent_top::band) {
            Some(crate::agent_top::Band::Caution) => {
                fuxx_ui::theme::readable(theme.palette[3], &on, fuxx_ui::theme::tokens::TEXT_MIN)
            }
            Some(crate::agent_top::Band::Critical) => {
                fuxx_ui::theme::readable(theme.palette[1], &on, fuxx_ui::theme::tokens::TEXT_MIN)
            }
            _ => ui.text_dim,
        };
        let open = self.usage_item.hover.is_open();
        let at = self.usage_item.strip_at.clone();
        let measure = gpui::canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {})
            .absolute()
            .size_full();
        let strip = div()
            .id("status-usage")
            .flex_none()
            .flex()
            .items_center()
            .gap(px(USAGE_AGENT_GAP))
            .h(px(CHIP))
            .px(px(CHIP_PAD))
            .rounded(px(CHIP_RADIUS))
            .relative()
            .font_features(tabular())
            .whitespace_nowrap()
            .child(measure)
            .when(open, |d| d.bg(hsla(ui.row_active)))
            .cursor_pointer()
            .hover(move |s| s.bg(hsla(if open { ui.row_active } else { ui.row_hover })))
            .children(shown.into_iter().map(|(agent, (pct, reset, used))| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(USAGE_GAP))
                    .children(
                        agent
                            .logo
                            .and_then(|l| crate::logos::image(l, USAGE_LOGO, cx))
                            .map(|img| gpui::img(img).size(px(USAGE_LOGO))),
                    )
                    .child(div().text_color(hsla(pct_ink(used))).child(pct))
                    .when_some(reset, |d, r| {
                        d.child(div().text_color(hsla(ui.text_dim)).child(r))
                    })
            }))
            // Orca-style (2026-11-22): the pointer on it opens the list after a moment; a
            // press opens it at once.
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.usage_hovered(Some(*hovered), None, cx)
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.usage_item.hover.open_now();
                    cx.notify();
                }),
            );
        // No tooltip: the list says it (your words, 2026-11-22: "remove the tooltip").
        div()
            .relative()
            .flex_none()
            .child(strip)
            .when(open, |d| d.child(self.usage_popover(ui, cx)))
    }

    /// The pointer came onto or left the strip or its popover (Orca-style, your word,
    /// 2026-11-22): on the strip a moment (`USAGE_OPEN_DELAY`) opens the list; off both a moment
    /// (`USAGE_CLOSE_DELAY`) closes it — the gap between them never closes it on the way. The
    /// rule is the agent box's (`hover_delay::HoverDelay`, the review's finding 13).
    pub(crate) fn usage_hovered(
        &mut self,
        on_strip: Option<bool>,
        on_popover: Option<bool>,
        cx: &mut Context<Self>,
    ) {
        use fuxx_ui::components::hover_delay::Part;
        let (part, on) = match (on_strip, on_popover) {
            (Some(on), _) => (Part::Anchor, on),
            (None, Some(on)) => (Part::Panel, on),
            (None, None) => return,
        };
        let wait = if on {
            self.usage_item
                .hover
                .enter(part)
                .map(|t| (t, USAGE_OPEN_DELAY))
        } else {
            self.usage_item
                .hover
                .leave(part)
                .map(|t| (t, USAGE_CLOSE_DELAY))
        };
        let Some((ticket, wait)) = wait else {
            return;
        };
        let timer = cx.background_executor().timer(wait);
        cx.spawn(async move |this, cx| {
            timer.await;
            this.update(cx, |this, cx| {
                if this.usage_item.hover.settle(ticket) {
                    if !this.usage_item.hover.is_open() {
                        this.usage_item.detail = None;
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }
}
