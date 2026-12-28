//! The right sidebar's Activity panel (M11h): the followed terminal's timeline, from its
//! `activity::ActivityLog` (kept in memory on its `Session`).
//!
//! M11v part 4 ("Activity A · Timeline"): a 42 pt header, the terminal's name (`terminal_label`)
//! and the status bar's words for it as a coloured pill (`Done · 4m`: green done, red waiting,
//! yellow cultivating, grey otherwise; `pill_inks`), a hairline under it; then the events,
//! newest first, on a thin rail, grouped under a day heading (`TODAY`, else the date): an 8 pt
//! dot coloured by kind (the status colours; progress the accent; a note grey; a command's ending: red failed, grey stopped, green else), the event's
//! words, a faint second line (`Worked 11 min`, `Note`), the time at the right; progress has a
//! 3 pt bar, and a waiting question shows whole in a tinted box. Events differ in height, so the
//! timeline is a GPUI `list` (only the events in sight are built). A title that is cut is whole
//! in its tooltip. Empty states: no terminal followed, nothing in its log yet. It follows
//! `right_sidebar.followed`, asks nothing of git or the disk, takes no keys, and nothing in it
//! moves.
//!
//! `rows_in`, `timeline` and `pill_inks` are pure and tested.

use fuxx_ui::theme::ActiveTheme;
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{
    AnyElement, AnyView, App, Context, FontWeight, ListAlignment, ListState, SharedString, div,
    list, prelude::*, px, relative,
};

use crate::activity::{ActivityLog, Kind, day_heading, event_detail, event_title};
use crate::status_bar;
use crate::workspace::{Session, Workspace};
use crate::workspace_agent::AgentSlot;
use fuxx_base::clock::clock_hm;
use fuxx_base::dates::local_day;
use fuxx_term::command_name::Ending;
use fuxx_term::procs::ProgramState;
use fuxx_term::status::Status;
use fuxx_ui::components::figures::tabular;
use fuxx_ui::components::panel_kit::{EDGE, SECTION_SIDE, SMALL, TEXT, TITLE, header_row, note};
use fuxx_ui::components::tip::Tip;
use fuxx_ui::icons::Icon;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::TEXT_MIN;
use fuxx_ui::theme::{UiColors, mix, readable};
use fuxx_workspace::model::TabId;
use fuxx_workspace::panel::PanelKind;

/// The Activity header's height (part 4): the name and its status pill, a hairline under it.
/// The panels' one 36 since the designer's redesign (was 42, beside the Files panel's 54).
pub(crate) const HEADER: f32 = 36.0;
pub(crate) const NO_ACTIVITY: &str = "No activity yet.";
pub(crate) const NO_TERMINAL: &str = "No terminal to follow.";
/// An event (part 4): the rail's width and the room after it, the dot and its room above,
/// the stem's room under the dot, the title's and the second line's line heights, the room
/// under an event, the progress bar's height and its room above.
pub(crate) const RAIL: f32 = 14.0;
const RAIL_GAP: f32 = 10.0;
pub(crate) const DOT: f32 = 8.0;
const DOT_TOP: f32 = 6.0;
const STEM_GAP: f32 = 3.0;
pub(crate) const TITLE_LINE: f32 = 20.0;
const DETAIL_LINE: f32 = 16.0;
pub(crate) const EVENT_BELOW: f32 = 12.0;
const BAR: f32 = 3.0;
const BAR_TOP: f32 = 5.0;
/// The question's box: its room above, padding, corners and text.
const QUESTION_TOP: f32 = 6.0;
const QUESTION_PAD_X: f32 = 10.0;
const QUESTION_PAD_Y: f32 = 8.0;
const QUESTION_CORNER: f32 = 8.0;
const QUESTION_TEXT: f32 = 13.0;
/// A day's heading: its room above and below.
const DAY_TOP: f32 = 16.0;
const DAY_BELOW: f32 = fuxx_ui::components::panel_kit::SECTION_BELOW;
/// The header's pill: its padding and how much of its colour tints its fill.
const PILL_PAD_X: f32 = 8.0;
const PILL_PAD_Y: f32 = 2.0;
const PILL_TINT: f32 = 0.16;
/// How far past the panel's edges the list lays events out (so a scroll doesn't pop).
pub(crate) const OVERDRAW: f32 = 200.0;

