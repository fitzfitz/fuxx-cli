//! The self-test's Chromium page in its tab as another size: a phone's, and the next page's after one goes.
//! Must not: know how a size is set.

use fuxx_browser::cdp::input::Fit;

use super::*;

const PHONE: (f64, f64) = (390.0, 844.0);
/// How wide a page that says nothing of phones is on one, seen small.
const NOT_FOR_PHONES: f64 = 980.0;

impl Drawn<'_> {
    pub(super) async fn a_phone_sized_page(&self, cx: &mut AsyncApp) -> Result<(), String> {
        const STEP: &str = "a_phone_sized_page";
        const LIST: &str = "document.getElementById('list').value";
        let high = self.eval("innerHeight").await?.as_f64().unwrap_or_default();
        let fit = Fit {
            shown: (f64::from(CONTENT.0), high),
            page: PHONE,
            zoom: 1.0,
        };
        let on_phone = |at: (f64, f64), scale: f64| {
            let (x, y) = fit.to_tab((at.0 * scale, at.1 * scale));
            point(px(x as f32), px((f64::from(CONTENT.1) - high + y) as f32))
        };
        let phone = self.web.page().device("phone".parse().ok());
        let phone = within(phone, ANSWER_LIMIT, self.ex).await?;
        check(phone["width"] == json!(390), STEP, &phone)?;
        let small = PHONE.0 / NOT_FOR_PHONES;
        for (made_for, wide, scale) in [
            ("", NOT_FOR_PHONES, small),
            ("width=device-width", 390.0, 1.0),
        ] {
            self.eval(&format!(
                "document.querySelector('meta[name=viewport]')?.remove(); if ({made_for:?}) document.head.insertAdjacentHTML(\
                 'beforeend', '<meta name=viewport content=\"{made_for}\">'); heard.length = 0; 1"
            ))
            .await?;
            self.comes_to(
                STEP,
                "document.documentElement.clientWidth",
                json!(wide as i64),
                cx,
            )
            .await?;
            let view = cx.update(|cx| self.tab.read(cx).view().cloned());
            let (view, shown) = (view.ok_or("nothing draws the page")?, cx.clone());
            // A press lands where the page is seen, so the picture of this size has to be there.
            self.until("the page is drawn that large", cx, async |_| {
                let zoom = view.read_with(&shown, |view, _| view.fit().zoom);
                Ok(((zoom - scale).abs() < 0.01, format!("{zoom}, not {scale}")))
            })
            .await?;
            // In the middle: nothing of the page is at the tab's own left.
            self.press_at(point(px(13.0), on_phone((13.0, 173.0), scale).y))?;
            self.press_at(on_phone((20.0, 180.0), scale))?;
            self.comes_to(STEP, "heard", json!(["go true"]), cx).await?;
            // A list opens right under where it is seen, and its second row is there.
            self.eval("document.getElementById('list').selectedIndex = 0; 1")
                .await?;
            self.press_at(on_phone((60.0, 20.0), scale))?;
            self.menu(STEP, true, cx).await?;
            let mut row = on_phone((60.0, 34.0), scale);
            row.y += px(2.0 + 6.0 + ITEM * 1.5);
            self.press_at(row)?;
            self.comes_to(STEP, LIST, json!("Two"), cx).await?;
            self.menu(STEP, false, cx).await?;
        }
        let touch = self
            .eval("[navigator.maxTouchPoints > 0, devicePixelRatio]")
            .await?;
        check(touch == json!([true, 3]), STEP, &touch)?;
        let off = within(self.web.page().device(None), ANSWER_LIMIT, self.ex).await?;
        check(off.is_null(), STEP, &off)?;
        self.comes_to(
            STEP,
            "[innerWidth, navigator.maxTouchPoints]",
            json!([CONTENT.0 as i64, 0]),
            cx,
        )
        .await
    }

    /// A stream begun just as one page takes another's place is refused: it is begun again.
    pub(super) async fn the_next_page_is_seen_too(
        &self,
        home: &str,
        cx: &mut AsyncApp,
    ) -> Result<(), String> {
        const STEP: &str = "the_next_page_is_seen_too";
        // Another site each time: only then is one page swapped for another.
        let beside = home.replace("127.0.0.1", "localhost");
        for n in 0..12 {
            let url = format!("{}two", if n % 2 == 0 { &beside } else { home });
            self.shown(false, false, cx);
            self.dirty(cx);
            self.draw(cx)?;
            self.web.page().load(&url);
            self.ex.timer(Duration::from_millis(3 * n)).await;
            self.shown(true, false, cx);
            self.dirty(cx);
            self.until(STEP, cx, async |d| {
                let state = d.web.page().state();
                Ok((state.url == url && !state.loading, format!("{state:?}")))
            })
            .await?;
            self.eval(MOVES).await?;
            let came = self.pictures(Duration::from_millis(150), cx).await?;
            check(came > 3, STEP, &(n, came))?;
        }
        self.web.page().load(home);
        self.until(STEP, cx, async |d| {
            let state = d.web.page().state();
            Ok((state.url == home && !state.loading, format!("{state:?}")))
        })
        .await
    }
}
