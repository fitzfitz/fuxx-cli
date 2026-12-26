//! Every section, group and row of the settings page, recorded before Arch 3d had each feature describe its own rows
//! (`tests/recorded/settings-page.txt`): a row's texts, how the palette finds it, and the lines each choice writes. The
//! file never changes with the code; a new row adds its lines.

use super::*;
use fuxx_ui::settings::row::{OFF, ON, RowControl};

/// The options a row shows and what each writes.
fn options(row: Row) -> Vec<(&'static str, Vec<String>)> {
    let Row::Set(row) = row else {
        return vec![];
    };
    match row.control {
        RowControl::Switch(_) => vec![("on", row.lines(ON)), ("off", row.lines(OFF))],
        RowControl::Choice(choice) => {
            let labels = choice.labels().into_iter().enumerate();
            labels.map(|(i, label)| (label, row.lines(i))).collect()
        }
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
                    Some(row.palette_name()),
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
    let recorded = std::fs::read_to_string(path).unwrap();
    for (now, recorded) in now.lines().zip(recorded.lines()) {
        assert_eq!(now, recorded);
    }
    assert_eq!(now.lines().count(), recorded.lines().count());
}
