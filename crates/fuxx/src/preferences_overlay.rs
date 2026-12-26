//! The Preferences panel over the window (M11x; Arch 3c, out of `workspace`), which is dimmed
//! behind it: opened and closed by ⌘,, closed by ⌘W, a click on the scrim, or the keyboard going
//! elsewhere. Its pages are `preferences`'.

use fuxx_ui::theme::{ActiveTheme, UiColors, hsla};
use fuxx_workspace::overlay::Overlay;
use gpui::{
    AnyElement, Context, DismissEvent, Entity, Focusable, Hsla, MouseButton, MouseDownEvent,
    Subscription, Window, div, prelude::*, px,
};

use crate::preferences::{PreferencesView, SCRIM_ALPHA, Section, panel_size};
use crate::workspace::Workspace;

/// The open panel.
pub(crate) struct PreferencesOverlay {
    pub panel: Entity<PreferencesView>,
    /// Closes the panel when the keyboard leaves it (a terminal focused by a script or a
    /// shortcut): it never stays up over a terminal that has the keys.
    _focus_out: Subscription,
}

impl Overlay<Workspace> for PreferencesOverlay {
    fn render(
        ws: &mut Workspace,
        window: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Option<AnyElement> {
        let panel = ws.preferences_panel()?.clone();
        let ui = cx.theme().ui();
        Some(
            ws.preferences_layer(panel, ui, window, cx)
                .into_any_element(),
        )
    }

    /// ⌘W with Preferences up closes it, never a terminal behind it (M11x).
    fn take_close(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) -> bool {
        ws.close_preferences(window, cx);
        true
    }
}

impl Workspace {
    /// The Preferences panel, while it is open.
    pub(crate) fn preferences_panel(&self) -> Option<&Entity<PreferencesView>> {
        self.overlay
            .get::<PreferencesOverlay>()
            .map(|open| &open.panel)
    }

    /// ⌘,: open Preferences over this window, or close it if it's open.
    pub(crate) fn toggle_preferences(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.preferences_panel().is_some() {
            self.close_preferences(window, cx);
        } else {
            self.open_preferences(window, cx);
        }
    }

    /// Open Preferences on `section` (the ⌘K palette's settings); an open panel switches to it.
    pub(crate) fn open_preferences_at(
        &mut self,
        section: Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.preferences_panel().is_none() {
            self.open_preferences(window, cx);
        }
        if let Some(panel) = self.preferences_panel().cloned() {
            panel.update(cx, |panel, cx| panel.select(section, cx));
        }
    }

    /// Open the panel and give it the keyboard; every other box over the window closes.
    fn open_preferences(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay();
        let workspace = cx.entity().downgrade();
        let dismissed = self.sidebar.hint_dismissed;
        let panel = cx.new(|cx| PreferencesView::new(workspace, dismissed, window, cx));
        cx.subscribe_in(
            &panel,
            window,
            |this, panel, _: &DismissEvent, window, cx| {
                // A late event from a panel already replaced or closed changes nothing.
                if this.preferences_panel() == Some(panel) {
                    this.close_preferences(window, cx);
                }
            },
        )
        .detach();
        let handle = panel.focus_handle(cx);
        handle.focus(window, cx);
        let focus_out = cx.on_focus_out(&handle, window, |this, _, _, cx| {
            // The keyboard went elsewhere on purpose: leave it there.
            this.overlay.take::<PreferencesOverlay>();
            cx.notify();
        });
        self.overlay.open(PreferencesOverlay {
            panel,
            _focus_out: focus_out,
        });
        cx.notify();
    }

    /// Close the panel; the keyboard goes back to the terminal (or tab) in front.
    pub(crate) fn close_preferences(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay.take::<PreferencesOverlay>().is_some() {
            self.focus_active(window, cx);
            cx.notify();
        }
    }

    /// The panel centred over a scrim that dims the whole window; a click on the scrim closes
    /// it.
    fn preferences_layer(
        &self,
        panel: Entity<PreferencesView>,
        ui: UiColors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let viewport = window.viewport_size();
        let (width, height) = panel_size(f32::from(viewport.width), f32::from(viewport.height));
        let dim = Hsla {
            a: SCRIM_ALPHA,
            ..hsla(ui.shadow)
        };
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .bg(dim)
                    .occlude()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, window, cx| {
                            this.close_preferences(window, cx)
                        }),
                    ),
            )
            // The panel takes its own clicks: the scrim behind it gets only those outside it.
            .child(div().w(px(width)).h(px(height)).occlude().child(panel))
    }
}
