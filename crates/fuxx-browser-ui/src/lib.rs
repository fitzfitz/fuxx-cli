//! fuxx's browser (Arch 4a, design 2026-12-27, layer 3), the first feature crate. This file is its only door:
//! `settings` (the address bar, kept data, where links open), `history` (the visited pages), `page` (a web page fuxx
//! drives), `window` (one popped out of its pane), `pane` (one over its pane), `tab` (the browser tab: its view, its
//! keys, what the layout keeps of it).
//! What needs the app's `Workspace` waits in the app's `browser_host` until the shell leaves too (4d).
//! Must not: name another feature or the app.

pub mod history;
pub mod page;
pub mod pane;
pub mod settings;
pub mod tab;
pub mod window;

#[cfg(test)]
mod tests_kit;
