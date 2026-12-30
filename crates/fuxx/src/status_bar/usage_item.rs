//! The usage strip in the status bar (M11ap): each agent's logo in a ring filled with how much of its tightest limit is
//! used (chore 2026-12-30; the figures are in the popover); the pointer resting on it opens the usage popover. Must not: read usage (`agent_catalog` keeps it).

use std::time::Duration;

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{Context, MouseButton, MouseDownEvent, Window, div, prelude::*, px};

use super::{CHIP_PAD, GROUND, GROUND_RADIUS};
use crate::agent_top::{Band, band};
use crate::usage_strip::{StripAgent, StripValue};
use crate::workspace::Workspace;
use fuxx_ui::components::ring::{RingLook, ring};
use fuxx_ui::theme::tokens::size::BOTTOM_ROW;
use fuxx_ui::theme::tokens::{MARK_MIN, QUIET_LINE_MIN};
use fuxx_ui::theme::{ActiveTheme, Theme, hsla, mix, readable};
use fuxx_workspace::status::{Form, Popover, Side, StatusItem, StatusPiece};

/// The usage strip (M11ap; rings since 2026-12-30): an agent's ring, its line, the logo in it, and between two rings.
pub const RING: f32 = 18.0;
const RING_LINE: f32 = 1.75;
pub const USAGE_LOGO: f32 = 10.0;
pub const RING_GAP: f32 = 6.0;
/// The usage popover opens after the pointer rests on the strip this long, and closes after it
/// has left the strip and the popover this long (Orca-style, 2026-11-22).
pub const USAGE_OPEN_DELAY: Duration = Duration::from_millis(150);
pub const USAGE_CLOSE_DELAY: Duration = Duration::from_millis(250);

/// Every agent's ring (`all` wide), the tightest agent's alone (`one`), and gone.
pub(super) fn forms(all: f32, one: f32) -> Vec<Form> {
    vec![Form::until(50, all), Form::until(70, one), Form::gone()]
}

/// How wide the strip is with `rings`.
fn strip_width(rings: usize) -> f32 {
    2.0 * CHIP_PAD + rings as f32 * RING + rings.saturating_sub(1) as f32 * RING_GAP
}

/// The filled part's colour for `used` percent: quiet, until the agent nears its limit.
pub(super) fn ring_ink(used: u8, theme: &Theme) -> Rgb {
    let ui = theme.ui();
    let on = [ui.sidebar_background, ui.row_hover, ui.row_active];
    match band(used) {
        Band::Ok => ui.text_dim,
        Band::Caution => readable(theme.palette[3], &on, MARK_MIN),
        Band::Critical => readable(theme.palette[1], &on, MARK_MIN),
    }
}

/// The rest of the ring's colour: seen on the strip's own ground, hovered and open too.
pub(super) fn ring_track(theme: &Theme) -> Rgb {
    let ui = theme.ui();
    let on = [ui.sidebar_background, ui.row_hover, ui.row_active];
    let quiet = mix(ui.sidebar_background, theme.foreground, 0.12);
    readable(quiet, &on, QUIET_LINE_MIN)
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

fn piece(
    _: &mut Workspace,
    _: &mut Window,
    cx: &mut Context<Workspace>,
) -> Option<StatusPiece<Workspace>> {
    let now_unix = fuxx_base::clock::now_unix() as i64;
    let catalogs = cx.try_global::<crate::agent_catalog::Catalogs>();
    let agents = crate::usage_strip::strip_agents(catalogs, now_unix);
    // The tightest agent: alone when there is no room for more (none: nothing read, no strip).
    let tightest = (agents.iter().enumerate())
        .max_by_key(|(_, a)| used(a).unwrap_or(0))
        .map(|(i, _)| i)?;
    Some(StatusPiece {
        side: Side::Right,
        forms: forms(strip_width(agents.len()), strip_width(1)),
        draw: Box::new(move |workspace, form, _, cx| {
            let mut shown = agents;
            if form > 0 {
                shown = vec![shown.swap_remove(tightest)];
            }
            workspace.render_usage_strip(shown, cx).into_any_element()
        }),
    })
}

/// How much of its tightest limit `agent` has used (none: still reading).
fn used(agent: &StripAgent) -> Option<u8> {
    match agent.value {
        StripValue::Used { used, .. } => Some(used),
        StripValue::Reading => None,
    }
}

impl Workspace {
    /// The strip with the agents `shown`, and its popover while open.
    fn render_usage_strip(
        &self,
        shown: Vec<StripAgent>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = *cx.theme();
        let ui = theme.ui();
        let track = ring_track(&theme);
        let open = self.usage_item.hover.is_open();
        let at = self.usage_item.strip_at.clone();
        // From the ground's own corner: without it, it starts past the padding.
        let measure = gpui::canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {})
            .absolute()
            .left_0()
            .top_0()
            .size_full();
        let strip = div()
            .id("status-usage")
            .flex_none()
            .flex()
            .items_center()
            .gap(px(RING_GAP))
            .h(px(GROUND))
            .px(px(CHIP_PAD))
            .rounded(px(GROUND_RADIUS))
            .relative()
            .child(measure)
            .when(open, |d| d.bg(hsla(ui.row_active)))
            .cursor_pointer()
            .hover(move |s| s.bg(hsla(if open { ui.row_active } else { ui.row_hover })))
            .children(shown.into_iter().map(|agent| {
                let used = used(&agent);
                let look = RingLook {
                    size: RING,
                    line: RING_LINE,
                    track,
                    ink: ring_ink(used.unwrap_or(0), &theme),
                };
                let logo = (agent.logo)
                    .and_then(|l| crate::logos::image(l, USAGE_LOGO, cx))
                    .map(|img| gpui::img(img).size(px(USAGE_LOGO)).into_any_element());
                ring(used, look, logo)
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
            .flex()
            .items_center()
            .h(px(BOTTOM_ROW))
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
