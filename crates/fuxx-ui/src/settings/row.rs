//! What a feature says about one of its settings, for the settings page and the ⌘K palette (Arch 3d): its texts, how it
//! is found, and its switch or choice. Constants, written beside the settings they are about. Must not: draw, or write
//! the settings file (the app does both).

use fuxx_base::config::{choice_values, switch_values};
use gpui::App;

/// One setting on the page.
#[derive(Clone, Copy)]
pub struct SettingRow {
    /// The settings-file key it writes, and the first word the palette finds it by.
    pub key: &'static str,
    pub label: &'static str,
    /// The short line under its name.
    pub explanation: &'static str,
    /// Its name in the palette, where it stands without its section; its label when that reads alone.
    pub palette_name: &'static str,
    /// More words the palette finds it by.
    pub words: &'static [&'static str],
    pub control: RowControl,
}

/// How it is set. Its options are numbered: a switch's are `OFF` and `ON`, a choice's are in the page's order.
#[derive(Clone, Copy)]
pub enum RowControl {
    Switch(Switch),
    Choice(&'static dyn Choice),
}

pub const OFF: usize = 0;
pub const ON: usize = 1;

/// An on / off setting.
#[derive(Clone, Copy)]
pub struct Switch {
    /// Whether it is on now.
    pub on: fn(&App) -> bool,
    /// Whether it can be turned; it shows off while it can't.
    pub enabled: fn(&App) -> bool,
    /// What to write for on and off: nothing for the default, so the line goes.
    pub lines: fn(bool) -> Vec<String>,
    /// It was turned by hand: what else happens at once.
    pub turned: fn(bool, &mut App),
}

/// A setting with a few named options (`Options` is one).
pub trait Choice: Sync {
    fn labels(&self) -> Vec<&'static str>;
    /// The option in use.
    fn current(&self, cx: &App) -> usize;
    fn lines(&self, option: usize) -> Vec<String>;
}

/// The options of a `T`.
pub struct Options<T: 'static> {
    /// In the page's order.
    pub all: &'static [T],
    pub label: fn(T) -> &'static str,
    /// As the settings file has it.
    pub value: fn(T) -> &'static str,
    pub now: fn(&App) -> T,
    /// Written for the default too, not left as no line.
    pub always_written: bool,
}

impl<T: Copy + PartialEq + Default + Sync> Choice for Options<T> {
    fn labels(&self) -> Vec<&'static str> {
        self.all
            .iter()
            .map(|&option| (self.label)(option))
            .collect()
    }

    fn current(&self, cx: &App) -> usize {
        let now = (self.now)(cx);
        self.all.iter().position(|&o| o == now).unwrap_or(0)
    }

    fn lines(&self, option: usize) -> Vec<String> {
        let option = self.all[option];
        if self.always_written {
            return vec![(self.value)(option).to_string()];
        }
        choice_values(option, T::default(), self.value)
    }
}

impl SettingRow {
    const fn new(
        key: &'static str,
        label: &'static str,
        explanation: &'static str,
        control: RowControl,
    ) -> Self {
        Self {
            key,
            label,
            explanation,
            palette_name: label,
            words: &[],
            control,
        }
    }

    /// A switch that is on by default.
    pub const fn switch(
        key: &'static str,
        label: &'static str,
        explanation: &'static str,
        on: fn(&App) -> bool,
    ) -> Self {
        let switch = Switch {
            on,
            enabled: |_| true,
            lines: |on| switch_values(on, true),
            turned: |_, _| {},
        };
        Self::new(key, label, explanation, RowControl::Switch(switch))
    }

    pub const fn choice(
        key: &'static str,
        label: &'static str,
        explanation: &'static str,
        options: &'static dyn Choice,
    ) -> Self {
        Self::new(key, label, explanation, RowControl::Choice(options))
    }

    /// Named so in the palette.
    pub const fn named(mut self, name: &'static str) -> Self {
        self.palette_name = name;
        self
    }

    /// Found by these words too.
    pub const fn found_by(mut self, words: &'static [&'static str]) -> Self {
        self.words = words;
        self
    }

    /// What to write for each of its options (`OFF`, `ON`, or a choice's).
    pub fn lines(&self, option: usize) -> Vec<String> {
        match self.control {
            RowControl::Switch(switch) => (switch.lines)(option == ON),
            RowControl::Choice(choice) => choice.lines(option),
        }
    }

    /// The option in use.
    pub fn current(&self, cx: &App) -> usize {
        match self.control {
            RowControl::Switch(switch) if (switch.on)(cx) => ON,
            RowControl::Switch(_) => OFF,
            RowControl::Choice(choice) => choice.current(cx),
        }
    }

    /// Whether it can be set now.
    pub fn can_change(&self, cx: &App) -> bool {
        match self.control {
            RowControl::Switch(switch) => (switch.enabled)(cx),
            RowControl::Choice(_) => true,
        }
    }

    /// The option the page shows: a switch that can't be turned shows off, its own line kept.
    pub fn shown(&self, cx: &App) -> usize {
        if self.can_change(cx) {
            self.current(cx)
        } else {
            OFF
        }
    }
}

impl RowControl {
    /// The switch it must be: a row is a constant, so asking it of a choice doesn't build.
    const fn switch(&mut self) -> &mut Switch {
        match self {
            Self::Switch(switch) => switch,
            Self::Choice(_) => panic!("only a switch can be told this"),
        }
    }
}

/// For switches alone.
impl SettingRow {
    /// Off by default: only on is written.
    pub const fn off_by_default(self) -> Self {
        self.writing(|on| switch_values(on, false))
    }

    /// Writes these lines for on and off.
    pub const fn writing(mut self, lines: fn(bool) -> Vec<String>) -> Self {
        self.control.switch().lines = lines;
        self
    }

    /// Can be turned only while `enabled`.
    pub const fn needs(mut self, enabled: fn(&App) -> bool) -> Self {
        self.control.switch().enabled = enabled;
        self
    }

    /// Does this too when turned by hand.
    pub const fn then(mut self, turned: fn(bool, &mut App)) -> Self {
        self.control.switch().turned = turned;
        self
    }
}
