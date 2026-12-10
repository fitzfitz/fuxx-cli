use super::*;

#[test]
fn cmd_z_at_the_prompt_sends_undo() {
    assert_eq!(
        undo_key("z", true, false, false, false, true),
        Some(&b"\x1f"[..])
    );
    // ⇧⌘Z sends nothing: no shell binds a redo key fuxx could send (the review's finding 1:
    // an unbound sequence types junk at a bash or plain zsh prompt).
    assert_eq!(undo_key("z", true, true, false, false, true), None);
    // Other modifiers, or another key: not ours.
    assert_eq!(undo_key("z", true, false, true, false, true), None);
    assert_eq!(undo_key("z", false, false, false, true, true), None);
    assert_eq!(undo_key("x", true, false, false, false, true), None);
}

#[test]
fn cmd_z_while_a_program_runs_passes_through() {
    assert_eq!(undo_key("z", true, false, false, false, false), None);
    assert_eq!(undo_key("z", true, true, false, false, false), None);
}

fn k(key: &str, key_char: Option<&str>) -> Option<Vec<u8>> {
    key_to_bytes(key, key_char, false, false, false, false)
}

#[test]
fn capslock_capitalises_letters_only() {
    assert_eq!(with_capslock("a", true), "A");
    assert_eq!(with_capslock("A", true), "A"); // shift + caps lock is still a capital on macOS
    assert_eq!(with_capslock("é", true), "É");
    assert_eq!(with_capslock("1", true), "1");
    assert_eq!(with_capslock(";", true), ";");
    assert_eq!(with_capslock("ß", true), "ß"); // no single-letter capital: left as typed
    assert_eq!(with_capslock("a", false), "a");
}

#[test]
fn printable_chars_pass_through() {
    assert_eq!(k("a", Some("a")), Some(b"a".to_vec()));
    assert_eq!(k("a", Some("A")), Some(b"A".to_vec())); // shift-a
    assert_eq!(k("!", Some("!")), Some(b"!".to_vec()));
    assert_eq!(k("s", Some("ß")), Some("ß".as_bytes().to_vec())); // option-s
}

#[test]
fn enter_backspace_tab_escape() {
    assert_eq!(k("enter", Some("\n")), Some(b"\r".to_vec()));
    assert_eq!(k("backspace", None), Some(b"\x7f".to_vec()));
    assert_eq!(k("tab", Some("\t")), Some(b"\t".to_vec()));
    assert_eq!(k("escape", None), Some(b"\x1b".to_vec()));
    assert_eq!(
        key_to_bytes("tab", Some("\t"), false, false, true, false),
        Some(b"\x1b[Z".to_vec())
    );
}

#[test]
fn arrows_respect_app_cursor_mode() {
    assert_eq!(k("up", None), Some(b"\x1b[A".to_vec()));
    assert_eq!(
        key_to_bytes("up", None, false, false, false, true),
        Some(b"\x1bOA".to_vec())
    );
    assert_eq!(
        key_to_bytes("left", None, false, false, false, true),
        Some(b"\x1bOD".to_vec())
    );
}

#[test]
fn ctrl_letters_become_control_bytes() {
    assert_eq!(
        key_to_bytes("c", None, true, false, false, false),
        Some(vec![0x03])
    );
    assert_eq!(
        key_to_bytes("d", None, true, false, false, false),
        Some(vec![0x04])
    );
    assert_eq!(
        key_to_bytes("a", None, true, false, true, false),
        Some(vec![0x01])
    ); // ctrl-shift-a
    assert_eq!(
        key_to_bytes("[", None, true, false, false, false),
        Some(vec![0x1b])
    );
}

#[test]
fn modified_navigation_keys_use_csi_modifier_codes() {
    assert_eq!(
        key_to_bytes("up", None, true, false, false, false),
        Some(b"\x1b[1;5A".to_vec())
    );
    assert_eq!(
        key_to_bytes("left", None, false, true, false, false),
        Some(b"\x1b[1;3D".to_vec())
    );
    assert_eq!(
        key_to_bytes("f5", None, false, false, true, false),
        Some(b"\x1b[15;2~".to_vec())
    );
}

#[test]
fn alt_prefixes_escape_for_named_keys() {
    assert_eq!(
        key_to_bytes("backspace", None, false, true, false, false),
        Some(b"\x1b\x7f".to_vec())
    );
    assert_eq!(
        key_to_bytes("space", Some(" "), false, true, false, false),
        Some(b"\x1b ".to_vec())
    );
}

#[test]
fn unmapped_combinations_send_nothing() {
    assert_eq!(
        key_to_bytes("enter", Some("\n"), true, false, false, false),
        None
    );
    assert_eq!(k("unknown-key", None), None);
}

#[test]
fn bracketed_paste_wraps_and_strips_escape() {
    assert_eq!(
        paste_bytes("a\x1b[201~b\nc", true),
        b"\x1b[200~a[201~b\nc\x1b[201~".to_vec()
    );
}

#[test]
fn plain_paste_turns_newlines_into_enter() {
    assert_eq!(paste_bytes("a\r\nb\nc", false), b"a\rb\rc".to_vec());
}

#[test]
fn mac_line_and_word_shortcuts() {
    assert_eq!(
        mac_shortcut("left", true, false, false, false),
        Some(&b"\x01"[..])
    );
    assert_eq!(
        mac_shortcut("right", true, false, false, false),
        Some(&b"\x05"[..])
    );
    assert_eq!(
        mac_shortcut("backspace", true, false, false, false),
        Some(&b"\x15"[..])
    );
    assert_eq!(
        mac_shortcut("left", false, true, false, false),
        Some(&b"\x1bb"[..])
    );
    assert_eq!(
        mac_shortcut("right", false, true, false, false),
        Some(&b"\x1bf"[..])
    );
    assert_eq!(mac_shortcut("left", true, false, false, true), None); // cmd-shift-left: not ours
    assert_eq!(mac_shortcut("up", true, false, false, false), None); // cmd-up scrolls (binding)
    assert_eq!(mac_shortcut("left", false, false, false, false), None);
}

#[test]
fn key_names_to_bytes() {
    assert_eq!(key_bytes("enter", false), Some(b"\r".to_vec()));
    assert_eq!(key_bytes("ctrl-c", false), Some(vec![3]));
    assert_eq!(key_bytes("up", false), Some(b"\x1b[A".to_vec()));
    assert_eq!(key_bytes("up", true), Some(b"\x1bOA".to_vec()));
    assert_eq!(key_bytes("esc", false), Some(vec![0x1b]));
    assert_eq!(key_bytes("f5", false), Some(b"\x1b[15~".to_vec()));
    assert_eq!(key_bytes("nope", false), None);
}

#[test]
fn key_table() {
    let cases: &[(&str, bool, Option<&[u8]>)] = &[
        ("alt-x", false, Some(b"\x1bx")),
        ("shift-tab", false, Some(b"\x1b[Z")),
        ("f1", false, Some(b"\x1bOP")),
        ("f12", false, Some(b"\x1b[24~")),
        ("space", false, Some(b" ")),
        ("tab", false, Some(b"\t")),
        ("backspace", false, Some(b"\x7f")),
        ("delete", false, Some(b"\x1b[3~")),
        ("pageup", false, Some(b"\x1b[5~")),
        ("home", true, Some(b"\x1bOH")),
        ("escape", false, Some(b"\x1b")),
        ("CTRL-C", false, None),
        ("ctrl-alt-x", false, None),
    ];
    for (name, app, want) in cases {
        assert_eq!(key_bytes(name, *app).as_deref(), *want, "{name}");
    }
}
