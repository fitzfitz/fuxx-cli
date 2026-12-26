//! Preferences (File > Preferences..., cmd-,): animations and the tips card, theme, font, size
//! and ligatures with a live preview of a terminal, how sessions are kept, the browser tabs, and
//! the sounds.
//!
//! Every click changes one line of fuxx's settings file and reloads the appearance, so it applies
//! at once to every session and is still there next time. This file is the view: its fields, keys and frame; the rows
//! are `pages`' and drawn by `rows`.
//!
//! Since M11x a panel over the fuxx window (a workspace overlay, `PreferencesOverlay`), not a
//! window of its own: the sections down the left, and each section a page (a title, a line under
//! it, then its groups, each a card of rows: a setting's name and a short explanation at the
//! left, its control at the right). The pages are one table (`Section::groups`), which the ⌘K
//! palette's settings list reads too. It opens on the section last used in this run.

mod choices;
mod font_menu;
mod own_rows;
mod pages;
mod plugin_fields;
mod preview;
mod rows;
mod theme_tiles;

pub(crate) use choices::FontStep;
pub(crate) use own_rows::step_font_size;
use pages::Row;
pub(crate) use pages::{PaletteSetting, Section, palette_settings};
pub(crate) use rows::{option, row_button, switch, toggle};

use font_menu::current_font;
use plugin_fields::PluginField;
use preview::PreviewScreen;
use theme_tiles::theme_lists;

use fuxx_ui::theme::ActiveTheme;
use std::rc::Rc;

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{
    App, BoxShadow, ClickEvent, Context, DismissEvent, Div, EventEmitter, FocusHandle, Focusable,
    FontWeight, Global, Hsla, KeyDownEvent, MouseButton, MouseDownEvent, ScrollHandle,
    SharedString, Subscription, WeakEntity, Window, div, font, point, prelude::*, px,
};

use crate::agent_updates;
use crate::appearance::Appearance;
use crate::fonts;
use crate::plugins;
use crate::settings_file::apply;
use crate::workspace::{CloseSession, Workspace};
use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use fuxx_ui::platform::sounds::{self, SoundKey};
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::{Theme, UiColors};

/// The panel (M11x): this size, or the window less `PANEL_MARGIN` each side when it's smaller.
const PANEL_WIDTH: f32 = 880.0;
const PANEL_HEIGHT: f32 = 580.0;
const PANEL_MARGIN: f32 = 24.0;
const PANEL_RADIUS: f32 = 22.0;
/// How dark the scrim over the window is behind the panel (the window's shadow colour).
pub(crate) const SCRIM_ALPHA: f32 = 0.5;
/// The section list down the left.
const NAV_WIDTH: f32 = 200.0;
const NAV_ROW: f32 = 32.0;
/// The page: around its content, and its words' sizes.
const PAGE_PAD_X: f32 = 44.0;
const PAGE_PAD_TOP: f32 = 34.0;
const TITLE_SIZE: f32 = 26.0;
const LEDE_SIZE: f32 = 14.0;
const GROUP_TITLE_SIZE: f32 = 15.0;
const ROW_NAME_SIZE: f32 = 14.0;
const EXPLANATION_SIZE: f32 = 12.5;
/// A group's card.
const CARD_RADIUS: f32 = 14.0;
/// The close button at the panel's top right.
const CLOSE: f32 = 28.0;
/// The size the monospace test measures glyphs at; any size gives the same answer.
const MEASURE_SIZE: f32 = 13.0;

/// The section last shown, so Preferences opens on it again for the rest of the run.
#[derive(Default)]
struct LastSection(Section);

impl Global for LastSection {}

