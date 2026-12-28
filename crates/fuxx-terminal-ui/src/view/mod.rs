//! The GPUI view for one terminal: paints a `GridSnapshot`, turns keystrokes into PTY bytes,
//! tracks the agent status, and reports what happened to whoever owns it (the workspace). Its fields and events here;
//! what it does is split by subject over the files beside this one, and what a frame draws is `paint`'s.
//!
//! On the Daemon backend (M10a) the daemon tracks the status and answers terminal queries, so
//! the view takes `Status` from the backend and runs no tracker of its own; its owner sees the
//! same `TerminalEvent`s either way. Must not: know the workspace, or another feature.

mod backend;
mod blocks;
mod cards;
mod chip;
mod cursor;
mod dropped;
mod events;
mod keys;
mod mouse;
mod render;
mod screen;
mod scroll;
#[cfg(feature = "ui-shots")]
mod shots;
mod tab;

#[cfg(feature = "ui-shots")]
pub use shots::{ChipButtonsShot, Spot};

use crate::paint::{GridLayout, GutterPaint};
use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use fuxx_term::command_name::{Change, CommandRun};
use fuxx_term::links::Link;
use fuxx_term::mouse::ScrollAccumulator;
use fuxx_term::status::{Status, StatusTracker};
use fuxx_term::terminal::{TermEvent, TerminalCore};
use fuxx_ui::components::text_cursor::CursorMotion;
use fuxx_ui::theme::ActiveTheme;
use fuxx_ui::theme::{GlobalTheme, Theme};
use gpui::{
    App, Bounds, Context, EventEmitter, FocusHandle, Focusable, Pixels, SharedString, Subscription,
    Task,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How often to run housekeeping (flush stuck synchronized updates, re-evaluate status).
const TICK: Duration = Duration::from_millis(50);

/// What a terminal tells its owner.
pub enum TerminalEvent {
    /// The detected agent status changed (M2 heuristics).
    StatusChanged(Status),
    /// The program set (Some) or reset (None) the title via OSC 0/2.
    TitleChanged(Option<SharedString>),
    /// The program exited (`code`: its exit code, if known); the session should close, or
    /// with SSH's "connection failed" (255) hold for a reconnect (M10b).
    Exited { code: Option<u32> },
    /// Enter was pressed in a held (disconnected) pane: reconnect it.
    Reconnect,
    /// Daemon backend: the connection to the daemon is gone. Not an exit: the session may
    /// still run there, so it stays.
    DaemonLost,
    /// The program reported another working folder (OSC 7: a `cd`).
    FolderMoved,
    /// What runs at the shell prompt changed (OSC 133 marks): only its short form is in it.
    Command(Change),
    /// A ⌘-clicked web or mail link (batch 3, chore 6): opened where "Open links in" says.
    OpenLink(String),
    /// A ⌘-clicked file path in the output, found on disk (batch 3, chore 6): a file tab, at
    /// its line if it gave one.
    OpenFile {
        path: std::path::PathBuf,
        line: Option<usize>,
    },
    /// A right-click, ⌃-click or ⇧F10 (batch 3, chore 4): fuxx's menu at window point `at`,
    /// for this selection and the link under the pointer.
    ContextMenu {
        at: gpui::Point<Pixels>,
        selection: Option<String>,
        link: Option<String>,
    },
}

pub struct TerminalView {
    core: TerminalCore,
    /// The window's theme, as last set (the core holds only its terminal colours, Arch 2b).
    theme: Theme,
    /// `TerminalCore::cwd_changes` as last heard: output that moves it is a `cd`.
    cwd_seen: u64,
    focus_handle: FocusHandle,
    tracker: StatusTracker,
    /// The command running at the shell prompt now (M11q), from the OSC 133 marks.
    run: CommandRun,
    /// Whether its zsh started with fuxx's marks (M11ab: it may show cards): known for a shell
    /// this window spawned (from its env); for a background-service session, unknown until its
    /// first mark, which makes it true (note 88, ruling 3).
    integration: Option<bool>,
    /// Marks seen so far (M11ab: the card cache reads the segments again when it moves).
    marks_seen: u64,
    /// The card view's state (M11ab), whether the last frame drew cards, and its line height
    /// (the wheel scrolls the column in points).
    cards: Rc<RefCell<crate::cards::CardsState>>,
    cards_on: Rc<Cell<bool>>,
    card_line_h: Rc<Cell<f32>>,
    /// The cell width and line height last measured (pointing into cards; the scenes check
    /// the box's inside).
    card_cell: Rc<Cell<(f32, f32)>>,
    /// The region a selection started in (`card_view::Region::key`): it stays in that card.
    card_region: Option<String>,
    /// This terminal's folder's branch, pushed by the workspace (the composer's context row).
    branch: Option<String>,
    /// Its folder, as the workspace found it (a shell's report, else the process's own): the
    /// composer's context row (M11ab chores).
    folder: Option<std::path::PathBuf>,
    /// A one-second redraw is pending for the running chip's time.
    tick_pending: bool,
    /// When the canvas last sent the pty a new size; the tracker hears of it before the next
    /// output, input or tick, so the redraw that follows isn't taken for work.
    resized_at: Rc<Cell<Option<Instant>>>,
    /// Written by the canvas prepaint; `None` until the first paint (mouse events are ignored).
    layout: Rc<Cell<Option<GridLayout>>>,
    /// Fractional wheel lines carried between scroll events.
    scroll: ScrollAccumulator,
    /// The link under the pointer while cmd is held (underlined, hand cursor).
    hovered: Option<Link>,
    /// The link a cmd-click went down on; opened if the button comes up on the same link.
    pressed_link: Option<Link>,
    /// The link fuxx's menu was opened on: underlined while the menu is open.
    menu_link: Option<Link>,
    /// File paths under the pointer with ⌘ held, as looked up off the UI thread: whether each
    /// is a file (batch 3, chore 6). Only a path known to be one is underlined.
    files_seen: std::collections::HashMap<std::path::PathBuf, bool>,
    /// The path a ⌘-click went down on (its file and line).
    pressed_file: Option<(std::path::PathBuf, Option<usize>)>,
    /// A left press started a local selection; drags extend it until the button comes up.
    selecting: bool,
    /// A press was reported to the program, so drags and the release are reported too.
    mouse_reported: bool,
    /// Whether this pane shares the screen with others (a split), which takes less padding. Set
    /// by the workspace as it lays the panes out.
    split: Cell<bool>,
    /// Held after an SSH disconnect (M10b): the program is gone, so input goes nowhere and Enter
    /// asks for a reconnect; the status no longer changes.
    disconnected: bool,
    /// The session's status, as the workspace has it (`set_status`): the cursor's colour.
    status: Status,
    /// The cursor's glide, breath and sparks between paints; the canvas updates it as it paints.
    motion: Rc<RefCell<CursorMotion>>,
    /// The breathing timer is running (`breathe`).
    breathing: bool,
    /// Command blocks (M11l): what the last paint drew in the gutter, written by the canvas.
    gutter: Rc<RefCell<GutterPaint>>,
    /// The block whose gutter the pointer is over (or was, until `chip_hide` runs out): its
    /// bar is wide and its chip open.
    hovered_block: Option<String>,
    /// The block picked (M11l Task 5: ⇧⌘↑ / ⇧⌘↓ or a click on its bar): its bar runs its
    /// whole height in the accent. Cleared by typing and by a press in the grid.
    chosen_block: Option<String>,
    /// Where the chip was last laid out (written as it prepaints), for the hover.
    chip_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Where its three buttons were laid out (UI screenshots press them).
    #[cfg(feature = "ui-shots")]
    chip_button_bounds: Rc<Cell<[Option<Bounds<Pixels>>; 3]>>,
    /// Where its command's words (the block's drag handle) were laid out.
    #[cfg(feature = "ui-shots")]
    chip_command_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// Every byte sent as input (UI screenshots read what Rerun sent).
    #[cfg(feature = "ui-shots")]
    sent: Vec<u8>,
    /// Hides the chip `CHIP_HIDE_MS` after the pointer left the gutter and the chip; dropped
    /// (cancelled) when it comes back.
    chip_hide: Option<Task<()>>,
    /// UI screenshots: count the window as the key one (an off-screen window never is).
    #[cfg(feature = "ui-shots")]
    shot_key_window: Cell<bool>,
    /// Dropping a GPUI `Task` cancels it, so these live as long as the view.
    _events: Task<()>,
    _ticker: Task<()>,
    /// A theme change repaints this session in its colours.
    _theme_seen: Subscription,
}

impl EventEmitter<TerminalEvent> for TerminalView {}

impl Focusable for TerminalView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TerminalView {
    fn new(
        core: TerminalCore,
        mut rx: UnboundedReceiver<TermEvent>,
        cx: &mut Context<Self>,
    ) -> Self {
        // Drain terminal events on the UI thread, in order.
        let events = cx.spawn(async move |this, cx| {
            while let Some(event) = rx.next().await {
                if this
                    .update(cx, |this, cx| this.on_term_event(event, cx))
                    .is_err()
                {
                    break; // view was dropped
                }
            }
        });

        let ticker = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, |this, cx| this.on_tick(cx)).is_err() {
                    break;
                }
            }
        });

        // The theme kept here (and in the core) follows the kit's theme; the rest of the look
        // (font, cursor) is read when drawn, and a changed setting draws every window again.
        let theme_seen = cx.observe_global::<GlobalTheme>(|this, cx| {
            let theme = *cx.theme();
            this.theme = theme;
            this.core.set_theme(theme.term_colors());
            cx.notify();
        });

        let focus_handle = cx.focus_handle();
        Self {
            cwd_seen: core.cwd_changes(),
            core,
            theme: *cx.theme(),
            focus_handle,
            tracker: StatusTracker::new(),
            run: CommandRun::default(),
            integration: None,
            marks_seen: 0,
            cards: Rc::default(),
            cards_on: Rc::default(),
            card_line_h: Rc::default(),
            card_cell: Rc::default(),
            card_region: None,
            branch: None,
            folder: None,
            tick_pending: false,
            resized_at: Rc::new(Cell::new(None)),
            layout: Rc::new(Cell::new(None)),
            scroll: ScrollAccumulator::default(),
            hovered: None,
            menu_link: None,
            files_seen: std::collections::HashMap::new(),
            pressed_file: None,
            pressed_link: None,
            selecting: false,
            mouse_reported: false,
            split: Cell::new(false),
            disconnected: false,
            status: Status::Idle,
            motion: Rc::new(RefCell::new(CursorMotion::new(Instant::now()))),
            breathing: false,
            gutter: Rc::new(RefCell::new(GutterPaint::default())),
            hovered_block: None,
            chosen_block: None,
            chip_bounds: Rc::new(Cell::new(None)),
            #[cfg(feature = "ui-shots")]
            chip_button_bounds: Rc::new(Cell::new([None; 3])),
            #[cfg(feature = "ui-shots")]
            chip_command_bounds: Rc::new(Cell::new(None)),
            #[cfg(feature = "ui-shots")]
            sent: Vec::new(),
            chip_hide: None,
            #[cfg(feature = "ui-shots")]
            shot_key_window: Cell::new(false),
            _events: events,
            _ticker: ticker,
            _theme_seen: theme_seen,
        }
    }
}
