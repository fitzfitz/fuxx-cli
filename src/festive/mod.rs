//! Festive snow (a chore after M11ba, 2026-12-08; design `docs/superpowers/specs/2026-12-08-festive-snow-design.md`):
//! from Dec 1 to Jan 6, snow falls behind every agent tab's chat and settles in a drift at the pane's bottom. This
//! file is the door. Must not: draw over messages or the agent box, redraw the chat, or run where it can't be seen.

/// The one line that takes festive snow out: `false` turns every entry point off.
pub const ON: bool = true;

pub mod snow;
