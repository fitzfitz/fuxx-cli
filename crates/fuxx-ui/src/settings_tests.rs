use std::cell::Cell;
use std::rc::Rc;

use fuxx_base::config::Entry;
use gpui::TestAppContext;

use super::*;
use crate::components::cursor_prefs::{CursorPrefs, CursorShapeSetting};
use crate::components::festive::Festive;
use crate::platform::reduce_motion::Motion;
use crate::platform::sounds::SoundPrefs;
use crate::theme::{ActiveTheme, builtin_theme, resolve};

fn latte() -> Theme {
    resolve(
        &fuxx_base::config::parse("theme = Catppuccin Latte"),
        true,
        &|n| builtin_theme(n).map(str::to_string),
    )
}

#[test]
fn installing_sets_every_kit_global() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        let cursor = CursorPrefs {
            shape: CursorShapeSetting::Block,
            glow: false,
        };
        KitPrefs {
            festive: Festive(false),
            cursor,
            ..KitPrefs::new(latte())
        }
        .install(cx);
        assert_eq!(*cx.theme(), latte());
        assert_eq!(cx.try_global::<Festive>(), Some(&Festive(false)));
        assert_eq!(CursorPrefs::get(cx), cursor);
    });
}

/// A settings reload that changes nothing the kit owns wakes none of its observers.
#[test]
fn installing_the_same_prefs_is_quiet() {
    let cx = TestAppContext::single();
    let calls = Rc::new(Cell::new(0));
    let seen = calls.clone();
    let _watch = cx.update(|cx| {
        KitPrefs::new(latte()).install(cx);
        cx.observe_global::<Festive>(move |_| seen.set(seen.get() + 1))
    });
    cx.update(|cx| KitPrefs::new(latte()).install(cx));
    assert_eq!(calls.get(), 0);
    cx.update(|cx| {
        KitPrefs {
            festive: Festive(false),
            ..KitPrefs::new(latte())
        }
        .install(cx)
    });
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
                glow: true
            }
        );
    });
}

/// What is in use reads back as one `KitPrefs`: change one setting, install the rest unchanged.
#[test]
fn the_prefs_in_use_read_back() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        let set = KitPrefs {
            festive: Festive(false),
            ..KitPrefs::new(latte())
        };
        set.clone().install(cx);
        assert_eq!(KitPrefs::current(cx), set);
    });
}

fn entry(key: &str, value: &str) -> Entry {
    Entry {
        key: key.to_string(),
        value: value.to_string(),
    }
}

/// The kit reads its own keys, by the names the settings file has always used.
#[test]
fn the_kit_reads_its_keys() {
    let entries = [
        entry("animations", "off"),
        entry("sound-enter-on", "off"),
        entry("sound-ctrl-c", "~/a.wav"),
        entry("cursor-style", "block"),
        entry("cursor-glow", "off"),
        entry("festive", "off"),
    ];
    let (kit, warnings) = KitPrefs::from_entries(&entries, latte());
    assert_eq!(warnings, Vec::<String>::new());
    assert_eq!(kit.theme, latte());
    assert_eq!(kit.motion, Motion { animations: false });
    assert_eq!(kit.sounds.on, [false, true, true]);
    assert_eq!(
        kit.sounds.links,
        ["".to_string(), "~/a.wav".into(), "".into()]
    );
    assert_eq!(
        kit.cursor,
        CursorPrefs {
            shape: CursorShapeSetting::Block,
            glow: false
        }
    );
    assert_eq!(kit.festive, Festive(false));
}

/// No lines: every kit setting at its default, the same as the globals before the app sets them.
#[test]
fn missing_keys_keep_the_defaults() {
    let (kit, warnings) = KitPrefs::from_entries(&[], Theme::default());
    assert!(warnings.is_empty());
    assert_eq!(kit, KitPrefs::default());
    assert_eq!(kit.motion, Motion { animations: true });
    assert_eq!(kit.sounds.on, [true; 3]);
    assert!(kit.festive.0 && kit.cursor.glow);
}

/// A value the kit can't read is a warning (in the kit's module order), and the setting keeps what
/// it was.
#[test]
fn the_kit_warns_on_junk() {
    let (kit, warnings) = KitPrefs::from_entries(
        &[entry("animations", "slow"), entry("cursor-style", "beam")],
        Theme::default(),
    );
    assert!(kit.motion.animations);
    assert_eq!(kit.cursor.shape, CursorShapeSetting::Bar);
    assert_eq!(
        warnings,
        [
            "cursor-style \"beam\": expected bar, underline, hollow or block",
            "animations \"slow\": expected on or off",
        ]
    );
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
