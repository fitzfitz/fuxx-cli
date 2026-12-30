//! WebKit, the engine built into macOS: a page (`page`), how one is drawn over its pane (`pane`) and what it leaves to
//! fuxx there (`gaps`).
//! Only here and in the popped-out window (`crate::window`) is WebKit named (Browser 1).
//! Must not: know the tab, or who asked for the page.

mod gaps;
pub(crate) mod page;
mod pane;

pub use page::{Page, forget_saved_data};
pub use pane::{NativeWindow, PaneWebView, native_frame};
