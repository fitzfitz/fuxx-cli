use std::cell::Cell;
use std::panic::AssertUnwindSafe;
use std::rc::Rc;

use gpui::TestAppContext;

use super::row::{Options, SettingRow};
use super::*;
use crate::components::cursor_prefs::{CursorFun, CursorShapeSetting};

fn entry(key: &str, value: &str) -> Entry {
    Entry {
        key: key.to_string(),
        value: value.to_string(),
    }
}

/// What `cx` has of a kit setting after `entries` are loaded.
fn load(entries: &[Entry], cx: &mut App) -> bool {
    kit_settings().read(entries).install(cx)
}

const LETTERS: Options<bool> = Options {
    all: &[false, true],
    label: |_| "",
    value: |_| "",
    now: |_| false,
    always_written: false,
};

/// Written as a constant, as rows are, it doesn't build: what a choice can't do is never dropped in silence.
#[test]
fn only_a_switch_takes_a_switch_s_words() {
    type Built = fn(SettingRow) -> SettingRow;
    let words: [Built; 4] = [
        |row| row.off_by_default(),
        |row| row.writing(|_| vec![]),
        |row| row.needs(|_| true),
        |row| row.then(|_, _| {}),
    ];
    for word in words {
        word(SettingRow::switch("k", "K", "", |_| true));
        let choice = SettingRow::choice("k", "K", "", &LETTERS);
        assert!(std::panic::catch_unwind(AssertUnwindSafe(|| word(choice))).is_err());
    }
}

#[test]
fn installing_sets_every_kit_global() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        assert!(load(
            &[
                entry("festive", "off"),
                entry("cursor-style", "block"),
                entry("cursor-glow", "off"),
            ],
            cx
        ));
        assert_eq!(cx.try_global::<Festive>(), Some(&Festive(false)));
        assert_eq!(
            CursorPrefs::get(cx),
            CursorPrefs {
                shape: CursorShapeSetting::Block,
                glow: false,
                ..CursorPrefs::default()
            }
        );
        assert!(cx.has_global::<Motion>() && cx.has_global::<SoundPrefs>());
    });
}

/// A settings reload that changes nothing the kit owns wakes none of its observers.
#[test]
fn installing_the_same_prefs_is_quiet() {
    let cx = TestAppContext::single();
    let calls = Rc::new(Cell::new(0));
    let seen = calls.clone();
    let _watch = cx.update(|cx| {
        load(&[], cx);
        cx.observe_global::<Festive>(move |_| seen.set(seen.get() + 1))
    });
    cx.update(|cx| load(&[], cx));
    assert_eq!(calls.get(), 0);
    cx.update(|cx| load(&[entry("festive", "off")], cx));
    assert_eq!(calls.get(), 1);
}

/// Until the app sets them, the cursor is a glowing bar (the settings file's defaults).
#[test]
fn the_cursor_starts_as_a_glowing_bar() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        assert_eq!(
            CursorPrefs::get(cx),
            CursorPrefs {
                shape: CursorShapeSetting::Bar,
                glow: true,
                glide: true,
                follows_status: true,
                fun: CursorFun::Off,
            }
        );
    });
}

/// The kit reads its own keys, by the names the settings file has always used.
#[test]
fn the_kit_reads_its_keys() {
    let entries = [
        entry("animations", "off"),
        entry("sound-enter-on", "off"),
        entry("sound-ctrl-c", ""),
        entry("cursor-style", "block"),
        entry("cursor-glow", "off"),
        entry("festive", "off"),
    ];
    let loaded = kit_settings().read(&entries);
    assert_eq!(loaded.warnings(), Vec::<String>::new());
    let cx = TestAppContext::single();
    cx.update(|cx| {
        loaded.install(cx);
        assert_eq!(Motion::get(cx), Motion { animations: false });
        assert_eq!(SoundPrefs::get(cx).on, [false, true, true]);
        let cursor = CursorPrefs::get(cx);
        assert!(cursor.shape == CursorShapeSetting::Block && !cursor.glow);
        assert_eq!(Festive::get(cx), Festive(false));
    });
}

