use super::*;
use fuxx_ui::theme::every_theme;
use fuxx_ui::theme::tokens::{TEXT_MIN, contrast};

/// Every ink the card draws, on every surface it draws it on.
#[test]
fn welcome_inks_meet_the_floors() {
    let mut failures = Vec::new();
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let mut pairs = Vec::new();
        for (bg_name, bg) in [
            ("panel", ui.panel),
            ("panel_hover", ui.panel_hover),
            ("row_active", ui.row_active),
        ] {
            for (fg_name, fg) in [
                ("text", ui.text),
                ("text_dim", ui.text_dim),
                ("text_faint", ui.text_faint),
            ] {
                pairs.push((fg_name, fg, bg_name, bg));
            }
        }
        pairs.push(("on_accent", ui.on_accent, "accent", ui.accent));
        for (fg_name, fg, bg_name, bg) in pairs {
            let c = contrast(fg, bg);
            if c < TEXT_MIN {
                failures.push(format!("{name}: {fg_name} on {bg_name} {c:.2}"));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The keys the card shows are the bound ones, read from the same table as Help's.
#[test]
fn the_three_shortcuts_are_bound() {
    let keys = WelcomeKeys::from_table(&binding_table(false), 3);
    assert_eq!(keys.shortcuts, ["⌘K", "⌘N", "⇧⌘U"]);
    assert_eq!(keys.presets.len(), 3);
    assert_eq!(keys.presets[0].as_deref(), Some("⌃⌘1"));
    assert_eq!(keys.presets[2].as_deref(), Some("⌃⌘3"));
}

/// Home on a first run; from Help the active folder (not an SSH terminal's), else home.
#[test]
fn the_folder_starts_at_home_or_the_active_folder() {
    let home = Path::new("/Users/me");
    let app = || Some(PathBuf::from("/w/app"));
    let first = Origin::FirstRun { over: 1 };
    assert_eq!(default_folder(first, app(), false, Some(home)), home);
    assert_eq!(
        default_folder(Origin::Help, app(), false, Some(home)),
        Path::new("/w/app")
    );
    assert_eq!(default_folder(Origin::Help, app(), true, Some(home)), home);
    assert_eq!(default_folder(Origin::Help, None, false, Some(home)), home);
    assert_eq!(
        default_folder(Origin::Help, None, false, None),
        Path::new("/")
    );
}
