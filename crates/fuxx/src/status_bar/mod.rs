//! The status bar (M11i): a `STATUS_BAR` bar along the window's bottom edge, on the canvas, about the
//! followed terminal (`right_sidebar.followed`: the focused one, or the last one shown).
//!
//! Left (M11bb): a gauge and fuxx's total memory and CPU (`1.8 GB · 12%`); a click opens the resources popover. Then the ports
//! (M11bc, here since M11bo): how many TCP ports listen under fuxx, `3 ports`, `0 ports` too; a click opens the ports popover.
//! Right: the usage strip, then the update pill (moved here from above the sidebar's footer).
//!
//! The items are a list (`ITEMS`, Arch 3c), each in a file of its own (`resources_item`, `ports_item`, `usage_item`,
//! `update_item`). Short of room, one rule over them all (`fuxx_workspace::status::fit`) has pieces give way by their forms'
//! numbers: the update pill's version (10), the ports down to their number (20), the usage strip's resets (30), the CPU (40),
//! the usage strip down to one agent (50), the memory (60), the usage strip (70). The gauge, the ports' number and the update
//! pill always show.
//!
//! The ports come with M11bb's read (`resources_watch`): one `lsof` over fuxx's processes every
//! 5 s while the window is seen and the bar is on (`ports_rows`, `ports_state`).
//!
//! `status_word` and `word_text` are pure and tested here, with each item's forms; the drawing is
//! checked by the `status-bar` ui-shots.

mod groups;
mod groups_list;
mod keyboard;
mod left_end;
mod network_bars;
mod network_gauges;
mod network_popover;
pub(crate) mod network_rows;
pub(crate) mod network_state;
mod network_watch;
mod owners;
pub(crate) mod popover;
mod ports_item;
mod ports_popover;
mod ports_row;
pub(crate) mod ports_rows;
pub(crate) mod ports_state;
mod ports_stop;
mod ports_watch;
mod resources_gauges;
mod resources_item;
mod resources_popover;
pub(crate) mod resources_rows;
pub(crate) mod resources_state;
mod resources_watch;
mod spots;
mod update_item;
mod usage_item;
mod usage_popover;
mod usage_state;
mod view_switch;

/// The popover's sizes, for the screenshots' clicks and pixel checks.
#[cfg(feature = "ui-shots")]
pub(crate) use popover::HEADER as POPOVER_HEADER;
pub(crate) use ports_state::Ports;
pub(crate) use resources_state::Resources;
pub(crate) use usage_state::UsageItem;
/// The items' sizes and words, for the screenshots' pixel checks.
#[cfg(feature = "ui-shots")]
pub(crate) use {
    left_end::{LEFT_GAP, LEFT_ICON},
    resources_item::{ResourcesShown, bar_text},
    update_item::{PILL, PILL_GAP, PILL_ICON, PILL_PAD, UPDATE_FILL, UPDATE_HOVER, UPDATE_TEXT},
};

use std::sync::LazyLock;
use std::time::Duration;

use gpui::{AnyElement, Context, FontWeight, SharedString, TextStyle, Window, div, prelude::*, px};

use crate::window_settings::WindowSettings;
use crate::workspace::Workspace;
use fuxx_term::procs::ProgramState;
use fuxx_term::status::{Status, age_label};
use fuxx_ui::components::figures::tabular;
use fuxx_ui::theme::tokens::size::STATUS_BAR;
use fuxx_workspace::status::{Side, StatusItem, StatusPiece, fit};

/// Between a status word and its age (`Working · 4m`), and a waiting row's status and question.
pub const SEPARATOR: &str = " · ";

/// The space at each end of the bar, and between its items.
pub const PAD: f32 = 16.0;
pub const ITEM_GAP: f32 = 14.0;
/// The bar's text size (M11al §7; not `text::META`, plan-time call 8).
pub const TEXT: f32 = 12.0;
/// The bar's chips (the usage strip): height, side padding, corners.
pub const CHIP: f32 = 16.0;
pub const CHIP_PAD: f32 = 6.0;
pub const CHIP_RADIUS: f32 = 4.0;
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
    /// An agent tab finished, with this many things still running (M11bl).
    StillRunning(usize),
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