/// No lines: every kit setting at its default, the same as the globals before the app sets them.
#[test]
fn missing_keys_keep_the_defaults() {
    assert!(kit_settings().read(&[]).warnings().is_empty());
    assert_eq!(Festive::from_entries(&[]).0, Festive::default());
    assert_eq!(CursorPrefs::from_entries(&[]).0, CursorPrefs::default());
    assert_eq!(Motion::from_entries(&[]).0, Motion { animations: true });
    assert_eq!(SoundPrefs::from_entries(&[]).0, SoundPrefs::default());
    assert_eq!(SoundPrefs::default().on, [true; 3]);
}

/// A value the kit can't read is a warning (in the kit's module order), and the setting keeps what
/// it was.
#[test]
fn the_kit_warns_on_junk() {
    let loaded = kit_settings().read(&[entry("animations", "slow"), entry("cursor-style", "beam")]);
    assert_eq!(
        loaded.warnings(),
        [
            "cursor-style \"beam\": expected bar, underline, hollow or block",
            "animations \"slow\": expected on or off",
        ]
    );
    let cx = TestAppContext::single();
    cx.update(|cx| {
        loaded.install(cx);
        assert!(Motion::get(cx).animations);
        assert_eq!(CursorPrefs::get(cx).shape, CursorShapeSetting::Bar);
    });
}

// Two settings of an app, for the list's own rules.

#[derive(Clone, Debug, Default, PartialEq)]
struct Width(String);
impl Global for Width {}
impl Setting for Width {
    const KEYS: &'static [&'static str] = &["width"];
    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (value, warnings) = last(entries, "width");
        (Self(value), warnings)
    }
    fn applied(&self, cx: &mut App) {
        let height = Height::get(cx).0.clone();
        cx.default_global::<Told>()
            .0
            .push(format!("width {} beside {height}", self.0));
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Height(String);
impl Global for Height {}
impl Setting for Height {
    const KEYS: &'static [&'static str] = &["height"];
    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>) {
        let (value, warnings) = last(entries, "height");
        (Self(value), warnings)
    }
}

/// What `Width::applied` told.
#[derive(Default)]
struct Told(Vec<String>);
impl Global for Told {}

/// `key`'s last value; a "?" is one it can't read.
fn last(entries: &[Entry], key: &str) -> (String, Vec<String>) {
    let value = entries.iter().rev().find(|e| e.key == key);
    let value = value.map(|e| e.value.clone()).unwrap_or_default();
    let warnings = (value == "?").then(|| format!("{key} is a puzzle"));
    (value, warnings.into_iter().collect())
}

fn two() -> SettingsList {
    SettingsList::new().with::<Width>().with::<Height>()
}

#[test]
fn a_list_reads_each_setting_and_its_warnings() {
    assert_eq!(two().keys(), ["width", "height"]);
    let loaded = two().read(&[entry("height", "?"), entry("width", "?")]);
    assert_eq!(
        loaded.warnings(),
        ["width is a puzzle", "height is a puzzle"]
    );
    let all = two().extend(kit_settings()).keys();
    assert_eq!(all[..3], ["width", "height", "festive"]);
}

#[test]
fn loading_the_same_lines_twice_sets_nothing() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        let lines = [entry("width", "3")];
        assert!(two().read(&lines).install(cx), "the first load sets them");
        assert!(!two().read(&lines).install(cx));
        assert_eq!(cx.global::<Told>().0.len(), 1, "applied once");
    });
}

#[test]
fn only_what_changed_is_set() {
    let cx = TestAppContext::single();
    let calls = Rc::new(Cell::new((0, 0)));
    let (w, h) = (calls.clone(), calls.clone());
    let _watches = cx.update(|cx| {
        two().read(&[]).install(cx);
        [
            cx.observe_global::<Width>(move |_| w.set((w.get().0 + 1, w.get().1))),
            cx.observe_global::<Height>(move |_| h.set((h.get().0, h.get().1 + 1))),
        ]
    });
    cx.update(|cx| assert!(two().read(&[entry("height", "4")]).install(cx)));
    assert_eq!(calls.get(), (0, 1));
}

#[test]
fn applied_runs_after_all_are_set() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        two()
            .read(&[entry("width", "3"), entry("height", "4")])
            .install(cx);
        assert_eq!(cx.global::<Told>().0, ["width 3 beside 4"]);
    });
}

