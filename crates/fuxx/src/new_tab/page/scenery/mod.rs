//! The New Tab page's landscape: a picture made off the UI thread, for a pane's size, your theme and the quarter hour,
//! and only while the page shows. Must not: move, take a click, or keep a picture it no longer shows.

mod colors;
mod draw;

use std::sync::Arc;
use std::time::Duration;

use fuxx_ui::theme::ActiveTheme;
use fuxx_ui::theme::tokens::size::{CARD_RADIUS, HAIRLINE};
use gpui::{
    Bounds, Context, Image, ImageFormat, Render, RenderImage, Subscription, Task, Window, div, img,
    prelude::*, px,
};

use colors::{Rgb, SceneColors};
use draw::Quarter;

/// A cell's side.
const CELL: f32 = 4.0;
/// How long a new size has to stand still before its picture is made.
const SETTLE: Duration = Duration::from_millis(150);
const QUARTER: i64 = 15 * 60;
const DAY: i64 = 24 * 60 * 60;

/// What a picture is made from: another one is needed only when this differs.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Key {
    columns: usize,
    rows: usize,
    /// A cell's side in the screen's own pixels.
    cell_px: usize,
    colors: SceneColors,
    quarter: Quarter,
    /// The first row under the words (none: they are over all of it).
    clear: Option<usize>,
}

/// What to do about a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    Keep,
    Now,
    /// Once the size has stood still.
    Settled,
}

/// What `key` needs, `was` being the last one a picture was made for or is being made for.
fn turn(was: Option<&Key>, key: &Key) -> Turn {
    let size = |k: &Key| (k.columns, k.rows, k.cell_px);
    match was {
        Some(was) if was == key => Turn::Keep,
        Some(was) if size(was) != size(key) => Turn::Settled,
        _ => Turn::Now,
    }
}

/// The quarter hour it is at `unix` seconds, `utc_offset` seconds east.
fn quarter(unix: i64, utc_offset: i64) -> Quarter {
    // A day more, so an hour west of UTC is never before the first one.
    Quarter(((unix + DAY + utc_offset) % DAY / QUARTER) as u8)
}

/// Seconds until the next quarter hour (every offset is a whole number of them).
fn until_next(unix: i64) -> u64 {
    (QUARTER - unix % QUARTER) as u64
}

/// `cells`, `width` to a row, as a 24 bit BMP with each cell `cell_px` square.
fn bmp(cells: &[Rgb], width: usize, cell_px: usize) -> Vec<u8> {
    const HEAD: usize = 54;
    let height = cells.len() / width.max(1);
    let (wide, high) = (width * cell_px, height * cell_px);
    let row = (wide * 3).next_multiple_of(4);
    let mut out = Vec::with_capacity(HEAD + row * high);
    let word = |out: &mut Vec<u8>, v: usize| out.extend_from_slice(&(v as u32).to_le_bytes());
    out.extend_from_slice(b"BM");
    word(&mut out, HEAD + row * high);
    word(&mut out, 0);
    word(&mut out, HEAD);
    word(&mut out, 40);
    word(&mut out, wide);
    word(&mut out, high);
    // One plane, 24 bits a pixel, not packed; the rest is unused.
    out.extend_from_slice(&[1, 0, 24, 0]);
    out.extend_from_slice(&[0; 24]);
    // From the bottom row up.
    for line in cells.chunks(width.max(1)).rev() {
        let from = out.len();
        for cell in line {
            for _ in 0..cell_px {
                out.extend_from_slice(&[cell.b, cell.g, cell.r]);
            }
        }
        out.resize(from + row, 0);
        for _ in 1..cell_px {
            out.extend_from_within(from..from + row);
        }
    }
    out
}

struct Picture {
    key: Key,
    image: Arc<RenderImage>,
}

/// The landscape on a page's foot.
#[derive(Default)]
pub struct Scenery {
    /// What it shall show: what `shown` is, or what is being made.
    want: Option<Key>,
    shown: Option<Picture>,
    /// Making one; another takes its place, and its answer is dropped.
    making: Option<Task<()>>,
    /// Waiting for the next quarter hour, only while it is drawn.
    tick: Option<Task<()>>,
    _gone: Option<Subscription>,
}

