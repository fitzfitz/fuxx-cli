//! What a person does to a page, as Chrome's DevTools is told of it (Browser 3): the mouse, keys with what macOS's own
//! editing keys do in a field (a Chrome without a window has no menu that would), and words an input method makes.
//! And where in its tab a page is seen (`Fit`).
//! Must not: know where in the window that tab is, or which keys are fuxx's.

use std::ops::Range;

use serde_json::{Value, json};

/// One call to a page's session.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub method: &'static str,
    pub params: Value,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mouse {
    Move,
    Down,
    Up,
    /// How far the page is to scroll, right and down.
    Wheel {
        dx: f64,
        dy: f64,
    },
}

/// The keys held meanwhile.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub cmd: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

impl Mods {
    fn bits(self) -> u8 {
        u8::from(self.alt)
            | u8::from(self.ctrl) << 1
            | u8::from(self.cmd) << 2
            | u8::from(self.shift) << 3
    }
}

/// A page's place in its tab: in the middle, as large as it is, made smaller only when it wouldn't fit; never stretched.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fit {
    /// The tab, in points.
    pub shown: (f64, f64),
    /// The page, in CSS pixels.
    pub page: (f64, f64),
    /// How many points one of those is.
    pub zoom: f64,
}

impl Fit {
    /// How many points a CSS pixel of the page is as it is seen.
    fn scale(&self) -> f64 {
        let fits = |shown: f64, page: f64| shown / (page * self.zoom);
        let most = fits(self.shown.0, self.page.0).min(fits(self.shown.1, self.page.1));
        self.zoom * most.min(1.0)
    }

    /// Where the page is seen: its top left in the tab, and its size, in points.
    pub fn place(&self) -> ((f64, f64), (f64, f64)) {
        let scale = self.scale();
        let size = (self.page.0 * scale, self.page.1 * scale);
        let left = (self.shown.0 - size.0) / 2.0;
        let top = (self.shown.1 - size.1) / 2.0;
        ((left, top), size)
    }

    /// Where in the tab `at` of the page is seen.
    pub fn to_tab(&self, at: (f64, f64)) -> (f64, f64) {
        let ((left, top), _) = self.place();
        let scale = self.scale();
        (left + at.0 * scale, top + at.1 * scale)
    }

    /// How far the page moves for `by` points: as far as it looks.
    pub fn by_page(&self, by: (f64, f64)) -> (f64, f64) {
        let scale = self.scale();
        (by.0 / scale, by.1 / scale)
    }

    /// What of the page is at `at` of the tab; none beside it.
    pub fn to_page(&self, at: (f64, f64)) -> Option<(f64, f64)> {
        let (x, y) = self.toward(at);
        let inside = |at: f64, most: f64| most > 0.0 && (0.0..=most).contains(&at);
        (inside(x, self.page.0) && inside(y, self.page.1)).then_some((x, y))
    }

    /// The same, however far beside it `at` is: a drag that has left the page goes on.
    pub fn toward(&self, at: (f64, f64)) -> (f64, f64) {
        let ((left, top), _) = self.place();
        let scale = self.scale();
        ((at.0 - left) / scale, (at.1 - top) / scale)
    }
}

/// `button` (0 left, 1 right, 2 middle) went down or up at `at` (CSS pixels), the `clicks`th time there, or is held while
/// the mouse moves.
pub fn mouse(kind: Mouse, at: (f64, f64), button: Option<u8>, clicks: u32, held: Mods) -> Call {
    let (name, bit) = match button {
        Some(0) => ("left", 1),
        Some(1) => ("right", 2),
        Some(2) => ("middle", 4),
        _ => ("none", 0),
    };
    let (kind, pressed, wheel) = match kind {
        Mouse::Move => ("mouseMoved", bit, None),
        Mouse::Down => ("mousePressed", bit, None),
        Mouse::Up => ("mouseReleased", 0, None),
        Mouse::Wheel { dx, dy } => ("mouseWheel", bit, Some((dx, dy))),
    };
    let mut params = json!({
        "type": kind,
        "x": at.0,
        "y": at.1,
        "button": name,
        "buttons": pressed,
        "clickCount": clicks,
        "modifiers": held.bits(),
    });
    if let Some((dx, dy)) = wheel {
        (params["deltaX"], params["deltaY"]) = (dx.into(), dy.into());
    }
    Call {
        method: "Input.dispatchMouseEvent",
        params,
    }
}

/// Key `name` (GPUI's name for it, `a` or `left`) went down or up; `text` is what it types.
pub fn key(name: &str, text: Option<&str>, held: Mods, down: bool) -> Call {
    let named = NAMED.iter().find(|(gpui, ..)| *gpui == name);
    let types = match named {
        Some((.., types)) => *types,
        None => text,
    }
    .filter(|_| !held.cmd && !held.ctrl);
    let (key, code, number) = match named {
        Some((_, key, code, number, _)) => (*key, (*code).to_string(), *number),
        None => {
            let (code, number) = place(name);
            (types.unwrap_or(name), code, number)
        }
    };
    let mut params = json!({
        "type": match (down, types) {
            (true, Some(_)) => "keyDown",
            (true, None) => "rawKeyDown",
            (false, _) => "keyUp",
        },
        "key": key,
        "code": code,
        "windowsVirtualKeyCode": number,
        "modifiers": held.bits(),
    });
    if let Some(types) = types.filter(|_| down) {
        params["text"] = types.into();
    }
    if let Some(command) = command(name, held).filter(|_| down) {
        params["commands"] = json!([command]);
    }
    Call {
        method: "Input.dispatchKeyEvent",
        params,
    }
}

