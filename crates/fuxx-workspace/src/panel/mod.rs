//! The panels a sidebar shows one at a time (Arch 3c): each registers what the sidebar's frame asks of it at its own
//! moments (`PanelKind`), and the frame draws whichever is chosen from the list (`PanelList`), so a new panel is one record
//! and one line in the list. Plain functions over the host. Must not: name a panel, or hold state.

use fuxx_ui::icons::Icon;
use fuxx_ui::theme::UiColors;
use gpui::{AnyElement, App, Context, Window};

/// The room a panel draws in, and its colours.
#[derive(Clone, Copy)]
pub struct PanelRoom {
    pub ui: UiColors,
    /// The sidebar's width as drawn.
    pub width: f32,
}

/// Whether a panel's tab shows now.
pub type ShownFn<H> = fn(&H) -> bool;

/// Marks what a panel shows as out of date.
pub type StaleFn<H> = fn(&mut H);

/// Work a panel does between frames, or as one starts.
pub type WorkFn<H> = fn(&mut H, &mut Context<H>);

/// What a panel does before a frame is drawn; the `bool`: the sidebar is drawn in it.
pub type PrepareFn<H> = fn(&mut H, bool, &mut Window, &mut Context<H>);

/// Whether the keyboard is in a panel.
pub type HasKeysFn<H> = fn(&H, &Window, &App) -> bool;

/// Draws a panel under the sidebar's strip.
pub type RenderFn<H> = fn(&H, PanelRoom, &mut Window, &mut Context<H>) -> AnyElement;

/// One panel, as its module registers it: `PanelKind::new(..)`, plus a setter for each hook it needs. Those left out do
/// nothing; its tab always shows, and it never has the keyboard.
pub struct PanelKind<H> {
    /// How the saved file names it.
    pub key: &'static str,
    /// Its tab's tooltip.
    pub label: &'static str,
    pub icon: Icon,
    pub shown: ShownFn<H>,
    pub stale: StaleFn<H>,
    pub look: WorkFn<H>,
    pub refresh: WorkFn<H>,
    pub follow: WorkFn<H>,
    pub prepare: PrepareFn<H>,
    pub has_keys: HasKeysFn<H>,
    pub render: RenderFn<H>,
}

impl<H> PanelKind<H> {
    pub fn new(key: &'static str, label: &'static str, icon: Icon, render: RenderFn<H>) -> Self {
        Self {
            key,
            label,
            icon,
            shown: |_| true,
            stale: |_| {},
            look: |_, _| {},
            refresh: |_, _| {},
            follow: |_, _| {},
            prepare: |_, _, _, _| {},
            has_keys: |_, _, _| false,
            render,
        }
    }

    /// Its tab shows only while `shown` says so; chosen meanwhile, the list's first panel stands in.
    pub fn shown_when(mut self, shown: ShownFn<H>) -> Self {
        self.shown = shown;
        self
    }

    /// Chosen, shown again, or something else followed: `stale` has its next `refresh` run at once.
    pub fn goes_stale(mut self, stale: StaleFn<H>) -> Self {
        self.stale = stale;
        self
    }

    /// `look` runs whenever the sidebar refreshes, whichever panel shows: what `shown` needs to know.
    pub fn looks(mut self, look: WorkFn<H>) -> Self {
        self.look = look;
        self
    }

    /// `refresh` runs whenever the sidebar refreshes, while this panel is the one shown (it keeps its own "is it due").
    pub fn refreshes(mut self, refresh: WorkFn<H>) -> Self {
        self.refresh = refresh;
        self
    }

    /// `follow` runs each time the sidebar follows a tab's folder, whichever panel shows, never while drawing.
    pub fn follows(mut self, follow: WorkFn<H>) -> Self {
        self.follow = follow;
        self
    }

    /// `prepare` runs before every frame is drawn, whichever panel shows: what needs a window, and rows brought in step.
    pub fn prepares(mut self, prepare: PrepareFn<H>) -> Self {
        self.prepare = prepare;
        self
    }

    /// It takes keys, and `has_keys` says when it has them: closed or left then, the keyboard goes back to the tab.
    pub fn holds_keys(mut self, has_keys: HasKeysFn<H>) -> Self {
        self.has_keys = has_keys;
        self
    }
}

/// A sidebar's panels, in its strip's order. The first stands in for a panel that isn't shown now, and for a saved key
/// nobody registered.
pub struct PanelList<H> {
    panels: Vec<PanelKind<H>>,
}

impl<H> PanelList<H> {
    /// `panels` in the strip's order: at least one (the first stands in for the others), each with a key of its own.
    pub fn new(panels: Vec<PanelKind<H>>) -> Self {
        assert!(!panels.is_empty(), "a sidebar shows a panel");
        Self { panels }
    }

    /// Every panel.
    pub fn all(&self) -> &[PanelKind<H>] {
        &self.panels
    }

    /// The panel registered as `key`, shown now or not.
    pub fn get(&self, key: &str) -> Option<&PanelKind<H>> {
        self.panels.iter().find(|p| p.key == key)
    }

    /// Those whose tabs show now.
    pub fn shown<'a>(&'a self, host: &'a H) -> impl Iterator<Item = &'a PanelKind<H>> {
        self.panels.iter().filter(|p| (p.shown)(host))
    }

    /// The panel that shows when `key` is the chosen one.
    pub fn chosen(&self, key: &str, host: &H) -> &PanelKind<H> {
        self.get(key)
            .filter(|p| (p.shown)(host))
            .unwrap_or(&self.panels[0])
    }

    /// The key a saved `key` stands for.
    pub fn known(&self, key: Option<&str>) -> &'static str {
        key.and_then(|key| self.get(key))
            .unwrap_or(&self.panels[0])
            .key
    }

    /// What the sidebar shows is asked again with `key` chosen: that panel goes stale, and the one that shows in its
    /// place, if another does.
    pub fn go_stale(&self, key: &str, host: &mut H) {
        if let Some(panel) = self.get(key) {
            (panel.stale)(host);
        }
        let showing = self.chosen(key, host);
        if showing.key != key {
            (showing.stale)(host);
        }
    }

    /// The sidebar refreshes with `key` chosen: every panel looks, then the one that shows refreshes.
    pub fn refresh(&self, key: &str, host: &mut H, cx: &mut Context<H>) {
        for panel in &self.panels {
            (panel.look)(host, cx);
        }
        (self.chosen(key, host).refresh)(host, cx);
    }
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