/// ⌘, (and File › Preferences…, the sidebar's gear, the title bar's button): in the fuxx window
/// in front, open the panel or close it; from another window (a browser window), bring the
/// first fuxx window forward and open it there.
pub fn open_or_activate(cx: &mut App) {
    // Action handlers run while the active window is checked out of the app, and a window that is
    // checked out can't be updated: deferred, this runs once the current update is over.
    cx.defer(|cx| {
        if let Some(front) = cx.active_window().and_then(|w| w.downcast::<Workspace>()) {
            let _ = front.update(cx, |ws, window, cx| ws.toggle_preferences(window, cx));
            return;
        }
        let first = cx
            .windows()
            .into_iter()
            .find_map(|w| w.downcast::<Workspace>());
        if let Some(first) = first {
            let _ = first.update(cx, |ws, window, cx| {
                window.activate_window();
                ws.open_preferences_at(last_section(cx), window, cx);
            });
        }
    });
}

/// The section Preferences opens on next: the one last shown in this run, else General.
pub(crate) fn last_section(cx: &App) -> Section {
    cx.try_global::<LastSection>()
        .map_or_else(Section::default, |l| l.0)
}

/// The panel's size in a `width` × `height` window (M11x): 880 × 580 pt, or the window less 24 pt
/// each side when that's smaller (never below nothing).
pub(crate) fn panel_size(width: f32, height: f32) -> (f32, f32) {
    (
        (width - 2.0 * PANEL_MARGIN).clamp(0.0, PANEL_WIDTH),
        (height - 2.0 * PANEL_MARGIN).clamp(0.0, PANEL_HEIGHT),
    )
}

/// The sound fields (by index) whose text, trimmed, isn't the saved link: what closing the panel
/// saves.
pub(crate) fn unsaved_fields(texts: &[String], saved: &[String]) -> Vec<usize> {
    texts
        .iter()
        .zip(saved)
        .enumerate()
        .filter(|(_, (text, saved))| text.trim() != saved.as_str())
        .map(|(i, _)| i)
        .collect()
}

/// Esc: a text field's own when it has the keys (it puts back what was saved), else it closes
/// the panel.
pub(crate) fn dismiss_on_escape(field_focused: bool) -> bool {
    !field_focused
}

pub struct PreferencesView {
    focus_handle: FocusHandle,
    /// The section shown beside the list.
    section: Section,
    /// `Default`, then every theme (built-in and the user's), worked out once.
    themes: Vec<String>,
    /// The display name of the plugin each theme came from (`None` for built-in and the user's),
    /// in the order of `themes`.
    theme_plugins: Vec<Option<String>>,
    /// Each theme's swatch (`choices::swatch`: background, foreground, palette 1-6), in the order
    /// of `themes`.
    swatches: Vec<[Rgb; 8]>,
    /// `Default`, then the installed fixed-width families, worked out once (measuring is slow).
    fonts: Vec<String>,
    /// Every installed family, to tell which configured family is really in use.
    installed: Vec<String>,
    /// The family `Default` stands for, to draw that row in it.
    default_family: SharedString,
    /// The preview's screen, kept between redraws.
    preview: Rc<PreviewScreen>,
    /// The workspace the panel is over, whose sidebar has the tips card.
    workspace: WeakEntity<Workspace>,
    /// Whether the tips card is dismissed, kept in step with the workspace.
    tips_dismissed: bool,
    /// The font dropdown's list is open.
    font_menu: bool,
    /// The page's scroll (back to the top on a section change).
    scroll: ScrollHandle,
    /// Keeps `tips_dismissed` in step with the workspace.
    _workspace: Option<Subscription>,
    /// Each sound's link field (M11s, M11x; `SoundKey::ALL` order).
    sound_inputs: Vec<gpui::Entity<NameInput>>,
    /// Saves a field on Enter or as it loses focus; redraws when a sound loads or fails.
    _sounds: Vec<Subscription>,
    /// The Plugins page's GitHub link field; Enter installs.
    pub(crate) plugin_link: gpui::Entity<NameInput>,
    /// Enter in the link field; the Plugins global changing redraws and rebuilds the theme lists.
    _plugins: Vec<Subscription>,
    /// A field for each number setting of the installed plugins (M11au), made as the Plugins
    /// page draws and dropped when its plugin or setting goes.
    plugin_fields: Vec<PluginField>,
    /// Settings → Agents' versions (M11bk).
    agent_updates: gpui::Entity<agent_updates::UpdatesGroup>,
    /// Settings → Agents (M11aw); its sign-ins open in the workspace.
    agents_page: gpui::Entity<crate::accounts::AgentsPage>,
    /// The temp files' size and buttons (the temp-files chore), measured as Settings opens.
    temp_files: gpui::Entity<crate::temp_files::TempFilesRow>,
    /// Settings → Agents' sessions (M11az).
    pub(crate) agent_sessions: gpui::Entity<crate::agent_sessions::SessionsGroup>,
    /// Settings → Remote (M11bh).
    remote_page: gpui::Entity<crate::flying_fuxx::RemotePage>,
    /// Settings → Storage (M11be): measured the first time it's drawn.
    pub(crate) storage: gpui::Entity<crate::storage::StoragePage>,
}

