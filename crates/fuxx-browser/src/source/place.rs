//! From what a page's framework notes of an element (`Level`, what `sources_js` answers) and the script a frame is in
//! (`Script`, what `script_js` answers) to a file of the workspace's folder and its line.
//! Reads the disk and parses maps: call `place` off the UI thread. Must not: ask the page for anything.

use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use super::{Frame, SourceMap, workspace_file};

/// A function's body, run in the page's own world: each picked element's `Level`s, nearest first.
pub fn sources_js() -> &'static str {
    include_str!("sources.js")
}

/// An async function's body, its parameter `url`, run in fuxx's world: that `Script`.
pub fn script_js() -> &'static str {
    include_str!("script.js")
}

/// Who rendered an element, and where they wrote it. The page's word.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Level {
    pub component: String,
    /// The file and line, when the framework says so itself (line 0: it doesn't).
    pub file: String,
    pub line: u32,
    /// Else the stack of the call that made it.
    pub stack: String,
}

/// What `sources_js` answered; nothing of what isn't that.
pub fn levels(answer: Value) -> Vec<Vec<Level>> {
    serde_json::from_value(answer).unwrap_or_default()
}

/// A script of the page's.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Script {
    /// Whether it could be read.
    pub served: bool,
    /// The one file it says it is made from.
    pub file: Option<String>,
    pub map: Option<String>,
}

/// The file of `root` that `frame`, in `script`, is in, and its line where that can be known.
pub fn place(frame: &Frame, script: &Script, root: &Path) -> Option<(PathBuf, Option<u32>)> {
    let said = || workspace_file(script.file.as_deref()?, "", root);
    match &script.map {
        Some(map) => {
            let map = SourceMap::parse(map)?;
            let (source, line) = map.lookup(frame.line, frame.column)?;
            let file = workspace_file(source, &frame.url, root).or_else(said)?;
            Some((file, Some(line)))
        }
        // Served as it is written: the frame's line is the file's. One that says its file was changed on the way.
        None if script.served => match said() {
            Some(file) => Some((file, None)),
            None => Some((workspace_file(&frame.url, "", root)?, Some(frame.line))),
        },
        // A bundler's own address (`webpack-internal://…`), which names the file and nothing more.
        None => Some((workspace_file(&frame.url, "", root)?, None)),
    }
}

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
