//! Drawing the New Tab page's landscape: hills, a lake, the sun by day and the moon by night, in terminal cells. Pure:
//! the same size, colours and quarter hour give the same cells. Must not: know a theme, a window or the clock.

use fuxx_text::color::mix;

use super::colors::{Rgb, SceneColors};

/// A quarter hour of the day, 0 to 95, by your clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quarter(pub u8);

/// How much of the landscape shows behind the words, and under them.
pub const THIN: f32 = 0.16;
const CLEAR: f32 = 0.85;
/// How many rows it takes from the one to the other (64 points).
const CLEARING: usize = 16;

/// The order a cell of eight by eight takes a second colour in: how one tone runs into the next.
const DITHER: [u8; 64] = [
    0, 32, 8, 40, 2, 34, 10, 42, 48, 16, 56, 24, 50, 18, 58, 26, 12, 44, 4, 36, 14, 46, 6, 38, 60,
    28, 52, 20, 62, 30, 54, 22, 3, 35, 11, 43, 1, 33, 9, 41, 51, 19, 59, 27, 49, 17, 57, 25, 15,
    47, 7, 39, 13, 45, 5, 37, 63, 31, 55, 23, 61, 29, 53, 21,
];

/// How far cell `x`, `y` is along the way from one tone to the next before it changes, 0 to 1.
fn dither(x: i64, y: i64) -> f64 {
    let at = (y & 7) * 8 + (x & 7);
    (f64::from(DITHER[at as usize]) + 0.5) / 64.0
}

/// A number that looks picked at random, 0 to 1, always the same for `n`.
fn hash(n: f64) -> f64 {
    let v = (n * 127.1).sin() * 43758.5453;
    v - v.floor()
}

fn round(v: f64) -> i64 {
    (v + 0.5).floor() as i64
}

/// The mockup's scene, laid out for one size and hour.
struct Scene<'a> {
    colors: &'a SceneColors,
    /// The size in cells, and how high the waves of a ridge are in it.
    width: f64,
    height: f64,
    wave: f64,
    day: bool,
    /// How low the sun or the moon stands: 0 at its highest, 1 at the horizon.
    low: f64,
    /// Its middle and its radius.
    at: (i64, i64),
    radius: f64,
    /// The first row of the lake.
    shore: i64,
}

impl<'a> Scene<'a> {
    fn new(width: usize, height: usize, colors: &'a SceneColors, at: Quarter) -> Self {
        let (width, height) = (width as f64, height as f64);
        let hour = f64::from(at.0) / 4.0;
        let day = (5.5..18.5).contains(&hour);
        // How much of the day or the night is over: it crosses from left to right.
        let part = if day {
            (hour - 5.5) / 13.0
        } else {
            ((hour + 5.5) % 24.0) / 11.0
        };
        let up = (std::f64::consts::PI * part).sin();
        let size = if day { 1.0 } else { 0.74 };
        Self {
            colors,
            width,
            height,
            wave: (height / 62.0).min(1.0),
            day,
            low: 1.0 - up,
            at: (
                round(width * (0.1 + 0.8 * part)),
                round(height * (0.5 - 0.24 * up)),
            ),
            radius: 14f64.min(width * 0.11).min(height * 0.2) * size,
            shore: round(height * 0.68),
        }
    }

    /// The top of the far range (0), the middle one (1) or the near bank (2) at column `x`.
    fn ridge(&self, range: usize, x: i64) -> i64 {
        let x = x as f64;
        let (foot, waves) = match range {
            0 => (
                0.53,
                5.0 * (x * 0.031 + 0.6).sin()
                    + 3.0 * (x * 0.083 + 2.0).sin()
                    + 1.4 * (x * 0.19).sin(),
            ),
            1 => (
                0.65,
                5.0 * (x * 0.023 + 3.1).sin()
                    + 2.2 * (x * 0.071 + 1.0).sin()
                    + (x * 0.23 + 2.0).sin(),
            ),
            _ => (
                0.9,
                4.5 * (x * 0.019 + 5.2).sin() + 1.5 * (x * 0.09 + 0.4).sin(),
            ),
        };
        round(self.height * foot - self.wave * waves)
    }

    /// The sky and the two far ranges at a cell; none where the page shows.
    fn land(&self, x: i64, y: i64, dither: f64) -> Option<Rgb> {
        let c = self.colors;
        for range in [1, 0] {
            let under = y - self.ridge(range, x);
            if under >= 0 {
                let (lit, shaded) = c.hills[range];
                let shade = dither < under as f64 / 18.0;
                return Some(if shade { shaded } else { lit });
            }
        }
        let (dx, dy) = ((x - self.at.0) as f64, (y - self.at.1) as f64);
        let (away, r) = (dx.hypot(dy), self.radius);
        if away < r + 0.3 {
            if self.day {
                // The lower the sun, the more of it is the colour of the haze.
                let haze = (dy + r * 0.25) / (r * 1.5) * (0.35 + 0.65 * self.low);
                return Some(if dither < haze { c.rim } else { c.sun });
            }
            // A crescent: what a second circle doesn't cover.
            if (dx - r * 0.5).hypot(dy + r * 0.28) > r * 0.86 {
                return Some(c.moon);
            }
        }
        let y = y as f64;
        let starry = !self.day || c.dark && self.low > 0.5;
        if starry
            && y < self.height * 0.46
            && away > r + 6.0
            && hash(x as f64 * 7.3 + y * 131.7) > 0.996
        {
            return Some(c.stars);
        }
        let sky = ((y / self.height - 0.1) / 0.5).max(0.0);
        let (by_height, around) = if self.day {
            (0.4 + 0.25 * self.low, 0.62)
        } else {
            (0.3, 0.3)
        };
        let glow = (sky * by_height).min(0.8)
            + (around - (away - r) / 34.0).max(0.0) * (y / (self.height * 0.22)).min(1.0);
        (dither < glow).then_some(c.glow)
    }

