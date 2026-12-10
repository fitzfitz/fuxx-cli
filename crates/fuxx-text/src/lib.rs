//! fuxx's text code (Arch 2a, design 2026-12-09, layer 1): syntax colours and the file-size rules
//! (`highlight`), colour maths (`color`), line helpers and layout numbers (`lines`, `metrics`), a
//! file's changes and its diff rows and cards (`diff`), the row map a file view scrolls over
//! (`row_map`), outlines, fuzzy matching, live lines and the edit ledger, and Markdown: the agent
//! subset, the reader and Mermaid blocks (`markdown`). GPUI-free. Must not: depend on GPUI or on the app.

pub mod color;
pub mod diff;
pub mod edit_ledger;
pub mod fuzzy;
pub mod highlight;
pub mod lines;
pub mod live_lines;
pub mod markdown;
pub mod metrics;
pub mod outline;
pub mod row_map;
