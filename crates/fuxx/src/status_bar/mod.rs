//! The status bar (M11i): a `STATUS_BAR` bar along the window's bottom edge, on the canvas, about the
//! followed terminal (`right_sidebar.followed`: the focused one, or the last one shown).
//!
//! Left (M11bb): a gauge and fuxx's total memory and CPU (`1.8 GB · 12%`); a click opens the
//! resources popover. Right: the usage strip, the ports chip (M11bc: every TCP port listening
//! under fuxx, `:3000` or `3 ports`; a click opens the ports popover), then the update pill
//! (moved here from above the sidebar's footer).
//!
//! Short of room, pieces go in a fixed order (`fit_status_bar`): the update pill's version, the
//! ports chip down to its count, the usage strip's resets, the CPU, the usage strip down to one
//! agent, the memory, the usage strip, the ports chip. The gauge and the update pill always
//! show.
//!
//! The ports come with M11bb's read (`resources_watch`): one `lsof` over fuxx's processes every
//! 5 s while the window is seen and the bar is on (`ports_rows`, `ports_state`).
//!
//! `status_word`, `word_text` and `fit_status_bar` are pure and tested here; the drawing is
//! checked by the `status-bar` ui-shots.

mod network_popover;
pub(crate) mod network_rows;
pub(crate) mod network_state;
mod network_watch;
mod ports_popover;
pub(crate) mod ports_rows;
pub(crate) mod ports_state;
mod ports_stop;
mod ports_watch;
mod resources_popover;
pub(crate) mod resources_rows;
pub(crate) mod resources_state;
mod resources_watch;

pub(crate) use ports_state::Ports;
/// The popover's sizes, for the screenshots' clicks and pixel checks.
#[cfg(feature = "ui-shots")]
pub(crate) use resources_popover::{
    HEADER as POPOVER_HEADER, ROW as POPOVER_ROW, WIDTH as POPOVER_WIDTH,
};
pub(crate) use resources_state::Resources;

use std::time::Duration;

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{
    AnyElement, AnyView, ClickEvent, Context, FontWeight, HighlightStyle, MouseButton,
    MouseDownEvent, SharedString, StyledText, TextStyle, Window, div, prelude::*, px,
};

use crate::sidebar::tabular;
use crate::sidebar_toggle::Tip;
use crate::tab_bar::{Glyph, glyph};
use crate::updater;
use crate::workspace::Workspace;
use fuxx_term::procs::ProgramState;
use fuxx_term::resources::{Cost, memory_text};
use fuxx_term::status::{Status, age_label};
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::size::STATUS_BAR;

/// Between a status word and its age (`Working · 4m`), and a waiting row's status and question.
pub const SEPARATOR: &str = " · ";

/// The space at each end of the bar, and between its items.
pub const PAD: f32 = 16.0;
pub const ITEM_GAP: f32 = 14.0;
/// The bar's text size (M11al §7; not `text::META`, plan-time call 8).
pub const TEXT: f32 = 12.0;
/// The resources' gauge (M11bb), and the space between it and the total.
pub const RESOURCE_ICON: f32 = 12.0;
pub const RESOURCE_GAP: f32 = 6.0;
/// The bar's chips (the ports, the usage strip): height, side padding, corners.
pub const CHIP: f32 = 16.0;
pub const CHIP_PAD: f32 = 6.0;
pub const CHIP_RADIUS: f32 = 4.0;
/// The ports chip's icon, and the space between it and the words (M11bc).
pub const PORT_ICON: f32 = 12.0;
pub const PORT_GAP: f32 = 4.0;
/// The update pill: its height, corners, package glyph, the glyph's space before the words,
/// and the room at each end inside it.
pub const PILL: f32 = 16.0;
pub const PILL_RADIUS: f32 = 8.0;
pub const PILL_ICON: f32 = 12.0;
pub const PILL_GAP: f32 = 6.0;
pub const PILL_PAD: f32 = 8.0;
/// The usage strip (M11ap): an agent's logo, the gap between its parts, the gap between agents.
pub const USAGE_LOGO: f32 = 12.0;
pub const USAGE_GAP: f32 = 4.0;
pub const USAGE_AGENT_GAP: f32 = 10.0;
/// The usage popover opens after the pointer rests on the strip this long, and closes after it
/// has left the strip and the popover this long (Orca-style, 2026-11-22).
pub const USAGE_OPEN_DELAY: Duration = Duration::from_millis(150);
pub const USAGE_CLOSE_DELAY: Duration = Duration::from_millis(250);
/// Its colours, fixed whatever the theme (M11e's blue, as asked): the fill, hovered, and its
/// words; the version part (` · v0.3.2`) is the words' white at this opacity.
pub(crate) const UPDATE_FILL: Rgb = Rgb {
    r: 0x1F,
    g: 0x6F,
    b: 0xEB,
};
pub(crate) const UPDATE_HOVER: Rgb = Rgb {
    r: 0x1A,
    g: 0x5F,
    b: 0xCC,
};
pub(crate) const UPDATE_TEXT: Rgb = Rgb {
    r: 0xFF,
    g: 0xFF,
    b: 0xFF,
};
pub(crate) const UPDATE_VERSION_ALPHA: f32 = 0.75;
/// The bar's room is measured this much short, so what the layout rounds up never pushes the
/// update pill past the bar's end.
const SLACK: f32 = 4.0;