/// The word for an agent tab in `status` (`program`: as an idle one's words go) that still runs `running` things.
fn agent_word(status: Status, program: &ProgramState, running: usize) -> StatusWord {
    match running {
        0 => status_word(status, program),
        n => StatusWord::StillRunning(n),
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
        StatusWord::StillRunning(n) => return crate::tab_facts::running_words(n),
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
        color: gpui::black(),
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
    if cx.global::<WindowSettings>().status_bar {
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
            .and_then(|tab| self.agents.slot(tab))
        {
            // Asleep (M11ba): "Idle", not the "Ready" of a tab that never spoke.
            let program = match slot.asleep {
                true => ProgramState::Unknown,
                false => ProgramState::Prompt,
            };
            let word = agent_word(slot.shown_status(), &program, slot.shown_running());
            return Some(BarFacts {
                status: slot.shown_status(),
                text: word_text(word, news(word).then(|| slot.standing.since.elapsed())),
            });
        }
        let id = self.right_sidebar.followed?;
        let s = self.sessions.items().iter().find(|s| s.id == id)?;
        // What runs over SSH is on the other machine: not looked up.
        let program = match s.ssh {
            Some(_) => ProgramState::Unknown,
            None => self.programs.state(id),
        };
        let word = status_word(s.standing.status, &program);
        Some(BarFacts {
            status: s.standing.status,
            text: word_text(word, news(word).then(|| s.standing.since.elapsed())),
        })
    }
}

/// The bar's items, in its order: the left side from the left, then the right side towards the window's edge.
static ITEMS: LazyLock<[StatusItem<Workspace>; 4]> = LazyLock::new(|| {
    [
        resources_item::item(),
        ports_item::item(),
        usage_item::item(),
        update_item::item(),
    ]
});

impl Workspace {
    /// Escape: close whichever of the items' popovers is open, the keyboard back to the tab if it had it; whether one was.
    pub(crate) fn close_status_popovers(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let mut closed = false;
        for popover in ITEMS.iter().filter_map(|i| i.popover.as_ref()) {
            if (popover.is_open)(self) {
                (popover.close)(self);
                closed = true;
            }
        }
        if closed {
            self.close_popovers(window, cx);
        }
        closed
    }

    /// The status bar (see the module): 22 pt along the window's bottom, on the canvas. Each
    /// item measures its piece as it draws it, then they are fitted to the window's width (`fit`).
    pub(crate) fn render_status_bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        crate::chrome_cache::bump(crate::chrome_cache::Counted::StatusBar);
        let mut pieces: Vec<StatusPiece<Self>> = Vec::with_capacity(ITEMS.len());
        for item in ITEMS.iter() {
            pieces.extend((item.piece)(self, window, cx));
        }
        let forms: Vec<_> = pieces
            .iter()
            .map(|p| (p.side, p.forms.as_slice()))
            .collect();
        let room = f32::from(window.viewport_size().width) - 2.0 * PAD - SLACK;
        let fitted = fit(&forms, ITEM_GAP, room);
        let (mut left, mut right) = (Vec::new(), Vec::new());
        for (piece, form) in pieces.into_iter().zip(fitted) {
            if piece.forms[form].width <= 0.0 {
                continue;
            }
            let element = (piece.draw)(self, form, window, cx);
            match piece.side {
                Side::Left => left.push(element),
                Side::Right => right.push(element),
            }
        }
        let side = |pieces: Vec<AnyElement>| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(ITEM_GAP))
                .children(pieces)
        };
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
            .child(side(left))
            // At least `ITEM_GAP` between the sides (`fit` keeps it).
            .child(div().flex_1().min_w(px(ITEM_GAP)))
            .child(side(right))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
