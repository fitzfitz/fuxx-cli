//! Temp files' rules (the temp-files chore after M11aw; moved here in Arch 1): what a tab's temp folder is
//! called and when it may go (`model`), and making, claiming, sizing and deleting those folders under a root
//! (`store`). The app's `temp_files` door decides the root and runs them. Must not: delete anything but a
//! folder of ours, or one whose process still runs.

pub mod model;
pub mod store;

/// Given to agents that take extra instructions (Claude, Codex): their `$TMPDIR` is the tab's folder.
pub const INSTRUCTION: &str = "For scratch files, use $TMPDIR, not /tmp.";

#[cfg(test)]
mod tests;
