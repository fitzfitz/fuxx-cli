//! A key press as the bytes a terminal program reads: fixed keys, navigation and function keys
//! (plain or modified, SS3 in application-cursor mode), Ctrl characters, Alt as Meta, typed text.

pub fn key_to_bytes(
    key: &str,
    key_char: Option<&str>,
    ctrl: bool,
    alt: bool,
    shift: bool,
    app_cursor: bool,
) -> Option<Vec<u8>> {
    let m = Mods { ctrl, alt, shift };
    fixed_key(key, m)
        .or_else(|| plain_navigation(key, m, app_cursor))
        .or_else(|| ctrl_char(key, m))
        .or_else(|| modified_navigation(key, m))
        .or_else(|| meta_key(key, m))
        .or_else(|| typed_text(key_char, m))
}

/// The modifiers held with a key.
#[derive(Clone, Copy)]
struct Mods {
    ctrl: bool,
    alt: bool,
    shift: bool,
}

impl Mods {
    fn none(self) -> bool {
        !self.ctrl && !self.alt && !self.shift
    }
    fn only_ctrl(self) -> bool {
        self.ctrl && !self.alt && !self.shift
    }
    fn only_alt(self) -> bool {
        self.alt && !self.ctrl && !self.shift
    }
    fn only_shift(self) -> bool {
        self.shift && !self.ctrl && !self.alt
    }
}

/// 1. Keys with fixed meanings per exact modifier combination.
fn fixed_key(key: &str, m: Mods) -> Option<Vec<u8>> {
    let bytes: &[u8] = match key {
        "tab" if m.none() => b"\t",
        "tab" if m.only_shift() => b"\x1b[Z",
        "escape" if m.none() => b"\x1b",
        "enter" if m.none() => b"\r",
        "enter" if m.only_shift() => b"\n",
        "enter" if m.only_alt() => b"\x1b\r",
        "backspace" if m.none() || m.only_shift() => b"\x7f",
        "backspace" if m.only_ctrl() => b"\x08",
        "backspace" if m.only_alt() => b"\x1b\x7f",
        "space" if m.only_ctrl() => b"\x00",
        _ => return None,
    };
    Some(bytes.to_vec())
}

/// 2. Unmodified navigation / function keys. Arrows + home/end switch to SS3 form in
///    application-cursor mode (vim, less, Claude Code's TUI set it).
fn plain_navigation(key: &str, m: Mods, app_cursor: bool) -> Option<Vec<u8>> {
    if !m.none() {
        return None;
    }
    let ss3 = app_cursor;
    let seq: &[u8] = match key {
        "up" => {
            if ss3 {
                b"\x1bOA"
            } else {
                b"\x1b[A"
            }
        }
        "down" => {
            if ss3 {
                b"\x1bOB"
            } else {
                b"\x1b[B"
            }
        }
        "right" => {
            if ss3 {
                b"\x1bOC"
            } else {
                b"\x1b[C"
            }
        }
        "left" => {
            if ss3 {
                b"\x1bOD"
            } else {
                b"\x1b[D"
            }
        }
        "home" => {
            if ss3 {
                b"\x1bOH"
            } else {
                b"\x1b[H"
            }
        }
        "end" => {
            if ss3 {
                b"\x1bOF"
            } else {
                b"\x1b[F"
            }
        }
        "insert" => b"\x1b[2~",
        "delete" => b"\x1b[3~",
        "pageup" => b"\x1b[5~",
        "pagedown" => b"\x1b[6~",
        "f1" => b"\x1bOP",
        "f2" => b"\x1bOQ",
        "f3" => b"\x1bOR",
        "f4" => b"\x1bOS",
        "f5" => b"\x1b[15~",
        "f6" => b"\x1b[17~",
        "f7" => b"\x1b[18~",
        "f8" => b"\x1b[19~",
        "f9" => b"\x1b[20~",
        "f10" => b"\x1b[21~",
        "f11" => b"\x1b[23~",
        "f12" => b"\x1b[24~",
        _ => return None,
    };
    Some(seq.to_vec())
}

/// 3. Ctrl + single character -> C0 control byte (ctrl-c = 0x03). Case-insensitive because
///    macOS reports ctrl-shift-a as key "a" + shift.
fn ctrl_char(key: &str, m: Mods) -> Option<Vec<u8>> {
    if !m.ctrl || m.alt || key.chars().count() != 1 {
        return None;
    }
    let c = key.chars().next()?;
    let b = match c {
        'a'..='z' => c as u8 - b'a' + 1,
        'A'..='Z' => c as u8 - b'A' + 1,
        '@' => 0x00,
        '[' => 0x1b,
        '\\' => 0x1c,
        ']' => 0x1d,
        '^' => 0x1e,
        '_' => 0x1f,
        '?' => 0x7f,
        _ => return None,
    };
    Some(vec![b])
}

/// 4. Modified navigation / function keys: CSI with modifier code m = 1 + shift + 2*alt + 4*ctrl.
fn modified_navigation(key: &str, m: Mods) -> Option<Vec<u8>> {
    if m.none() {
        return None;
    }
    let code = 1 + (m.shift as u8) + ((m.alt as u8) << 1) + ((m.ctrl as u8) << 2);
    let (number, last) = match key {
        "up" => ("1", 'A'),
        "down" => ("1", 'B'),
        "right" => ("1", 'C'),
        "left" => ("1", 'D'),
        "home" => ("1", 'H'),
        "end" => ("1", 'F'),
        "f1" => ("1", 'P'),
        "f2" => ("1", 'Q'),
        "f3" => ("1", 'R'),
        "f4" => ("1", 'S'),
        "f5" => ("15", '~'),
        "f6" => ("17", '~'),
        "f7" => ("18", '~'),
        "f8" => ("19", '~'),
        "f9" => ("20", '~'),
        "f10" => ("21", '~'),
        "f11" => ("23", '~'),
        "f12" => ("24", '~'),
        "insert" => ("2", '~'),
        "delete" => ("3", '~'),
        "pageup" => ("5", '~'),
        "pagedown" => ("6", '~'),
        _ => return None,
    };
    Some(format!("\x1b[{number};{code}{last}").into_bytes())
}

/// 5. Alt as Meta: ESC prefix (only reached for named keys, see module docs).
fn meta_key(key: &str, m: Mods) -> Option<Vec<u8>> {
    if !m.alt || m.ctrl {
        return None;
    }
    let base = if key == "space" { " " } else { key };
    if base.len() != 1 || !base.is_ascii() {
        return None;
    }
    let ch = if m.shift {
        base.to_ascii_uppercase()
    } else {
        base.to_string()
    };
    Some(format!("\x1b{ch}").into_bytes())
}

/// 6. Plain text: whatever character macOS produced (handles shift, symbols, Option chars).
fn typed_text(key_char: Option<&str>, m: Mods) -> Option<Vec<u8>> {
    key_char
        .filter(|t| !m.ctrl && !t.is_empty())
        .map(|t| t.as_bytes().to_vec())
}
