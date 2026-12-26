//! New models (M11bk): every model an agent ever listed, per way of talking to it and account, and which of them are news
//! until you clear them. What makes a model the same one is its provider's answer (`Provider::model_key`). Pure. Must
//! not: name an agent.

use crate::providers::{Catalog, ModelChoice, Provider};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// What makes a model the same one from list to list, and who serves it when the agent has several services.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelKey {
    pub key: String,
    pub service: Option<String>,
}

impl ModelKey {
    /// The same id, the same model.
    pub fn by_id(model: &ModelChoice) -> Self {
        ModelKey {
            key: model.id.clone(),
            service: None,
        }
    }
}

/// Whose list it is: the agent, the way fuxx talks to it (`Provider::catalog_key`) and the account.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scope {
    pub agent: String,
    pub way: String,
    pub account: String,
}

/// What one scope ever listed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Seen {
    #[serde(flatten)]
    scope: Scope,
    models: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    services: BTreeSet<String>,
}

/// The models ever listed, and the news not cleared yet (by agent).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelNews {
    seen: Vec<Seen>,
    news: BTreeMap<String, BTreeSet<String>>,
    /// Those cleared: not news again when another account or way lists them later.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    cleared: BTreeMap<String, BTreeSet<String>>,
}

impl ModelNews {
    /// `list` came for `scope`: what it hasn't listed before is news, unless this is its first list or the model's
    /// service is new to it (a login, not a new model). Whether anything changed.
    pub fn heard(&mut self, scope: &Scope, provider: &dyn Provider, list: &Catalog) -> bool {
        // The provider's stand-in list says nothing about what the agent offers.
        if list.fallback_models || list.models.is_empty() {
            return false;
        }
        let known = self.seen.iter().position(|s| s.scope == *scope);
        let first = known.is_none();
        let at = known.unwrap_or_else(|| {
            self.seen.push(Seen {
                scope: scope.clone(),
                models: BTreeSet::new(),
                services: BTreeSet::new(),
            });
            self.seen.len() - 1
        });
        let seen = &mut self.seen[at];
        let services = seen.services.clone();
        let mut changed = first;
        for ModelKey { key, service } in list.models.iter().filter_map(|m| provider.model_key(m)) {
            let new_service = service.as_ref().is_some_and(|s| !services.contains(s));
            seen.services.extend(service);
            if !seen.models.insert(key.clone()) {
                continue;
            }
            changed = true;
            let cleared = self.cleared.get(&scope.agent);
            let known = cleared.is_some_and(|c| c.contains(&key));
            if !first && !new_service && !known {
                self.news
                    .entry(scope.agent.clone())
                    .or_default()
                    .insert(key);
            }
        }
        changed
    }

    /// The models of `list` that are news for `agent`: only what this very list has, so choosing one always works.
    pub fn fresh<'a>(
        &self,
        agent: &str,
        provider: &dyn Provider,
        list: &'a Catalog,
    ) -> Vec<&'a ModelChoice> {
        let Some(news) = self.news.get(agent) else {
            return Vec::new();
        };
        let is_news = |m: &&ModelChoice| {
            let key = provider.model_key(m);
            key.is_some_and(|k| news.contains(&k.key))
        };
        list.models.iter().filter(is_news).collect()
    }

    /// `keys` aren't news for `agent` any more, in every tab and account. Whether anything changed.
    pub fn clear(&mut self, agent: &str, keys: &[String]) -> bool {
        let Some(news) = self.news.get_mut(agent) else {
            return false;
        };
        let (gone, left): (BTreeSet<_>, _) = std::mem::take(news)
            .into_iter()
            .partition(|k| keys.contains(k));
        *news = left;
        if news.is_empty() {
            self.news.remove(agent);
        }
        if gone.is_empty() {
            return false;
        }
        self.cleared.entry(agent.into()).or_default().extend(gone);
        true
    }
}

#[cfg(test)]
#[path = "model_news_tests.rs"]
mod tests;