    /// The pines on the near bank, in loose groups, and by day a few birds: the cells they are on.
    fn front(&self) -> Vec<bool> {
        let (width, height) = (self.width as i64, self.height as i64);
        let mut front = vec![false; (width * height) as usize];
        let mut mark = |x: i64, y: i64| {
            if (0..width).contains(&x) && (0..height).contains(&y) {
                front[(y * width + x) as usize] = true;
            }
        };
        for i in (0..).take_while(|i| i * 5 < width + 10) {
            let n = i as f64;
            if (n * 0.55 + 1.0).sin() + hash(n) <= 1.05 {
                continue;
            }
            let x = i * 5 + (hash(n + 9.0) * 3.0).floor() as i64;
            let size = 7.0 + (hash(n + 40.0) * 7.0).floor();
            let tall = round(size * (0.4 + 0.6 * self.wave));
            let top = self.ridge(2, x) - tall;
            for y in 0..=tall + 2 {
                let wide = if y > tall - 1 {
                    0
                } else {
                    ((y % 4) as f64 * 0.7 + y as f64 * 0.28).floor() as i64
                };
                for d in -wide..=wide {
                    mark(x + d, top + y);
                }
            }
        }
        if self.day && height > 40 {
            // On the side of the sun with more room.
            let side = if (self.at.0 as f64) < self.width * 0.4 {
                -1
            } else {
                1
            };
            for (dx, dy) in [(-30, -5), (-38, -1), (-23, 1)] {
                for (a, b) in [(-2, -1), (-1, -1), (0, 0), (1, -1), (2, -1)] {
                    mark(self.at.0 + side * dx + a, self.at.1 + dy + b);
                }
            }
        }
        front
    }

    /// The lake: it gives the shore back, broken into ripples, with a path of light under the sun or the moon.
    fn lake(&self, x: i64, y: i64, dither: f64) -> Rgb {
        let c = self.colors;
        let deep = y - self.shore;
        let wide = self.radius * (0.3 + deep as f64 * 0.035) * (0.5 + hash(y as f64 * 3.7));
        let path = ((x - self.at.0).abs() as f64) < wide && deep & 1 == 1;
        if path && dither < 0.8 {
            return if self.day { c.sun } else { c.moon };
        }
        if dither >= 0.62 - deep as f64 * 0.012 {
            return c.lake;
        }
        let ripple = round((y as f64 * 1.9).sin() * 1.4);
        let from = self.shore - round(deep as f64 * 1.3) - 1;
        let shown = self.land(x + ripple, from, self::dither(x, self.shore - deep));
        shown.unwrap_or(c.lake)
    }
}

/// The landscape `width` × `height` cells big, row by row from the top. A cell with nothing in it is the page's colour.
pub fn cells(width: usize, height: usize, colors: &SceneColors, at: Quarter) -> Vec<Rgb> {
    if width == 0 || height == 0 {
        return Vec::new();
    }
    let scene = Scene::new(width, height, colors, at);
    let front = scene.front();
    let mut cells = Vec::with_capacity(width * height);
    for y in 0..height as i64 {
        for x in 0..width as i64 {
            let dither = dither(x, y);
            let bank = y - scene.ridge(2, x);
            let (lit, shaded) = colors.hills[2];
            cells.push(if front[cells.len()] {
                shaded
            } else if bank >= 0 {
                let shade = dither < bank as f64 / 12.0;
                if shade { shaded } else { lit }
            } else if y >= scene.shore {
                scene.lake(x, y, dither)
            } else {
                scene.land(x, y, dither).unwrap_or(colors.page)
            });
        }
    }
    cells
}

/// `cells`, `width` to a row, faded into `page`: thin down to row `clear` (the first one under the words), then clearer
/// row by row. None: thin all over.
pub fn thin(cells: &mut [Rgb], width: usize, page: Rgb, clear: Option<usize>) {
    for (y, row) in cells.chunks_mut(width.max(1)).enumerate() {
        let under = clear.map_or(0, |clear| y.saturating_sub(clear));
        let along = under.min(CLEARING) as f32 / CLEARING as f32;
        let shows = THIN + (CLEAR - THIN) * along;
        for cell in row {
            *cell = mix(page, *cell, shows);
        }
    }
}

#[cfg(test)]
#[path = "draw_tests.rs"]
mod tests;
