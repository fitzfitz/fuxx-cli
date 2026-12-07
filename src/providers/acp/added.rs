//! The agents you add by their command (`custom-agent = name: command`, M11ax): each a generic ACP profile behind
//! the shared provider, with a look made from its name. Owns: the registry, filled when settings load.

use super::native_agents::look;
use super::provider::{AcpProvider, Client, Look, OwnUsage};
use crate::providers::ProviderInfo;
use fuxx_acp::profiles::generic::Generic;
use std::sync::Mutex;

/// Every agent provider made from a `custom-agent` line, with the command it runs (leaked: settings reload rarely,
/// an unchanged line reuses its provider, and an open tab keeps one whose line went).
static MADE: Mutex<Vec<(&'static AcpProvider, Vec<String>)>> = Mutex::new(Vec::new());
/// The ones the settings list now: what lookups find.
static ADDED: Mutex<Vec<&'static AcpProvider>> = Mutex::new(Vec::new());

/// The added agents are now `list` (name, command program first), as the settings say: a new command replaces an
/// agent, a line that went is forgotten.
pub(crate) fn set(list: &[(String, Vec<String>)]) {
    let mut made = MADE.lock().unwrap_or_else(|e| e.into_inner());
    let now = list
        .iter()
        .map(|(name, command)| {
            let same = made.iter().find(|(p, c)| p.agent() == name && c == command);
            match same {
                Some((p, _)) => *p,
                None => {
                    let p = make(name, command.clone());
                    made.push((p, command.clone()));
                    p
                }
            }
        })
        .collect();
    *ADDED.lock().unwrap_or_else(|e| e.into_inner()) = now;
}

/// The provider of agent `name` running `command`, leaked.
fn make(name: &str, command: Vec<String>) -> &'static AcpProvider {
    let name: &'static str = Box::leak(name.to_string().into_boxed_str());
    let badge: String = name.chars().take(2).collect::<String>().to_uppercase();
    let info: &'static ProviderInfo = Box::leak(Box::new(look(
        name,
        name,
        Box::leak(badge.into_boxed_str()),
        0x3a3a3a,
        None,
    )));
    let profile: &'static Generic = Box::leak(Box::new(Generic::new(command)));
    Box::leak(Box::new(AcpProvider::new(
        Look::Own {
            info,
            classic: &[],
            usage: OwnUsage::None,
            sessions: None,
        },
        Client::Acp(profile),
        &[],
        || None,
    )))
}

/// The added agent `agent`, if there is one.
pub(super) fn find(agent: &str) -> Option<&'static AcpProvider> {
    let added = ADDED.lock().unwrap_or_else(|e| e.into_inner());
    added.iter().copied().find(|p| p.agent() == agent)
}
