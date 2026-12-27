//! The browser window's own shortcuts, on every keyboard layout.

use super::*;

#[test]
fn only_the_person_s_open_takes_the_keyboard() {
    assert_eq!(front_order(true), FrontOrder::TakeKeyboard);
    assert_eq!(front_order(false), FrontOrder::KeepKeyboard);
}

#[test]
fn the_browser_window_s_own_shortcuts() {
    assert_eq!(
        window_key("w", true, false, false, false),
        Some(WindowKey::Close)
    );
    assert_eq!(
        window_key("W", true, false, false, false),
        Some(WindowKey::Close)
    );
    assert_eq!(
        window_key("z", true, false, false, false),
        Some(WindowKey::Undo)
    );
    assert_eq!(
        window_key("Z", true, true, false, false),
        Some(WindowKey::Redo)
    );
    assert_eq!(
        window_key("z", true, true, false, false),
        Some(WindowKey::Redo)
    );
    // ⌘= / ⌘+ / ⌘- / ⌘0 are the terminals' font size (an app-wide menu action): the browser
    // window takes them and does nothing.
    for key in ["=", "+", "-", "0"] {
        assert_eq!(
            window_key(key, true, false, false, false),
            Some(WindowKey::FontSize),
            "{key}"
        );
    }
    assert_eq!(
        window_key("+", true, true, false, false),
        Some(WindowKey::FontSize)
    );
    assert_eq!(window_key("-", true, false, true, false), None);
    assert_eq!(window_key("0", false, false, false, false), None);
    // ⌘L: the address field, as in Safari.
    assert_eq!(
        window_key("l", true, false, false, false),
        Some(WindowKey::FocusAddress)
    );
    assert_eq!(window_key("l", true, true, false, false), None);
    assert_eq!(window_key("l", false, false, false, false), None);
    // Not with another modifier, nor without ⌘; other keys go on to the page and menus.
    assert_eq!(window_key("w", true, true, false, false), None);
    assert_eq!(window_key("w", true, false, true, false), None);
    assert_eq!(window_key("z", true, false, false, true), None);
    assert_eq!(window_key("w", false, false, false, false), None);
    assert_eq!(window_key("c", true, false, false, false), None);
    assert_eq!(window_key("q", true, false, false, false), None);
}

#[test]
fn shortcuts_read_the_key_as_the_menus_do() {
    // A layout that types Latin letters: the key's own letter, wherever it sits (AZERTY
    // has W where a U.S. keyboard has Z, and Z where it has W).
    assert_eq!(shortcut_letter(Some("w"), KEY_W), Some('w'));
    assert_eq!(shortcut_letter(Some("w"), KEY_Z), Some('w'));
    assert_eq!(shortcut_letter(Some("z"), KEY_W), Some('z'));
    assert_eq!(shortcut_letter(Some("Z"), KEY_Z), Some('z'));
    assert_eq!(shortcut_letter(Some(","), KEY_W), Some(','));
    // Another script (Russian, Greek…): the letter at that place on a U.S. keyboard, as
    // the menus fall back to, so ⌘W never reaches fuxx's Close Tab.
    assert_eq!(shortcut_letter(Some("ц"), KEY_W), Some('w'));
    assert_eq!(shortcut_letter(Some("я"), KEY_Z), Some('z'));
    assert_eq!(shortcut_letter(Some("ж"), 0x29), None);
    assert_eq!(shortcut_letter(None, KEY_W), Some('w'));
    // The font-size keys, in a script that has no `=`, `-` or `0` of its own.
    assert_eq!(shortcut_letter(Some("ж"), KEY_EQUAL), Some('='));
    assert_eq!(shortcut_letter(None, KEY_MINUS), Some('-'));
    assert_eq!(shortcut_letter(Some(""), KEY_ZERO), Some('0'));
    assert_eq!(shortcut_letter(Some(""), KEY_Z), Some('z'));
    // ⌘L, in a script with no L of its own.
    assert_eq!(shortcut_letter(Some("д"), KEY_L), Some('l'));
}
