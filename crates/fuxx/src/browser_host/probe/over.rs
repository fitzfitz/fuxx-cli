//! What fuxx draws over the page: popups and a divider's strip. The page stays, but lets go of their areas.

use gpui::{AsyncApp, Pixels, Point, point, px};
use objc2_app_kit::NSView;
use serde_json::{Value, json};

use super::events::{check, hit, to_content};
use super::view::{popup_places, second_place, strip_place};
use super::{Probe, TALLER};

impl Probe {
    /// With popups and a strip over the page: a press on any of them is fuxx's (where two popups lie over each other
    /// too), one beside them the page's, and the page is neither hidden nor drawn over them; once they are gone, all of
    /// it is the page's again in that very frame.
    pub(super) fn over_the_page(
        &self,
        content: &NSView,
        cx: &mut AsyncApp,
    ) -> Result<Value, String> {
        let web: &NSView = self.web.view();
        let [panel, tip] = popup_places();
        let page = second_place();
        let points: [(&str, Point<Pixels>, &str); 7] = [
            ("panel", point(px(120.0), px(170.0)), "GPUIView"),
            ("both", point(px(275.0), px(225.0)), "GPUIView"),
            ("tip", tip.center() + point(px(30.0), px(20.0)), "GPUIView"),
            ("strip", page.origin + point(px(1.5), px(130.0)), "GPUIView"),
            (
                "beside_strip",
                page.origin + point(px(8.0), px(130.0)),
                "web view",
            ),
            (
                "above_panel",
                panel.origin + point(px(50.0), px(-10.0)),
                "web view",
            ),
            (
                "far",
                page.bottom_right() - point(px(20.0), px(20.0)),
                "web view",
            ),
        ];
        debug_assert!(strip_place().contains(&points[3].1));
        let hits = |up: bool, cx: &mut AsyncApp| -> Result<Vec<(String, String)>, String> {
            self.window
                .update(cx, |v, _, cx| {
                    v.popups = up;
                    cx.notify();
                })
                .map_err(|e| e.to_string())?;
            self.draw(cx)?;
            let at = |p: Point<Pixels>| hit(content, to_content(p, TALLER), web);
            Ok(points
                .iter()
                .map(|(n, p, _)| (n.to_string(), at(*p)))
                .collect())
        };
        let up = hits(true, cx)?;
        let cut = self.web.is_cut();
        let fuxxs: Vec<_> = points
            .iter()
            .map(|(n, _, who)| (n.to_string(), who.to_string()))
            .collect();
        check(
            up == fuxxs && cut && !web.isHidden(),
            "a press on a popup or a strip over the page is fuxx's",
            &up,
        )?;
        let gone = hits(false, cx)?;
        check(
            gone.iter().all(|(_, who)| who == "web view") && !self.web.is_cut(),
            "with the popups gone the page is whole again",
            &gone,
        )?;
        Ok(json!({ "while_up": up, "once_gone": gone }))
    }
}
