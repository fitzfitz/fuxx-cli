//! The sidebar button (M11): a sidebar-outline icon in the top band that hides or shows the
//! sidebar like ⌘\. With the sidebar shown it sits at the right edge of the sidebar's band, over
//! the footer gear (M11m), and rides the sidebar when it slides; hidden, it is the first of the
//! collapsed sidebar's buttons, just past the traffic lights (`title_area::band_buttons`). With motion
//! on, the sidebar slides in or out over 160 ms (`shown_fraction`); the pane column takes its
//! final width at once, so the terminals re-fit one time and not on every frame of the slide.

use std::time::{Duration, Instant};

use gpui::{
    AnyElement, AnyView, Context, Div, MouseButton, MouseDownEvent, SharedString, Stateful, Window,
    div, prelude::*, px,
};

use crate::appearance::Appearance;
use crate::workspace::Workspace;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::size::{CHROME_LINE, LIGHT, LIGHT_PITCH, TRAFFIC_LIGHTS};

/// How long the slide takes.
pub const SLIDE: Duration = Duration::from_millis(160);
/// The hit area's side, and its corner radius.
pub(crate) const HIT: f32 = 24.0;
pub(crate) const HIT_RADIUS: f32 = 6.0;
/// The icon's side (the icon set's panel-left since 2026-11-20; a drawn 15 × 12 outline before).
const ICON: f32 = 16.0;
/// How far the collapsed title band's buttons keep from the window's right edge (and the
/// open button, in a window narrower than its sidebar).
pub(crate) const BAND_EDGE: f32 = 8.0;
/// How far the open sidebar's button keeps from its band's right edge: its centre is then the
/// footer gear's (`OPEN_EDGE + HIT / 2 == FOOTER_SIDE + FOOTER_BUTTON / 2`; M11al).
pub(crate) const OPEN_EDGE: f32 = 12.0;
/// The button's top: its hit area centred on the window's line (`CHROME_LINE`), with the
/// traffic lights.
pub(crate) const BUTTON_Y: f32 = CHROME_LINE - HIT / 2.0;
/// The clear space between the green light's edge and the next icon (your call, 2026-11-20:
/// "add more acceptable gaps").
pub(crate) const LIGHTS_GAP: f32 = 12.0;
/// Where the traffic lights' area ends, the left edge of a button after them: its icon
/// `LIGHTS_GAP` past the green light (windowed), or the band's left margin (full screen, which
/// has no lights).
const LIGHTS_CLEAR: f32 =
    TRAFFIC_LIGHTS.0 + 2.0 * LIGHT_PITCH + LIGHT + LIGHTS_GAP - (HIT - ICON) / 2.0;
const LIGHTS_CLEAR_FULL_SCREEN: f32 = 13.0;

/// A slide in progress: towards shown or hidden, since when, and from how much shown (a
/// slide turned back half way starts where the other one had got to).
#[derive(Clone, Copy)]
pub struct Slide {
    pub showing: bool,
    pub since: Instant,
    pub from: f32,
}

impl Slide {
    /// A slide towards `showing` starting now, from where `current` (the slide under way, if
    /// any) has got to: fully in or out when there's none.
    pub fn start(showing: bool, current: Option<Slide>) -> Self {
        let from = current.map_or(if showing { 0.0 } else { 1.0 }, |s| s.shown());
        Slide {
            showing,
            since: Instant::now(),
            from,
        }
    }

    /// How much of the sidebar shows now.
    pub fn shown(&self) -> f32 {
        shown_fraction(self.since.elapsed(), self.from, self.showing)
    }
}

/// The first x clear of the traffic lights: 84 windowed, 13 in full screen.
pub fn lights_clear(full_screen: bool) -> f32 {
    if full_screen {
        LIGHTS_CLEAR_FULL_SCREEN
    } else {
        LIGHTS_CLEAR
    }
}

/// The open sidebar's button's left edge in a sidebar `sidebar_width` wide: at the band's right
/// edge, `OPEN_EDGE` in.
pub fn open_button_x(sidebar_width: f32) -> f32 {
    sidebar_width - OPEN_EDGE - HIT
}

/// Where the open sidebar's button is drawn in a window `window_width` wide: at the sidebar
/// band's right edge (`open_button_x`), or, in a window narrower than the sidebar (which isn't
/// clamped to it), `BAND_EDGE` in from the window's right edge so it can still be clicked.
pub fn open_button_at(sidebar_width: f32, window_width: f32) -> f32 {
    open_button_x(sidebar_width).min(window_width - BAND_EDGE - HIT)
}

/// How much of the sidebar's width is on screen `elapsed` into a slide from `from` towards
/// `showing` (0 to 1), easing out: fast at first, settling at the end.
pub fn shown_fraction(elapsed: Duration, from: f32, showing: bool) -> f32 {
    let t = (elapsed.as_secs_f32() / SLIDE.as_secs_f32()).clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - t).powi(3);
    let to = if showing { 1.0 } else { 0.0 };
    from + (to - from) * eased
}

