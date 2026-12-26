//! Which open tab has which handle: `<agent>-<n>` until its first message names it, yours when you rename it, never two
//! the same. Old names are kept for a hint only; nothing is ever routed by one. Must not: keep a closed tab.

use crate::handle;
use std::collections::HashMap;
use std::hash::Hash;

/// A tab's names, as saved with it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Saved {
    pub auto: String,
    pub yours: Option<String>,
}

/// The name you gave is another open tab's.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is taken by another tab")]
pub struct Taken(pub String);

/// No open tab has that handle.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NotFound {
    #[error("no open tab `{0}`")]
    Unknown(String),
    #[error("no tab `{old}`; it was renamed to `{now}`")]
    Renamed { old: String, now: String },
}

#[derive(Debug)]
struct Entry {
    /// The handle it has now.
    now: String,
    /// The automatic one, given back when yours is taken off.
    auto: String,
    yours: Option<String>,
    /// `auto` is still `<agent>-<n>`: its first message may name it.
    numbered: bool,
}

#[derive(Debug)]
pub struct Names<T> {
    tabs: HashMap<T, Entry>,
    /// `Entry::now` to its tab.
    taken: HashMap<String, T>,
    /// The last number each agent's tabs got; never reused.
    counts: HashMap<String, u64>,
    /// Handles tabs had before, the newest last.
    past: Vec<(String, T)>,
}

impl<T> Default for Names<T> {
    fn default() -> Self {
        Self {
            tabs: HashMap::new(),
            taken: HashMap::new(),
            counts: HashMap::new(),
            past: Vec::new(),
        }
    }
}

impl<T: Copy + Eq + Hash> Names<T> {
    /// `tab` opened, running `agent` (`codex`): the names saved with it, else the agent's next number.
    pub fn add(&mut self, tab: T, agent: &str, saved: Option<Saved>) {
        let count = self.counts.entry(agent.to_string()).or_default();
        let number_of = |name: &str| -> Option<u64> {
            name.strip_prefix(agent)?.strip_prefix('-')?.parse().ok()
        };
        let saved = saved.unwrap_or_else(|| Saved {
            auto: format!("{agent}-{}", *count + 1),
            yours: None,
        });
        let number = number_of(&saved.auto);
        *count = (*count).max(number.unwrap_or(0));
        let now = self.free(saved.yours.as_deref().unwrap_or(&saved.auto), tab);
        self.taken.insert(now.clone(), tab);
        self.tabs.insert(
            tab,
            Entry {
                now,
                auto: saved.auto,
                yours: saved.yours,
                numbered: number.is_some(),
            },
        );
    }

    /// `tab`'s first message. True when it named the tab (or would have, under your own name).
    pub fn first_message(&mut self, tab: T, said: &str) -> bool {
        let Some(entry) = self.tabs.get_mut(&tab).filter(|e| e.numbered) else {
            return false;
        };
        let Some(name) = handle::from_message(said) else {
            return false;
        };
        entry.numbered = false;
        entry.auto = name;
        if entry.yours.is_none() {
            let auto = entry.auto.clone();
            self.set(tab, &auto);
        }
        true
    }

    /// Your name for `tab`; one with nothing usable in it gives the automatic name back.
    pub fn rename(&mut self, tab: T, name: &str) -> Result<(), Taken> {
        let name = handle::clean(name);
        if let Some(name) = &name
            && self.taken.get(name).is_some_and(|t| *t != tab)
        {
            return Err(Taken(name.clone()));
        }
        if let Some(entry) = self.tabs.get_mut(&tab) {
            entry.yours = name;
            let now = entry.yours.clone().unwrap_or_else(|| entry.auto.clone());
            self.set(tab, &now);
        }
        Ok(())
    }

    /// `tab` closed: its name is free.
    pub fn close(&mut self, tab: T) {
        if let Some(entry) = self.tabs.remove(&tab) {
            self.taken.remove(&entry.now);
        }
        self.past.retain(|(_, t)| *t != tab);
    }

    pub fn of(&self, tab: T) -> Option<&str> {
        self.tabs.get(&tab).map(|e| e.now.as_str())
    }

    /// The open tab `name` is the handle of (with or without its `@tab:`).
    pub fn find(&self, name: &str) -> Result<T, NotFound> {
        let name = name.trim().trim_start_matches('@');
        let name = name.strip_prefix("tab:").unwrap_or(name).to_lowercase();
        if let Some(tab) = self.taken.get(&name) {
            return Ok(*tab);
        }
        let renamed = self.past.iter().rev().find(|(old, _)| *old == name);
        Err(match renamed.and_then(|(_, tab)| self.of(*tab)) {
            Some(now) => NotFound::Renamed {
                now: now.to_string(),
                old: name,
            },
            None => NotFound::Unknown(name),
        })
    }

    pub fn saved(&self, tab: T) -> Option<Saved> {
        self.tabs.get(&tab).map(|e| Saved {
            auto: e.auto.clone(),
            yours: e.yours.clone(),
        })
    }

    /// `tab` is called `name` (or the next free one) from now on; its old name is a hint.
    fn set(&mut self, tab: T, name: &str) {
        let now = self.free(name, tab);
        let Some(entry) = self.tabs.get_mut(&tab) else {
            return;
        };
        let old = std::mem::replace(&mut entry.now, now.clone());
        if old != now {
            self.taken.remove(&old);
            self.past.push((old, tab));
        }
        self.taken.insert(now, tab);
    }

    /// `name`, or with the first number no other tab than `tab` has it under.
    fn free(&self, name: &str, tab: T) -> String {
        let mine = |n: &str| self.taken.get(n).is_none_or(|t| *t == tab);
        if mine(name) {
            return name.to_string();
        }
        (2u64..)
            .map(|n| {
                let end = format!("-{n}");
                let room = handle::MAX.saturating_sub(end.len());
                let head = name.get(..room).unwrap_or(name).trim_end_matches('-');
                format!("{head}{end}")
            })
            .find(|n| mine(n))
            .expect("some number is free")
    }
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