impl EventEmitter<DismissEvent> for PreferencesView {}

impl Focusable for PreferencesView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// `section` is shown. Only on arriving: a look costs network requests, and GitHub's limit is small.
fn arrived(section: Section, cx: &mut App) {
    match section {
        Section::Plugins => plugins::check_updates(cx),
        Section::Agents => agent_updates::check(agent_updates::Why::PageOpened, cx),
        _ => {}
    }
}

impl PreferencesView {
    /// The panel over `workspace` (it opens it, so it is being updated: it passes the tips card's
    /// state, `tips_dismissed`, rather than be read here).
    pub(crate) fn new(
        workspace: WeakEntity<Workspace>,
        tips_dismissed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus_handle = cx.focus_handle();
        let section = last_section(cx);
        // Reopening on a section is arriving there too.
        arrived(section, cx);

        // The tips card lives in the workspace's sidebar. Its workspace notifies often, so
        // redraw only when the card comes or goes.
        let workspace_sub = workspace.upgrade().map(|w| {
            cx.observe(&w, |this, workspace, cx| {
                let dismissed = workspace.read(cx).sidebar.hint_dismissed;
                if dismissed != this.tips_dismissed {
                    this.tips_dismissed = dismissed;
                    cx.notify();
                }
            })
        });

        let (themes, theme_plugins, swatches) = theme_lists(cx);
        let families = cx.global::<Appearance>().font_settings.families.clone();

        let text_system = cx.text_system().clone();
        let installed = text_system.all_font_names();
        // Monospace: a narrow "i" advances as far as a wide "m". A missing glyph means "not mono".
        let is_mono = |name: &str| {
            let id = text_system.resolve_font(&font(SharedString::from(name.to_string())));
            let size = px(MEASURE_SIZE);
            match (
                text_system.advance(id, size, 'i'),
                text_system.advance(id, size, 'm'),
            ) {
                (Ok(i), Ok(m)) => choices::is_monospace(i.width.into(), m.width.into()),
                _ => false,
            }
        };
        let current = current_font(&families, &installed);
        let fonts = choices::font_choices(&installed, &is_mono, current);
        let default_family = fonts::gpui_font(&fonts::from_entries(&[]), &installed).family;

        // The sound fields: saved on Enter, and as they lose focus; Escape puts back what was
        // saved (M11s).
        let links = fuxx_ui::platform::sounds::SoundPrefs::get(cx).links.clone();
        let sound_inputs: Vec<gpui::Entity<NameInput>> = SoundKey::ALL
            .iter()
            .map(|&key| {
                let text = links[key as usize].clone();
                cx.new(|cx| NameInput::new(text, window, cx))
            })
            .collect();
        let mut sound_subs: Vec<Subscription> = SoundKey::ALL
            .iter()
            .zip(&sound_inputs)
            .map(|(&key, input)| {
                cx.subscribe_in(input, window, move |_, input, event, window, cx| {
                    let saved =
                        fuxx_ui::platform::sounds::SoundPrefs::get(cx).links[key as usize].clone();
                    let text = match event {
                        NameInputEvent::Confirm(text) => text.clone(),
                        // Escape (the box still has focus): back to what was saved.
                        NameInputEvent::Cancel
                            if gpui::Focusable::focus_handle(input.read(cx), cx)
                                .is_focused(window) =>
                        {
                            input.update(cx, |input, cx| {
                                input.set_text(saved);
                                cx.notify();
                            });
                            return;
                        }
                        NameInputEvent::Cancel => input.read(cx).text().to_string(),
                    };
                    if text.trim() != saved {
                        apply(cx, key.key(), &sounds::values(&text));
                    }
                })
            })
            .collect();
        sound_subs.push(cx.observe_global::<sounds::Sounds>(|_, cx| cx.notify()));
        // However the panel closes (✕, Esc, ⌘W, ⌘,, a click outside, another box), a link typed
        // but not yet saved is kept.
        sound_subs.push(cx.on_release(|this, cx| this.save_fields(cx)));

        let plugin_link = cx.new(|cx| NameInput::new(String::new(), window, cx));
        let at = workspace.clone();
        let agent_sessions = cx.new(|cx| crate::agent_sessions::SessionsGroup::new(at, cx));
        sound_subs.push(cx.observe(&agent_sessions, |_, _, cx| cx.notify()));
        let sessions = agent_sessions.clone();
        let at = workspace.clone();
        let storage = cx.new(|cx| crate::storage::StoragePage::new(at, sessions, cx));
        // Its "Manage →": Settings → Agents, at that agent's sessions.
        sound_subs.push(cx.subscribe(
            &storage,
            |this, _, crate::storage::ManageSessions(agent), cx| {
                this.select(Section::Agents, cx);
                (this.agent_sessions).update(cx, |group, cx| group.show_list(agent, cx));
            },
        ));
        let asked = workspace.clone();
        let agents_page = cx.new(|cx| {
            crate::accounts::AgentsPage::new(
                move |ask, window, cx| {
                    let _ = asked.update(cx, |w, cx| w.sign_in_asked(ask, window, cx));
                },
                cx,
            )
        });
        let plugin_subs = vec![
            // A plugin installed or removed changes the theme list, so the Appearance page
            // is rebuilt without reopening the panel.
            cx.observe_global::<plugins::Plugins>(|this, cx| {
                (this.themes, this.theme_plugins, this.swatches) = theme_lists(cx);
                cx.notify();
            }),
            cx.subscribe_in(&plugin_link, window, |_, input, event, window, cx| {
                if let NameInputEvent::Confirm(text) = event {
                    // Enter with focus in the box is Install; a blur is not.
                    if gpui::Focusable::focus_handle(input.read(cx), cx).is_focused(window) {
                        plugins::install(text, window, cx);
                    }
                }
            }),
        ];

        Self {
            focus_handle,
            section,
            themes,
            theme_plugins,
            swatches,
            fonts,
            installed,
            default_family,
            preview: Rc::default(),
            workspace,
            tips_dismissed,
            font_menu: false,
            scroll: ScrollHandle::new(),
            _workspace: workspace_sub,
            sound_inputs,
            _sounds: sound_subs,
            plugin_link,
            _plugins: plugin_subs,
            plugin_fields: Vec::new(),
            agent_updates: cx.new(agent_updates::UpdatesGroup::new),
            agents_page,
            temp_files: cx.new(crate::temp_files::TempFilesRow::new),
            agent_sessions,
            storage,
            remote_page: cx.new(crate::flying_fuxx::RemotePage::new),
        }
    }

