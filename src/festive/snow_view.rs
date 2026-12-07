//! The snow, drawn: a view that fills an agent tab's pane under the chat (the Workspace stacks it, `behind_snow`).
//! The page colour first, then the flakes, then the drift, all as quads (no paths: a path batch costs a whole-window
//! MSAA pass every frame it runs, chore 46). A timer about every `TICK_MS` notifies only this view while
//! `keeps_ticking` holds; otherwise the clock stops, so the flakes go on from where they were.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    Bounds, ContentMask, Context, IntoElement, Pixels, Render, Rgba, Styled, Window, canvas, div,
    point, px, size,
};

use super::snow::{
    Clock, DRIFT_GROW_SECS, TICK_MS, drift_height, drift_outline, flake_rgb, flakes, keeps_ticking,
};
use crate::appearance::Appearance;
use crate::terminal_view::hsla;
use alacritty_terminal::vte::ansi::Rgb;

/// The snow behind one agent tab.
pub struct SnowView {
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
    pub fn new() -> Self {
        Self {
            clock: Clock::new(),
            ticking: false,
            drawn: Rc::default(),
            #[cfg(feature = "ui-shots")]
            frozen: None,
        }
    }

    /// The screenshots: draw the snow `secs` in, still.
    #[cfg(feature = "ui-shots")]
    pub fn shot_at(&mut self, secs: f32) {
        self.frozen = Some(secs);
    }

    /// Whether the snow was drawn since the last tick took it (the screenshots read it without taking it).
    #[cfg(feature = "ui-shots")]
    pub fn shot_drawn(&self) -> bool {
        self.drawn.get()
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

    /// The time to draw: the screenshots' fixed one; with motion off, a still scene (the drift full); else the clock,
    /// running only while the window is in front.
    fn time(&mut self, window: &mut Window, cx: &mut Context<Self>) -> f32 {
        #[cfg(feature = "ui-shots")]
        if let Some(secs) = self.frozen {
            return secs;
        }
        let now = Instant::now();
        if cx.reduce_motion() {
            self.clock.stop(now);
            return DRIFT_GROW_SECS;
        }
        if window.is_window_active() {
            self.clock.run(now);
            self.tick(window, cx);
        } else {
            self.clock.stop(now);
        }
        self.clock.secs(now)
    }
}

impl Default for SnowView {
    fn default() -> Self {
        Self::new()
    }
}

impl Render for SnowView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !super::showing(cx) {
            self.clock.stop(Instant::now());
            return div().into_any_element();
        }
        let t = self.time(window, cx);
        let colors = crate::agent_tab::Colors::of(&cx.global::<Appearance>().theme);
        let (page, ink) = (colors.page, flake_rgb(colors.page_is_dark));
        let drawn = self.drawn.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                drawn.set(true);
                paint(window, bounds, t, page, ink);
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }
}

/// One frame over `bounds`, `t` seconds in: the page, the flakes, the drift; nothing outside `bounds`.
fn paint(window: &mut Window, bounds: Bounds<Pixels>, t: f32, page: Rgb, ink: Rgb) {
    let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let (left, top) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        window.paint_quad(gpui::fill(bounds, hsla(page)));
        let snow = hsla(ink);
        for f in flakes(w, h, t) {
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
        let outline = drift_outline(w, drift_height(t));
        let drift: Rgba = snow.opacity(0.92).into();
        for pair in outline.windows(2) {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            let high = y0.max(y1);
            if high <= 0. {
                continue;
            }
            window.paint_quad(
                gpui::fill(
                    Bounds::new(
                        point(px(left + x0), px(top + h - high)),
                        size(px(x1 - x0 + 0.5), px(high)),
                    ),
                    drift,
                )
                .corner_radii(gpui::Corners {
                    top_left: px(high.min(4.)),
                    top_right: px(high.min(4.)),
                    bottom_left: px(0.),
                    bottom_right: px(0.),
                }),
            );
        }
    });
}
