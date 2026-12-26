//! A tab's view as the shell sees it: how it draws (cached or live), what may sit behind it, and what closing it
//! means. Must not: carry a kind's events; each kind subscribes to its own view where it makes it (`Kind::make_view`,
//! in the host's context), since no two kinds ask the same thing with the same data.

use gpui::{AnyView, App, Context, Focusable, Render};

/// How a tab's view draws in its pane: from the last frame while nothing in it changed, or every frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenderPolicy {
    Cached,
    Live,
}

/// What closing a tab leaves: nothing, or its view kept alive until its kind lets it go (a browser's pages).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Close {
    Drop,
    KeepAlive,
}

/// A tab kind's view.
pub trait TabItem: Render + Focusable + 'static {
    /// The kind's name, as its `TabData` gives it.
    const KIND: &'static str;

    fn render_policy(&self) -> RenderPolicy {
        RenderPolicy::Cached
    }

    /// A view drawn under this one in its pane (an agent tab's festive snow), so its frames never redraw the tab.
    fn behind(&self, _cx: &App) -> Option<AnyView> {
        None
    }

    /// What closing one of its tabs leaves, decided by the kind (no view or frame to ask, so a dropped view goes at once).
    const CLOSE: Close = Close::Drop;

    /// The person chose its tab (an agent lands the keys on a question that waits).
    fn on_shown(&mut self, _cx: &mut Context<Self>) {}

    /// It is about to be drawn in a pane, one of several (`split`) or alone: asked of every shown tab before the panes
    /// are (a terminal fetches its screen and takes its padding). True: that changed its size, so it draws live this
    /// frame (it can't notify itself while drawing).
    fn placed(&mut self, _split: bool, _cx: &mut Context<Self>) -> bool {
        false
    }
}

/// How a tab draws this frame: live in a pane resplit this frame (its size changed), else as its kind draws.
pub fn render_policy(own: RenderPolicy, resplit: bool) -> RenderPolicy {
    if resplit { RenderPolicy::Live } else { own }
}
