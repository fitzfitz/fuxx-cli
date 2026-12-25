use std::cell::Cell;
use std::rc::Rc;

use gpui::TestAppContext;

use super::*;
use crate::components::cursor_prefs::{CursorPrefs, CursorShapeSetting};
use crate::components::festive::Festive;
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
        set.install(cx);
        assert_eq!(KitPrefs::current(cx), set);
    });
}