impl Scenery {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let gone = cx.on_release(|this, cx| {
            if let Some(old) = this.shown.take() {
                cx.drop_image(old.image, None);
            }
        });
        Self {
            _gone: Some(gone),
            ..Self::default()
        }
    }

    /// It is drawn at `place` in a page whose words end at `bottom`, on a screen of `scale`: a new picture if it needs one.
    pub fn fit(&mut self, place: Bounds<f32>, bottom: f32, scale: f32, cx: &mut Context<Self>) {
        let rows = (place.size.height / CELL).floor() as usize;
        let columns = (place.size.width / CELL).ceil() as usize;
        let now = fuxx_base::clock::now_unix() as i64;
        let offset = fuxx_base::clock::utc_offset(now as u64 * 1000);
        self.wait_for_the_next(now, cx);
        if rows == 0 || columns == 0 {
            return;
        }
        let top = place.origin.y + place.size.height - rows as f32 * CELL;
        let clear = ((bottom - top) / CELL).ceil().max(0.0) as usize;
        let key = Key {
            columns,
            rows,
            cell_px: ((CELL * scale).round() as usize).max(1),
            colors: SceneColors::of(cx.theme()),
            quarter: quarter(now, offset),
            clear: (clear < rows).then_some(clear),
        };
        let wait = match turn(self.want.as_ref(), &key) {
            Turn::Keep => return,
            Turn::Now => None,
            Turn::Settled => Some(SETTLE),
        };
        self.want = Some(key);
        self.make(key, wait, cx);
    }

    #[cfg(feature = "ui-shots")]
    pub fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    fn make(&mut self, key: Key, wait: Option<Duration>, cx: &mut Context<Self>) {
        self.making = Some(cx.spawn(async move |this, cx| {
            if let Some(wait) = wait {
                cx.background_executor().timer(wait).await;
            }
            let svg = cx.update(|cx| cx.svg_renderer());
            let made = cx.background_spawn(async move {
                let mut cells = draw::cells(key.columns, key.rows, &key.colors, key.quarter);
                draw::thin(&mut cells, key.columns, key.colors.page, key.clear);
                let bytes = bmp(&cells, key.columns, key.cell_px);
                Image::from_bytes(ImageFormat::Bmp, bytes).to_image_data(svg)
            });
            let made = made.await;
            let _ = this.update(cx, |this, cx| match made {
                Ok(image) => this.show(Picture { key, image }, cx),
                Err(e) => eprintln!("[fuxx] new tab: the landscape couldn't be drawn: {e}"),
            });
        }));
    }

    fn show(&mut self, picture: Picture, cx: &mut Context<Self>) {
        if let Some(old) = self.shown.replace(picture) {
            cx.drop_image(old.image, None);
        }
        cx.notify();
    }

    /// Drawn again at the next quarter hour. Not drawn by then (another tab is shown), nothing waits any more.
    fn wait_for_the_next(&mut self, now: i64, cx: &mut Context<Self>) {
        if self.tick.is_some() {
            return;
        }
        let wait = Duration::from_secs(until_next(now));
        self.tick = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(wait).await;
            let _ = this.update(cx, |this, cx| {
                this.tick = None;
                cx.notify();
            });
        }));
    }
}

impl Render for Scenery {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let picture = self.shown.as_ref().map(|picture| {
            let side = |cells: usize| px(cells as f32 * CELL);
            img(picture.image.clone())
                .absolute()
                .left_0()
                .bottom_0()
                .w(side(picture.key.columns))
                .h(side(picture.key.rows))
                // A pane at the card's foot keeps inside the card's corners.
                .rounded_b(px(CARD_RADIUS - HAIRLINE))
        });
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .children(picture)
    }
}

#[cfg(test)]
#[path = "mod_tests.rs"]
mod tests;
