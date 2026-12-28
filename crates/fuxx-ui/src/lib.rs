//! fuxx's UI kit (Arch 3a, design 2026-12-25, layer 2): what every GPUI view in fuxx draws with.
//! This file is the crate's only public door. Must not: name a feature (a tab kind, a panel, the
//! workspace) or the app's settings struct; what it needs from settings it owns as its own globals.

pub mod components;
pub mod icons;
pub mod marks;
pub mod platform;
pub mod settings;
pub mod theme;
pub mod typeface;
