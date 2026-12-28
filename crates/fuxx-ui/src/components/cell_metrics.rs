//! The size of one character cell in the font in use: what a terminal, the message box and a
//! file's text are all laid out on. Must not: know what is written in the cells.

use gpui::{Font, Pixels, Window, px};

use crate::typeface::Typeface;

/// GPUI's default line height (1.618 x size) is too airy for a terminal.
const LINE_HEIGHT_FACTOR: f32 = 1.3;

/// Monospace cell geometry for the terminal font (also the file tabs' text, M11g).
pub struct CellMetrics {
    pub font: Font,
    pub font_size: Pixels,
    pub cell_width: Pixels,
    pub line_height: Pixels,
}

impl CellMetrics {
    /// The configured font and size; bold/italic runs derive from `font`, keeping its fallbacks
    /// and features.
    pub fn measure(typeface: &Typeface, window: &Window) -> Self {
        let font = typeface.font.clone();
        let font_size = px(typeface.size);
        let text_system = window.text_system();
        let font_id = text_system.resolve_font(&font);
        let cell_width = text_system
            .em_advance(font_id, font_size)
            .unwrap_or(font_size * 0.6)
            .max(px(1.0));
        let line_height = (font_size * LINE_HEIGHT_FACTOR).round().max(px(1.0));
        Self {
            font,
            font_size,
            cell_width,
            line_height,
        }
    }
}
