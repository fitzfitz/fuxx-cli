//! Provider logos (chores after M11ab, the lead designer's spec B-A): the agents' marks, drawn in
//! their own colours with `img()` (the Lucide icons are tinted with `svg()`); Codex, Gemini and
//! opencode's since the icons chore (2026-12-04). See `assets/logos/NOTICE.md` for where they come
//! from. The "embedded SVG → image at a size" they are drawn with is the kit's (`fuxx_ui::icons::svg_image`).

use fuxx_ui::theme::ActiveTheme;
use std::sync::Arc;

use fuxx_browser::drive::Mark;
use fuxx_ui::icons::{fill_svg, svg_image};
use gpui::{App, RenderImage};

pub const CLAUDE_SVG: &str = include_str!("../../../assets/logos/claude.svg");
pub const ANTIGRAVITY_SVG: &str = include_str!("../../../assets/logos/antigravity.svg");
/// OpenAI's mark has no colour of its own: filled with the theme's text colour (`Logo::tone`).
pub const OPENAI_SVG: &str = include_str!("../../../assets/logos/openai.svg");
pub const GEMINI_SVG: &str = include_str!("../../../assets/logos/gemini.svg");
/// opencode's mark for a dark theme (light on a dark square) and for a light one.
pub const OPENCODE_SVG: &str = include_str!("../../../assets/logos/opencode.svg");
pub const OPENCODE_LIGHT_SVG: &str = include_str!("../../../assets/logos/opencode-light.svg");
/// The two drawn again for the cursor an agent has in a page (`LogoArt::mark`): vectors only, and no ground of their own.
const ANTIGRAVITY_FLAT_SVG: &str = include_str!("../../../assets/logos/antigravity-flat.svg");
const OPENCODE_FLAT_SVG: &str = include_str!("../../../assets/logos/opencode-flat.svg");
/// A mark without a colour of its own, on a page and on the cursor's dark ground.
const INK: u32 = 0x23262d;
const PAPER: u32 = 0xf1f1f5;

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
    /// It as the cursor of its agent in a page; none if its drawing can't be read.
    fn mark(self) -> Option<Mark>;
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

    fn mark(self) -> Option<Mark> {
        let (svg, color, light) = match self {
            Logo::Claude => (CLAUDE_SVG.into(), 0xd97757, 0xd97757),
            Logo::Antigravity => (ANTIGRAVITY_FLAT_SVG.into(), 0x3186ff, 0x3186ff),
            Logo::Gemini => (GEMINI_SVG.into(), 0xa58bcb, 0xa58bcb),
            Logo::Codex => (fill_svg(OPENAI_SVG, PAPER), INK, PAPER),
            Logo::OpenCode => (OPENCODE_FLAT_SVG.into(), INK, PAPER),
        };
        Mark::svg(&svg, color, light)
    }
}

/// `logo` sized `size` points in the theme's drawing of it, ready to draw (`img`). `None` if it
/// can't be read.
pub fn image(logo: Logo, size: f32, cx: &App) -> Option<Arc<RenderImage>> {
    let tone = logo.tone(cx.theme());
    svg_image(logo.id(), tone, size, || logo.svg(tone), &cx.svg_renderer())
}

#[cfg(test)]
mod tests;
