//! The cursor settings' choices: its shape and its fun, each as the settings file writes it and as Preferences shows
//! it. Read them through `cursor_prefs`. Must not: read the settings file or draw.

/// The `cursor-style` setting: the shape fuxx draws when no program has chosen one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CursorShapeSetting {
    #[default]
    Bar,
    Underline,
    Hollow,
    Block,
}

impl CursorShapeSetting {
    /// In Preferences' order.
    pub const ALL: [CursorShapeSetting; 4] = [
        CursorShapeSetting::Bar,
        CursorShapeSetting::Underline,
        CursorShapeSetting::Hollow,
        CursorShapeSetting::Block,
    ];

    /// As written in the settings file.
    pub fn value(self) -> &'static str {
        match self {
            CursorShapeSetting::Bar => "bar",
            CursorShapeSetting::Underline => "underline",
            CursorShapeSetting::Hollow => "hollow",
            CursorShapeSetting::Block => "block",
        }
    }

    /// As Preferences shows it.
    pub fn label(self) -> &'static str {
        match self {
            CursorShapeSetting::Bar => "Bar",
            CursorShapeSetting::Underline => "Underline",
            CursorShapeSetting::Hollow => "Hollow",
            CursorShapeSetting::Block => "Block",
        }
    }
}

/// The `cursor-fun` setting: an optional effect on the cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CursorFun {
    #[default]
    Off,
    Trail,
    Sparks,
}

impl CursorFun {
    /// In Preferences' order.
    pub const ALL: [CursorFun; 3] = [CursorFun::Off, CursorFun::Trail, CursorFun::Sparks];

    /// As written in the settings file.
    pub fn value(self) -> &'static str {
        match self {
            CursorFun::Off => "off",
            CursorFun::Trail => "trail",
            CursorFun::Sparks => "sparks",
        }
    }

    /// As Preferences shows it.
    pub fn label(self) -> &'static str {
        match self {
            CursorFun::Off => "Off",
            CursorFun::Trail => "Trail",
            CursorFun::Sparks => "Sparks",
        }
    }
}
