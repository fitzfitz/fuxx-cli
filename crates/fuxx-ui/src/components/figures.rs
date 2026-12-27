//! Figures that line up under each other.

use std::sync::Arc;

use gpui::FontFeatures;

/// Tabular figures, so numbers and times line up.
pub fn tabular() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}
