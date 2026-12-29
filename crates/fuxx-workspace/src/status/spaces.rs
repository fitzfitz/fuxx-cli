//! Which of many have one of the three colours (M11bo): those ranked first, each keeping the colour it had while it still
//! belongs. Pure. Must not: say what the colours are, or what is ranked.

/// How many have a colour (a fourth hue can't be told from these with every kind of colour blindness).
const COLOURS: usize = 3;

/// Who has each colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spaces<K>([Option<K>; COLOURS]);

impl<K> Default for Spaces<K> {
    fn default() -> Self {
        Self([const { None }; COLOURS])
    }
}

impl<K: Copy + Eq> Spaces<K> {
    /// `k`'s colour, by its number; none: it is one of the rest.
    pub fn of(&self, k: K) -> Option<usize> {
        self.0.iter().position(|had| *had == Some(k))
    }
}

/// The colours after `prev` for the first of `ranked`.
pub fn assign<K: Copy + Eq>(prev: &Spaces<K>, ranked: &[K]) -> Spaces<K> {
    let first = &ranked[..ranked.len().min(COLOURS)];
    let mut next = Spaces(prev.0.map(|had| had.filter(|k| first.contains(k))));
    for k in first {
        if next.of(*k).is_none()
            && let Some(free) = next.0.iter_mut().find(|slot| slot.is_none())
        {
            *free = Some(*k);
        }
    }
    next
}

#[cfg(test)]
#[path = "spaces_tests.rs"]
mod tests;