/// The word after the status mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusWord {
    Working,
    NeedsInput,
    Done,
    /// Idle, a program other than the shell running there.
    Running,
    /// Idle at the shell's prompt.
    Ready,
    /// Idle, what runs there not known.
    Idle,
}

/// The word for a terminal in `status` running `program`.
pub fn status_word(status: Status, program: &ProgramState) -> StatusWord {
    match (status, program) {
        (Status::Working, _) => StatusWord::Working,
        (Status::Waiting, _) => StatusWord::NeedsInput,
        (Status::Done, _) => StatusWord::Done,
        (Status::Idle, ProgramState::Running(_)) => StatusWord::Running,
        (Status::Idle, ProgramState::Prompt) => StatusWord::Ready,
        (Status::Idle, ProgramState::Unknown) => StatusWord::Idle,
    }
}

/// The word as the bar says it: `Cultivating` (working), `Needs input` and `Done` with how long (`age`, as a
/// sidebar row's: `4m`) after ` · `; the idle words alone.
pub fn word_text(word: StatusWord, age: Option<Duration>) -> String {
    let news = match word {
        StatusWord::Working => "Cultivating",
        StatusWord::NeedsInput => "Needs input",
        StatusWord::Done => "Done",
        StatusWord::Running => return "Running".into(),
        StatusWord::Ready => return "Ready".into(),
        StatusWord::Idle => return "Idle".into(),
    };
    match age {
        Some(age) => format!("{news}{SEPARATOR}{}", age_label(age)),
        None => news.into(),
    }
}

/// Whether `word` is news, said with how long it has been so.
fn news(word: StatusWord) -> bool {
    matches!(
        word,
        StatusWord::Working | StatusWord::NeedsInput | StatusWord::Done
    )
}

/// How wide each piece is drawn (0: it isn't there), measured as the bar draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Measured {
    /// The resources' total (`1.8 GB · 12%`), and the memory alone (the gauge itself is always
    /// `RESOURCE_ICON`; 0: nothing read yet).
    pub resources_full: f32,
    pub resources_memory: f32,
    /// The ports chip (`:3000`, `3 ports`), and the chip with its count alone (`3`).
    pub ports: f32,
    pub ports_count: f32,
    /// The update pill with its version, and without.
    pub update_wide: f32,
    pub update_narrow: f32,
    /// The usage strip (M11ap): every agent with its reset, without, and the tightest alone.
    pub usage_full: f32,
    pub usage_short: f32,
    pub usage_one: f32,
    /// The ports popover is open: its chip (what it hangs from) stays, down to its count.
    pub ports_pinned: bool,
}

/// The usage strip as shown (M11ap).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageShown {
    Full,
    /// No resets.
    Short,
    /// The tightest agent alone, its percent only.
    One,
    Hidden,
}

/// The ports chip as shown (M11bc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortsShown {
    /// Its icon and `:3000` / `3 ports`.
    Full,
    /// Its icon and the count alone.
    Count,
    None,
}

/// The resources' total as shown (M11bb).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourcesShown {
    /// The memory and the CPU.
    Full,
    MemoryOnly,
    /// The gauge alone.
    IconOnly,
}

/// What the bar shows, fitted to its room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub update_wide: bool,
    pub ports: PortsShown,
    pub resources: ResourcesShown,
    pub usage: UsageShown,
}

/// Everything shown, nothing cut.
const ALL: Shown = Shown {
    update_wide: true,
    ports: PortsShown::Full,
    resources: ResourcesShown::Full,
    usage: UsageShown::Full,
};

