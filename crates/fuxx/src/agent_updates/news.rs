//! New models from the app's side: every list an agent gives is heard, what is news in a tab's own list (its banner and
//! its menu's "New"), and which lists are read again. What is news is `fuxx_agent::model_news`'.

use super::{AgentUpdates, save};
use crate::workspace_agent::agent_tabs_everywhere;
use fuxx_agent::model_news::Scope;
use fuxx_agent::providers::{self, Catalog, ModelChoice, Provider, acp};
use gpui::App;
use std::path::PathBuf;

/// What a tab's banner says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Banner {
    pub(crate) words: String,
    /// The only new model, by its place in the list; None: several.
    pub(crate) one: Option<usize>,
}

/// The banner for `fresh`, the new models of `list`; none when nothing is new.
pub(crate) fn banner(label: &str, fresh: &[&ModelChoice], list: &Catalog) -> Option<Banner> {
    Some(match fresh {
        [] => return None,
        [model] => Banner {
            words: format!("{label} has a new model: {}", model.label),
            one: list.models.iter().position(|m| m.id == model.id),
        },
        several => Banner {
            words: format!("{label} has {} new models", several.len()),
            one: None,
        },
    })
}

/// `provider`, started with `env`, gave `list`: kept when it says anything new.
pub(crate) fn heard(
    provider: &'static dyn Provider,
    env: &[(String, String)],
    list: &Catalog,
    cx: &mut App,
) {
    if !cx.has_global::<AgentUpdates>() {
        return;
    }
    let agent = provider.info().name;
    let scope = Scope {
        agent: agent.into(),
        way: provider.catalog_key(),
        account: crate::accounts::account_of(agent, env, cx).as_str().into(),
    };
    let news = &mut cx.global_mut::<AgentUpdates>().state.news;
    if news.heard(&scope, provider, list) {
        save(cx);
    }
}

/// The models of `list`, a tab's own, that are news.
pub(crate) fn fresh<'a>(
    provider: &dyn Provider,
    list: &'a Catalog,
    cx: &App,
) -> Vec<&'a ModelChoice> {
    let updates = cx.try_global::<AgentUpdates>();
    updates.map_or_else(Vec::new, |u| {
        u.state.news.fresh(provider.info().name, provider, list)
    })
}

/// `models` aren't news any more, in any tab.
pub(crate) fn clear(provider: &dyn Provider, models: &[ModelChoice], cx: &mut App) {
    if !cx.has_global::<AgentUpdates>() {
        return;
    }
    let keys: Vec<String> = models
        .iter()
        .filter_map(|m| provider.model_key(m))
        .map(|k| k.key)
        .collect();
    let news = &mut cx.global_mut::<AgentUpdates>().state.news;
    if news.clear(provider.info().name, &keys) {
        save(cx);
    }
}

/// Which lists are read again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Again<'a> {
    /// Those `program` gives: its version changed.
    Program(&'a str),
    /// Those no tab's own start brings: a day went by.
    Daily,
}

/// The providers whose lists are read again: only those a short process can ask.
pub(super) fn asked_again(again: Again) -> Vec<&'static dyn Provider> {
    let native = acp::updatable().into_iter().map(|(_, p)| p);
    let all = providers::all().iter().copied().chain(native);
    all.filter(|p| !p.catalog_probes().is_empty())
        .filter(|p| match again {
            Again::Program(program) => p.program() == program,
            Again::Daily => !p.catalog_on_start(),
        })
        .collect()
}

/// Reads those lists again. A list every tab's own start brings goes to the open tabs on the account it is read on; one
/// only a short process gives, to every folder that has it.
pub(super) fn read_again(again: Again, cx: &mut App) {
    for provider in asked_again(again) {
        let agent = provider.info().name;
        let (env, folders) = if provider.catalog_on_start() {
            let env = crate::accounts::active_env(agent, cx);
            (env, Some(tab_folders(provider, cx)))
        } else {
            (Vec::new(), None)
        };
        crate::agent_catalog::read_again(provider, env, folders, cx);
    }
}

/// The folders of `provider`'s open tabs on its active account.
fn tab_folders(provider: &dyn Provider, cx: &App) -> Vec<PathBuf> {
    let key = provider.catalog_key();
    let tabs = agent_tabs_everywhere(cx);
    let mut folders: Vec<_> = tabs
        .iter()
        .filter_map(|tab| tab.read(cx).folder_on_active(&key, cx))
        .collect();
    folders.sort();
    folders.dedup();
    folders
}

#[cfg(test)]
#[path = "news_tests.rs"]
mod tests;
