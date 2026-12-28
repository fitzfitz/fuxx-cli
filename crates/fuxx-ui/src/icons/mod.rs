//! The kit's pictures (Arch 3a): Lucide's outline icons (`Icon`), the file-type icons, and the
//! SVG-to-image drawing the agents' logos use. `glyph` draws one in its box. Must not: know which feature shows them.

pub mod file_icons;
mod glyph;
mod lucide;
mod svg_image;

pub use glyph::{GLYPH, glyph, glyph_sized};
pub use lucide::*;
pub use svg_image::{fill_svg, sized_svg, svg_image};
