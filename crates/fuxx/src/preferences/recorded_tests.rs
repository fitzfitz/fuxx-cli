//! Every section, group and row of the settings page, recorded before Arch 3d had each feature describe its own rows
//! (`tests/recorded/settings-page.txt`): a row's texts, how the palette finds it, and the lines each choice writes. The
//! file never changes with the code; a new row adds its lines.

use super::*;
use crate::browser_settings::OpenLinksIn;
use fuxx_agent::providers::Protocol;
use fuxx_ui::components::cursor_prefs::{CursorFun, CursorShapeSetting};

/// The options a choice shows and what each writes.
fn options(control: Control) -> Vec<(String, Vec<String>)> {
    fn of<T: Copy>(
        all: &[T],
        label: fn(T) -> &'static str,
        values: fn(T) -> Vec<String>,
    ) -> Vec<(String, Vec<String>)> {
        all.iter()
            .map(|&c| (label(c).to_string(), values(c)))
            .collect()
    }
    use crate::{agent_sessions, temp_files};
    match control {
        Control::Switch(s) => vec![
            ("on".into(), s.values(true)),
            ("off".into(), s.values(false)),
        ],
        Control::CursorStyle => of(
            &CursorShapeSetting::ALL,
            CursorShapeSetting::label,
            choices::cursor_style_values,
        ),
        Control::CursorFun => of(
            &CursorFun::ALL,
            CursorFun::label,
            choices::cursor_fun_values,
        ),
        Control::OpenLinks => of(
            &OpenLinksIn::ALL,
            OpenLinksIn::label,
            choices::open_links_values,
        ),
        Control::Agents => of(
            &Protocol::ALL,
            Protocol::label,
            choices::agent_protocol_values,
        ),
        Control::TempKeep => of(
            &temp_files::Keep::ALL,
            temp_files::Keep::label,
            choices::temp_files_keep_values,
        ),
        Control::AgentSessionsKeep => of(
            &agent_sessions::Keep::ALL,
            agent_sessions::Keep::label,
            choices::agent_sessions_keep_values,
        ),
        Control::Restore => vec![
            ("Off".into(), vec!["off".into()]),
            ("Layout".into(), vec!["layout".into()]),
            ("Layout + agents".into(), vec![]),
        ],
        _ => vec![],
    }
}

fn page() -> String {
    let mut out = String::new();
    for section in Section::ALL {
        out += &format!("{}: {}\n", section.title(), section.lede());
        for group in section.groups() {
            out += &format!("  {}\n", group.title);
            for &row in group.rows {
                out += &format!("    {} | {}\n", row.label(), row.explanation());
                out += &format!(
                    "      palette: {:?} {:?}\n",
                    row.palette_name(),
                    row.keywords()
                );
                for (option, lines) in options(row) {
                    out += &format!("      {option}: {lines:?}\n");
                }
            }
        }
    }
    out
}

#[test]
fn the_page_lists_as_recorded() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/recorded/settings-page.txt"
    );
    let now = page();
    if std::env::var_os("RECORD_PAGE").is_some() {
        std::fs::write(path, &now).unwrap();
    }
    let recorded = std::fs::read_to_string(path).unwrap();
    for (now, recorded) in now.lines().zip(recorded.lines()) {
        assert_eq!(now, recorded);
    }
    assert_eq!(now.lines().count(), recorded.lines().count());
}
