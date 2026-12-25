//! One list stepper (Arch 3a): ↑/↓ (and Tab) through a list's rows by one rule — wrap, clamp or
//! nothing past the ends; from no choice to the first, the last or by direction; over the
//! selectable rows only (headings, separators and disabled rows are passed over). Pure. Scrolling
//! the choice into view stays the caller's (it owns the scroll handle).

/// What a step past either end does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    /// Round to the other end.
    Wrap,
    /// Stay on the end row.
    Clamp,
    /// No choice (the address field's suggestions: past the ends is the field).
    NoneAtEnds,
}

/// Where a step from no choice lands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FromNone {
    First,
    Last,
    /// Down to the first, up to the last.
    ByDirection,
}

/// A list's stepping rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepRule<'a> {
    pub ends: Ends,
    pub from_none: FromNone,
    /// The rows that can be chosen, ascending; none: every row.
    pub selectable: Option<&'a [usize]>,
}

/// Round both ends, from no choice to the first: the commonest rule.
pub const WRAP: StepRule<'static> = StepRule {
    ends: Ends::Wrap,
    from_none: FromNone::First,
    selectable: None,
};

/// The ends stay put, from no choice to the first.
pub const CLAMP: StepRule<'static> = StepRule {
    ends: Ends::Clamp,
    from_none: FromNone::First,
    selectable: None,
};

/// The row `delta` rows on from `current` in a list of `len`, by `rule`; none on an empty list,
/// with nothing selectable, or past the ends under `NoneAtEnds`.
pub fn step(current: Option<usize>, len: usize, delta: i32, rule: &StepRule) -> Option<usize> {
    // The choosable rows: every row (no list is built) or the selectable ones.
    let (n, nth): (usize, &dyn Fn(usize) -> usize) = match rule.selectable {
        Some(rows) => (rows.len(), &|i| rows[i]),
        None => (len, &|i| i),
    };
    if len == 0 || n == 0 {
        return None;
    }
    let Some(current) = current else {
        let first = match rule.from_none {
            FromNone::First => true,
            FromNone::Last => false,
            FromNone::ByDirection => delta >= 0,
        };
        return Some(nth(if first { 0 } else { n - 1 }));
    };
    // Where `current` is among them; a choice that isn't selectable sits between two that are.
    let found = match rule.selectable {
        Some(rows) => rows.binary_search(&current),
        None => Ok(current),
    };
    let delta = i64::from(delta);
    let to = match found {
        Ok(at) => at as i64 + delta,
        Err(after) if delta > 0 => after as i64 - 1 + delta,
        Err(after) => after as i64 + delta,
    };
    let n = n as i64;
    let at = match rule.ends {
        Ends::Wrap => to.rem_euclid(n),
        Ends::Clamp => to.clamp(0, n - 1),
        Ends::NoneAtEnds if (0..n).contains(&to) => to,
        Ends::NoneAtEnds => return None,
    };
    Some(nth(at as usize))
}

/// The row whose key is the `chosen` one, after a refilter (the palette, the branch switcher and the
/// host picker keep their choice); none if it is gone or there was none (each list has its own
/// fallback: the top, or the old place held in range).
pub fn keep_by_key<K: PartialEq>(
    chosen: Option<&K>,
    mut keys: impl Iterator<Item = K>,
) -> Option<usize> {
    let chosen = chosen?;
    keys.position(|k| &k == chosen)
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
