//! The ACP subfeature (M11av): Claude and agy over the Agent Client Protocol, side by side with their stream-json
//! providers; Codex, opencode, Gemini and added agents only this way (M11ax). `provider` is the one `Provider` they
//! share, `agents` the agents, `client` what speaks to each, `adapter` the `Translator` over the clients, `tools`
//! how a tool call shows, `branching` your messages' ids for Rewind and Fork. This file is the door. Must not: name an agent outside `agents.rs`, `native_agents.rs`
//! and `client.rs`.

mod actions;
mod adapter;
mod added;
mod agents;
mod asks;
mod branching;
mod calls;
mod catalog;
mod client;
mod drafts;
mod native_agents;
mod own_calls;
mod provider;
mod shells;
mod tools;

pub use added::set as set_added;
pub use agents::{
    account_agents, account_env, account_ways, login_hint, runs_in_terminal, updatable,
};
pub(crate) use agents::{by_name, native_only};

#[cfg(test)]
mod tests;
