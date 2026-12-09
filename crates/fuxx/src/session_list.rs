//! The ordered list of sessions and which one is active. Generic and GPUI-free, so the
//! switching / closing rules are unit-tested.

pub struct SessionList<T> {
    items: Vec<T>,
    active: Option<usize>,
}

impl<T> SessionList<T> {
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            active: None,
        }
    }

    pub fn items(&self) -> &[T] {
        &self.items
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn active_index(&self) -> Option<usize> {
        self.active
    }

    pub fn active(&self) -> Option<&T> {
        self.active.map(|i| &self.items[i])
    }

    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.items.get_mut(index)
    }

    pub fn position(&self, pred: impl Fn(&T) -> bool) -> Option<usize> {
        self.items.iter().position(pred)
    }

    /// Append and make it active (a new session is where you want to type).
    #[allow(dead_code)] // tests only; sessions are added with `insert`
    pub fn push(&mut self, item: T) -> usize {
        self.items.push(item);
        let index = self.items.len() - 1;
        self.active = Some(index);
        index
    }

    /// Insert at `index` (clamped to the end) and make it active.
    pub fn insert(&mut self, index: usize, item: T) -> usize {
        let index = index.min(self.items.len());
        self.items.insert(index, item);
        self.active = Some(index);
        index
    }

    /// Reorder by `key` (stable); the same item stays active.
    pub fn sort_by_key<K: Ord>(&mut self, key: impl Fn(&T) -> K) {
        let mut order: Vec<usize> = (0..self.items.len()).collect();
        order.sort_by_key(|&i| key(&self.items[i]));
        self.active = self.active.and_then(|a| order.iter().position(|&i| i == a));
        let mut old: Vec<Option<T>> = std::mem::take(&mut self.items)
            .into_iter()
            .map(Some)
            .collect();
        self.items = order.into_iter().filter_map(|i| old[i].take()).collect();
    }

    /// Returns false (and changes nothing) when out of range.
    pub fn select(&mut self, index: usize) -> bool {
        if index < self.items.len() {
            self.active = Some(index);
            true
        } else {
            false
        }
    }

    /// None is active (the focused tab is a browser tab, which isn't a session).
    pub fn deselect(&mut self) {
        self.active = None;
    }

    /// Remove; if it was active, the next one (or the new last one) becomes active.
    pub fn remove(&mut self, index: usize) -> Option<T> {
        if index >= self.items.len() {
            return None;
        }
        let item = self.items.remove(index);
        self.active = match self.active {
            _ if self.items.is_empty() => None,
            Some(a) if a > index => Some(a - 1),
            Some(a) if a == index => Some(index.min(self.items.len() - 1)),
            other => other,
        };
        Some(item)
    }
}

#[cfg(test)]
#[path = "session_list_tests.rs"]
mod tests;
