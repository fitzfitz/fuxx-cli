//! A tab whose Chrome is gone: what it says, and how it comes back. Must not: check what the page does otherwise.

use std::sync::mpsc::{Receiver, TryRecvError};

use gpui::Context;
use objc2::MainThreadMarker;

use fuxx_browser_ui::chromium::{ChromiumPage, Setup};
use fuxx_browser_ui::engine::Engine as _;

use super::*;

impl Drawn<'_> {
    /// Chrome ends under the page: the tab says so, and Reload has it back in another.
    pub(super) async fn a_stopped_chrome_is_said(
        &self,
        home: &str,
        cx: &mut AsyncApp,
    ) -> Result<(), String> {
        let says = |cx: &mut AsyncApp| cx.update(|cx| self.tab.read(cx).engine_says(cx));
        self.shown(true, false, cx);
        check(
            says(cx).is_none(),
            "nothing is said of a Chrome that runs",
            &says(cx),
        )?;
        let ended = cx.update(|cx| cx.global::<Chromium>().stop());
        let stopped = Some(("Chromium stopped.".to_string(), vec![Button::Reload]));
        let deadline = Instant::now() + SETTLE_LIMIT;
        while says(cx) != stopped {
            check(
                Instant::now() < deadline,
                "the tab says it stopped",
                &says(cx),
            )?;
            self.draws_for(FRAME, cx).await?;
        }
        self.has_ended(ended).await?;
        cx.update(|cx| self.tab.update(cx, |tab, cx| tab.reload(true, cx)));
        self.until("Reload has the page back", cx, async |d| {
            let state = d.web.page().state();
            let back = state.url == home && !state.loading && state.error.is_none();
            Ok((back, format!("{state:?}")))
        })
        .await?;
        check(says(cx).is_none(), "nothing more is said", &says(cx))
    }

    /// A Chrome that can't start (its profile is taken, say): the tab says so, and what waited for the page is answered.
    pub(super) async fn a_chrome_that_never_starts_is_said(
        &self,
        home: &str,
        cx: &mut AsyncApp,
    ) -> Result<(), String> {
        const STEP: &str = "a_chrome_that_never_starts_is_said";
        // Both: one asks Chrome for a place that keeps nothing first.
        for keep_data in [true, false] {
            let page = cx.update(|cx| {
                let setup = Setup {
                    chrome: "/usr/bin/false".into(),
                    ..cx.global::<Chromium>().setup()
                };
                let none = Chromium::new(setup, cx.foreground_executor());
                let mtm = MainThreadMarker::new().expect("GPUI's App lives on the main thread");
                ChromiumPage::new(none, keep_data, mtm)
            });
            page.load(home);
            let waits = page.eval("1");
            let said = within(waits, ANSWER_LIMIT, self.ex).await;
            let state = page.state();
            check(
                said.as_ref().is_err_and(|why| why.contains("Chromium")) && page.chrome_is_gone(),
                STEP,
                &(keep_data, &said),
            )?;
            check(
                !state.loading && state.error.is_some(),
                STEP,
                &(keep_data, state),
            )?;
        }
        Ok(())
    }

    /// A Chrome that was stopped has ended, and its profile is free: nobody sends, so that is when it closes.
    async fn has_ended(&self, ended: Option<Receiver<()>>) -> Result<(), String> {
        let deadline = Instant::now() + SETTLE_LIMIT;
        let runs = || {
            matches!(
                ended.as_ref().map(|e| e.try_recv()),
                Some(Err(TryRecvError::Empty))
            )
        };
        while runs() {
            check(Instant::now() < deadline, "Chrome ends", &"it runs")?;
            self.ex.timer(FRAME).await;
        }
        Ok(())
    }

    /// The plugin was uninstalled and is back: its Chrome is another. An address or a reload, whoever asks, moves the tab
    /// there; nothing asks the one that is gone.
    pub(super) async fn a_chrome_no_longer_used_is_left(
        &self,
        home: &str,
        cx: &mut AsyncApp,
    ) -> Result<(), String> {
        let first = cx.update(|cx| cx.global::<Chromium>().clone());
        type Goes = fn(&mut BrowserTab, &str, &mut Context<BrowserTab>);
        let ways: [(&str, Goes); 2] = [
            ("an address moves it", |tab, home, cx| {
                tab.load(home, false, cx)
            }),
            ("a reload moves it", |tab, _, cx| tab.reload(false, cx)),
        ];
        for (step, goes) in ways {
            let (setup, ended) = cx.update(|cx| {
                let used = cx.global::<Chromium>();
                (used.setup(), used.stop())
            });
            self.has_ended(ended).await?;
            let next = cx.update(|cx| {
                let next = Chromium::new(setup, cx.foreground_executor());
                cx.set_global(next.clone());
                self.tab.update(cx, |tab, cx| goes(tab, home, cx));
                next
            });
            let tab = cx.update(|cx| self.tab.read(cx).surface());
            let page = tab.and_then(|t| t.drawn()).ok_or("no page")?;
            check(page.is_on(&next), step, &"it is on the one that is gone")?;
            self.until(step, cx, async |_| {
                let state = page.state();
                let there = state.url == home && !state.loading && state.error.is_none();
                Ok((there, format!("{state:?}")))
            })
            .await?;
        }
        // The steps after these are the first one's.
        let ended = cx.update(|cx| {
            let ended = cx.global::<Chromium>().stop();
            cx.set_global(first);
            ended
        });
        self.has_ended(ended).await
    }
}
