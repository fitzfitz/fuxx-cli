//! Whose each page of the one Chrome is (Browser 3): fuxx's, one a page of its opened, or another client's (a Playwright
//! test's). Chrome tells everyone of every page, and of fuxx's own before it answers that it made it.
//! Must not: open or close one.

use std::collections::HashSet;

use serde_json::Value;

/// A page that isn't one fuxx asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Whose {
    /// One of fuxx's own pages opened it.
    Popup(String),
    /// Another client's.
    Another(String),
    /// Another client's is gone.
    Gone(String),
}

#[derive(Debug, Default)]
pub struct Targets {
    /// Pages of others are told of only from then on.
    others: bool,
    /// How many fuxx has asked for and not heard of.
    asked: usize,
    ours: HashSet<String>,
    /// Told of while some of fuxx's own were still to be known.
    unsure: Vec<String>,
    theirs: HashSet<String>,
}

impl Targets {
    /// Another client may come in.
    pub fn lets_others_in(&mut self) {
        self.others = true;
    }

    /// fuxx asks for a page of its own.
    pub fn asks(&mut self) {
        self.asked += 1;
    }

    /// It is there (none: it failed). What is known now of the others.
    pub fn made(&mut self, target: Option<&str>) -> Vec<Whose> {
        self.asked = self.asked.saturating_sub(1);
        self.ours.extend(target.map(str::to_string));
        if self.asked > 0 {
            return Vec::new();
        }
        let unsure = std::mem::take(&mut self.unsure);
        let others = unsure.into_iter().filter(|t| !self.ours.contains(t));
        let others: Vec<String> = others.collect();
        others.into_iter().map(|t| self.another(t)).collect()
    }

    /// Whether `target` is another client's page, and there.
    pub fn is_another(&self, target: &str) -> bool {
        self.theirs.contains(target)
    }

    /// Chrome is gone, and every page with it.
    pub fn ends(&mut self) -> Vec<Whose> {
        let theirs = std::mem::take(self).theirs;
        theirs.into_iter().map(Whose::Gone).collect()
    }

    /// What `method` (an event of the browser's own) means, if anything.
    pub fn hears(&mut self, method: &str, params: &Value) -> Option<Whose> {
        match method {
            "Target.targetCreated" => self.appears(&params["targetInfo"]),
            "Target.targetDestroyed" => {
                let target = params["targetId"].as_str()?;
                self.ours.remove(target);
                self.unsure.retain(|t| t != target);
                let was = self.theirs.take(target)?;
                Some(Whose::Gone(was))
            }
            _ => None,
        }
    }

    fn appears(&mut self, info: &Value) -> Option<Whose> {
        if info["type"] != "page" {
            return None;
        }
        let target = info["targetId"].as_str()?.to_string();
        match info["openerId"].as_str() {
            Some(opener) if self.theirs.contains(opener) => Some(self.another(target)),
            Some(_) => Some(Whose::Popup(target)),
            None if !self.others => None,
            None if self.asked > 0 => {
                self.unsure.push(target);
                None
            }
            None => Some(self.another(target)),
        }
    }

    fn another(&mut self, target: String) -> Whose {
        self.theirs.insert(target.clone());
        Whose::Another(target)
    }
}

#[cfg(test)]
#[path = "targets_tests.rs"]
mod tests;
