use std::cell::Cell;
use std::rc::Rc;

use gpui::TestAppContext;

use fuxx_base::config::parse;

use super::*;
use crate::theme::{builtin_theme, resolve};

fn light() -> Theme {
    resolve(&parse("theme = Catppuccin Latte"), true, &|n| {
        builtin_theme(n).map(str::to_string)
    })
}

#[test]
fn the_theme_set_is_the_theme_read() {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        set_theme(cx, light());
        assert_eq!(*cx.theme(), light());
        assert!(!cx.theme().is_dark());
    });
}

/// Every view that draws with the theme observes it: each change reaches them once.
#[test]
fn changing_the_theme_reaches_observers() {
    let cx = TestAppContext::single();
    let calls = Rc::new(Cell::new(0));
    let seen = calls.clone();
    let _watch = cx.update(|cx| {
        set_theme(cx, Theme::default());
        cx.observe_global::<GlobalTheme>(move |_| seen.set(seen.get() + 1))
    });
    cx.update(|cx| set_theme(cx, light()));
    cx.update(|cx| set_theme(cx, Theme::default()));
    assert_eq!(calls.get(), 2);
}
