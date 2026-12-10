//! Layout numbers the text code computes with (Arch 2a): a diff card's title and gap heights, and the
//! Markdown reader's front rows and jump room. The design tokens re-export them (`ui_tokens::code`,
//! `ui_tokens::reader`), so they stay listed with the other sizes.

/// The gap between two diff cards, in points.
pub const CARD_GAP: f32 = 10.0;

/// A diff card's title row, in points.
pub const CARD_TITLE: f32 = 30.0;

/// The most key/value rows the front matter shows ("+ N more" for the rest).
pub const FRONT_ROWS: usize = 20;

/// How far under the Preview's top a jumped-to heading's text lands.
pub const JUMP_ROOM: f32 = 16.0;