/// How wide the bar's content is with `shown` (its end padding not included): the gauge and
/// its total (`RESOURCE_GAP` before it), then the right side's pieces there with `ITEM_GAP`
/// between them, at least `ITEM_GAP` between the left side and the right.
pub fn needed(m: &Measured, shown: &Shown) -> f32 {
    // Pieces not there (0 wide) take no gap either.
    let after = |gap: f32, width: f32| if width > 0.0 { gap + width } else { 0.0 };
    let total = match shown.resources {
        ResourcesShown::Full => m.resources_full,
        ResourcesShown::MemoryOnly => m.resources_memory,
        ResourcesShown::IconOnly => 0.0,
    };
    let left = RESOURCE_ICON + after(RESOURCE_GAP, total);
    let ports = match shown.ports {
        PortsShown::Full => m.ports,
        PortsShown::Count => m.ports_count,
        PortsShown::None => 0.0,
    };
    let update = if shown.update_wide {
        m.update_wide
    } else {
        m.update_narrow
    };
    let usage = match shown.usage {
        UsageShown::Full => m.usage_full,
        UsageShown::Short => m.usage_short,
        UsageShown::One => m.usage_one,
        UsageShown::Hidden => 0.0,
    };
    // The right side's pieces there, `ITEM_GAP` apart: the usage strip, the ports, the update.
    let parts = [usage, ports, update];
    let there = parts.iter().filter(|w| **w > 0.0).count();
    let right = parts.iter().sum::<f32>() + ITEM_GAP * there.saturating_sub(1) as f32;
    left + after(ITEM_GAP, right)
}

/// What fits in `room` (the bar's width less its end padding): everything if it can; else
/// pieces go in this order until the rest fits: the update pill's version, the ports chip down
/// to its count, the usage strip's resets (M11ap), the CPU, the usage strip down to its
/// tightest agent, the memory, the usage strip, and last the ports chip (not while its popover is
/// open). The gauge and the update pill (its short form) always show.
pub fn fit_status_bar(m: &Measured, room: f32) -> Shown {
    let mut shown = ALL;
    let steps: [fn(&mut Shown); 8] = [
        |s| s.update_wide = false,
        |s| s.ports = PortsShown::Count,
        |s| s.usage = UsageShown::Short,
        |s| s.resources = ResourcesShown::MemoryOnly,
        |s| s.usage = UsageShown::One,
        |s| s.resources = ResourcesShown::IconOnly,
        |s| s.usage = UsageShown::Hidden,
        |s| s.ports = PortsShown::None,
    ];
    // With no usage strip (nothing read), its steps change nothing: skipped.
    let usage_steps = [2, 4, 6];
    for (i, step) in steps.into_iter().enumerate() {
        if needed(m, &shown) <= room {
            break;
        }
        if m.usage_full == 0.0 && usage_steps.contains(&i) {
            continue;
        }
        if m.ports_pinned && i == steps.len() - 1 {
            continue;
        }
        step(&mut shown);
    }
    shown
}

/// The bar's words for fuxx's `total` as `shown`: `1.8 GB · 12%`, `1.8 GB`, or none (the gauge
/// alone; nothing read yet).
pub fn bar_text(total: Option<Cost>, shown: ResourcesShown) -> Option<String> {
    let total = total?;
    let memory = memory_text(total.footprint);
    match shown {
        ResourcesShown::Full => Some(format!("{memory}{SEPARATOR}{:.0}%", total.cpu)),
        ResourcesShown::MemoryOnly => Some(memory),
        ResourcesShown::IconOnly => None,
    }
}

/// What is said about the followed terminal or agent tab (`Workspace::status_bar_facts`): the
/// Activity header's words.
#[derive(Clone, Debug, PartialEq)]
pub struct BarFacts {
    pub status: Status,
    /// The word as said (`Working · 4m`).
    pub text: String,
}

/// How wide `text` is drawn at the bar's size (the UI font, `weight`, tabular figures when
/// `tabular`).
pub(crate) fn text_width(
    text: &str,
    weight: FontWeight,
    tabular_figures: bool,
    window: &Window,
) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let mut font = TextStyle::default().font();
    font.weight = weight;
    if tabular_figures {
        font.features = tabular();
    }
    let run = gpui::TextRun {
        len: text.len(),
        font,
        color: hsla(UPDATE_TEXT),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window.text_system().shape_line(
        SharedString::from(text.to_string()),
        px(TEXT),
        &[run],
        None,
    );
    f32::from(line.width())
}

/// The room the status bar takes at the window's bottom: `STATUS_BAR`, or none while
/// Settings → General → Status Bar is off (M11v part 3). The footer's popovers sit above it.
pub(crate) fn status_bar_room(cx: &gpui::App) -> f32 {
    if cx.global::<crate::appearance::Appearance>().status_bar {
        STATUS_BAR
    } else {
        0.0
    }
}

