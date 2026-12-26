//! fuxx's agent core (Arch 2c, design 2026-12-09, layer 1): an agent conversation and everything under
//! it. The providers and fuxx's own event language (`providers`: Claude, agy, the native agents over
//! their protocol, their recorded fixtures), the conversation they feed (`agent_conversation`,
//! `agent_items`, `agent_lanes`, `agent_shells`, `agent_compaction`), what each step did
//! (`agent_activity`, `agent_activity_checks`, `agent_activity_command`), the agent's process
//! (`agent_process`), the presets that start one (`presets`) how an agent is updated (`updates`) and which of its models are new (`model_news`). GPUI-free. Must not: depend on GPUI
//! or on the app; know an agent by name outside its provider's files.

pub mod agent_activity;
pub mod agent_activity_checks;
pub mod agent_activity_command;
pub mod agent_compaction;
pub mod agent_conversation;
pub mod agent_items;
pub mod agent_lanes;
pub mod agent_process;
pub mod agent_shells;
pub mod model_news;
pub mod presets;
pub mod providers;
pub mod updates;

#[cfg(test)]
#[path = "lib_tests.rs"]
mod tests;
