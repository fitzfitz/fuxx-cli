//! Settings → Storage's measure (M11be): fuxx's places, the agents' folders and the open projects,
//! each with its size, Show in Finder, and Clean on the downloaded updates. Measured the first
//! time the page is drawn, off the UI thread, each result drawn as it comes; "Measure again"
//! starts over. "Manage →" asks Settings to show that agent's sessions. What's measured is kept
//! for the rest of the run when Settings closes (a measure cut short is measured again).

use std::path::PathBuf;
use std::time::Instant;

use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, EventEmitter, FontWeight, Global, SharedString,
    Subscription, WeakEntity, Window, div, prelude::*, px,
};

use super::clean::clean_updates;
use super::measure::{Inputs, measure, places_of};
use super::places::FuxxPlace;
use super::rows::{Clean, Row, measured_words, storage_rows};
use super::state::{Measured, PlaceKey, Places, StorageState};
use crate::agent_sessions::SessionsGroup;
use crate::appearance::Appearance;
use crate::preferences_plugins::action;
use crate::terminal_view::hsla;
use crate::theme::UiColors;
use crate::workspace::Workspace;
use fuxx_base::temp_files::model::size_label;

/// "Manage →" on an agent's sessions line: show Settings → Agents at `0`'s sessions.
pub(crate) struct ManageSessions(pub String);

/// The page's state while Settings is closed.
#[derive(Default)]
struct Kept(StorageState);

impl Global for Kept {}

/// A message from the measure job.
enum Found {
    Places(Places),
    Measured(Measured),
}

pub(crate) struct StoragePage {
    workspace: WeakEntity<Workspace>,
    sessions: Entity<SessionsGroup>,
    state: StorageState,
    cleaning: bool,
    _sessions: Subscription,
    _kept: Subscription,
}

impl EventEmitter<ManageSessions> for StoragePage {}

impl StoragePage {
    pub(crate) fn new(
        workspace: WeakEntity<Workspace>,
        sessions: Entity<SessionsGroup>,
        cx: &mut Context<Self>,
    ) -> Self {
        let observed = cx.observe(&sessions, |_, _, cx| cx.notify());
        // Settings closed: a measure under way stops (its sends fail), what's measured is kept.
        let kept = cx.on_release(|page, cx| {
            let mut state = std::mem::take(&mut page.state);
            state.stopped();
            cx.set_global(Kept(state));
        });
        let state = if cx.try_global::<Kept>().is_some() {
            std::mem::take(&mut cx.global_mut::<Kept>().0)
        } else {
            StorageState::default()
        };
        StoragePage {
            workspace,
            sessions,
            state,
            cleaning: false,
            _sessions: observed,
            _kept: kept,
        }
    }

