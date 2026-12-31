//! A tab whose page another program opened in fuxx's Chrome (Browser 3): a Playwright test's, to be watched. It comes and
//! goes with its page, and isn't saved. Must not: decide where it goes, or how many there may be.

use std::rc::Rc;

use gpui::Context;

use fuxx_workspace::model::TabId;

use super::BrowserTab;
use crate::chromium::ChromiumPage;

impl BrowserTab {
    /// A browser tab for `tab` with `page`, which is another's; its visits aren't recorded.
    pub fn of_guest(tab: TabId, page: ChromiumPage, cx: &mut Context<Self>) -> Self {
        let mut this = Self::without_page(tab, None, false, cx);
        page.listen(this.events.clone());
        this.surface = Some(Rc::new(page));
        this
    }

    /// Its page is gone already: nothing is left to close.
    pub fn guest_went(&self) {
        if let Some(page) = self.chromium_page() {
            page.went();
        }
    }

    /// Its page, if that is on Chromium.
    pub fn chromium_page(&self) -> Option<Rc<ChromiumPage>> {
        self.surface.clone()?.drawn()
    }
}
