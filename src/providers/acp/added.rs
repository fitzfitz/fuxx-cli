//! The agents you add by their command (`custom-agent = name: command`, M11ax): each a generic ACP profile behind
//! the shared provider, with a look made from its name. Owns: the registry, filled when settings load.

use super::native_agents::look;
use super::provider::{AcpProvider, Client, Look};
use crate::providers::ProviderInfo;
use fuxx_acp::profiles::generic::Generic;
use std::sync::Mutex;

/// The agents added by `custom-agent` lines, each with the command it was added with (leaked: settings reload
/// rarely, and an unchanged line reuses its provider).
static ADDED: Mutex<Vec<(&'static AcpProvider, Vec<String>)>> = Mutex::new(Vec::new());

/// Adds (or, with a new command, replaces) the agent `name` that runs `command` (program first) as an agent tab.
pub(crate) fn add(name: &str, command: Vec<String>) {
    let mut added = ADDED.lock().unwrap_or_else(|e| e.into_inner());
    if added
        .iter()
        .any(|(p, c)| p.agent() == name && *c == command)
    {
        return;
    }
    added.retain(|(p, _)| p.agent() != name);
    let name: &'static str = Box::leak(name.to_string().into_boxed_str());
    let badge: String = name.chars().take(2).collect::<String>().to_uppercase();
    let info: &'static ProviderInfo = Box::leak(Box::new(look(
        name,
        name,
        Box::leak(badge.into_boxed_str()),
        0x3a3a3a,
    )));
    let profile: &'static Generic = Box::leak(Box::new(Generic::new(command.clone())));
    let provider = Box::leak(Box::new(AcpProvider::new(
        Look::Own { info, classic: &[] },
        Client::Acp(profile),
        &[],
        || None,
    )));
    added.push((provider, command));
}

/// The added agent `agent`, if there is one.
pub(super) fn find(agent: &str) -> Option<&'static AcpProvider> {
    let added = ADDED.lock().unwrap_or_else(|e| e.into_inner());
    added.iter().map(|(p, _)| *p).find(|p| p.agent() == agent)
}