    /// For the screenshots: `places` with `measured` (none: still measuring) and `open` rows.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot(&mut self, places: Places, measured: Vec<Measured>, open: &[PlaceKey]) {
        let job = self.state.start(places);
        let done = !measured.is_empty();
        for m in measured {
            self.state.take(job, m);
        }
        if done {
            self.state.done(job, Instant::now());
        }
        for &key in open {
            self.state.toggle(key);
        }
    }

    /// What's read on the UI thread before a measure (outside any draw: the workspace is read).
    fn inputs(&self, cx: &App) -> Inputs {
        let home = fuxx_base::paths::home().unwrap_or_default();
        let mut accounts = Vec::new();
        let mut claude_homes = vec![home.join(".claude")];
        if let Some(store) = cx.try_global::<crate::accounts::Store>() {
            for (agent, _) in fuxx_agent::providers::acp::account_agents() {
                for account in store.accounts().of(agent) {
                    let id = &account.id;
                    let Some(folder) = crate::accounts::Accounts::folder(store.root(), agent, id)
                    else {
                        continue;
                    };
                    if agent == "claude" {
                        let env = fuxx_agent::providers::acp::account_env(agent, &folder);
                        let dir = fuxx_agent::providers::claude::config_dir_in(&home, &env);
                        if !claude_homes.contains(&dir) {
                            claude_homes.push(dir);
                        }
                    }
                    accounts.push((agent.to_string(), account.label.clone(), folder));
                }
            }
        }
        let known = (self.workspace.upgrade())
            .map(|ws| ws.read(cx).storage_folders(cx))
            .unwrap_or_default();
        Inputs {
            home,
            dev: cfg!(debug_assertions),
            accounts,
            known,
            claude_homes,
        }
    }

    /// Starts a measure (a running one's late results are dropped).
    fn measure(&mut self, cx: &mut Context<Self>) {
        let job = self.state.start(Places::default());
        self.state.places = None;
        cx.spawn(async move |this, cx| {
            let Ok(inputs) = this.update(cx, |page, cx| page.inputs(cx)) else {
                return;
            };
            let (tx, mut rx) = mpsc::unbounded();
            cx.background_spawn(async move {
                let git = fuxx_git::run::find_git();
                let places = places_of(&inputs, git.as_deref());
                if tx.unbounded_send(Found::Places(places.clone())).is_err() {
                    return;
                }
                // Once the page is gone nobody listens: the walk stops at the next place.
                measure(&places, git.as_deref(), |m| {
                    tx.unbounded_send(Found::Measured(m)).is_ok()
                });
            })
            .detach();
            while let Some(found) = rx.next().await {
                let drawn = this.update(cx, |page, cx| {
                    match found {
                        Found::Places(places) => page.state.placed(job, places),
                        Found::Measured(m) => page.state.take(job, m),
                    }
                    cx.notify();
                });
                if drawn.is_err() {
                    return;
                }
            }
            let _ = this.update(cx, |page, cx| {
                page.state.done(job, Instant::now());
                cx.notify();
            });
        })
        .detach();
    }

    /// Whether an update is downloading (its folder's Clean is off meanwhile).
    fn downloading(cx: &App) -> bool {
        cx.try_global::<crate::updater::Updates>()
            .is_some_and(|u| matches!(u.state, crate::updater::UpdateState::Downloading(_)))
    }

    /// Empties the downloaded updates' folder off the UI thread, then its row is measured again
    /// (also when it failed: part of it may be gone); a failure says so on the row.
    fn clean(&mut self, cx: &mut Context<Self>) {
        let Some(home) = fuxx_base::paths::home() else {
            return;
        };
        if self.cleaning || cfg!(feature = "ui-shots") {
            return;
        }
        self.cleaning = true;
        let downloading = Self::downloading(cx);
        let job = self.state.job;
        cx.spawn(async move |this, cx| {
            let dir = crate::updater::cache_dir(&home);
            let (cleaned, left) = cx
                .background_spawn(async move {
                    let cleaned = clean_updates(&dir, downloading);
                    (cleaned, fuxx_base::disk::disk_usage(&dir))
                })
                .await;
            let _ = this.update(cx, |page, cx| {
                page.cleaning = false;
                match cleaned {
                    Ok(freed) => page.state.freed = Some(freed),
                    Err(problem) => {
                        eprintln!(
                            "[fuxx] storage: cleaning the downloaded updates failed: {problem}"
                        );
                        page.state.clean_problem = Some(problem);
                    }
                }
                let key = PlaceKey::Fuxx(FuxxPlace::Updates);
                let parts = page.state.sizes.get(&key).map(|m| m.parts.clone());
                let mut parts = parts.unwrap_or_default();
                parts.iter_mut().for_each(|p| p.bytes = left);
                let m = Measured {
                    key,
                    bytes: left,
                    parts,
                    changes: Vec::new(),
                };
                page.state.take(job, m);
                cx.notify();
            });
        })
        .detach();
    }

    /// The top line: "Measuring…", or how long ago and "Measure again".
    fn top_line(&self, ui: UiColors, cx: &Context<Self>) -> gpui::Div {
        let words = match (self.state.measuring, self.state.measured_at) {
            (false, Some(at)) => measured_words(at.elapsed()),
            _ => MEASURING.to_string(),
        };
        div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .px(px(16.0))
            .py(px(10.0))
            .child(quiet(words, ui).flex_1())
            .child(
                action(
                    "Measure again".into(),
                    !self.state.measuring,
                    "storage-measure".into(),
                    ui,
                )
                .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
                    if !page.state.measuring {
                        page.measure(cx);
                        cx.notify();
                    }
                })),
            )
    }

    fn row(&self, ix: usize, row: Row, ui: UiColors, cx: &Context<Self>) -> AnyElement {
        match row {
            Row::Group { title, bytes } => div()
                .flex()
                .items_center()
                .px(px(16.0))
                .pt(px(12.0))
                .pb(px(4.0))
                .text_size(px(13.0))
                .child(
                    div()
                        .flex_1()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(hsla(ui.text))
                        .child(title),
                )
                .child(size_text(bytes, ui))
                .into_any_element(),
            Row::Place {
                key,
                label,
                path,
                bytes,
                depth,
                open,
                clean,
                changes,
            } => self.place_row(
                ix,
                PlaceRow {
                    key,
                    label,
                    path,
                    bytes,
                    depth,
                    open,
                    clean,
                    changes,
                },
                ui,
                cx,
            ),
            Row::Sessions {
                agent,
                count,
                bytes,
            } => {
                let words = format!(
                    "Sessions fuxx started: {count} \u{b7} {}",
                    size_label(bytes)
                );
                indented(2)
                    .child(quiet(words, ui).flex_1())
                    .child(
                        action(
                            "Manage \u{2192}".into(),
                            true,
                            ("storage-manage", ix).into(),
                            ui,
                        )
                        .on_click(cx.listener(
                            move |_, _: &ClickEvent, _, cx| {
                                cx.emit(ManageSessions(agent.clone()));
                            },
                        )),
                    )
                    .into_any_element()
            }
            Row::Nothing => indented(2).child(quiet(NOTHING, ui)).into_any_element(),
        }
    }

    fn place_row(&self, ix: usize, p: PlaceRow, ui: UiColors, cx: &Context<Self>) -> AnyElement {
        let PlaceRow {
            key,
            label,
            path,
            bytes,
            depth,
            open,
            clean,
            changes,
        } = p;
        let color = if depth > 1 { ui.text_dim } else { ui.text };
        let mut d = indented(depth).id(("storage-row", ix));
        if let Some(open) = open {
            d = d
                .cursor_pointer()
                .child(chevron(open, ui))
                .on_click(cx.listener(move |page, _: &ClickEvent, _, cx| {
                    page.state.toggle(key);
                    cx.notify();
                }));
        }
        let name = div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .text_ellipsis()
            .whitespace_nowrap()
            .text_size(px(13.0))
            .text_color(hsla(color))
            .child(label);
        let shown = path.clone();
        d.child(name)
            .when(changes, |d| d.child(tag(CHANGES, ui)))
            .child(size_text(bytes, ui))
            .when_some(clean_button(ix, clean, self.cleaning, ui, cx), |d, b| {
                d.child(b)
            })
            .child(
                action(
                    "Show".into(),
                    shown.is_some(),
                    ("storage-show", ix).into(),
                    ui,
                )
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    if let Some(path) = shown.clone() {
                        reveal(path);
                    }
                })),
            )
            .into_any_element()
    }
}

