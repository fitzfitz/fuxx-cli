use super::choices::FontStep;
use super::own_rows::write_font_step;
use super::preview::{preview_text, preview_text_for};
use super::*;
use crate::agent_settings::PROTOCOL;
use crate::settings_file::app_settings;
use crate::settings_file::write_setting;
use fuxx_base::config::Entry;
use fuxx_browser_ui::settings::ENGINE;
use fuxx_term::grid;
use fuxx_term::term_dims::TermDims;
use fuxx_terminal_ui::settings::SHELL_CARDS;
use fuxx_ui::components::cursor_rows;
use fuxx_ui::settings::row::{OFF, ON, SettingRow};
use gpui::TestAppContext;

/// The icons chore (2026-12-04): an outline icon before each section's name.
#[test]
fn each_section_has_its_icon() {
    use fuxx_ui::icons::Icon;
    let icons = Section::ALL.map(Section::icon);
    assert_eq!(
        icons,
        [
            Icon::Gear,
            Icon::Bot,
            Icon::Palette,
            Icon::Layers,
            Icon::HardDrive,
            Icon::Globe,
            Icon::Volume,
            Icon::Link,
            Icon::Puzzle
        ]
    );
}

/// Review fix: closing the panel keeps what was typed in a sound field (not yet saved):
/// the fields whose text, trimmed, differs from the saved link.
#[test]
fn closing_keeps_typed_links() {
    let texts = [
        "~/a.wav ".to_string(),
        String::new(),
        "https://x.io/c.wav".into(),
    ];
    let saved = ["~/a.wav".to_string(), String::new(), String::new()];
    assert_eq!(unsaved_fields(&texts, &saved), [2]);
    assert!(unsaved_fields(&saved, &saved).is_empty());
}

/// M11x: 880 × 580 pt, or the window less 24 pt each side; never below nothing.
#[test]
fn the_panel_fits_the_window() {
    assert_eq!(panel_size(1400.0, 900.0), (880.0, 580.0));
    assert_eq!(panel_size(700.0, 500.0), (652.0, 452.0));
    assert_eq!(panel_size(30.0, 20.0), (0.0, 0.0));
}

/// M11x: Esc in a text field is the field's (it puts back what was saved); elsewhere it
/// closes the panel.
#[test]
fn escape_in_a_field_keeps_the_panel() {
    assert!(!dismiss_on_escape(true));
    assert!(dismiss_on_escape(false));
}

/// What each row says and is found by is in the recording (`recorded_tests.rs`); here, what holds for any row.
#[test]
fn the_palette_lists_every_row_under_its_own_name() {
    let all = palette_settings();
    let rows: usize = Section::ALL.iter().map(|s| s.rows().len()).sum();
    assert_eq!(all.len(), rows);
    let mut names: Vec<&str> = all.iter().map(|s| s.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), rows, "names unique");
    let order = |s: Section| Section::ALL.iter().position(|&x| x == s);
    assert!(
        all.windows(2)
            .all(|w| order(w[0].section) <= order(w[1].section))
    );
}

