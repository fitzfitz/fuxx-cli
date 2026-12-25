//! The temp-files chore's scene: Settings → General scrolled to its "Temp files" group — the size of a closed tab's
//! folder (1.4 MB, in the scene's own root), Open folder, Clean, and "Delete closed tabs' files after" on 7 days.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{AnyView, AnyWindowHandle, App, VisualTestAppContext, Window, px, size};

use super::overlays::open_preferences_on;
use super::{
    Kind, Scene, Slot, Themes, palette_build, render_with, save_shot, shot_theme, shot_themes,
    slotted,
};

pub(super) const FILE: &str = file!();

pub(super) const SCENES: &[Scene] = &[Scene {
    name: "prefs-temp-files",
    run: prefs_temp_files,
    themes: Themes::Both,
    serial: false,
    kind: Kind::Visual,
    sources: &[
        "crates/fuxx/src/temp_files/row.rs",
        "crates/fuxx/src/temp_files/mod.rs",
    ],
}];

/// One closed tab's folder holding `bytes`, in the scene's root.
fn fill_root(bytes: usize) {
    let root = crate::temp_files::root().expect("a scene root");
    let _ = std::fs::remove_dir_all(&root);
    let folder = root.join("codex-1796400000-0");
    std::fs::create_dir_all(&folder).expect("the scene's folder");
    std::fs::write(folder.join("report.html"), vec![b'x'; bytes]).expect("a file");
}

fn prefs_temp_files() {
    use crate::preferences::Section;
    let dims = size(px(1400.0), px(900.0));
    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        let slot: Slot = Rc::new(RefCell::new(None));
        let inner = palette_build(theme, slot.clone());
        let build = move |window: &mut Window, cx: &mut App| -> AnyView {
            fill_root(1_400_000);
            inner(window, cx)
        };
        let n = format!("prefs-temp-files-{slug}");
        let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
            let ws = slotted(&slot);
            open_preferences_on(cx, window, &ws, Section::General, true);
            let scroll = cx.read(|cx| {
                let panel = ws
                    .read(cx)
                    .preferences_panel()
                    .cloned()
                    .expect("Preferences open");
                assert_eq!(panel.read(cx).section(), Section::General, "{n}");
                panel.read(cx).scroll_for_shots()
            });
            // The group is last: to the page's foot.
            let max = f32::from(scroll.max_offset().y);
            scroll.set_offset(gpui::point(px(0.0), px(-max)));
            super::settle(cx, window);
            slot.borrow_mut().take();
        };
        let shot = render_with(&theme, dims, build, act);
        save_shot("prefs-temp-files", slug, &shot);
    }
}
