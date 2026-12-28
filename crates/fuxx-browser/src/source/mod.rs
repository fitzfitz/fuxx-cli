//! Where a picked part of a page is in your code (Browser 1): the frames of the stack a page's framework keeps (`stack`),
//! a source map to look one up in (`map`), the file of the workspace's folder it names (`file`), and all three put together (`place`).
//! Must not: fetch anything; the tab asks the page for its scripts and maps.

mod file;
mod map;
mod place;
mod stack;

pub use file::workspace_file;
pub use map::SourceMap;
pub use place::{Level, Script, levels, place, script_js, sources_js};
pub use stack::{Frame, own_frames};
