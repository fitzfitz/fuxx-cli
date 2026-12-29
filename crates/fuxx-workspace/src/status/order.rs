//! How a list that is read again every few seconds stays readable (M11bo): rows keep their places until one is clearly
//! bigger, and what is quiet doesn't hop in and out of the quiet ones. Pure.

/// A row passes the one above it only when it is this much bigger.
const STEADY: f64 = 1.1;
/// One that isn't quiet turns so only this far under the limit.
const UNDER: f64 = 0.9;

/// `items` (largest first) put back in `prev`'s order where sizes are close: known keys in
/// their old order, new ones after (largest first), then an item moves above the one before
/// it only while it's `STEADY` times bigger.
pub fn steady<T, K: PartialEq>(
    prev: &[K],
    items: &mut [T],
    key: impl Fn(&T) -> K,
    size: impl Fn(&T) -> f64,
) {
    let place = |t: &T| prev.iter().position(|k| *k == key(t)).unwrap_or(usize::MAX);
    // Stable: new items keep their largest-first order among themselves.
    items.sort_by_key(|t| place(t));
    for i in 1..items.len() {
        let mut j = i;
        while j > 0 && size(&items[j]) > size(&items[j - 1]) * STEADY {
            items.swap(j, j - 1);
            j -= 1;
        }
    }
}

/// Whether something is quiet: every value under its limit, `(value, limit)`; 10% under it unless it `was` quiet.
pub fn quiet(was: bool, values: &[(f64, f64)]) -> bool {
    let share = if was { 1.0 } else { UNDER };
    values.iter().all(|(value, limit)| *value < limit * share)
}

#[cfg(test)]
#[path = "order_tests.rs"]
mod tests;
