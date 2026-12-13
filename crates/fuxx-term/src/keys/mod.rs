//! Translate a GPUI keystroke into the bytes a terminal program expects.
//!
//! Pure functions, no GPUI types, so they are unit-testable. A key press's bytes are in `press`. The caller skips cmd (platform)
//! shortcuts, which belong to the app, and passes `alt` only for named keys (arrows, enter, ...);
//! for character keys macOS already composed the Option character into `key_char`.
//! Byte table follows Zed's `crates/terminal/src/mappings/keys.rs` (xterm conventions).

mod press;

pub use press::key_to_bytes;

/// The typed text with Caps Lock applied. GPUI's macOS key_char only accounts for shift and
/// option, so a letter typed with Caps Lock on arrives lowercase. As on macOS, Caps Lock
/// capitalises letters only (shift + caps lock is still a capital); a letter whose capital isn't
/// a single character (ß) is left as typed.
pub fn with_capslock(text: &str, on: bool) -> String {
    if !on {
        return text.to_string();
    }
    text.chars()
        .map(|c| {
            let mut upper = c.to_uppercase();
            match (upper.next(), upper.next()) {
                (Some(u), None) => u,
                _ => c,
            }
        })
        .collect()
}

/// Bytes to send for pasted text. Bracketed: wrapped in `ESC[200~ ... ESC[201~` with every ESC
/// removed, so the text can't end the paste early. Plain: line breaks become Enter (`\r`).
pub fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    if bracketed {
        let mut out = b"\x1b[200~".to_vec();
        out.extend(text.replace('\x1b', "").as_bytes());
        out.extend(b"\x1b[201~");
        out
    } else {
        text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
    }
}

/// Mac line/word editing keys that readline-style shells understand, sent as Ghostty and Zed do.
/// Matches only when exactly that one modifier is held; everything else is `None`.
pub fn mac_shortcut(
    key: &str,
    cmd: bool,
    alt: bool,
    ctrl: bool,
    shift: bool,
) -> Option<&'static [u8]> {
    if ctrl || shift || (cmd && alt) {
        return None;
    }
    match (key, cmd, alt) {
        ("left", true, false) => Some(b"\x01"), // cmd-left: line start (^A)
        ("right", true, false) => Some(b"\x05"), // cmd-right: line end (^E)
        ("backspace", true, false) => Some(b"\x15"), // cmd-backspace: kill line (^U)
        ("left", false, true) => Some(b"\x1bb"), // option-left: word back (ESC b)
        ("right", false, true) => Some(b"\x1bf"), // option-right: word forward (ESC f)
        _ => None,
    }
}

/// ⌘Z in a terminal (the 2026-11-24 chores): at the shell's prompt (`prompt_ready`), the line
/// editor's own undo (⌃_, which zsh, bash and fish bind to undo); anywhere else none, so a
/// program in the terminal (vim, htop) gets nothing. ⇧⌘Z sends nothing: no shell has a redo key
/// fuxx could rely on.
pub fn undo_key(
    key: &str,
    cmd: bool,
    shift: bool,
    alt: bool,
    ctrl: bool,
    prompt_ready: bool,
) -> Option<&'static [u8]> {
    (key == "z" && cmd && !shift && !alt && !ctrl && prompt_ready).then_some(&b"\x1f"[..])
}

/// Bytes for a key name like `enter`, `ctrl-c`, `alt-left`, `shift-tab`, `f5`.
pub fn key_bytes(name: &str, app_cursor: bool) -> Option<Vec<u8>> {
    let (mut ctrl, mut alt, mut shift) = (false, false, false);
    let mut rest = name;
    loop {
        if let Some(r) = rest.strip_prefix("ctrl-") {
            ctrl = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("alt-") {
            alt = true;
            rest = r;
        } else if let Some(r) = rest.strip_prefix("shift-") {
            shift = true;
            rest = r;
        } else {
            break;
        }
    }
    let mut chars = rest.chars();
    let (key, key_char) = match (chars.next(), chars.next()) {
        (Some(c), None) => {
            let shown = if shift {
                c.to_uppercase().to_string()
            } else {
                c.to_string()
            };
            (c.to_lowercase().to_string(), Some(shown))
        }
        _ => {
            let lower = rest.to_lowercase();
            let key = if lower == "esc" {
                "escape".to_string()
            } else {
                lower
            };
            let key_char = (key == "space").then(|| " ".to_string());
            (key, key_char)
        }
    };
    key_to_bytes(&key, key_char.as_deref(), ctrl, alt, shift, app_cursor)
}

#[cfg(test)]
mod tests;
