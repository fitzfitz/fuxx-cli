//! A tab's view as the shell sees it: how it draws (cached or live), what may sit behind it, what closing it means,
//! and the events every kind shares. Must not: hold a kind's own events (a file's mode, an agent's fork); those stay
//! on the kind's own event type.

use std::path::PathBuf;

use gpui::{AnyView, App, Context, Focusable, Pixels, Point, Render};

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

/// What any tab may ask of the shell.
#[derive(Clone, Debug, PartialEq)]
pub enum TabEvent {
    /// Close this tab (a missing file's Close button, an ended conversation).
    Close,
    /// Open this address (a link clicked in the tab).
    OpenLink(String),
    /// Open this file, at this line if given.
    OpenFile { path: PathBuf, line: Option<u32> },
    /// Show the tab's context menu here.
    ContextMenu(Point<Pixels>),
    /// The tab was clicked: make it the focused one.
    Activate,
}

/// A tab kind's view.
pub trait TabItem: Render + Focusable + gpui::EventEmitter<TabEvent> + 'static {
    /// The kind's name, as its `TabData` gives it.
    const KIND: &'static str;

    fn render_policy(&self) -> RenderPolicy {
        RenderPolicy::Cached
    }

    /// A view drawn under this one in its pane (an agent tab's festive snow), so its frames never redraw the tab.
    fn behind(&self, _cx: &App) -> Option<AnyView> {
        None
    }

    fn on_close(&mut self, _cx: &mut Context<Self>) -> Close {
        Close::Drop
    }
}

/// How a tab draws this frame: live in a pane resplit this frame (its size changed), else as its kind draws.
pub fn render_policy(own: RenderPolicy, resplit: bool) -> RenderPolicy {
    if resplit { RenderPolicy::Live } else { own }
}
