//! The ACP subfeature (M11av): Claude and agy over the Agent Client Protocol, side by side with their stream-json
//! providers. `provider` is the one `Provider` both share, `agents` the two of them, `adapter` the `Translator` over
//! `fuxx_acp`'s client, `tools` how a tool call shows. This file is the door. Must not: name an agent outside `agents.rs`.

mod actions;
mod adapter;
mod agents;
mod asks;
mod calls;
mod catalog;
mod drafts;
mod provider;
mod tools;

pub(crate) use agents::{by_name, names};

#[cfg(test)]
mod tests;