/// What an event's dot is coloured by: its status, or progress (the accent), or a note (grey).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowMark {
    Status(Status),
    Progress,
    Note,
    /// A command that ended, by how.
    Command(Ending),
}

/// An event as drawn: its local time, dot, words, second line, progress, question and
/// tooltip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityRow {
    pub time: String,
    pub mark: RowMark,
    pub text: String,
    pub detail: Option<String>,
    pub progress: Option<u8>,
    pub question: Option<String>,
    pub tip: Option<String>,
}

/// A line of the timeline: a day's heading, or the event at that index (newest first).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Item {
    Day(String),
    Event(usize),
}

/// The log's rows, newest first (see `rows_in`).
#[cfg(test)]
pub fn rows(log: &ActivityLog, offset: impl Fn(SystemTime) -> i64) -> Vec<ActivityRow> {
    rows_in(log, 0..log.len(), offset)
}

fn secs_of(at: SystemTime) -> i64 {
    at.duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// The rows `range` of the log's events (newest first), only those built (the list asks for
/// the ones in sight): each entry's local `HH:MM` (`offset`: seconds east of UTC at that
/// time), its dot, words and second line (`event_title`, `event_detail`), a progress's
/// percent, a status's question. The tooltip is for what a title can cut: a note's or a
/// progress's words whole, and a Waiting entry's words with its question on a second line;
/// none for the other status words (short, never cut).
pub fn rows_in(
    log: &ActivityLog,
    range: std::ops::Range<usize>,
    offset: impl Fn(SystemTime) -> i64,
) -> Vec<ActivityRow> {
    log.newest_first()
        .skip(range.start)
        .take(range.len())
        .map(|entry| {
            let text = event_title(&entry.kind);
            let (mark, tip, progress, question) = match &entry.kind {
                Kind::Status {
                    status, question, ..
                } => (
                    RowMark::Status(*status),
                    question.as_ref().map(|q| format!("{text}\n{q}")),
                    None,
                    question.clone(),
                ),
                Kind::Note(_) => (RowMark::Note, Some(text.clone()), None, None),
                Kind::Progress(p, _) => (RowMark::Progress, Some(text.clone()), Some(*p), None),
                Kind::Command { ending, .. } => {
                    (RowMark::Command(*ending), Some(text.clone()), None, None)
                }
            };
            ActivityRow {
                time: clock_hm(secs_of(entry.at), offset(entry.at)),
                mark,
                detail: event_detail(&entry.kind),
                text,
                progress,
                question,
                tip,
            }
        })
        .collect()
}

/// The timeline's lines, newest first: a day's heading (`day_heading`, against `today`) before
/// the first event of each day (its local day, `offset` at its time), then its events.
pub fn timeline(log: &ActivityLog, offset: impl Fn(SystemTime) -> i64, today: i64) -> Vec<Item> {
    let mut items = Vec::with_capacity(log.len() + 2);
    let mut last = None;
    for (i, entry) in log.newest_first().enumerate() {
        let day = local_day(secs_of(entry.at), offset(entry.at));
        if last != Some(day) {
            items.push(Item::Day(day_heading(day, today)));
            last = Some(day);
        }
        items.push(Item::Event(i));
    }
    items
}

/// The colour a status stands for (the status marks'): Working yellow, Waiting red, Done
/// green, Idle grey.
fn status_ink(status: Status, ui: &UiColors) -> Rgb {
    match status {
        Status::Working => ui.ring_working,
        Status::Waiting => ui.ring_waiting,
        Status::Done => ui.ring_done,
        Status::Idle => ui.text_faint,
    }
}

/// The header pill's fill (a wash of the status's colour over the card) and its words' colour
/// (the status's, pushed, hue kept, to read on that fill).
pub fn pill_inks(status: Status, ui: &UiColors) -> (Rgb, Rgb) {
    let colour = status_ink(status, ui);
    let fill = mix(ui.card, colour, PILL_TINT);
    (fill, readable(colour, &[fill], TEXT_MIN))
}

/// An event's dot colour: its status's, the accent for progress, grey for a note.
fn dot_ink(mark: RowMark, ui: &UiColors) -> Rgb {
    match mark {
        RowMark::Status(status) => status_ink(status, ui),
        RowMark::Progress => ui.accent,
        RowMark::Note => ui.text_faint,
        RowMark::Command(Ending::Failed(_)) => ui.block_failed,
        RowMark::Command(Ending::Stopped) => ui.text_faint,
        RowMark::Command(Ending::Done | Ending::Finished) => ui.block_ok,
    }
}

/// A day's heading: the words in capitals (12 pt semibold, faint) on the 12 pt edge.
fn day_row(words: &str, ui: &UiColors) -> AnyElement {
    div()
        .w_full()
        .px(px(SECTION_SIDE))
        .pt(px(DAY_TOP))
        .pb(px(DAY_BELOW))
        .text_size(px(SMALL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(hsla(ui.text_faint))
        .child(words.to_uppercase())
        .into_any_element()
}

/// Event `i` on the rail: the dot (and, unless it is the day's last, the stem down to the
/// next), the words (14 pt, cut at the end, whole in the tooltip), the second line (12 pt,
/// faint), a progress bar or the question's tinted box; the time at the right (12 pt, faint,
/// tabular).
fn event_row(i: usize, row: &ActivityRow, stem: bool, ui: &UiColors) -> AnyElement {
    let rail = div()
        .flex_none()
        .flex()
        .flex_col()
        .items_center()
        .w(px(RAIL))
        .child(
            div()
                .flex_none()
                .mt(px(DOT_TOP))
                .size(px(DOT))
                .rounded_full()
                .bg(hsla(dot_ink(row.mark, ui))),
        )
        .when(stem, |r| {
            r.child(
                div()
                    .flex_1()
                    .w(px(1.0))
                    .mt(px(STEM_GAP))
                    .bg(hsla(ui.guide)),
            )
        });
    let tip: Option<SharedString> = row.tip.clone().map(Into::into);
    let title = div()
        .id(("activity-row", i))
        .min_w(px(0.0))
        .truncate()
        .line_height(px(TITLE_LINE))
        .text_size(px(TEXT))
        .text_color(hsla(ui.text))
        .when_some(tip, |r, tip| {
            r.tooltip(move |_, cx| -> AnyView { cx.new(|_| Tip(tip.clone())).into() })
        })
        .child(row.text.clone());
    let detail = row.detail.clone().map(|d| {
        div()
            .line_height(px(DETAIL_LINE))
            .text_size(px(SMALL))
            .text_color(hsla(ui.text_faint))
            .child(d)
    });
    let bar = row.progress.map(|p| {
        div()
            .mt(px(BAR_TOP))
            .h(px(BAR))
            .w_full()
            .rounded(px(BAR))
            .bg(hsla(ui.divider))
            .child(
                div()
                    .h_full()
                    .w(relative(f32::from(p.min(100)) / 100.0))
                    .rounded(px(BAR))
                    .bg(hsla(ui.accent)),
            )
    });
    let question = row.question.clone().map(|q| {
        div()
            .mt(px(QUESTION_TOP))
            .px(px(QUESTION_PAD_X))
            .py(px(QUESTION_PAD_Y))
            .rounded(px(QUESTION_CORNER))
            .bg(hsla(ui.waiting_tint))
            .text_size(px(QUESTION_TEXT))
            .text_color(hsla(ui.text))
            .child(q)
    });
    let body = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w(px(0.0))
        .pb(px(EVENT_BELOW))
        .child(title)
        .children(detail)
        .children(bar)
        .children(question);
    let time = div()
        .flex_none()
        .line_height(px(TITLE_LINE))
        .text_size(px(SMALL))
        .font_features(tabular())
        .text_color(hsla(ui.text_faint))
        .child(row.time.clone());
    div()
        .flex()
        .gap(px(RAIL_GAP))
        .w_full()
        .px(px(EDGE))
        .child(rail)
        .child(body)
        .child(time)
        .into_any_element()
}

/// The header (part 4, 42 pt): the name (14 pt semibold) and the status bar's words for the
/// terminal in a pill of its status's colour (`pill_inks`); a hairline under it.
fn activity_header_element(
    label: SharedString,
    words: String,
    status: Status,
    ui: &UiColors,
) -> AnyElement {
    let (fill, ink) = pill_inks(status, ui);
    let row = header_row(HEADER)
        .child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_size(px(TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(hsla(ui.text))
                .child(label),
        )
        .child(
            div()
                .id("activity-status")
                .flex_none()
                .px(px(PILL_PAD_X))
                .py(px(PILL_PAD_Y))
                .rounded_full()
                .whitespace_nowrap()
                .bg(hsla(fill))
                .text_size(px(SMALL))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(hsla(ink))
                .child(words),
        );
    div()
        .flex_none()
        .flex()
        .flex_col()
        .w_full()
        .child(row)
        .child(div().mx(px(EDGE)).h(px(1.0)).bg(hsla(ui.divider)))
        .into_any_element()
}

/// Seconds east of UTC at `at`, on this Mac.
fn offset_at(at: SystemTime) -> i64 {
    let ms = at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    fuxx_base::clock::utc_offset(ms as u64)
}

/// What the Activity list's place is kept by (`RightSidebar::activity_key`): whether its subject
/// is an agent tab, the tab's or terminal's id, its lines, its newest entry's time.
type ActivityKey = (bool, u64, usize, Option<SystemTime>);

/// How the sessions file names it (`right_sidebar_panel`).
pub(crate) const KEY: &str = "activity";

/// The panel, as the right sidebar lists it: it asks nothing of anyone, so it only draws.
pub(crate) fn panel() -> PanelKind<Workspace> {
    PanelKind::<Workspace>::new(KEY, "Activity", Icon::Activity, |w, room, _, cx| {
        w.render_activity_panel(room.ui, cx)
    })
    .goes_stale(|w| w.panels.activity.key.set(None))
}

/// Its timeline (part 4: a `list`, its events differ in height) and what its lines were last made
/// from (whether an agent tab, the terminal's or the tab's id, how many lines, its newest event's
/// time): when that changes, or the key is dropped (shown again, another subject), the list starts
/// again at its top, the newest.
pub(crate) struct ActivityPanel {
    list: ListState,
    key: Cell<Option<ActivityKey>>,
}

impl ActivityPanel {
    pub(crate) fn new() -> Self {
        Self {
            list: ListState::new(0, ListAlignment::Top, px(OVERDRAW)),
            key: Cell::new(None),
        }
    }
}

/// What the Activity panel is about: the focused agent tab (R9), else the followed terminal.
enum Subject<'a> {
    Agent(TabId, &'a AgentSlot),
    Terminal(&'a Session),
}

impl Subject<'_> {
    fn log(&self) -> &ActivityLog {
        match self {
            Subject::Agent(_, slot) => &slot.activity,
            Subject::Terminal(session) => &session.activity,
        }
    }

    /// What its list's place is kept by: which subject it is (an agent tab or a terminal, by
    /// id), and its log's length and newest entry.
    fn key(&self, lines: usize) -> ActivityKey {
        let newest = self.log().newest_first().next().map(|e| e.at);
        match self {
            Subject::Agent(tab, _) => (true, tab.0, lines, newest),
            Subject::Terminal(session) => (false, session.id, lines, newest),
        }
    }
}

impl Workspace {
    /// The panel's subject: the focused agent tab (its slot's log), else the followed terminal
    /// (`right_sidebar.followed`), if there is one.
    fn activity_subject(&self) -> Option<Subject<'_>> {
        if let Some(tab) = self.model.focused_tab()
            && let Some(slot) = self.agents.slot(tab)
        {
            return Some(Subject::Agent(tab, slot));
        }
        let id = self.right_sidebar.followed?;
        let session = self.sessions.items().iter().find(|s| s.id == id)?;
        Some(Subject::Terminal(session))
    }

    /// The header's words: the subject's name (an agent tab's title, a terminal's
    /// `terminal_label`), the status bar's words for its status, and its status (the pill's
    /// colour). None with no subject.
    pub(crate) fn activity_header(&self) -> Option<(SharedString, String, Status)> {
        match self.activity_subject()? {
            Subject::Agent(tab, slot) => {
                let word = status_bar::status_word(slot.standing.status, &ProgramState::Unknown);
                let news = slot.standing.status != Status::Idle;
                let age = news.then(|| slot.standing.since.elapsed());
                let text = status_bar::word_text(word, age);
                Some((self.agent_title(tab), text, slot.standing.status))
            }
            Subject::Terminal(session) => {
                let facts = self.status_bar_facts()?;
                Some((self.terminal_label(session.id), facts.text, facts.status))
            }
        }
    }

    /// The Activity header's age when it is an agent tab's (the focused one, not idle) and the
    /// panel is shown: its since, for the ages' timer (`refresh_ages`; a terminal's there is the
    /// followed one's, timed already).
    pub(crate) fn activity_agent_since(&self) -> Option<Instant> {
        if self.right_sidebar.hidden || self.right_sidebar.panel != KEY {
            return None;
        }
        match self.activity_subject()? {
            Subject::Agent(_, slot) if slot.standing.status != Status::Idle => {
                Some(slot.standing.since)
            }
            _ => None,
        }
    }

    /// What the panel shows in place of its timeline, if anything: no subject, or one with
    /// nothing in its log yet.
    pub(crate) fn activity_note(&self) -> Option<&'static str> {
        match self.activity_subject() {
            None => Some(NO_TERMINAL),
            Some(s) if s.log().is_empty() => Some(NO_ACTIVITY),
            Some(_) => None,
        }
    }

    /// The subject's timeline rows, newest first, in this Mac's local time.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn activity_rows(&self) -> Vec<ActivityRow> {
        let all = self.activity_subject().map_or(0, |s| s.log().len());
        self.activity_rows_in(0..all)
    }

    /// The timeline's lines (`timeline`), today being this Mac's.
    pub(crate) fn activity_timeline(&self) -> Vec<Item> {
        let now = fuxx_base::clock::now();
        let today = local_day(secs_of(now), offset_at(now));
        self.activity_subject()
            .map_or_else(Vec::new, |s| timeline(s.log(), offset_at, today))
    }

    /// The timeline's rows `range` (newest first), only those built (`rows_in`).
    fn activity_rows_in(&self, range: std::ops::Range<usize>) -> Vec<ActivityRow> {
        self.activity_subject()
            .map_or_else(Vec::new, |s| rows_in(s.log(), range, offset_at))
    }

    /// The Activity panel under the strip: the header, then the timeline (a GPUI `list`: the
    /// events differ in height), or a note in its place (`activity_note`). The list starts
    /// again at the top (the newest) when its lines change, when it is shown again or follows
    /// another terminal. Nothing in it moves, and it asks nothing of git or the disk.
    fn render_activity_panel(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let header = self
            .activity_header()
            .map(|(label, words, status)| activity_header_element(label, words, status, &ui));
        let body = match self.activity_note() {
            Some(text) => note(&ui, text),
            None => {
                let items = Rc::new(self.activity_timeline());
                let key = self.activity_subject().map(|s| s.key(items.len()));
                let state = self.panels.activity.list.clone();
                if self.panels.activity.key.get() != key {
                    state.reset(items.len());
                    self.panels.activity.key.set(key);
                }
                let this = cx.entity();
                list(state, move |i, _window, cx: &mut App| {
                    let ui = cx.theme().ui();
                    match items.get(i) {
                        Some(Item::Day(words)) => day_row(words, &ui),
                        Some(Item::Event(at)) => {
                            let stem = matches!(items.get(i + 1), Some(Item::Event(_)));
                            let row = this.read(cx).activity_rows_in(*at..*at + 1);
                            match row.first() {
                                Some(row) => event_row(*at, row, stem, &ui),
                                None => div().into_any_element(),
                            }
                        }
                        None => div().into_any_element(),
                    }
                })
                .size_full()
                .into_any_element()
            }
        };
        div()
            .id("activity-panel")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .children(header)
            .child(div().flex_1().min_h(px(0.0)).w_full().child(body))
            .into_any_element()
    }
}

#[cfg(test)]
#[path = "activity_panel_tests.rs"]
mod tests;