/// `text` without its escape sequences (CSI `ESC [ ... letter`), as it shows on screen.
fn visible(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            // Skip '[' and the parameters, up to and including the final letter.
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// M11x: the preview is wide and short across the page: the agent's box beside the text,
/// so nothing scrolls away; tall enough, or too narrow, it stays under the text.
#[test]
fn a_wide_short_preview_puts_the_box_beside_the_text() {
    let lines: Vec<String> = preview_text_for(100, 10)
        .split("\r\n")
        .map(visible)
        .collect();
    assert_eq!(lines.len(), 8, "{lines:?}");
    assert!(lines[0].starts_with("~/api $ ls"), "{lines:?}");
    assert!(
        lines[0].contains('\u{256d}'),
        "the box's top beside the first line"
    );
    assert!(lines.iter().any(|l| l.contains("git diff")));
    assert!(lines.iter().any(|l| l.contains("Do you want")));
    assert!(lines.iter().all(|l| l.chars().count() <= 100));
    assert_eq!(preview_text_for(100, 16), preview_text(100));
    assert_eq!(preview_text_for(40, 10), preview_text(40));
}

#[test]
fn preview_text_fits_its_width() {
    for cols in [80, 40, 30, 28, 24, 20, 16, 15] {
        let text = visible(&preview_text(cols));
        let lines: Vec<&str> = text.split("\r\n").collect();
        for line in &lines {
            assert!(
                line.chars().count() <= cols,
                "{cols} columns: {line:?} is too wide"
            );
        }
        // The agent's box is whole: one top and one bottom edge, every line between them
        // closed on both sides, all as wide as each other.
        let top = lines.iter().position(|l| l.starts_with('╭'));
        let bottom = lines.iter().position(|l| l.starts_with('╰'));
        let (Some(top), Some(bottom)) = (top, bottom) else {
            panic!("{cols} columns: no box in {lines:#?}");
        };
        let width = lines[top].chars().count();
        assert!(
            lines[top].ends_with('╮') && lines[bottom].ends_with('╯'),
            "{cols}"
        );
        for line in &lines[top + 1..bottom] {
            assert!(
                line.starts_with('│') && line.ends_with('│'),
                "{cols}: {line:?}"
            );
            assert_eq!(line.chars().count(), width, "{cols}: {line:?}");
        }
        // The question is all there, however it wraps.
        let inside: Vec<&str> = lines[top + 1..bottom]
            .iter()
            .map(|l| l.trim_matches('│').trim())
            .collect();
        assert!(
            inside
                .join(" ")
                .contains("Do you want to make this edit to auth.rs?"),
            "{cols}: {inside:?}"
        );
        // The ligature samples are never cut.
        for sample in ["a == b", "a != b", "&& n >= 8"] {
            assert!(text.contains(sample), "{cols}: {sample:?} is missing");
        }
    }
    // Too narrow for the box: no box, still a prompt.
    for cols in [14, 8, 2] {
        let text = visible(&preview_text(cols));
        assert!(
            !text.contains('╭') && !text.contains('│'),
            "{cols}: {text:?}"
        );
        assert!(text.contains("$ claude"), "{cols}");
    }
    // Wide enough, the box is as wide as before (26 inside), not the whole screen.
    let wide = visible(&preview_text(80));
    let top = wide.split("\r\n").find(|l| l.starts_with('╭')).unwrap();
    assert_eq!(top.chars().count(), 28);
}

#[test]
fn preview_screen_is_built_once_per_theme_and_size() {
    let cache = PreviewScreen::default();
    let builds = std::cell::Cell::new(0);
    let dims = TermDims { cols: 30, rows: 16 };
    let theme = Theme::default();
    let get = |theme: &Theme, dims: TermDims| {
        cache.get(theme, dims, || {
            builds.set(builds.get() + 1);
            grid::fixed_screen(&preview_text(dims.cols), dims, &theme.term_colors())
        })
    };
    let first = get(&theme, dims);
    let again = get(&theme, dims);
    assert_eq!(
        builds.get(),
        1,
        "a redraw with nothing changed rebuilt the screen"
    );
    assert_eq!(first.lines, again.lines);
    // A new size (font, size or window) or a new theme builds it again.
    get(&theme, TermDims { cols: 24, rows: 13 });
    assert_eq!(builds.get(), 2);
    let mut other = theme;
    other.background = other.foreground;
    get(&other, TermDims { cols: 24, rows: 13 });
    assert_eq!(builds.get(), 3);
}

#[test]
fn plugins_page_follows_note_76() {
    let titles: Vec<&str> = Section::Plugins.groups().iter().map(|g| g.title).collect();
    assert_eq!(titles, ["Install", "Installed"]);
    assert_eq!(Section::ALL.last(), Some(&Section::Plugins));
    assert_eq!(
        Section::Plugins.lede(),
        "Add themes and helper programs from a GitHub link. Uninstalling removes everything a plugin added."
    );
    // Found in ⌘K, opening Plugins.
    let found = palette_settings()
        .into_iter()
        .find(|p| p.name == "Install a plugin")
        .expect("listed");
    assert_eq!(found.section, Section::Plugins);
    assert!(found.keywords.contains(&"github"));
    // A plugin that runs code says so on its card; one with no themes doesn't count "0 themes".
    assert_eq!(crate::preferences_plugins::RUNS_A_PROGRAM, "Runs a program");
    assert_eq!(crate::preferences_plugins::themes_part(0), None);
    assert_eq!(
        crate::preferences_plugins::themes_part(2).as_deref(),
        Some("2 themes")
    );
}

#[test]
fn appearance_lists_the_cursor_rows_in_order() {
    use fuxx_ui::components::cursor_prefs::{CursorFun, CursorShapeSetting};
    // The "Cursor" group (note 58; a group of its own since M11x): Style, Glide, Breathing
    // glow, Colour follows the agent and Fun, under the theme, font, size and ligatures.
    let labels: Vec<&str> = Section::Appearance
        .rows()
        .iter()
        .map(|c| c.label())
        .collect();
    assert_eq!(
        labels,
        [
            "Theme",
            "Font",
            "Size",
            "Ligatures",
            "Style",
            "Glide",
            "Breathing glow",
            "Colour follows the agent",
            "Fun",
            "Festive",
        ]
    );
    // The choices, in order, under their own names.
    assert_eq!(
        CursorShapeSetting::ALL.map(CursorShapeSetting::label),
        ["Bar", "Underline", "Hollow", "Block"]
    );
    assert_eq!(
        CursorFun::ALL.map(CursorFun::label),
        ["Off", "Trail", "Sparks"]
    );
    // Through the file: only that key's line changes, and the default removes it.
    let dir = fuxx_base::test_temp::dir("fuxx-cursor-values");
    let path = dir.join("config");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, "theme = Nord\n").unwrap();
    let read = || std::fs::read_to_string(&path).unwrap();
    let choose =
        |row: &SettingRow, option| write_setting(&path, row.key, &row.lines(option)).unwrap();
    choose(&cursor_rows::STYLE, 2);
    choose(&cursor_rows::FUN, 2);
    choose(&cursor_rows::COLOR, OFF);
    assert_eq!(
        read(),
        "theme = Nord\ncursor-style = hollow\ncursor-fun = sparks\ncursor-color = theme\n"
    );
    choose(&cursor_rows::STYLE, 0);
    choose(&cursor_rows::FUN, 0);
    choose(&cursor_rows::COLOR, ON);
    assert_eq!(read(), "theme = Nord\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn font_size_steps_write_the_setting() {
    let dir = fuxx_base::test_temp::dir("fuxx-font-step");
    let path = dir.join("config");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, "# mine\ntheme = Nord\nfont-size = 14\n").unwrap();
    let read = || std::fs::read_to_string(&path).unwrap();

    write_font_step(&path, 14.0, FontStep::Bigger).unwrap();
    assert_eq!(read(), "# mine\ntheme = Nord\nfont-size = 15\n");
    write_font_step(&path, 15.0, FontStep::Smaller).unwrap();
    assert_eq!(read(), "# mine\ntheme = Nord\nfont-size = 14\n");
    // Actual Size: the default size (13), written out.
    write_font_step(&path, 14.0, FontStep::ActualSize).unwrap();
    assert_eq!(read(), "# mine\ntheme = Nord\nfont-size = 13\n");
    // A fractional size steps from its rounded value, and is written without ".0".
    write_font_step(&path, 13.4, FontStep::Bigger).unwrap();
    assert_eq!(read(), "# mine\ntheme = Nord\nfont-size = 14\n");

    // No file yet: it is created with only that line.
    let fresh = dir.join("fresh/config");
    write_font_step(&fresh, 13.0, FontStep::Smaller).unwrap();
    assert_eq!(std::fs::read_to_string(&fresh).unwrap(), "font-size = 12\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Storage (M11be) comes after Sessions, with its title and lede.
#[test]
fn storage_section_after_sessions() {
    let at = |s| Section::ALL.iter().position(|x| *x == s).expect("listed");
    assert_eq!(at(Section::Storage), at(Section::Sessions) + 1);
    assert_eq!(Section::Storage.title(), "Storage");
    assert_eq!(
        Section::Storage.lede(),
        "What fuxx and your agents keep on this Mac."
    );
}

/// The temp files' group left General for Storage (its own test: `temp_files::tests::settings`);
/// the measure follows it there.
#[test]
fn temp_files_group_lives_in_storage() {
    let labels = |s: Section| s.rows().into_iter().map(Row::label).collect::<Vec<_>>();
    assert!(!labels(Section::General).contains(&"Temp files"));
    assert_eq!(labels(Section::Storage).last(), Some(&"On this Mac"));
}

#[test]
fn an_agents_updates_are_found_by_its_name() {
    let words = Row::Own(&own_rows::AGENT_VERSIONS).keywords();
    for (agent, _) in fuxx_agent::providers::acp::updatable() {
        assert!(words.contains(&agent), "{agent}: {words:?}");
    }
}

#[test]
fn the_sections_go_in_order_and_the_arrows_stop_at_the_ends() {
    // The 2026-11-06 amendment to note 53.
    let titles: Vec<&str> = Section::ALL.iter().map(|s| s.title()).collect();
    assert_eq!(
        titles,
        [
            "General",
            "Agents",
            "Appearance",
            "Sessions",
            "Storage",
            "Browser",
            "Sound",
            "Remote",
            "Plugins"
        ]
    );
    assert_eq!(Section::General.step(true), Section::Agents);
    assert_eq!(Section::Sessions.step(false), Section::Appearance);
    assert_eq!(Section::Browser.step(true), Section::Sound);
    assert_eq!(Section::Sound.step(true), Section::Remote);
    assert_eq!(Section::Remote.step(true), Section::Plugins);
    assert_eq!(Section::Plugins.step(true), Section::Plugins);
    assert_eq!(Section::General.step(false), Section::General);
    // A fresh run opens on General.
    assert_eq!(Section::default(), Section::General);
}

/// The page's switches and choices.
fn setting_rows() -> Vec<&'static SettingRow> {
    let rows = Section::ALL.into_iter().flat_map(Section::rows);
    rows.filter_map(|row| match row {
        Row::Set(row) => Some(row),
        Row::Own(_) => None,
    })
    .collect()
}

/// Each writes a key of its own, which some feature reads.
#[test]
fn every_row_has_its_own_key() {
    let mut keys: Vec<&str> = setting_rows().iter().map(|row| row.key).collect();
    let read = app_settings().keys();
    for key in &keys {
        assert!(read.contains(key), "nothing reads {key}");
    }
    let rows = keys.len();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), rows, "two rows write one key");
}

/// With no settings file each row shows the default, and choosing that leaves no line. Only the agents' choice
/// (`PROTOCOL` says why) and the browser's engine (no line: never asked) are always written.
#[test]
fn the_default_writes_no_line_in_every_row() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        app_settings().read(&[]).install(cx);
        for row in setting_rows() {
            let lines = row.lines(row.current(cx));
            assert_eq!(
                lines.is_empty(),
                ![PROTOCOL.key, ENGINE.key].contains(&row.key),
                "{}: {lines:?}",
                row.key
            );
        }
    });
}

/// M11ab: "Commands as cards" can't be turned while Command blocks is off, and its own line stays as it was.
#[test]
fn cards_need_blocks() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        app_settings().read(&[]).install(cx);
        assert!(SHELL_CARDS.can_change(cx));
        assert_eq!(SHELL_CARDS.shown(cx), ON);
        let off = Entry {
            key: "command-blocks".into(),
            value: "off".into(),
        };
        app_settings().read(&[off]).install(cx);
        assert!(!SHELL_CARDS.can_change(cx), "no click");
        assert_eq!(SHELL_CARDS.shown(cx), OFF);
        assert_eq!(SHELL_CARDS.current(cx), ON, "its own line stays");
    });
}