/// What an input method shows before it is chosen, with the part of it that is selected (UTF-16 units).
pub fn composing(text: &str, selected: Range<usize>) -> Call {
    Call {
        method: "Input.imeSetComposition",
        params: json!({
            "text": text,
            "selectionStart": selected.start,
            "selectionEnd": selected.end,
        }),
    }
}

/// Words that come without a key each: chosen in an input method, dictated, or pasted.
pub fn typed(text: &str) -> Call {
    Call {
        method: "Input.insertText",
        params: json!({ "text": text }),
    }
}

type Named = (
    &'static str,
    &'static str,
    &'static str,
    u16,
    Option<&'static str>,
);

/// Keys that have a name: GPUI's, then the page's name for it and its place, Windows' number, and what it types.
const NAMED: [Named; 18] = [
    ("enter", "Enter", "Enter", 13, Some("\r")),
    ("tab", "Tab", "Tab", 9, None),
    ("space", " ", "Space", 32, Some(" ")),
    ("escape", "Escape", "Escape", 27, None),
    ("backspace", "Backspace", "Backspace", 8, None),
    ("delete", "Delete", "Delete", 46, None),
    ("left", "ArrowLeft", "ArrowLeft", 37, None),
    ("up", "ArrowUp", "ArrowUp", 38, None),
    ("right", "ArrowRight", "ArrowRight", 39, None),
    ("down", "ArrowDown", "ArrowDown", 40, None),
    ("home", "Home", "Home", 36, None),
    ("end", "End", "End", 35, None),
    ("pageup", "PageUp", "PageUp", 33, None),
    ("pagedown", "PageDown", "PageDown", 34, None),
    ("shift", "Shift", "ShiftLeft", 16, None),
    ("control", "Control", "ControlLeft", 17, None),
    ("alt", "Alt", "AltLeft", 18, None),
    ("platform", "Meta", "MetaLeft", 91, None),
];

/// Where the key of a character is on a U.S. keyboard, and Windows' number for it; nowhere for one that isn't on it.
fn place(name: &str) -> (String, u16) {
    let mut chars = name.chars();
    let (Some(c), None) = (chars.next(), chars.next()) else {
        // F1 to F12, by name.
        let number = name.strip_prefix('f').and_then(|n| n.parse::<u16>().ok());
        return match number {
            Some(n @ 1..=12) => (name.to_uppercase(), 111 + n),
            _ => (String::new(), 0),
        };
    };
    let upper = c.to_ascii_uppercase();
    match c {
        'a'..='z' | 'A'..='Z' => (format!("Key{upper}"), upper as u16),
        '0'..='9' => (format!("Digit{c}"), c as u16),
        _ => {
            let sign = SIGNS.iter().find(|(sign, ..)| *sign == c);
            sign.map_or((String::new(), 0), |(_, code, n)| ((*code).into(), *n))
        }
    }
}

const SIGNS: [(char, &str, u16); 11] = [
    ('-', "Minus", 189),
    ('=', "Equal", 187),
    ('[', "BracketLeft", 219),
    (']', "BracketRight", 221),
    ('\\', "Backslash", 220),
    (';', "Semicolon", 186),
    ('\'', "Quote", 222),
    ('`', "Backquote", 192),
    (',', "Comma", 188),
    ('.', "Period", 190),
    ('/', "Slash", 191),
];

/// What macOS does in a field for a key held with others.
fn command(name: &str, held: Mods) -> Option<String> {
    let keys = (held.cmd, held.ctrl, held.alt);
    let (does, selects) = match (keys, name) {
        ((true, false, false), "a") => ("selectAll", false),
        ((true, false, false), "z") if held.shift => ("redo", false),
        ((true, false, false), "z") => ("undo", false),
        ((true, false, false), "left") => ("moveToLeftEndOfLine", true),
        ((true, false, false), "right") => ("moveToRightEndOfLine", true),
        ((true, false, false), "up") => ("moveToBeginningOfDocument", true),
        ((true, false, false), "down") => ("moveToEndOfDocument", true),
        ((true, false, false), "backspace") => ("deleteToBeginningOfLine", false),
        ((false, false, true), "left") => ("moveWordLeft", true),
        ((false, false, true), "right") => ("moveWordRight", true),
        ((false, false, true), "up") => ("moveToBeginningOfParagraph", true),
        ((false, false, true), "down") => ("moveToEndOfParagraph", true),
        ((false, false, true), "backspace") => ("deleteWordBackward", false),
        ((false, false, true), "delete") => ("deleteWordForward", false),
        ((false, true, false), "a") => ("moveToBeginningOfParagraph", true),
        ((false, true, false), "e") => ("moveToEndOfParagraph", true),
        ((false, true, false), "k") => ("deleteToEndOfParagraph", false),
        ((false, true, false), "d") => ("deleteForward", false),
        ((false, true, false), "h") => ("deleteBackward", false),
        ((false, true, false), "f") => ("moveForward", true),
        ((false, true, false), "b") => ("moveBackward", true),
        ((false, true, false), "n") => ("moveDown", true),
        ((false, true, false), "p") => ("moveUp", true),
        _ => return None,
    };
    let selecting = if selects && held.shift {
        "AndModifySelection"
    } else {
        ""
    };
    Some(format!("{does}{selecting}"))
}

#[cfg(test)]
#[path = "input_tests.rs"]
mod tests;
