//! fuxx's browser (Arch 4a, design 2026-12-27, layer 3), the first feature crate. This file is its only door:
//! `settings` (the address bar, kept data, where links open), `history` (the visited pages), `engine` (what a page is
//! driven through; `answers`: what it answers), `surface` (how it is shown), `webkit` (the engine built in), `chromium` (the one a plugin brings), `steps` (an agent's act on a page,
//! and what it caused), `showing` (when a page shows), `window` (one popped out of its pane),
//! `tab` (the browser tab: its view, its keys, what the layout keeps of it), `address_box` (⇧⌘B), `links` (where a clicked
//! link opens), `state` (what the window keeps of its browser tabs, and where a browser goes).
//! What needs the app's `Workspace` waits in the app's `browser_host` until the shell leaves too (4e).
//! Must not: name another feature or the app.

pub mod address_box;
mod answers;
pub mod chromium;
pub mod engine;
pub mod history;
pub mod links;
pub mod settings;
pub mod showing;
pub mod state;
pub mod steps;
pub mod surface;
pub mod tab;
pub mod webkit;
pub mod window;

#[cfg(test)]
mod tests_kit;