impl Workspace {
    /// What the status bar says about the followed terminal (`right_sidebar.followed`): none
    /// with no terminal followed.
    pub(crate) fn status_bar_facts(&self) -> Option<BarFacts> {
        // An agent tab followed: its status.
        if let Some(slot) = self
            .right_sidebar
            .followed_agent
            .and_then(|tab| self.agents.get(&tab))
        {
            // Asleep (M11ba): "Idle", not the "Ready" of a tab that never spoke.
            let program = match slot.asleep {
                true => ProgramState::Unknown,
                false => ProgramState::Prompt,
            };
            let word = status_word(slot.shown_status(), &program);
            return Some(BarFacts {
                status: slot.shown_status(),
                text: word_text(word, news(word).then(|| slot.since.elapsed())),
            });
        }
        let id = self.right_sidebar.followed?;
        let s = self.sessions.items().iter().find(|s| s.id == id)?;
        // What runs over SSH is on the other machine: not looked up.
        let program = match s.ssh {
            Some(_) => ProgramState::Unknown,
            None => self.programs.state(id),
        };
        let word = status_word(s.status, &program);
        Some(BarFacts {
            status: s.status,
            text: word_text(word, news(word).then(|| s.status_since.elapsed())),
        })
    }

    /// The pointer came onto or left the strip or its popover (Orca-style, your word,
    /// 2026-11-22): on the strip a moment (`USAGE_OPEN_DELAY`) opens the list; off both a moment
    /// (`USAGE_CLOSE_DELAY`) closes it — the gap between them never closes it on the way. The
    /// rule is the agent box's (`hover_delay::HoverDelay`, the review's finding 13).
    pub(crate) fn usage_hovered(
        &mut self,
        on_strip: Option<bool>,
        on_popover: Option<bool>,
        cx: &mut Context<Self>,
    ) {
        use crate::hover_delay::Part;
        let (part, on) = match (on_strip, on_popover) {
            (Some(on), _) => (Part::Anchor, on),
            (None, Some(on)) => (Part::Panel, on),
            (None, None) => return,
        };
        let wait = if on {
            self.usage_hover.enter(part).map(|t| (t, USAGE_OPEN_DELAY))
        } else {
            self.usage_hover.leave(part).map(|t| (t, USAGE_CLOSE_DELAY))
        };
        let Some((ticket, wait)) = wait else {
            return;
        };
        let timer = cx.background_executor().timer(wait);
        cx.spawn(async move |this, cx| {
            timer.await;
            this.update(cx, |this, cx| {
                if this.usage_hover.settle(ticket) {
                    if !this.usage_hover.is_open() {
                        this.usage_detail = None;
                    }
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// The usage popover (M11ap; Orca-style since 2026-11-22): above the strip, its right edge on
    /// the strip's. A short list — "Usage", when it was last read and a refresh (turning while a
    /// read runs), then a row per agent: its logo, name, a small bar and the tightest limit's
    /// percent and reset. Hovering a row shows that agent's limits beside the list, in the box
    /// panel's rows. It closes as the pointer leaves it and the strip, on Esc, or a press outside.
    fn usage_popover(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        use crate::agent_catalog::{Catalogs, Lookup};
        use crate::icons::{Icon, icon};
        use crate::usage_strip::StripValue;
        use crate::usage_view::UsageInk;
        use gpui::{
            Animation, AnimationExt, Transformation, anchored, deferred, percentage, point,
        };
        let theme = cx.global::<crate::appearance::Appearance>().theme;
        let ink = UsageInk::of(&theme);
        let catalogs = cx.try_global::<Catalogs>();
        let now_unix = fuxx_base::clock::now_unix() as i64;
        let offset = fuxx_base::clock::utc_offset(now_unix as u64 * 1000);
        let agents = crate::usage_strip::strip_agents(catalogs, now_unix);
        let reading = agents.iter().any(|a| {
            catalogs.is_some_and(|c| matches!(c.usage_last(a.name), Some(Lookup::Loading)))
        });
        let updated = agents
            .iter()
            .filter_map(|a| catalogs.and_then(|c| c.usage_ready_at(a.name)))
            .max()
            .map(|at| {
                let ago = std::time::Instant::now()
                    .saturating_duration_since(at)
                    .as_secs();
                if ago < 60 {
                    "Updated just now".to_string()
                } else {
                    format!("Updated {}m ago", ago / 60)
                }
            });
        let spin = icon(Icon::Reload, px(14.), hsla(ui.text_dim));
        let refresh_icon: AnyElement = if reading {
            spin.with_animation(
                "usage-refresh-spin",
                Animation::new(std::time::Duration::from_millis(800)).repeat(),
                |svg, t| svg.with_transformation(Transformation::rotate(percentage(t))),
            )
            .into_any_element()
        } else {
            spin.into_any_element()
        };
        // A light hover, as the menus' (the lead designer's review, 2026-11-22: `panel_hover`
        // was much heavier in Latte, against "one light").
        let hover = fuxx_ui::theme::mix(ui.panel, theme.foreground, 0.04);
        let header = div()
            .h(px(28.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(hsla(ui.text))
                    .child("Usage"),
            )
            .children(updated.map(|u| {
                div()
                    .text_size(px(fuxx_ui::theme::tokens::text::META))
                    .text_color(hsla(ui.text_dim))
                    .child(u)
            }))
            .child(div().flex_1())
            .child(
                div()
                    .id("usage-refresh")
                    .size(px(22.))
                    .rounded(px(6.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(!reading, |d| {
                        d.cursor_pointer()
                            .hover(move |s| s.bg(hsla(hover)))
                            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                                let home = fuxx_base::paths::home().unwrap_or_default();
                                for &p in fuxx_agent::providers::all() {
                                    crate::agent_catalog::load_usage(p, home.clone(), cx);
                                }
                            }))
                    })
                    .tooltip(|_, cx| -> AnyView { cx.new(|_| Tip("Refresh usage".into())).into() })
                    .child(refresh_icon),
            );
        // A row per agent: the tightest limit at a glance; hovering it shows the detail.
        self.usage_rows_at.borrow_mut().clear();
        let rows: Vec<AnyElement> = agents
            .iter()
            .map(|agent| {
                let name = agent.name;
                let (pct, reset, used) = match agent.value {
                    StripValue::Used { used, reset_in } => (
                        format!("{used}%"),
                        reset_in.map(crate::usage_strip::short_reset),
                        Some(used),
                    ),
                    StripValue::Reading => ("\u{2026}".into(), None, None),
                };
                let (bar, pct_ink) = used.map_or((ink.bar_ok, ui.text_dim), |u| ink.band(u));
                let shown = self.usage_detail == Some(name);
                let at = self.usage_rows_at.clone();
                let measure = gpui::canvas(
                    move |b, _, _| at.borrow_mut().push((name, b)),
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full();
                div()
                    .id(SharedString::from(format!("usage-row-{name}")))
                    .relative()
                    .h(px(32.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .font_features(tabular())
                    .when(shown, |d| d.bg(hsla(hover)))
                    .hover(move |s| s.bg(hsla(hover)))
                    .child(measure)
                    .children(
                        agent
                            .logo
                            .and_then(|l| crate::logos::image(l, 14., cx))
                            .map(|img| gpui::img(img).size(px(14.))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(hsla(ui.text))
                            .child(agent.label),
                    )
                    .children(reset.map(|r| {
                        div()
                            .text_size(px(fuxx_ui::theme::tokens::text::META))
                            .text_color(hsla(ui.text_dim))
                            .child(r)
                    }))
                    .children(used.map(|u| {
                        div()
                            .w(px(40.))
                            .h(px(4.))
                            .rounded(px(2.))
                            .bg(hsla(ink.track))
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(f32::from(u.min(100)) / 100.))
                                    .rounded(px(2.))
                                    .bg(hsla(bar)),
                            )
                    }))
                    .child(
                        div()
                            .min_w(px(36.))
                            .flex()
                            .justify_end()
                            .text_color(hsla(pct_ink))
                            .child(pct),
                    )
                    .child(icon(Icon::ChevronRight, px(12.), hsla(ui.text_dim)))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if *hovered && this.usage_detail != Some(name) {
                            this.usage_detail = Some(name);
                            cx.notify();
                        }
                    }))
                    .into_any_element()
            })
            .collect();
        let list = crate::overlay_panel::shell(&ui, crate::agent_box::USAGE_WIDTH)
            .id("usage-popover")
            .p(px(4.))
            .gap(px(0.))
            .child(header)
            .children(rows);
        // The hovered agent's limits beside the list.
        let detail = self
            .usage_detail
            .and_then(|name| agents.iter().find(|a| a.name == name))
            .map(|agent| {
                let failed = catalogs
                    .is_some_and(|c| matches!(c.usage_last(agent.name), Some(Lookup::Failed(_))));
                let header = div()
                    .h(px(28.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .children(
                        agent
                            .logo
                            .and_then(|l| crate::logos::image(l, 14., cx))
                            .map(|img| gpui::img(img).size(px(14.))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(hsla(ui.text))
                            .child(agent.label),
                    )
                    .when(failed, |d| {
                        d.child(
                            div()
                                .text_size(px(fuxx_ui::theme::tokens::text::META))
                                .text_color(hsla(ui.text_dim))
                                .child("Couldn't refresh"),
                        )
                    })
                    .into_any_element();
                // Its accounts under its name, to switch the active one (M11aw).
                let header = div()
                    .flex()
                    .flex_col()
                    .child(header)
                    .children(crate::accounts::popover_row(agent.name, &ui, cx))
                    .into_any_element();
                // The agent box's usage panel, with the agent's name over it (one look: your
                // words, 2026-11-22, "why can't we just reuse it").
                let rows =
                    crate::usage_view::agent_rows(agent.name, None, catalogs, now_unix, offset);
                let items = crate::usage_view::limit_items(rows, &ui, &ink, |_, row| {
                    row.into_any_element()
                });
                crate::usage_view::limits_panel("usage-detail-body", Some(header), items, &ui)
                    .id("usage-detail")
            });
        // The panels' box blocks the mouse, not each panel: a panel that did would hide the
        // pointer from this box's hover, and the popover closed under a resting pointer (your
        // report, 2026-11-22).
        let panels = div()
            .id("usage-panels")
            .occlude()
            .flex()
            .items_end()
            .gap(px(6.))
            .children(detail)
            .child(list)
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.usage_hovered(None, Some(*hovered), cx)
            }))
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                // A press on the strip is its own, not "outside".
                if this
                    .usage_strip_at
                    .get()
                    .is_some_and(|b| b.contains(&event.position))
                {
                    return;
                }
                this.usage_hover.close();
                this.usage_detail = None;
                cx.notify();
            }));
        div()
            .absolute()
            .top_0()
            .right_0()
            .child(deferred(
                anchored()
                    .anchor(gpui::Anchor::BottomRight)
                    .offset(point(px(0.), px(-6.)))
                    .snap_to_window_with_margin(px(8.))
                    .child(panels),
            ))
            .into_any_element()
    }

    /// The status bar (see the module): 22 pt along the window's bottom, on the canvas. Each
    /// piece is measured as drawn, then fitted to the window's width (`fit_status_bar`).
    pub(crate) fn render_status_bar(
        &mut self,
        ui: UiColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        crate::chrome_cache::bump(crate::chrome_cache::Counted::StatusBar);
        let update = cx.try_global::<updater::Updates>().map(|u| u.state.clone());
        let wide = update.as_ref().and_then(|s| updater::button(s, true));
        let narrow = update.as_ref().and_then(|s| updater::button(s, false));

        // Measured as drawn.
        let pill = |b: &Option<updater::UpdateButton>| {
            b.as_ref().map_or(0.0, |b| {
                let words = text_width(&b.text(), FontWeight::MEDIUM, false, window);
                PILL_PAD + PILL_ICON + PILL_GAP + words + PILL_PAD
            })
        };
        // The ports chip (M11bc): its icon and `:3000` / `3 ports`, or the count alone.
        let port_words = ports_rows::chip_text(self.ports.rows(), self.ports.open());
        let port_count = self.ports.rows().len().to_string();
        let port_chip = |t: &str| {
            CHIP_PAD
                + PORT_ICON
                + PORT_GAP
                + text_width(t, FontWeight::NORMAL, true, window)
                + CHIP_PAD
        };
        // The resources' total (M11bb), whole and the memory alone.
        let total = self.resources.shown().map(|b| b.total);
        let tab_text =
            |t: Option<String>| t.map_or(0.0, |t| text_width(&t, FontWeight::NORMAL, true, window));
        // The usage strip (M11ap): each agent's logo, percent and reset, measured as drawn.
        let now_unix = fuxx_base::clock::now_unix() as i64;
        let agents = crate::usage_strip::strip_agents(
            cx.try_global::<crate::agent_catalog::Catalogs>(),
            now_unix,
        );
        let texts: Vec<(String, Option<String>, Option<u8>)> = agents
            .iter()
            .map(|a| match a.value {
                crate::usage_strip::StripValue::Used { used, reset_in } => (
                    format!("{used}%"),
                    reset_in.map(crate::usage_strip::short_reset),
                    Some(used),
                ),
                crate::usage_strip::StripValue::Reading => ("\u{2026}".into(), None, None),
            })
            .collect();
        let tab_w = |t: &str| text_width(t, FontWeight::NORMAL, true, window);
        let agent_w = |(pct, reset, _): &(String, Option<String>, Option<u8>), resets: bool| {
            USAGE_LOGO
                + USAGE_GAP
                + tab_w(pct)
                + reset
                    .as_deref()
                    .filter(|_| resets)
                    .map_or(0.0, |r| USAGE_GAP + tab_w(r))
        };
        let strip_w = |resets: bool| {
            if texts.is_empty() {
                return 0.0;
            }
            2.0 * CHIP_PAD
                + texts.iter().map(|t| agent_w(t, resets)).sum::<f32>()
                + USAGE_AGENT_GAP * (texts.len() - 1) as f32
        };
        // The tightest agent alone: its percent only.
        let tightest_ix = texts
            .iter()
            .enumerate()
            .max_by_key(|(_, t)| t.2.unwrap_or(0))
            .map(|(i, _)| i);
        let usage_widths = (
            strip_w(true),
            strip_w(false),
            tightest_ix.map_or(0.0, |i| 2.0 * CHIP_PAD + agent_w(&texts[i], false)),
        );
        let m = Measured {
            resources_full: tab_text(bar_text(total, ResourcesShown::Full)),
            resources_memory: tab_text(bar_text(total, ResourcesShown::MemoryOnly)),
            ports: port_words.as_deref().map_or(0.0, port_chip),
            ports_count: port_words.as_ref().map_or(0.0, |_| port_chip(&port_count)),
            update_wide: pill(&wide),
            update_narrow: pill(&narrow),
            usage_full: usage_widths.0,
            usage_short: usage_widths.1,
            usage_one: usage_widths.2,
            ports_pinned: self.ports.open(),
        };
        let bar_width = f32::from(window.viewport_size().width);
        let room = bar_width - 2.0 * PAD - SLACK;
        let shown = fit_status_bar(&m, room);

        // The left side (M11bb): the gauge and fuxx's total; a click opens the resources popover.
        let left = {
            use crate::icons::{Icon, icon};
            let words = bar_text(total, shown.resources);
            div()
                .id("status-resources")
                .relative()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(RESOURCE_GAP))
                .cursor_pointer()
                .text_color(hsla(ui.text_dim))
                .hover(move |s| s.text_color(hsla(ui.text)))
                .child(icon(Icon::Gauge, px(RESOURCE_ICON), hsla(ui.text_dim)))
                // Where it is: a press on it isn't "outside" the popover.
                .child({
                    let at = self.resources.gauge_at.clone();
                    gpui::canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {})
                        .absolute()
                        .size_full()
                })
                .when_some(words, |d, words| {
                    d.child(
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .font_features(tabular())
                            .child(words),
                    )
                })
                .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                    cx.stop_propagation()
                })
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.toggle_resources(cx);
                }))
                .when(self.resources.open(), |d| {
                    let window_h = f32::from(window.viewport_size().height);
                    d.child(self.resources_popover(ui, window_h, cx))
                })
        };

        // The right side: the ports chip (M11bc), then the update pill.
        let ports_el = match (shown.ports, port_words) {
            (PortsShown::None, _) | (_, None) => None,
            (shown_ports, Some(words)) => {
                use crate::icons::{Icon, icon};
                let words = match shown_ports {
                    PortsShown::Full => words,
                    _ => port_count,
                };
                let chip = div()
                    .id("status-ports")
                    .relative()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(PORT_GAP))
                    .h(px(CHIP))
                    .px(px(CHIP_PAD))
                    .rounded(px(CHIP_RADIUS))
                    .bg(hsla(ui.row_hover))
                    .font_features(tabular())
                    .text_color(hsla(ui.text_dim))
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(move |s| s.bg(hsla(ui.row_active)))
                    .child(icon(Icon::EthernetPort, px(PORT_ICON), hsla(ui.text_dim)))
                    // Where it is: a press on it isn't "outside" the popover.
                    .child({
                        let at = self.ports.chip_at.clone();
                        gpui::canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {})
                            .absolute()
                            .size_full()
                    })
                    .child(words)
                    .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                        cx.stop_propagation()
                    })
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.toggle_ports(cx);
                    }))
                    .when(self.ports.open(), |d| {
                        let window_h = f32::from(window.viewport_size().height);
                        d.child(self.ports_popover(ui, window_h, cx))
                    });
                Some(chip.into_any_element())
            }
        };
        let label = if shown.update_wide { wide } else { narrow };
        let pill_el = label.map(|label| {
            let clickable = label.clickable;
            let words = label.text();
            // The version in the same white, faded (a highlight's colour is blended over the
            // text's, so white at 75% over white would still be white).
            let faint = label.version.as_ref().map(|v| {
                let start = label.words.len();
                let style = HighlightStyle {
                    fade_out: Some(1.0 - UPDATE_VERSION_ALPHA),
                    ..Default::default()
                };
                (start..start + v.len(), style)
            });
            div()
                .id("status-update")
                .flex_none()
                .flex()
                .items_center()
                .gap(px(PILL_GAP))
                .h(px(PILL))
                .px(px(PILL_PAD))
                .rounded(px(PILL_RADIUS))
                .bg(hsla(UPDATE_FILL))
                .font_weight(FontWeight::MEDIUM)
                .text_color(hsla(UPDATE_TEXT))
                .child(glyph(Glyph::Package, UPDATE_TEXT))
                .child(
                    div()
                        .flex_none()
                        .whitespace_nowrap()
                        .child(StyledText::new(words).with_highlights(faint)),
                )
                .when(clickable, |pill| {
                    pill.cursor_pointer()
                        .hover(|style| style.bg(hsla(UPDATE_HOVER)))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                            updater::show_offer(this, window, cx)
                        }))
                })
                .into_any_element()
        });
        let usage_el = (shown.usage != UsageShown::Hidden && !agents.is_empty()).then(|| {
            let theme = cx.global::<crate::appearance::Appearance>().theme;
            let on = [ui.sidebar_background, ui.row_hover, ui.row_active];
            let pct_ink = |used: Option<u8>| match used.map(crate::agent_top::band) {
                Some(crate::agent_top::Band::Caution) => fuxx_ui::theme::readable(
                    theme.palette[3],
                    &on,
                    fuxx_ui::theme::tokens::TEXT_MIN,
                ),
                Some(crate::agent_top::Band::Critical) => fuxx_ui::theme::readable(
                    theme.palette[1],
                    &on,
                    fuxx_ui::theme::tokens::TEXT_MIN,
                ),
                _ => ui.text_dim,
            };
            let shown_ix: Vec<usize> = match shown.usage {
                UsageShown::One => tightest_ix.into_iter().collect(),
                _ => (0..agents.len()).collect(),
            };
            let resets = shown.usage == UsageShown::Full;
            let open = self.usage_hover.is_open();
            let at = self.usage_strip_at.clone();
            let measure = gpui::canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {})
                .absolute()
                .size_full();
            let strip = div()
                .id("status-usage")
                .flex_none()
                .flex()
                .items_center()
                .gap(px(USAGE_AGENT_GAP))
                .h(px(CHIP))
                .px(px(CHIP_PAD))
                .rounded(px(CHIP_RADIUS))
                .relative()
                .font_features(tabular())
                .whitespace_nowrap()
                .child(measure)
                .when(open, |d| d.bg(hsla(ui.row_active)))
                .cursor_pointer()
                .hover(move |s| s.bg(hsla(if open { ui.row_active } else { ui.row_hover })))
                .children(shown_ix.into_iter().map(|i| {
                    let (pct, reset, used) = texts[i].clone();
                    div()
                        .flex()
                        .items_center()
                        .gap(px(USAGE_GAP))
                        .children(
                            agents[i]
                                .logo
                                .and_then(|l| crate::logos::image(l, USAGE_LOGO, cx))
                                .map(|img| gpui::img(img).size(px(USAGE_LOGO))),
                        )
                        .child(div().text_color(hsla(pct_ink(used))).child(pct))
                        .when_some(reset.filter(|_| resets), |d, r| {
                            d.child(div().text_color(hsla(ui.text_dim)).child(r))
                        })
                }))
                // Orca-style (2026-11-22): the pointer on it opens the list after a moment; a
                // press opens it at once.
                .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                    this.usage_hovered(Some(*hovered), None, cx)
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        this.usage_hover.open_now();
                        cx.notify();
                    }),
                );
            // No tooltip: the list says it (your words, 2026-11-22: "remove the tooltip").
            div()
                .relative()
                .flex_none()
                .child(strip)
                .when(open, |d| d.child(self.usage_popover(ui, cx)))
                .into_any_element()
        });
        let right = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(ITEM_GAP))
            .children(usage_el)
            .children(ports_el)
            .children(pill_el);

        div()
            .id("status-bar")
            .flex_none()
            .flex()
            .items_center()
            .w_full()
            .h(px(STATUS_BAR))
            .px(px(PAD))
            .overflow_hidden()
            .text_size(px(TEXT))
            .child(left)
            // At least `ITEM_GAP` between the sides (`fit_status_bar` keeps it).
            .child(div().flex_1().min_w(px(ITEM_GAP)))
            .child(right)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
