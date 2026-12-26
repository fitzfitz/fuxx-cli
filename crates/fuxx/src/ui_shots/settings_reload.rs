//! The settings file read again (Arch 3d): who hears of a changed line, and that the same lines are nobody's news.

use super::*;
use crate::file_tab::FileTab;
use crate::settings_file::{ShotsHome, apply, reload};
use crate::window_settings::WindowSettings;
use fuxx_text::row_map::FileMode;
use fuxx_ui::settings::SettingsRevision;

/// This file, as `file!()` gives it (repo-relative under cargo): `registry::AREAS` pairs it with
/// `SCENES`, so `--changed` runs these scenes when this file changes.
pub(super) const FILE: &str = file!();

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[Scene {
    name: "settings-reload",
    run: settings_reload,
    themes: Themes::One,
    serial: false,
    kind: Kind::State,
    sources: &[
        "crates/fuxx/src/settings_file.rs",
        "crates/fuxx/src/appearance.rs",
        "crates/fuxx-ui/src/settings/mod.rs",
    ],
}];

/// A file tab in Preview, and a settings file of its own. The Status Bar's switch reaches its reader and measures no
/// file tab; a font size measures it once; reading the same lines again changes nothing.
fn settings_reload() {
    let dir = fuxx_base::test_temp::dir("fuxx-ui-shots-settings");
    std::fs::create_dir_all(dir.join("fuxx")).expect("the settings folder");
    let doc = dir.join("README.md");
    std::fs::write(&doc, "# Read me\n\nOne paragraph.\n").expect("README.md");
    let (_, name) = shot_themes()[0];
    let theme = shot_theme(name);
    let slot: std::rc::Rc<std::cell::RefCell<Option<gpui::Entity<FileTab>>>> = Default::default();
    let keep = slot.clone();
    let home = dir.clone();
    let build = move |window: &mut Window, cx: &mut App| -> AnyView {
        install_shot(theme, cx);
        cx.set_global(ShotsHome(home));
        reload(cx);
        let tab = cx.new(|cx| {
            let mut tab = FileTab::new(doc, FileMode::Plain, window, cx);
            tab.frozen = true;
            tab
        });
        *keep.borrow_mut() = Some(tab.clone());
        tab.into()
    };
    let config = dir.join("fuxx").join("config");
    render_with(
        &theme,
        size(px(760.0), px(460.0)),
        build,
        move |cx, window| {
            settle_frames(cx, window);
            let tab = slot.borrow_mut().take().expect("the file tab");
            let seen = |cx: &mut VisualTestAppContext| {
                cx.run_until_parked();
                cx.read(|cx| {
                    let revision = cx.try_global::<SettingsRevision>().map_or(0, |r| r.0);
                    (tab.read(cx).look_measures(), revision)
                })
            };
            // Through the window, so the globals' observers are told before this returns.
            let set = |cx: &mut VisualTestAppContext, key: &str, value: &str| {
                cx.update_window(window, |_, _, cx| apply(cx, key, &[value.to_string()]))
                    .expect("the window")
            };
            let (measures, revision) = seen(cx);
            set(cx, "status-bar", "off");
            assert!(!cx.read(|cx| cx.global::<WindowSettings>().status_bar));
            assert_eq!(
                seen(cx),
                (measures, revision + 1),
                "the Status Bar's switch"
            );
            set(cx, "font-size", "20");
            assert_eq!(seen(cx), (measures + 1, revision + 2), "the font's size");
            set(cx, "font-size", "20");
            assert_eq!(seen(cx), (measures + 1, revision + 2), "the same lines");
            assert_eq!(
                std::fs::read_to_string(&config).expect("the settings file"),
                "status-bar = off\nfont-size = 20\n"
            );
        },
    );
    std::fs::remove_dir_all(&dir).expect("the scene's folder");
}
