//! An embedded SVG drawn as an image at a size (Arch 3a, from the provider logos): the agents' marks
//! and the file icons are drawn with it. GPUI rasterises an SVG image at twice the file's own width
//! and height, so each size drawn gets its own copy of the file sized to it (`sized_svg`), made once.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use gpui::{Image, ImageFormat, RenderImage, SvgRenderer};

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
#[path = "svg_image_tests.rs"]
mod tests;
