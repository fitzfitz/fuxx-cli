//! File and folder logos (the icons chore, 2026-12-04): each file and folder fuxx names shows its
//! kind's full-colour logo from the Material icon set (`assets/icons/material/NOTICE.md`), drawn
//! as an image like the agents' marks (`logos::svg_image`). The one door: `logo_for` (a name's
//! logo), `svg_name` (its light variant on a light theme), `file_logo` (drawn).

mod assets;
mod table;

#[cfg(test)]
mod tests;

use gpui::{AnyElement, App, Hsla, img, prelude::*, px};

use crate::icons::{Icon, icon};

/// A logo of the set, by its Material name (`rust`, `folder-src-open`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileLogo(pub &'static str);

/// What a name is: a file, or a folder shown open or closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    File,
    Folder { open: bool },
}

/// `name`'s logo (any case): a file's by its whole name, else its longest known extension, else
/// the plain page; a folder's by its name (never an extension), else the plain folder; open or
/// closed.
pub fn logo_for(name: &str, entry: Entry) -> FileLogo {
    match entry {
        Entry::File => FileLogo(table::file(name).unwrap_or("file")),
        Entry::Folder { open } => {
            let closed = table::folder(name).unwrap_or("folder-base");
            let open = open.then(|| assets::with_suffix(closed, "-open")).flatten();
            FileLogo(open.unwrap_or(closed))
        }
    }
}

/// The file `logo` is drawn from: its light variant on a light theme, where the set has one.
pub fn svg_name(logo: FileLogo, dark: bool) -> &'static str {
    match dark {
        true => logo.0,
        false => assets::with_suffix(logo.0, "_light").unwrap_or(logo.0),
    }
}

/// What drawing a logo needs, for parts drawn without the app at hand (an agent tab's rows):
/// the SVG renderer and whether the theme is dark.
#[derive(Clone)]
pub struct Painter {
    renderer: gpui::SvgRenderer,
    dark: bool,
}

impl Painter {
    pub fn of(cx: &App) -> Painter {
        Painter {
            renderer: cx.svg_renderer(),
            dark: cx.global::<crate::appearance::Appearance>().theme.is_dark(),
        }
    }

    /// `logo` drawn `size` square in its own colours; `fallback` in `ink` (today's outline
    /// icon) if it can't be drawn.
    pub fn draw(&self, logo: FileLogo, size: f32, fallback: Icon, ink: Hsla) -> AnyElement {
        let name = svg_name(logo, self.dark);
        let image = assets::svg(name).and_then(|svg| {
            crate::logos::svg_image(name, 0, size, || svg.to_string(), &self.renderer)
        });
        match image {
            Some(image) => img(image).flex_none().size(px(size)).into_any_element(),
            None => icon(fallback, px(size), ink).into_any_element(),
        }
    }
}

/// `Painter::draw` with the app at hand.
pub fn file_logo(logo: FileLogo, size: f32, fallback: Icon, ink: Hsla, cx: &App) -> AnyElement {
    Painter::of(cx).draw(logo, size, fallback, ink)
}
