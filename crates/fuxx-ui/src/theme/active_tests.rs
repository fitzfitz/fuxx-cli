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

/// Setting the theme in use again is no change: no observer runs, no window redraws.
#[test]
fn setting_the_same_theme_is_quiet() {
    let cx = TestAppContext::single();
    let calls = Rc::new(Cell::new(0));
    let seen = calls.clone();
    let _watch = cx.update(|cx| {
        set_theme(cx, light());
        cx.observe_global::<GlobalTheme>(move |_| seen.set(seen.get() + 1))
    });
    cx.update(|cx| set_theme(cx, light()));
    assert_eq!(calls.get(), 0);
}

/// A view that reads `cx.theme()` and observes nothing still draws the new theme.
struct Drawn(Rc<Cell<u32>>);

impl gpui::Render for Drawn {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        self.0.set(self.0.get() + 1);
        gpui::div()
    }
}

#[test]
fn changing_the_theme_redraws_every_window() {
    let mut cx = TestAppContext::single();
    let draws = Rc::new(Cell::new(0));
    let counted = draws.clone();
    let (_view, cx) = cx.add_window_view(move |_, _| Drawn(counted));
    cx.run_until_parked();
    let before = draws.get();
    cx.update(|_, cx| set_theme(cx, light()));
    cx.run_until_parked();
    assert!(draws.get() > before, "drawn {before} then {}", draws.get());
}
