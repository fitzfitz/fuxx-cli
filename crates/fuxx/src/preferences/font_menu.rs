//! The font: its dropdown and the list under it.

use fuxx_ui::components::select::{Select, SelectLook, SelectRow, select};
use gpui::{Context, Div, SharedString, Stateful};

use super::choices::DEFAULT_CHOICE;
use super::rows::SIZE_ROW;
use super::{Menu, PreferencesView};
use crate::settings_file::apply;
use fuxx_ui::theme::UiColors;
use fuxx_ui::typeface::Typeface;

/// How the page's dropdowns look.
pub(super) const LOOK: SelectLook = SelectLook {
    width: 200.0,
    height: SIZE_ROW + 2.0,
    radius: 9.0,
    pad: 12.0,
    text: 13.0,
    field: false,
    list_width: 260.0,
};

impl PreferencesView {
    /// `menu`'s list opens or closes.
    pub(super) fn unfold(&mut self, menu: Menu, open: bool, cx: &mut Context<Self>) {
        self.menu = open.then_some(menu);
        cx.notify();
    }

    pub(super) fn current_font(&self, a: &Typeface) -> String {
        current_font(&a.settings.families, &self.installed)
            .unwrap_or(DEFAULT_CHOICE)
            .to_string()
    }

    /// The family a font choice is drawn in (`Default`: the one it stands for).
    pub(super) fn family_of(&self, name: &str) -> SharedString {
        if name == DEFAULT_CHOICE {
            self.default_family.clone()
        } else {
            SharedString::from(name.to_string())
        }
    }

    /// The font: a pill with the font in use (in its face); a click opens the list under it, Default first, each name in
    /// its own face.
    pub(super) fn font_dropdown(&self, ui: UiColors, cx: &Context<Self>) -> Stateful<Div> {
        let current = self.current_font(Typeface::get(cx));
        let row = |name: &str| SelectRow {
            label: name.to_string().into(),
            face: Some(self.family_of(name)),
        };
        let rows = || {
            let chosen = |name: &str| name.eq_ignore_ascii_case(&current);
            let all = self.fonts.iter();
            all.map(|name| (row(name), chosen(name))).collect()
        };
        let font = Select {
            id: "font-dropdown",
            chosen: row(&current),
            open: self.menu == Some(Menu::Font),
            look: LOOK,
        };
        let unfold = cx.listener(|this, open: &bool, _, cx| {
            this.unfold(Menu::Font, *open, cx);
        });
        let pick = cx.listener(|this, at: &usize, _, cx| {
            this.unfold(Menu::Font, false, cx);
            let Some(name) = this.fonts.get(*at) else {
                return;
            };
            let values = match name.as_str() {
                DEFAULT_CHOICE => vec![],
                name => vec![name.to_string()],
            };
            apply(cx, "font-family", &values);
        });
        select(font, ui, rows, unfold, pick)
    }
}

/// The font family in use: the first configured one that is installed (as `typeface::gpui_font`
/// picks it), or `None` for the default.
pub(super) fn current_font<'a>(families: &'a [String], installed: &[String]) -> Option<&'a str> {
    families
        .iter()
        .find(|f| installed.contains(f))
        .map(String::as_str)
}
