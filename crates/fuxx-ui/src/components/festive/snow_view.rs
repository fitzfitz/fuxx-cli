//! The snow, drawn: a view that fills an agent tab's pane under the chat (the Workspace stacks it under the tab: `TabItem::behind`).
//! The page colour first, then the flakes, then the drift, all as quads (no paths: a path batch costs a whole-window
//! MSAA pass every frame it runs, chore 46). A timer about every `TICK_MS` notifies only this view while
//! `keeps_ticking` holds; otherwise the clock stops, so the flakes go on from where they were.

use crate::theme::{ActiveTheme, Theme};
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    Bounds, ContentMask, Context, IntoElement, Pixels, Render, Styled, Window, canvas, div, point,
    px, size,
};

use super::snow::{Clock, DRIFT_FULL, TICK_MS, drift, flake_rgb, flakes, in_corner, keeps_ticking};
use crate::theme::hsla;
use alacritty_terminal::vte::ansi::Rgb;

/// The two colours the snow is drawn with: the page under it, and whether that page is dark
/// (white flakes on a dark page, a soft grey on a light one).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnowColors {
    pub page: Rgb,
    pub page_is_dark: bool,
}

/// The snow behind one pane: its owner says what its page looks like in a theme (`colors`).
pub struct SnowView {
    colors: fn(&Theme) -> SnowColors,
    clock: Clock,
    ticking: bool,
    /// Set by each paint, taken by each tick: a tick finding it unset means the snow wasn't drawn (its tab is hidden
    /// or closed), so it stops.
    drawn: Rc<Cell<bool>>,
    /// The screenshots' fixed time (`shot_at`).
    #[cfg(feature = "ui-shots")]
    frozen: Option<f32>,
}

impl SnowView {
    pub fn new(colors: fn(&Theme) -> SnowColors) -> Self {
        Self {
            colors,
            clock: Clock::new(),
            ticking: false,
            drawn: Rc::default(),
            #[cfg(feature = "ui-shots")]
            frozen: None,
        }
    }

    /// The screenshots: draw the flakes `secs` in, still, over a full drift.
    #[cfg(feature = "ui-shots")]
    pub fn shot_at(&mut self, secs: f32) {
        self.frozen = Some(secs);
    }

    /// Whether the snow was drawn since the last time this (or a tick) asked; asking clears it.
    #[cfg(feature = "ui-shots")]
    pub fn shot_take_drawn(&self) -> bool {
        self.drawn.replace(false)
    }

    /// Start the ticker unless it runs: each wake moves the snow on, or stops it and the clock.
    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ticking {
            return;
        }
        self.ticking = true;
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(TICK_MS))
                    .await;
                let go = this
                    .update_in(cx, |this, window, cx| {
                        let go = keeps_ticking(
                            super::showing(cx),
                            !cx.reduce_motion(),
                            window.is_window_active(),
                            this.drawn.replace(false),
                        );
                        if go {
                            cx.notify();
                        } else {
                            this.clock.stop(Instant::now());
                            this.ticking = false;
                        }
                        go
                    })
                    .unwrap_or(false);
                if !go {
                    break;
                }
            }
        })
        .detach();
    }

    /// The flakes' time and the drift's height to draw: the screenshots' fixed time over a full drift; with motion off,
    /// a still scene (the drift full); else this tab's clock, running only while the window is in front, over the one
    /// drift every tab shares (`festive::drift_height`).
    fn time(&mut self, window: &mut Window, cx: &mut Context<Self>) -> (f32, f32) {
        #[cfg(feature = "ui-shots")]
        if let Some(secs) = self.frozen {
            return (secs, DRIFT_FULL);
        }
        let now = Instant::now();
        if cx.reduce_motion() {
            self.clock.stop(now);
            return (0.0, DRIFT_FULL);
        }
        if window.is_window_active() {
            self.clock.run(now);
            self.tick(window, cx);
        } else {
            self.clock.stop(now);
        }
        (self.clock.secs(now), super::drift_height(cx))
    }
}

impl Render for SnowView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !super::showing(cx) {
            self.clock.stop(Instant::now());
            return div().into_any_element();
        }
        let (t, bank) = self.time(window, cx);
        let colors = (self.colors)(cx.theme());
        let (page, ink) = (colors.page, flake_rgb(colors.page_is_dark));
        let drawn = self.drawn.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                drawn.set(true);
                paint(window, bounds, t, bank, page, ink);
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }
}

/// One frame over `bounds`, the flakes `t` seconds in over a drift `bank` high: the page (rounded at the bottom like
/// the agent tab's, `CARD_RADIUS`), the flakes, the drift; nothing outside `bounds` or in the rounded corners.
fn paint(window: &mut Window, bounds: Bounds<Pixels>, t: f32, bank: f32, page: Rgb, ink: Rgb) {
    let round = crate::theme::tokens::size::CARD_RADIUS;
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let (left, top) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        window.paint_quad(gpui::fill(bounds, hsla(page)).corner_radii(gpui::Corners {
            top_left: px(0.),
            top_right: px(0.),
            bottom_left: px(round),
            bottom_right: px(round),
        }));
        let snow = hsla(ink);
        for f in flakes(w, h, t)
            .into_iter()
            .filter(|f| !in_corner(f.x, f.y, w, h, round))
        {
            window.paint_quad(
                gpui::fill(
                    Bounds::new(
                        point(px(left + f.x - f.r), px(top + f.y - f.r)),
                        size(px(f.r * 2.), px(f.r * 2.)),
                    ),
                    snow.opacity(f.alpha),
                )
                .corner_radii(px(f.r)),
            );
        }
        // Opaque (the page mixed in), so where humps overlap no seam shows.
        let fill = hsla(crate::theme::mix(page, ink, 0.85));
        for m in drift(w, bank, round) {
            let centre_y = top + h - m.top + m.r;
            window.paint_quad(
                gpui::fill(
                    Bounds::new(
                        point(px(left + m.x - m.r), px(centre_y - m.r)),
                        size(px(m.r * 2.), px(m.r * 2.)),
                    ),
                    fill,
                )
                .corner_radii(px(m.r)),
            );
        }
    });
}
