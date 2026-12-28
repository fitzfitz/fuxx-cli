//! fuxx's terminal tab (Arch 4b, design 2026-12-28, layer 3), the second feature crate. This file is its only door:
//! `view` (a running terminal on screen), `actions` (its keys), `paint` (what a frame draws), `settings` (command blocks, cards), `blocks` (the bars and the hover chip), `cards` (finished commands as cards),
//! `layout` (what the layout and its file keep of a terminal tab), `host_picker` (File → New SSH Workspace…).
//! What needs the app's `Workspace` waits in the app's `terminal_host` until the shell leaves too (4e).
//! Must not: name another feature or the app.

pub mod actions;
pub mod blocks;
pub mod cards;
pub mod host_picker;
pub mod layout;
pub mod paint;
pub mod settings;
pub mod view;

#[cfg(test)]
mod tests_kit;
