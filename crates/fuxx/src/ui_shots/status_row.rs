//! The bottom row's scenes (chore 2026-12-30): the status beside the narrowest sidebar, and the whole row with it hidden.

use super::status_bar::{narrow_bar_workspace, runs_of, usage_catalogs};
use super::*;

/// This file, as `file!()` gives it (see `status_bar::FILE`).
pub(super) const FILE: &str = file!();

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[Scene {
    name: "status-row",
    run: status_row_scenes,
    themes: Themes::Both,
    serial: false,
    kind: Kind::Visual,
    sources: &[
        "crates/fuxx/src/status_bar/",
        "crates/fuxx/src/workspace.rs",
        "crates/fuxx/src/sidebar_toggle.rs",
        "crates/fuxx-ui/src/components/ring.rs",
    ],
}];

/// The bottom row (chore 2026-12-30), with an update to offer:
/// - `status-row-hidden`: the sidebar hidden: the gauge `PAD` from the window's left, the ports by it; the rings and the
///   update at the right end;
/// - `status-row-narrowest`: a 330 pt window beside the narrowest sidebar: the gauge, the ports' number and the update's
///   glyph alone;
/// - `status-row-cramped`: the same window beside the default sidebar, too narrow even for those: the update's glyph stays
///   whole, the others are cut from the left.
///
/// Panics unless they stand there, whole and apart.
fn status_row_scenes() {
    use crate::status_bar::{ITEM_GAP, PAD, PAD_END, PILL_ICON, PILL_PAD, UPDATE_FILL};
    use fuxx_ui::theme::tokens::size::{BOTTOM_ROW, SIDEBAR_DEFAULT_WIDTH, SIDEBAR_MIN_WIDTH};
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    for &(slug, name) in shot_themes() {
        let theme = shot_theme(name);
        for (scene, width, sidebar, hidden) in [
            ("status-row-hidden", 1000.0, SIDEBAR_DEFAULT_WIDTH, true),
            ("status-row-narrowest", 330.0, SIDEBAR_MIN_WIDTH, false),
            ("status-row-cramped", 330.0, SIDEBAR_DEFAULT_WIDTH, false),
        ] {
            let n = format!("{scene}-{slug}");
            let dims = size(px(width), px(480.0));
            let w = f32::from(dims.width);
            let slot: Slot = Rc::new(RefCell::new(None));
            let keep = slot.clone();
            let build = move |window: &mut Window, cx: &mut App| -> AnyView {
                install_sidebar_shot(theme, cx);
                cx.set_global(usage_catalogs());
                cx.set_global(crate::updater::Updates {
                    state: crate::updater::UpdateState::Available(shot_release()),
                });
                let ws = cx.new(|cx| {
                    let mut ws = narrow_bar_workspace(window, cx);
                    ws.sidebar.width = sidebar;
                    ws.sidebar.hidden = hidden;
                    ws
                });
                *keep.borrow_mut() = Some(ws.clone());
                ws.into()
            };
            // Each item's left and right end: the gauge, the ports, the usage (none: not there).
            type Ends = [Option<(f32, f32)>; 3];
            let ends: Rc<Cell<Ends>> = Rc::default();
            let seen = ends.clone();
            let act = move |cx: &mut VisualTestAppContext, window: AnyWindowHandle| {
                let ws = slotted(&slot);
                let _ = frame_fresh(cx, window);
                let at = cx.read(|cx| {
                    let ws = ws.read(cx);
                    let (gauge, ports) = (ws.resources.gauge_at.get(), ws.ports.chip_at.get());
                    [gauge, ports, ws.usage_item.strip()]
                });
                seen.set(at.map(|b| Some((f32::from(b?.left()), f32::from(b?.right())))));
                slot.borrow_mut().take();
            };
            let shot = render_with(&theme, dims, build, act);
            save_shot(scene, slug, &shot);
            let [gauge, ports, usage] = ends.get();
            let (gauge, ports) = (gauge.expect("the gauge"), ports.expect("the ports"));
            let mid = f32::from(dims.height) - BOTTOM_ROW / 2.0;
            // The glyph and the words cut the pill's run: its first start, its last end.
            let pills = runs_of(&shot, dims, mid, UPDATE_FILL);
            assert!(!pills.is_empty(), "{n}: the update pill");
            let pill = (pills[0].0, pills[pills.len() - 1].1);
            println!(
                "ui-shots: {n}: gauge {gauge:?}, ports {ports:?}, usage {usage:?}, pill {pill:?}"
            );
            let near = |a: f32, b: f32| (a - b).abs() <= 1.0;
            assert!(near(pill.1, w - PAD_END), "{n}: the pill ends the row");
            assert!(near(ports.0, gauge.1 + ITEM_GAP), "{n}: the ports by it");
            if hidden {
                assert!(near(gauge.0, PAD), "{n}: the gauge starts the row");
                let usage = usage.expect("the rings");
                assert!(near(usage.1 + ITEM_GAP, pill.0), "{n}: the rings by it");
                assert!(usage.0 > w / 2.0, "{n}: at the right end");
                continue;
            }
            let glyph = 2.0 * PILL_PAD + PILL_ICON;
            assert!(near(pill.1 - pill.0, glyph), "{n}: the glyph, whole");
            if scene == "status-row-narrowest" {
                assert!(gauge.0 >= sidebar + PAD - 1.0, "{n}: past New");
                assert!(ports.1 + ITEM_GAP <= pill.0 + 1.0, "{n}: apart");
                assert_eq!(usage, None, "{n}: no room for a ring");
            }
        }
    }
}