#[test]
fn a_change_goes_up_by_one() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        changed(cx);
        changed(cx);
        assert_eq!(*cx.global::<SettingsRevision>(), SettingsRevision(2));
    });
}

#[test]
fn no_key_is_read_twice() {
    let mut keys = kit_settings().keys();
    keys.sort_unstable();
    let all = keys.len();
    keys.dedup();
    assert_eq!(keys.len(), all);
}

/// `SoundPrefs::from_entries`'s switches, as the old reader returned them.
fn sound_on(entries: &[Entry]) -> ([bool; 3], Vec<String>) {
    let (prefs, warnings) = SoundPrefs::from_entries(entries);
    (prefs.on, warnings)
}

/// `Motion::from_entries`, as the old reader returned it.
fn animations(entries: &[Entry]) -> (bool, Vec<String>) {
    let (motion, warnings) = Motion::from_entries(entries);
    (motion.animations, warnings)
}

fn s(value: &str) -> Entry {
    entry("scripting", value)
}

fn a(value: &str) -> Entry {
    Entry {
        key: "animations".into(),
        value: value.into(),
    }
}

#[test]
fn each_key_s_sound_is_on_unless_switched_off() {
    let e = |key: &str, value: &str| Entry {
        key: key.into(),
        value: value.into(),
    };
    assert_eq!(SoundPrefs::from_entries(&[]).0.on, [true, true, true]);
    let (on, warnings) = sound_on(&[e("sound-enter-on", "off"), e("sound-ctrl-c-on", "loud")]);
    assert_eq!(on, [false, true, true]);
    assert_eq!(warnings.len(), 1, "a junk value warns");
    // M11x: the banner's sound, switched off by its own key.
    let (on, _) = sound_on(&[e("sound-banner-on", "off")]);
    assert_eq!(on, [true, true, false]);
}

#[test]
fn each_key_s_sound_is_its_last_line_and_a_blank_one_clears_it() {
    let e = |key: &str, value: &str| Entry {
        key: key.into(),
        value: value.into(),
    };
    assert_eq!(links(&[]), [String::new(), String::new(), String::new()]);
    assert_eq!(
        links(&[
            e("sound-enter", "~/a.wav"),
            e("sound-ctrl-c", "https://x.io/b.mp3"),
            e("sound-enter", "/System/Library/Sounds/Tink.aiff"),
        ]),
        [
            "/System/Library/Sounds/Tink.aiff".to_string(),
            "https://x.io/b.mp3".to_string(),
            String::new()
        ]
    );
    assert_eq!(
        links(&[e("sound-enter", "~/a.wav"), e("sound-enter", "")]),
        [String::new(), String::new(), String::new()]
    );
    // M11x: the banner's link is the third.
    assert_eq!(links(&[e("sound-banner", "~/c.wav")])[2], "~/c.wav");
}

#[test]
fn animations_setting_parses() {
    assert_eq!(animations(&[]), (true, vec![]));
    assert_eq!(animations(&[a(" OFF ")]), (false, vec![]));
    assert_eq!(animations(&[a("off"), a("On")]), (true, vec![]));
    let (on, warnings) = animations(&[a("off"), a("sometimes")]);
    assert!(!on); // the bad value leaves the previous one in place
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("sometimes") && warnings[0].contains("animations"));
    // An empty value resets to the default (on).
    assert_eq!(animations(&[a("off"), a("")]), (true, vec![]));
    // Other keys are ignored.
    assert_eq!(animations(&[s("off")]), (true, vec![]));
}

/// Festive snow (a chore after M11ba): on unless turned off.
#[test]
fn festive_reads() {
    let festive = |v: &str| Festive::from_entries(&[entry("festive", v)]);
    assert_eq!(Festive::from_entries(&[]), (Festive(true), vec![]));
    assert_eq!(festive("off"), (Festive(false), vec![]));
    assert_eq!(festive("on"), (Festive(true), vec![]));
    let (on, warnings) = festive("maybe");
    assert!(on.0);
    assert_eq!(
        warnings,
        vec!["festive \"maybe\": expected on or off".to_string()]
    );
}