    #[cfg(feature = "ui-shots")]
    pub(crate) fn agents_page(&self) -> gpui::Entity<crate::accounts::AgentsPage> {
        self.agents_page.clone()
    }

    /// The section shown.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn section(&self) -> Section {
        self.section
    }

    /// For the screenshots: show `section`, with the tips card dismissed or not.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shown_as(&mut self, section: Section, tips_dismissed: bool) {
        self.section = section;
        self.tips_dismissed = tips_dismissed;
    }

    /// For the screenshots: the page's scroll.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn scroll_for_shots(&self) -> ScrollHandle {
        self.scroll.clone()
    }

    /// Show `section` from its top, and open on it next time in this run.
    pub(crate) fn select(&mut self, section: Section, cx: &mut Context<Self>) {
        if section != self.section {
            self.scroll.set_offset(point(px(0.0), px(0.0)));
            arrived(section, cx);
        }
        self.section = section;
        self.font_menu = false;
        cx.set_global(LastSection(section));
        cx.notify();
    }

    /// Save each sound field whose text isn't its saved link.
    fn save_fields(&self, cx: &mut App) {
        let texts: Vec<String> = self
            .sound_inputs
            .iter()
            .map(|input| input.read(cx).text().to_string())
            .collect();
        let saved = fuxx_ui::platform::sounds::SoundPrefs::get(cx).links.clone();
        for i in unsaved_fields(&texts, &saved) {
            let key = SoundKey::ALL[i];
            apply(cx, key.key(), &sounds::values(&texts[i]));
        }
    }

    /// A sound's link field has the keys.
    fn field_focused(&self, window: &Window, cx: &App) -> bool {
        self.sound_inputs
            .iter()
            .chain(std::iter::once(&self.plugin_link))
            .chain(self.plugin_fields.iter().map(|f| &f.input))
            .any(|input| input.focus_handle(cx).contains_focused(window, cx))
    }

    /// Esc closes the font list, else the panel (not while a field has the keys: it's the
    /// field's); up and down move through the sections.
    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        let key = event.keystroke.key.as_str();
        if key == "escape" {
            if self.font_menu {
                self.font_menu = false;
                cx.notify();
                cx.stop_propagation();
            } else if dismiss_on_escape(self.field_focused(window, cx)) {
                cx.emit(DismissEvent);
                cx.stop_propagation();
            }
            return;
        }
        if self.field_focused(window, cx) {
            return;
        }
        let down = match key {
            "down" => true,
            "up" => false,
            _ => return,
        };
        self.select(self.section.step(down), cx);
        cx.stop_propagation();
    }

    /// The sections down the left: "Settings", the sections (a soft fill on the one shown), and
    /// fuxx's version at the foot.
    fn nav(&self, ui: UiColors, cx: &Context<Self>) -> Div {
        div()
            .flex_none()
            .w(px(NAV_WIDTH))
            .h_full()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .px(px(10.0))
            .pt(px(18.0))
            .pb(px(14.0))
            .rounded_l(px(PANEL_RADIUS))
            .bg(hsla(ui.sidebar_background))
            .border_r_1()
            .border_color(hsla(ui.divider))
            .child(
                div()
                    .pl(px(10.0))
                    .pb(px(6.0))
                    .text_size(px(12.0))
                    .text_color(hsla(ui.text_faint))
                    .child("Settings"),
            )
            .children(Section::ALL.iter().enumerate().map(|(i, &section)| {
                let current = section == self.section;
                let ink = if current { ui.text } else { ui.text_dim };
                div()
                    .id(("section", i))
                    .h(px(NAV_ROW))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(10.0))
                    .rounded(px(9.0))
                    .text_size(px(ROW_NAME_SIZE))
                    .text_color(hsla(ink))
                    .when(current, |r| r.bg(hsla(ui.row_active)))
                    .when(!current, |r| r.hover(|s| s.bg(hsla(ui.row_hover))))
                    .cursor_pointer()
                    .child(fuxx_ui::icons::icon(section.icon(), px(14.0), hsla(ink)))
                    .child(section.title())
                    .on_click(
                        cx.listener(move |this, _: &ClickEvent, _, cx| this.select(section, cx)),
                    )
            }))
            .child(div().flex_1())
            .child(
                div()
                    .px(px(10.0))
                    .text_size(px(EXPLANATION_SIZE))
                    .text_color(hsla(ui.text_faint))
                    .child(format!("fuxx {}", env!("CARGO_PKG_VERSION"))),
            )
    }

    /// The page: its title, the line under it, (Appearance) the preview, then its groups.
    fn page(&self, theme: Theme, ui: UiColors, cx: &Context<Self>) -> impl IntoElement {
        let section = self.section;
        let page = div()
            .id("preferences-page")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .px(px(PAGE_PAD_X))
            .pt(px(PAGE_PAD_TOP))
            .pb(px(PAGE_PAD_X))
            .flex()
            .flex_col();
        // Show sessions (M11az): an agent's list in place of the page.
        if section == Section::Agents && self.agent_sessions.read(cx).listing() {
            return page.child(self.agent_sessions.clone());
        }
        page.child(
            div()
                .text_size(px(TITLE_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .child(section.title()),
        )
        .child(
            div()
                .mt(px(6.0))
                .mb(px(24.0))
                .text_size(px(LEDE_SIZE))
                .text_color(hsla(ui.text_dim))
                .child(section.lede()),
        )
        .when(section == Section::Appearance, |page| {
            page.child(self.preview(theme, ui))
        })
        .children(section.groups().iter().map(|group| {
            div()
                .flex()
                .flex_col()
                .mb(px(24.0))
                .child(
                    div()
                        .mb(px(10.0))
                        .text_size(px(GROUP_TITLE_SIZE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(group.title),
                )
                .child(match group.rows {
                    [
                        Row::Own(own_rows::OwnRow {
                            shape: own_rows::Shape::Bare(draw),
                            ..
                        }),
                    ] => draw(self, ui, cx),
                    _ => self.card(group, ui, cx).into_any_element(),
                })
        }))
    }
}

/// The panel's raised shadow, and the font list's.
fn raised(ui: UiColors) -> BoxShadow {
    BoxShadow {
        color: Hsla {
            a: 0.45,
            ..hsla(ui.shadow)
        },
        offset: point(px(0.0), px(24.0)),
        blur_radius: px(64.0),
        spread_radius: px(0.0),
        inset: false,
    }
}

impl Render for PreferencesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.section == Section::Plugins {
            self.sync_plugin_fields(window, cx);
        }
        let theme = *cx.theme();
        let ui = theme.ui();
        let close = div()
            .id("preferences-close")
            .absolute()
            .top(px(16.0))
            .right(px(18.0))
            .size(px(CLOSE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.0))
            .text_size(px(15.0))
            .text_color(hsla(ui.text_dim))
            .hover(|s| s.bg(hsla(ui.row_hover)).text_color(hsla(ui.text)))
            .cursor_pointer()
            .child("\u{2715}")
            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(DismissEvent)));
        // While the font list is open, a click anywhere else on the panel closes it.
        let backdrop = self.font_menu.then(|| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.font_menu = false;
                        cx.notify();
                    }),
                )
        });
        div()
            .key_context("Preferences")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|_, _: &CloseSession, _, cx| cx.emit(DismissEvent)))
            .on_key_down(cx.listener(Self::on_key_down))
            .relative()
            .size_full()
            .flex()
            .flex_row()
            .rounded(px(PANEL_RADIUS))
            .bg(hsla(ui.panel))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .shadow(vec![raised(ui)])
            .text_size(px(ROW_NAME_SIZE))
            .text_color(hsla(ui.text))
            .child(self.nav(ui, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_w(px(0.0))
                    .h_full()
                    .child(self.page(theme, ui, cx))
                    .child(close),
            )
            .children(backdrop)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "recorded_tests.rs"]
mod recorded;