/// A place row's parts, gathered (the row's own fields).
struct PlaceRow {
    key: PlaceKey,
    label: String,
    path: Option<PathBuf>,
    bytes: Option<u64>,
    depth: u8,
    open: Option<bool>,
    clean: Clean,
    changes: bool,
}

const MEASURING: &str = "Measuring\u{2026}";
const NOTHING: &str = "Nothing kept here.";
const CHANGES: &str = "changes";

/// A row's box, indented by its depth.
fn indented(depth: u8) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .min_h(px(36.0))
        .pl(px(16.0 + 16.0 * f32::from(depth.saturating_sub(1))))
        .pr(px(16.0))
        .py(px(4.0))
}

fn quiet(text: impl Into<SharedString>, ui: UiColors) -> gpui::Div {
    crate::accounts::quiet(text, ui)
}

fn chevron(open: bool, ui: UiColors) -> gpui::Svg {
    use crate::icons::{Icon, icon};
    let glyph = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    icon(glyph, px(12.0), hsla(ui.text_dim))
}

fn size_text(bytes: Option<u64>, ui: UiColors) -> gpui::Div {
    let text = bytes.map_or_else(|| MEASURING.to_string(), size_label);
    div()
        .flex_none()
        .text_size(px(13.0))
        .text_color(hsla(ui.text_faint))
        .child(text)
}

fn tag(text: &'static str, ui: UiColors) -> gpui::Div {
    div()
        .flex_none()
        .px(px(6.0))
        .rounded(px(4.0))
        .text_size(px(11.0))
        .text_color(hsla(ui.ring_waiting))
        .child(text)
}

/// The Clean button (or "Freed …") a place has.
fn clean_button(
    ix: usize,
    clean: Clean,
    cleaning: bool,
    ui: UiColors,
    cx: &Context<StoragePage>,
) -> Option<AnyElement> {
    let button = |enabled: bool| {
        let label = if cleaning {
            "Cleaning\u{2026}"
        } else {
            "Clean"
        };
        action(
            label.into(),
            enabled && !cleaning,
            ("storage-clean", ix).into(),
            ui,
        )
        .on_click(cx.listener(|page, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            page.clean(cx);
            cx.notify();
        }))
        .into_any_element()
    };
    match clean {
        Clean::None => None,
        Clean::Ready => Some(button(true)),
        Clean::Off => Some(button(false)),
        Clean::Freed(freed) => {
            Some(quiet(format!("Freed {}", size_label(freed)), ui).into_any_element())
        }
        Clean::Failed => Some(quiet("Couldn't clean", ui).into_any_element()),
    }
}

/// Selects `path` in Finder, off the UI thread.
fn reveal(path: PathBuf) {
    if cfg!(feature = "ui-shots") {
        return;
    }
    std::thread::spawn(move || {
        fuxx_base::proc::open([std::ffi::OsStr::new("-R"), path.as_os_str()]);
    });
}

impl Render for StoragePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Measured the first time it's drawn: nothing runs until the page is shown.
        if self.state.needs_measure() && !cfg!(feature = "ui-shots") {
            self.measure(cx);
        }
        let ui = cx.global::<Appearance>().theme.ui();
        let sessions = self.sessions.read(cx).per_agent(cx);
        let rows = storage_rows(&self.state, &sessions, Self::downloading(cx));
        div()
            .flex()
            .flex_col()
            .pb(px(8.0))
            .child(self.top_line(ui, cx))
            .children(
                rows.into_iter()
                    .enumerate()
                    .map(|(ix, row)| self.row(ix, row, ui, cx)),
            )
    }
}
