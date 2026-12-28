//! WebKit, the engine built into macOS: a page (`page`) and how one is drawn over its pane (`pane`).
//! Only here and in the popped-out window (`crate::window`) is WebKit named (Browser 1).
//! Must not: know the tab, or who asked for the page.

pub(crate) mod page;
mod pane;

pub use page::{Page, forget_saved_data};
pub use pane::{NativeWindow, PaneWebView, native_frame};
