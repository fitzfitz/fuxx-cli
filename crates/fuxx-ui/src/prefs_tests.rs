use std::cell::Cell;
use std::rc::Rc;

use gpui::TestAppContext;

use super::*;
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
        KitPrefs {
            festive: Festive(false),
            ..KitPrefs::new(latte())
        }
        .install(cx);
        assert_eq!(*cx.theme(), latte());
        assert_eq!(cx.try_global::<Festive>(), Some(&Festive(false)));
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