/// `SoundPrefs::from_entries`'s links.
fn links(entries: &[Entry]) -> [String; 3] {
    SoundPrefs::from_entries(entries).0.links
}

#[test]
fn the_cursor_reads_its_shape_and_glow() {
    let style = |v: &str| {
        CursorPrefs::from_entries(&[entry("cursor-style", v)])
            .0
            .shape
    };
    assert_eq!(style("bar"), CursorShapeSetting::Bar);
    assert_eq!(style("underline"), CursorShapeSetting::Underline);
    assert_eq!(style(" Hollow "), CursorShapeSetting::Hollow);
    assert_eq!(style("BLOCK"), CursorShapeSetting::Block);
    let glow = |v: &str| CursorPrefs::from_entries(&[entry("cursor-glow", v)]);
    assert!(!glow("off").0.glow);
    // An empty value resets to the default; the last valid line wins.
    let both = [entry("cursor-style", "block"), entry("cursor-style", "")];
    assert_eq!(
        CursorPrefs::from_entries(&both).0.shape,
        CursorShapeSetting::Bar
    );
    let kept = [entry("cursor-style", "block"), entry("cursor-style", "x")];
    assert_eq!(
        CursorPrefs::from_entries(&kept).0.shape,
        CursorShapeSetting::Block
    );
    let (dim, warnings) = glow("dim");
    assert!(dim.glow);
    assert_eq!(warnings, ["cursor-glow \"dim\": expected on or off"]);
}

#[test]
fn cursor_shapes_name_their_settings_values() {
    assert_eq!(
        CursorShapeSetting::ALL.map(CursorShapeSetting::value),
        ["bar", "underline", "hollow", "block"]
    );
    assert_eq!(
        CursorShapeSetting::ALL.map(CursorShapeSetting::label),
        ["Bar", "Underline", "Hollow", "Block"]
    );
    assert_eq!(CursorShapeSetting::default(), CursorShapeSetting::Bar);
}

#[test]
fn cursor_settings_default_to_a_breathing_gliding_bar_in_the_status_colour() {
    let (cursor, warnings) = CursorPrefs::from_entries(&[]);
    assert!(cursor.glide && cursor.follows_status && warnings.is_empty());
    assert_eq!(cursor.fun, CursorFun::Off);
}

#[test]
fn cursor_settings_read_each_value() {
    let read = |entries: &[Entry]| CursorPrefs::from_entries(entries).0;
    assert!(!read(&[entry("cursor-glide", "off")]).glide);
    let theme = entry("cursor-color", "theme");
    assert!(!read(std::slice::from_ref(&theme)).follows_status);
    assert!(read(&[theme, entry("cursor-color", "status")]).follows_status);
    let fun = |v: &str| read(&[entry("cursor-fun", v)]).fun;
    assert_eq!(fun("off"), CursorFun::Off);
    assert_eq!(fun("trail"), CursorFun::Trail);
    assert_eq!(fun("Sparks"), CursorFun::Sparks);
    // Other keys are ignored.
    assert_eq!(read(&[entry("cursor-style", "trail")]).fun, CursorFun::Off);
}

#[test]
fn cursor_settings_warn_on_junk_and_keep_the_previous_value() {
    for (key, value, warning) in [
        (
            "cursor-glide",
            "fast",
            "cursor-glide \"fast\": expected on or off",
        ),
        (
            "cursor-color",
            "red",
            "cursor-color \"red\": expected status or theme",
        ),
        (
            "cursor-fun",
            "confetti",
            "cursor-fun \"confetti\": expected off, trail or sparks",
        ),
    ] {
        let (cursor, warnings) = CursorPrefs::from_entries(&[entry(key, value)]);
        assert_eq!(cursor, CursorPrefs::default());
        assert_eq!(warnings, [warning]);
    }
}

#[test]
fn cursor_choices_name_their_settings_values() {
    assert_eq!(
        CursorFun::ALL.map(CursorFun::value),
        ["off", "trail", "sparks"]
    );
    assert_eq!(
        CursorFun::ALL.map(CursorFun::label),
        ["Off", "Trail", "Sparks"]
    );
    assert_eq!(CursorFun::default(), CursorFun::Off);
}
