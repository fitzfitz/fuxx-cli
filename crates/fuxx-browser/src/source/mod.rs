//! Where a picked part of a page is in your code (Browser 1): the frames of the stack a page's framework keeps (`stack`),
//! a source map to look one up in (`map`), and the file of the workspace's folder it names (`file`).
//! Must not: fetch anything; the tab asks the page for its scripts and maps.

mod file;
mod map;
mod stack;

pub use file::workspace_file;
pub use map::SourceMap;
pub use stack::{Frame, own_frames};
