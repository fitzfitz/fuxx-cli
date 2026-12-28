//! How motion settles: the ease-out, and the highlight that flashes once and fades. Must not: know what moves.

/// Cubic ease-out: fast, then settling (the bar's blends and the meter's glide).
pub fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// The highlight of what you were just taken to (a message, a link's tab): how long it lasts, and how much of that it holds full.
pub const FLASH_MS: u64 = 600;
pub const FLASH_HOLD: f32 = 0.3;

/// The highlight's strength at `t` (0..1 of `FLASH_MS`): full while held, then easing to none.
pub fn flash_strength(t: f32) -> f32 {
    if t <= FLASH_HOLD {
        return 1.0;
    }
    1.0 - ease_out_cubic((t - FLASH_HOLD) / (1.0 - FLASH_HOLD))
}

#[cfg(test)]
#[path = "easing_tests.rs"]
mod tests;
