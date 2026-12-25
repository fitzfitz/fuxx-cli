//! Provider logos (chores after M11ab, the lead designer's spec B-A): the agents' marks, drawn in
//! their own colours with `img()` (the Lucide icons are tinted with `svg()`); Codex, Gemini and
//! opencode's since the icons chore (2026-12-04). See `assets/logos/NOTICE.md` for where they come
//! from. `svg_image` is the shared "embedded SVG → image at a size" the file logos use too.
//!
//! GPUI rasterises an SVG image at twice the file's own width and height, so each size drawn gets
//! its own copy of the file sized to it (`sized_svg`), made once (`image`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use gpui::{App, Image, ImageFormat, RenderImage, SvgRenderer};

pub const CLAUDE_SVG: &str = include_str!("../../../assets/logos/claude.svg");
pub const ANTIGRAVITY_SVG: &str = include_str!("../../../assets/logos/antigravity.svg");
/// OpenAI's mark has no colour of its own: filled with the theme's text colour (`Logo::tone`).
pub const OPENAI_SVG: &str = include_str!("../../../assets/logos/openai.svg");
pub const GEMINI_SVG: &str = include_str!("../../../assets/logos/gemini.svg");
/// opencode's mark for a dark theme (light on a dark square) and for a light one.
pub const OPENCODE_SVG: &str = include_str!("../../../assets/logos/opencode.svg");
pub const OPENCODE_LIGHT_SVG: &str = include_str!("../../../assets/logos/opencode-light.svg");

pub use fuxx_agent::providers::Logo;

/// How a provider's logo is drawn: the provider names its mark (`Logo`), the app holds the drawings.
pub trait LogoArt {
    /// Which drawing of it a theme takes: Codex's text colour (`0xRRGGBB`), opencode's dark (1) or
    /// light (0) mark; 0 for the rest, drawn the same on every theme.
    fn tone(self, theme: &fuxx_ui::theme::Theme) -> u32;
    /// Its drawing in `tone`.
    fn svg(self, tone: u32) -> String;
    /// Its key in the image cache.
    fn id(self) -> &'static str;
}

impl LogoArt for Logo {
    fn tone(self, theme: &fuxx_ui::theme::Theme) -> u32 {
        match self {
            Logo::Codex => {
                let c = theme.foreground;
                (c.r as u32) << 16 | (c.g as u32) << 8 | c.b as u32
            }
            Logo::OpenCode => theme.is_dark() as u32,
            _ => 0,
        }
    }

    fn svg(self, tone: u32) -> String {
        match self {
            Logo::Claude => CLAUDE_SVG.into(),
            Logo::Antigravity => ANTIGRAVITY_SVG.into(),
            Logo::Codex => fill_svg(OPENAI_SVG, tone),
            Logo::Gemini => GEMINI_SVG.into(),
            Logo::OpenCode if tone == 1 => OPENCODE_SVG.into(),
            Logo::OpenCode => OPENCODE_LIGHT_SVG.into(),
        }
    }

    fn id(self) -> &'static str {
        match self {
            Logo::Claude => "logo-claude",
            Logo::Antigravity => "logo-antigravity",
            Logo::Codex => "logo-codex",
            Logo::Gemini => "logo-gemini",
            Logo::OpenCode => "logo-opencode",
        }
    }
}

/// `svg` with its root filled `rgb` (`#rrggbb`): a one-colour mark in the theme's ink.
pub fn fill_svg(svg: &str, rgb: u32) -> String {
    match svg.find("<svg") {
        Some(at) => format!("{}<svg fill=\"#{rgb:06x}\"{}", &svg[..at], &svg[at + 4..]),
        None => svg.to_string(),
    }
}

/// `svg` with its root `width` and `height` set to `size` (a viewBox made from its own size if
/// it has none, so the drawing scales rather than crops).
pub fn sized_svg(svg: &str, size: f32) -> String {
    let Some(start) = svg.find("<svg") else {
        return svg.to_string();
    };
    let Some(end) = svg[start..].find('>').map(|e| start + e) else {
        return svg.to_string();
    };
    let attrs = &svg[start + 4..end];
    let value = |name: &str| {
        let key = format!(" {name}=\"");
        let at = attrs.find(&key)? + key.len();
        let len = attrs[at..].find('"')?;
        Some(attrs[at..at + len].to_string())
    };
    let mut kept = attrs.to_string();
    for name in ["width", "height"] {
        if let Some(v) = value(name) {
            kept = kept.replacen(&format!(" {name}=\"{v}\""), "", 1);
        }
    }
    let view_box = match (attrs.contains("viewBox="), value("width"), value("height")) {
        (false, Some(w), Some(h)) => format!(" viewBox=\"0 0 {w} {h}\""),
        _ => String::new(),
    };
    format!(
        "{}<svg width=\"{size}\" height=\"{size}\"{view_box}{kept}{}",
        &svg[..start],
        &svg[end..]
    )
}

/// `logo` sized `size` points in the theme's drawing of it, ready to draw (`img`). `None` if it
/// can't be read.
pub fn image(logo: Logo, size: f32, cx: &App) -> Option<Arc<RenderImage>> {
    let tone = logo.tone(&cx.global::<crate::appearance::Appearance>().theme);
    svg_image(logo.id(), tone, size, || logo.svg(tone), &cx.svg_renderer())
}

/// The SVG `id` (in `tone`) sized `size` points, ready to draw (`img`): rasterised now, once per
/// id, tone and size, so the first frame that shows it has it (an `Image` would be decoded on a
/// task, and a cached part like the tab bar wouldn't be drawn again when it was ready). `svg`
/// gives its text the first time. `None` if it can't be read.
pub fn svg_image(
    id: &'static str,
    tone: u32,
    size: f32,
    svg: impl FnOnce() -> String,
    renderer: &SvgRenderer,
) -> Option<Arc<RenderImage>> {
    cached((id, (size * 100.0).round() as u32, tone), || {
        Image::from_bytes(ImageFormat::Svg, sized_svg(&svg(), size).into_bytes())
            .to_image_data(renderer.clone())
            .ok()
    })
}

/// An SVG's id, its size (hundredths of a point) and tone, and what was made of it.
type Key = (&'static str, u32, u32);
type Made = HashMap<Key, Option<Arc<RenderImage>>>;

thread_local! {
    /// The images made so far (the UI thread's).
    static MADE: RefCell<Made> = RefCell::new(HashMap::new());
}

/// The image made for `key`, made by `make` the first time.
fn cached(key: Key, make: impl FnOnce() -> Option<Arc<RenderImage>>) -> Option<Arc<RenderImage>> {
    if let Some(made) = MADE.with(|m| m.borrow().get(&key).cloned()) {
        return made;
    }
    let made = make();
    MADE.with(|m| m.borrow_mut().insert(key, made.clone()));
    made
}

#[cfg(test)]
mod tests;
