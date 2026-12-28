//! fuxx's shell (Arch 3b, design 2026-12-25, layer 2): the tab registry. A tab kind (terminal, browser, file, agent,
//! or a new one) keeps its data in the layout as a `TabData`, draws as a `TabItem`, and registers both with the
//! `TabRegistry`; the shell holds every tab the same way. This file is the crate's only public door. Must not: name a
//! feature (a tab kind, a panel) or any app type; the app is the host the registry is generic over.

pub mod actions;
pub mod drag;
pub mod events;
pub mod model;
pub mod overlay;
pub mod panel;
pub mod status;
pub mod tab;
