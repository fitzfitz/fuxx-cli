//! The ACP subfeature (M11av): Claude and agy over the Agent Client Protocol, side by side with their stream-json
//! providers; Codex, opencode, Gemini and added agents only this way (M11ax). `provider` is the one `Provider` they
//! share, `agents` the agents, `client` what speaks to each, `adapter` the `Translator` over the clients, `tools`
//! how a tool call shows. This file is the door. Must not: name an agent outside `agents.rs`, `native_agents.rs`
//! and `client.rs`.

mod actions;
mod adapter;
mod added;
mod agents;
mod asks;
mod calls;
mod catalog;
mod client;
mod drafts;
mod native_agents;
mod provider;
mod tools;

pub(crate) use added::set as set_added;
pub(crate) use agents::{
    account_agents, account_env, account_ways, by_name, login_hint, native_only, runs_in_terminal,
};

#[cfg(test)]
mod tests;
