//! fuxx's plugins (Arch 2a, design 2026-12-09, layer 1): a plugin's manifest, where it comes from (a GitHub
//! release or a repo's head), downloading and unpacking it, the store on disk, its settings, the zsh
//! script that loads helpers, and the themes plugins bring. GPUI-free; the app's Preferences page and
//! install flow (`plugins.rs` in the app) build on it. Must not: depend on GPUI or on the app.

pub mod fetch;
pub mod manifest;
pub mod settings;
pub mod shell;
pub mod source;
pub mod store;
#[cfg(any(test, feature = "test-support"))]
pub mod test_support;
pub mod themes;
