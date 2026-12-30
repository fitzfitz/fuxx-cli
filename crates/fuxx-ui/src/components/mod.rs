//! The kit's components (Arch 3a): each a public module, named for what it draws or does. Must
//! not: know which feature uses it, or read a setting the kit does not own.

pub mod caret_blink;
pub mod cell_metrics;
pub mod color_dot;
mod cursor_choices;
pub mod cursor_look;
pub mod cursor_prefs;
pub mod cursor_rows;
pub mod drag_cursor;
pub mod easing;
pub mod festive;
pub mod figures;
pub mod fold_group;
pub mod folder_tab;
pub mod hover_delay;
pub mod list;
pub mod menu_row;
pub mod name_input;
pub mod over_page;
pub mod overlay_panel;
pub mod panel_edge;
pub mod panel_kit;
pub mod pick_rows;
pub mod popup;
pub mod ring;
pub mod scrollbar;
pub mod select;
pub mod strokes;
pub mod text_cursor;
pub mod text_select;
pub mod tip;
pub mod undo_history;
