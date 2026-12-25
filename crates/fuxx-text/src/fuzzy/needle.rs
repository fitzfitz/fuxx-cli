//! A plain filter's query: the case-blind "holds" and "starts with" every non-fuzzy list asks.

/// A plain filter's query (the host picker, the file tree, the help lists): lowercased once. An
/// ASCII row is matched letter by letter, no `String` per row; any other is lowercased whole, as
/// `str::to_lowercase` does (a final `Σ` is `ς` there, not `σ`), so every row matches as before.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Needle {
    lower: String,
}

impl Needle {
    pub fn new(query: &str) -> Self {
        Self {
            lower: query.to_lowercase(),
        }
    }

    /// Whether the query is empty (every row matches).
    pub fn is_empty(&self) -> bool {
        self.lower.is_empty()
    }

    /// Whether `hay` holds the query, ignoring case.
    pub fn in_text(&self, hay: &str) -> bool {
        if self.is_empty() {
            return true;
        }
        if !hay.is_ascii() {
            return hay.to_lowercase().contains(&self.lower);
        }
        (0..hay.len()).any(|i| self.leads(&hay[i..]))
    }

    /// Whether `hay` starts with the query, ignoring case.
    pub fn starts(&self, hay: &str) -> bool {
        if self.is_empty() {
            return true;
        }
        if !hay.is_ascii() {
            return hay.to_lowercase().starts_with(&self.lower);
        }
        self.leads(hay)
    }

    /// Whether ASCII `hay`, lowercased letter by letter, begins with the query.
    fn leads(&self, hay: &str) -> bool {
        self.lower.len() <= hay.len()
            && hay
                .bytes()
                .zip(self.lower.bytes())
                .all(|(h, q)| h.to_ascii_lowercase() == q)
    }
}