/// The tooltip's text for the sidebar being `hidden` or not.
pub fn tooltip_text(hidden: bool) -> &'static str {
    if hidden {
        "Show sidebar (⌘\\)"
    } else {
        "Hide sidebar (⌘\\)"
    }
}

/// The tooltip's view.
pub(crate) struct Tip(pub SharedString);

/// ui-shots only: the text of the tooltip drawn last, for the scenes to read.
#[cfg(feature = "ui-shots")]
pub(crate) static SHOWN_TIP: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// The widest a tooltip gets (chore 2026-12-08: a long one spread across the screen); its
/// side padding.
pub(crate) const TIP_MAX: f32 = 420.0;
const TIP_PAD_X: f32 = 8.0;

/// Whether a tooltip whose widest line is `widest` pt wide wraps at `TIP_MAX`: when it, its
/// padding and its 1 pt edges wouldn't fit.
pub(crate) fn tip_wraps(widest: f32) -> bool {
    widest + 2.0 * TIP_PAD_X + 2.0 > TIP_MAX
}

impl Render for Tip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(feature = "ui-shots")]
        if let Ok(mut shown) = SHOWN_TIP.lock() {
            *shown = Some(self.0.to_string());
        }
        let ui = cx.global::<Appearance>().theme.ui();
        // GPUI lays a tooltip out at its least width, so wrapping text would break at every
        // word: one line (its own lines) while it fits, else wrapped at `TIP_MAX`.
        let style = window.text_style();
        let size = px(fuxx_ui::theme::tokens::text::META);
        let widest = self
            .0
            .lines()
            .map(|line| {
                let run = style.to_run(line.len());
                let shaped = window.text_system().shape_line(
                    SharedString::from(line.to_string()),
                    size,
                    &[run],
                    None,
                );
                f32::from(shaped.width)
            })
            .fold(0.0, f32::max);
        let tip = tip_box(self.0.clone(), &ui);
        if tip_wraps(widest) {
            tip.whitespace_normal().w(px(TIP_MAX))
        } else {
            tip
        }
    }
}

/// A tooltip's box with `text` (also drawn in place, as the Changes bar's tooltips above
/// their buttons are, M11v).
pub(crate) fn tip_box(text: SharedString, ui: &UiColors) -> Div {
    div()
        .px(px(TIP_PAD_X))
        .py(px(4.0))
        .rounded(px(6.0))
        .bg(hsla(ui.panel))
        .border_1()
        .border_color(hsla(ui.panel_border))
        .text_size(px(fuxx_ui::theme::tokens::text::META))
        .text_color(hsla(ui.text))
        .whitespace_nowrap()
        .child(text)
}

/// The icon: the icon set's panel-left, dim, full on hover of the button.
fn icon(ui: UiColors) -> gpui::Svg {
    crate::icons::icon(crate::icons::Icon::PanelLeft, px(ICON), hsla(ui.text_dim))
        .group_hover("sidebar-toggle", move |s| s.text_color(hsla(ui.text)))
}

/// A band button's shell, absolutely placed at (`x`, `BUTTON_Y`) in its parent: a `HIT` square
/// with `HIT_RADIUS` corners, its contents centred, `panel_hover` under the pointer. Its press is
/// its own: it occludes the band under it, which would start a window drag on a press. The
/// sidebar button and the collapsed band's 🔔 and ⚙ (M11m) share it.
pub(crate) fn band_button(
    id: &'static str,
    group: &'static str,
    x: f32,
    ui: UiColors,
) -> Stateful<Div> {
    div()
        .id(id)
        .group(group)
        .absolute()
        .left(px(x))
        .top(px(BUTTON_Y))
        .size(px(HIT))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(HIT_RADIUS))
        .hover(move |s| s.bg(hsla(ui.panel_hover)))
        .occlude()
        // The band under it starts a window drag on a press; this press is the button's.
        .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
            cx.stop_propagation()
        })
}

impl Workspace {
    /// The sidebar button, absolutely placed at (`x`, `BUTTON_Y`) in its parent: the sidebar's
    /// band (at `open_button_x`), or the collapsed band's buttons (at `band_buttons(W)[2]`).
    pub(crate) fn render_sidebar_button(
        &self,
        ui: UiColors,
        x: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hidden = self.sidebar.hidden;
        band_button("sidebar-toggle", "sidebar-toggle", x, ui)
            .child(icon(ui))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_sidebar(window, cx)))
            .tooltip(move |_, cx| -> AnyView {
                cx.new(|_| Tip(tooltip_text(hidden).into())).into()
            })
            .into_any_element()
    }
}

#[cfg(test)]
#[path = "sidebar_toggle_tests.rs"]
mod tests;
