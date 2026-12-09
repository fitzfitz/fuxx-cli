//! The app's icon set (chore 2026-11-20: "find icon with outline no backgrounds… we need to have
//! icon sets"): Lucide's outline icons (ISC, `assets/icons/lucide/LICENSE`, lucide-static 0.460.0),
//! embedded in the binary and served to GPUI as its asset source, so `svg()` can draw them, tinted
//! with the element's text colour. Each icon is a 24-unit square drawn with a 2-unit round stroke.
//!
//! `Icon` names the ones in use; `Assets` is the asset source (`application().with_assets`, and
//! the screenshot harness's).

use std::borrow::Cow;

use gpui::{AssetSource, Hsla, Pixels, SharedString, Svg, prelude::*, svg};

/// The set, one line an icon (the icons chore, 2026-12-04): its variant and its file under
/// `assets/icons/`. Makes `Icon`, `Icon::path`, `Icon::ALL` (tests) and the embedded `FILES`.
macro_rules! icon_set {
    ($($(#[$m:meta])* $name:ident => $file:literal,)*) => {
        /// An icon of the set (`tab_bar::Glyph` names the same set, for the bars' older call
        /// sites).
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Icon {
            $($(#[$m])* $name,)*
        }

        impl Icon {
            #[cfg(test)]
            pub const ALL: &[Icon] = &[$(Icon::$name),*];

            /// Its asset path.
            pub fn path(self) -> &'static str {
                match self {
                    $(Icon::$name => concat!("icons/", $file),)*
                }
            }
        }

        /// The embedded files, by asset path (a file two icons share is here twice).
        const FILES: &[(&str, &[u8])] = &[
            $((concat!("icons/", $file), include_bytes!(concat!("../../../assets/icons/", $file))),)*
        ];
    };
}

icon_set! {
    Terminal => "lucide/terminal.svg",
    Globe => "lucide/globe.svg",
    File => "lucide/file.svg",
    Plus => "lucide/plus.svg",
    /// The tab bars' Split Right and Split Down (batch 3, chore 1).
    SplitRight => "lucide/square-split-horizontal.svg",
    SplitDown => "lucide/square-split-vertical.svg",
    PanelRight => "lucide/panel-right.svg",
    PanelLeft => "lucide/panel-left.svg",
    Folder => "lucide/folder.svg",
    FolderOpen => "lucide/folder-open.svg",
    /// Your home folder's row in the folder picker (the 2026-11-25 chores).
    House => "lucide/house.svg",
    GitCompare => "lucide/git-compare.svg",
    Activity => "lucide/activity.svg",
    Back => "lucide/chevron-left.svg",
    Forward => "lucide/chevron-right.svg",
    Reload => "lucide/rotate-cw.svg",
    Stop => "lucide/x.svg",
    Search => "lucide/search.svg",
    Bell => "lucide/bell.svg",
    Gear => "lucide/settings.svg",
    Package => "lucide/package.svg",
    CollapseAll => "lucide/chevrons-down-up.svg",
    Branch => "lucide/git-branch.svg",
    Pull => "lucide/arrow-down-to-line.svg",
    Push => "lucide/arrow-up-from-line.svg",
    Publish => "lucide/cloud-upload.svg",
    Revert => "lucide/undo-2.svg",
    ChevronRight => "lucide/chevron-right.svg",
    ChevronDown => "lucide/chevron-down.svg",
    /// A card's "Show less" (chore 30, note 93).
    ChevronUp => "lucide/chevron-up.svg",
    Wrap => "lucide/wrap-text.svg",
    OpenExternal => "lucide/external-link.svg",
    ChangeUp => "lucide/arrow-up.svg",
    ChangeDown => "lucide/arrow-down.svg",
    SideBySide => "lucide/columns-2.svg",
    Copy => "lucide/copy.svg",
    Check => "lucide/check.svg",
    Outline => "lucide/table-of-contents.svg",
    Info => "lucide/info.svg",
    Bulb => "lucide/lightbulb.svg",
    Report => "lucide/message-square-warning.svg",
    Alert => "lucide/triangle-alert.svg",
    Octagon => "lucide/octagon-alert.svg",
    Eye => "lucide/eye.svg",
    EyeOff => "lucide/eye-off.svg",
    /// The agent composer (the designer's details): the send arrow, the modes' icons and the
    /// model menu's Usage row.
    ArrowUp => "lucide/arrow-up.svg",
    Shield => "lucide/shield.svg",
    FilePen => "lucide/file-pen.svg",
    ListChecks => "lucide/list-checks.svg",
    Zap => "lucide/zap.svg",
    Gauge => "lucide/gauge.svg",
    /// The agent box's cost and context (the 2026-11-24 chores).
    Clock => "lucide/clock.svg",
    /// The agent box's plan tab (the 2026-11-24 chores).
    Menu => "lucide/menu.svg",
    /// The agent chat (spec B-B): a todo's pending and active marks, an attachment chip.
    Circle => "lucide/circle.svg",
    CircleDot => "lucide/circle-dot.svg",
    Paperclip => "lucide/paperclip.svg",
    /// Fork from one of your messages into a new tab (batch 3, chore 2).
    Fork => "lucide/git-fork.svg",
    /// A subagent (the subagent row chore, 2026-11-24): its row, its lane's row, and the
    /// subagents tab (chore 19).
    Bot => "lucide/bot.svg",
    /// The menus' rows and Settings' sections (the icons chore, 2026-12-04).
    Close => "lucide/x.svg",
    Link => "lucide/link.svg",
    Scissors => "lucide/scissors.svg",
    Paste => "lucide/clipboard-paste.svg",
    SelectAll => "lucide/text-select.svg",
    AddToChat => "lucide/message-square-plus.svg",
    Pencil => "lucide/pencil.svg",
    FilePlus => "lucide/file-plus.svg",
    FolderPlus => "lucide/folder-plus.svg",
    Trash => "lucide/trash-2.svg",
    Pin => "lucide/pin.svg",
    PinOff => "lucide/pin-off.svg",
    Layers => "lucide/layers.svg",
    Palette => "lucide/palette.svg",
    Volume => "lucide/volume-2.svg",
    Puzzle => "lucide/puzzle.svg",
    /// The status marks' own glyphs (the scroll-lag chore, 2026-11-25: drawn as SVG sprites, not
    /// paths, which cost the GPU a whole-window pass each), not Lucide's: Working's arc (a
    /// 12-unit box), the check and the ✕ (8-unit boxes), their line 1.5 units, as
    /// `status_mark` drew them.
    MarkArc => "marks/arc.svg",
    MarkCheck => "marks/check.svg",
    MarkCross => "marks/cross.svg",
    /// The chrome's own shapes, drawn as SVG sprites for the same reason (2026-11-25): a composer
    /// tab's concave step (its wedge and its edge, radius 8), the agent box's send notch (its
    /// fill and its lit edge, 58 pt square) and the tab colour menu's "no colour" slash.
    TabStepFill => "shapes/tab-step-fill.svg",
    TabStepEdge => "shapes/tab-step-edge.svg",
    /// The same step on a tab's left (the plan tab's, flush with the box's right edge: the
    /// 2026-11-25 chores).
    TabStepFillLeft => "shapes/tab-step-fill-left.svg",
    TabStepEdgeLeft => "shapes/tab-step-edge-left.svg",
    NotchFill => "shapes/notch-fill.svg",
    NotchEdge => "shapes/notch-edge.svg",
    SwatchSlash => "shapes/swatch-slash.svg",
}

/// The app's asset source: the embedded icons.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(FILES
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let mut out: Vec<SharedString> = Vec::new();
        for (p, _) in FILES.iter().filter(|(p, _)| p.starts_with(path)) {
            if !out.iter().any(|o| o.as_ref() == *p) {
                out.push(SharedString::from(*p));
            }
        }
        Ok(out)
    }
}

/// `icon` drawn `size` square in `color`.
pub fn icon(icon: Icon, size: Pixels, color: Hsla) -> Svg {
    svg()
        .path(icon.path())
        .flex_none()
        .size(size)
        .text_color(color)
}

/// `icon`'s viewBox, `(x, y, width, height)`: a test checks a shape against the box it's
/// painted in.
#[cfg(test)]
pub fn view_box(icon: Icon) -> (f32, f32, f32, f32) {
    let bytes = Assets.load(icon.path()).unwrap().unwrap();
    let text = std::str::from_utf8(&bytes).unwrap();
    let at = text.find(r#"viewBox=""#).expect("a viewBox") + r#"viewBox=""#.len();
    let n: Vec<f32> = text[at..]
        .split('"')
        .next()
        .unwrap()
        .split_whitespace()
        .map(|v| v.parse().unwrap())
        .collect();
    (n[0], n[1], n[2], n[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_loads_from_the_embedded_assets_as_an_outline_svg() {
        for i in Icon::ALL {
            let bytes = Assets.load(i.path()).expect("loads").expect("present");
            let text = std::str::from_utf8(&bytes).expect("text");
            assert!(text.contains("<svg"), "{i:?}: an svg");
            // Drawn in the colour it's given.
            assert!(text.contains("currentColor"), "{i:?}: in the given colour");
            // Lucide's: outline (no fill, stroked in the colour it's drawn in).
            if i.path().starts_with("icons/lucide/") {
                assert!(text.contains(r#"fill="none""#), "{i:?}: no fill");
                assert!(text.contains(r#"stroke="currentColor""#), "{i:?}: stroked");
            }
        }
    }

    #[test]
    fn an_unknown_path_is_none_and_the_list_has_every_icon() {
        assert!(Assets.load("icons/lucide/nope.svg").unwrap().is_none());
        let mut distinct: Vec<&str> = FILES.iter().map(|(p, _)| *p).collect();
        distinct.sort();
        distinct.dedup();
        assert_eq!(Assets.list("icons/").unwrap().len(), distinct.len());
        // Every file is some icon's.
        for (path, _) in FILES {
            assert!(
                Icon::ALL.iter().any(|i| i.path() == *path),
                "{path}: unused"
            );
        }
    }
}
