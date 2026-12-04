//! The sidebar (M11; M11b: a row per workspace): every workspace as a row that reads at a
//! glance, under its group's header (its first terminal's folder or host); pinned workspaces
//! lead, above every header, with a 📌.
//!
//! `rows` is the pure view-model: what each row shows (its name in semibold, its most urgent
//! terminal's status and how long it has been in it, whether a program runs there, focused,
//! pinned, its colour, and one line under the name: `line_two`, who is in front and where when
//! nothing else applies), built from facts the Workspace hands over. The rest of the file draws
//! it (M11al: 56 pt rows on the canvas, group headings as quiet capitals, no group cards); the
//! selected row is a soft tint of the accent with a 3 pt accent bar at the sidebar's left edge,
//! everything on it in its own colours. Rows behave like tabs: a × over the avatar on hover, a
//! middle-click closes, a right-click opens the row's menu (`tab_menu`, with Pin / Unpin); on
//! the right, the age and, on hover, the ⌘1–⌘9 shortcut.

use std::cell::Cell;
use std::f32::consts::TAU;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{
    Animation, AnimationExt, AnyElement, AnyView, App, Bounds, BoxShadow, ClickEvent, Context,
    DispatchPhase, Div, DragMoveEvent, FontFeatures, FontWeight, Hsla, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, ScrollHandle, SharedString, Task, Window, canvas, div,
    linear_color_stop, linear_gradient, point, prelude::*, px, relative,
};

use crate::appearance::Appearance;
use crate::drag_gap::{self, Slid};
use crate::groups::{self, GroupKey, Row};
use crate::layout_model::{Model, TabDrop, TabId, TabKind, WorkspaceId};
use crate::mark_view::MarkView;
use crate::palette_items::Scope;
use crate::preferences;
use crate::procs::ProgramState;
use crate::reduce_motion::WindowVisible;
use crate::restore::SavedState;
use crate::sidebar_toggle::{Tip, open_button_at};
use crate::status::{self, Status};
use crate::status_mark;
use crate::tab_bar::{DraggedTab, Glyph, glyph, hold_closed_hand};
use crate::tab_color::TabColor;
use crate::tab_menu::TabMenu;
use crate::terminal_view::hsla;
use crate::theme::{UiColors, mix};
use crate::title_area::{
    BAND_GAP, BELL_GROUP, FOOTER_BUTTON, FOOTER_DOT_INSET, FOOTER_GAP, FOOTER_SIDE,
    FOOTER_WORDS_MIN, NOTIFICATIONS_TIP, PREFERENCES_GROUP, PREFERENCES_TIP, footer_icon,
    unseen_dot,
};
use crate::ui_tokens::size::{
    DIVIDER_ACTIVE, GROUP_HEADER, SIDEBAR_DEFAULT_WIDTH, SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH,
    SIDEBAR_ROW, SIDEBAR_ROW_TWO, STATUS_MARK,
};
use crate::ui_tokens::text;
use crate::workspace::{POP_SHOWN, Renaming, Session, Workspace};
use crate::workspace_agent::{RowWinner, row_winner};

/// What the sidebar needs to know of one workspace, in display order: its name, colour and
/// group, and the rest from the terminal its ring is (its most urgent: `subject`), or (R3) from
/// its agent tab more urgent than that (`agent`).
pub struct WorkspaceFacts<'a> {
    pub workspace: WorkspaceId,
    pub label: &'a str,
    /// The session (its place in the session list) of its terminal rollup; none for a workspace
    /// with no terminal. The row's mark and age are about it unless `agent` is set.
    pub subject: Option<usize>,
    /// The agent tab the row's mark, age and question are about, when one is more urgent than
    /// the terminal rollup (`workspace_agent::row_winner`).
    pub agent: Option<TabId>,
    /// The winner's (the agent tab's, else the terminal's).
    pub status: Status,
    /// When `status` last changed.
    pub since: Instant,
    /// While Waiting: the screen line that asked (an agent tab: its permission's question).
    pub question: Option<&'a str>,
    pub group: Option<GroupKey>,
    pub progress: Option<&'a (u8, Option<String>)>,
    pub note: Option<&'a str>,
    /// The background service's connection was lost (M10a).
    pub lost: bool,
    pub color: Option<TabColor>,
    /// Pinned to the top of the sidebar (out of its group).
    pub pinned: bool,
    /// Where its first terminal is, as shown (`home_relative`; an SSH one's host).
    pub folder: Option<String>,
    /// A program other than the shell runs in `subject` (M11i: an idle row's filled dot).
    pub running: bool,
    /// The program's own title in the terminal it is named after (M11r: under the name, when
    /// it says more than the name).
    pub title: Option<&'a str>,
    /// In a folder's group: where its terminal is now (`home_relative`).
    pub here: Option<String>,
    /// One of its terminals or agent tabs is Working, whatever `status` won (a closed group's
    /// header shows work in progress over a finished one's ✓).
    pub working: bool,
    /// Who is in front (`who_in_front`): line two's first half (M11al §2.4).
    pub who: Who,
    /// An SSH workspace's host: line two's where.
    pub ssh_host: Option<&'a str>,
}

/// Who is in front in a workspace (M11al §2.4): an agent (its provider's glyph and name), else
/// a program other than the shell, else the shell.
#[derive(Clone, Debug, PartialEq)]
pub enum Who {
    Agent {
        glyph: &'static str,
        name: &'static str,
        /// Its mark, drawn in place of the glyph (the icons chore, 2026-12-04).
        logo: Option<crate::logos::Logo>,
    },
    Program(String),
    Shell(String),
}

impl Who {
    /// As line two says it: "✳ Claude", "› npm", "›_ zsh".
    pub fn label(&self) -> String {
        match self {
            Who::Agent { glyph, name, .. } => format!("{glyph} {name}"),
            Who::Program(name) => format!("\u{203a} {name}"),
            Who::Shell(name) => format!("\u{203a}_ {name}"),
        }
    }
}

/// Line two's "who · where" (`·` with a space each side), or who alone with no where.
pub fn who_where(who: &Who, place: Option<&str>) -> String {
    match place {
        Some(place) => format!("{}{WHO_SEP}{place}", who.label()),
        None => who.label(),
    }
}

/// As `who_where`, an agent without its glyph: its mark is drawn before it.
pub fn who_where_marked(who: &Who, place: Option<&str>) -> String {
    match (who, place) {
        (Who::Agent { name, .. }, Some(place)) => format!("{name}{WHO_SEP}{place}"),
        (Who::Agent { name, .. }, None) => name.to_string(),
        _ => who_where(who, place),
    }
}

/// Who is in front (plan-time call 6): the first of `agents` (provider names, most telling
/// first: `who_of` passes the active agent tab, then the agent running in the terminal) that
/// fuxx has a provider for, else `program` (what runs in front of the shell, if anything), else
/// the `shell`.
pub fn who_in_front<'a>(
    agents: impl IntoIterator<Item = Option<&'a str>>,
    program: Option<&str>,
    shell: &str,
) -> Who {
    let agent = agents
        .into_iter()
        .flatten()
        .find_map(crate::providers::by_name);
    if let Some(provider) = agent {
        let (glyph, name) = provider.info().who;
        let logo = provider.info().logo;
        return Who::Agent { glyph, name, logo };
    }
    match program.filter(|p| !p.is_empty()) {
        Some(program) => Who::Program(program.to_string()),
        None => Who::Shell(shell.to_string()),
    }
}

/// What a workspace's row says who about (M11al Task 8b): its active tab and its terminal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WhoFacts<'a> {
    /// The workspace's active tab (its focused pane's) is an agent tab: its provider's name.
    pub active_agent: Option<&'a str>,
    /// Its terminal (the active tab's, else its first): the agent fuxx saw running in it
    /// (`agents_now`), the program in front, and its shell.
    pub terminal_agent: Option<&'a str>,
    pub program: Option<&'a str>,
    /// The command running at its shell prompt (M11q), as its short form.
    pub command: Option<&'a str>,
    pub shell: &'a str,
}

/// Who a row names (M11al Task 8b, the user's ruling): whatever its workspace's active tab is.
/// An agent tab: its provider ("✳ Claude"). Else its terminal: the agent running in it, else the
/// command running at its prompt as its short form ("› pnpm dev"), else the program in front
/// ("› npm"), else its shell ("›_ zsh"). Other agent tabs of the workspace
/// don't count.
pub fn who_of(f: &WhoFacts) -> Who {
    who_in_front(
        [f.active_agent, f.terminal_agent],
        f.command.or(f.program),
        f.shell,
    )
}

/// A local shell's name: the file name of `shell` (`$SHELL`, a login shell's `-` dropped),
/// else "shell".
pub fn shell_name(shell: Option<&std::ffi::OsStr>) -> String {
    let name = shell
        .and_then(|s| Path::new(s).file_name())
        .map(|n| n.to_string_lossy().trim_start_matches('-').to_string())
        .unwrap_or_default();
    if name.is_empty() {
        SHELL_NAME.to_string()
    } else {
        name
    }
}

/// The name a terminal's launch program gives its shell: the file name of the program's first
/// word (a login shell's `-` dropped). None for the default shell, or a word with no name.
pub fn launch_name(program: Option<&[String]>) -> Option<String> {
    let first = program?.first()?;
    let name = Path::new(first).file_name()?.to_string_lossy();
    let name = name.trim_start_matches('-');
    (!name.is_empty()).then(|| name.to_string())
}

/// The local shell's name (`shell_name` of `$SHELL`), read once.
pub(crate) fn local_shell() -> &'static str {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| shell_name(std::env::var_os("SHELL").as_deref()))
}

/// A group heading's words (M11al §2.5): its name in capitals.
pub fn heading_words(label: &str) -> String {
    label.to_uppercase()
}

/// One row of the sidebar.
#[derive(Clone, Debug, PartialEq)]
pub enum SidebarRow {
    Header(HeaderRow),
    Workspace(WorkspaceRow),
}

/// A group's header.
#[derive(Clone, Debug, PartialEq)]
pub struct HeaderRow {
    pub key: GroupKey,
    pub label: String,
    /// Its workspaces: `first..first + count` in the sidebar's order.
    pub first: usize,
    pub count: usize,
    pub collapsed: bool,
    /// The group's most urgent status, shown only while it's collapsed (open, its rows say it).
    pub mark: Option<Status>,
    /// How many of its workspaces wait for you ("N waiting" while it's collapsed).
    pub waiting: usize,
    /// One of its workspaces has a terminal or agent tab Working (its live mark while collapsed).
    pub working: bool,
}

/// A workspace's row.
#[derive(Clone, Debug, PartialEq)]
pub struct WorkspaceRow {
    pub workspace: WorkspaceId,
    /// Its place in the sidebar (⌘1–⌘9 select the first nine by it).
    pub index: usize,
    /// Its terminal rollup's session (none: a workspace with no terminal); its mark and age are
    /// about it unless `agent` is set.
    pub subject: Option<usize>,
    /// The agent tab its mark, age and question are about (R3), when it wins the row.
    pub agent: Option<TabId>,
    pub label: String,
    pub status: Status,
    /// How long it has been in its status ("4m"); Idle shows none.
    pub age: Option<String>,
    /// The small line under the name, if any.
    pub sub: Option<Sub>,
    /// The focused workspace.
    pub active: bool,
    /// On screen, but not the focused one (never, since one workspace shows at a time).
    pub on_screen: bool,
    /// Under a group header.
    pub grouped: bool,
    /// The script-set progress bar's percent.
    pub progress: Option<u8>,
    /// Its tab colour, drawn as a dot.
    pub color: Option<TabColor>,
    /// Pinned: at the top, out of its group, with a 📌.
    pub pinned: bool,
    /// Where it is: the folder (the branch no longer shows in a row; it is on the Changes
    /// tab's bar and the status bar).
    pub folder: Option<String>,
    /// A program other than the shell runs in its subject: idle, its mark is a filled dot, not
    /// a ring (M11i).
    pub running: bool,
    /// The program's title when it says more than the name (M11r, `groups::extra_title`).
    pub title: Option<String>,
    /// Who is in front, and where (`where_of`): line two's words (M11al §2.4).
    pub who: Who,
    pub place: Option<String>,
}

/// The line under a workspace's name.
#[derive(Clone, Debug, PartialEq)]
pub enum Sub {
    /// What a waiting session is asking.
    Question(String),
    /// Waiting, but no question was found on screen (the "Needs input" pill alone).
    NeedsInput,
    /// A script's note or progress label.
    Note(String),
    /// The background service's connection was lost (M10a).
    NotLive,
}

/// The sidebar's rows: leading ungrouped workspaces, then each group under its header (a closed
/// group's workspaces left out). `active` is the focused workspace; `shown`, the others on
/// screen.
pub fn rows(
    sessions: &[WorkspaceFacts],
    collapsed: &[GroupKey],
    active: Option<WorkspaceId>,
    shown: &[WorkspaceId],
    now: Instant,
) -> Vec<SidebarRow> {
    // Pinned ones are out of their groups: they lead, above every header.
    let keys: Vec<Option<&GroupKey>> = sessions
        .iter()
        .map(|s| s.group.as_ref().filter(|_| !s.pinned))
        .collect();
    let all: Vec<&GroupKey> = keys.iter().flatten().copied().collect();
    groups::rows(&keys, collapsed)
        .into_iter()
        .map(|row| match row {
            Row::Header {
                key,
                first,
                len,
                collapsed,
            } => {
                let inside = &sessions[first..first + len];
                let statuses = inside.iter().map(|s| s.status);
                SidebarRow::Header(HeaderRow {
                    waiting: inside
                        .iter()
                        .filter(|s| s.status == Status::Waiting)
                        .count(),
                    working: inside
                        .iter()
                        .any(|s| s.working || s.status == Status::Working),
                    label: groups::group_label(&key, &all),
                    key,
                    first,
                    count: len,
                    collapsed,
                    mark: collapsed.then(|| groups::rolled_up(statuses)),
                })
            }
            Row::Session { index, grouped } => {
                let s = &sessions[index];
                let is_active = active == Some(s.workspace);
                SidebarRow::Workspace(WorkspaceRow {
                    workspace: s.workspace,
                    index,
                    subject: s.subject,
                    agent: s.agent,
                    label: s.label.to_string(),
                    status: s.status,
                    age: (s.status != Status::Idle)
                        .then(|| status::age_label(now.saturating_duration_since(s.since))),
                    sub: sub(s),
                    active: is_active,
                    on_screen: !is_active && shown.contains(&s.workspace),
                    grouped,
                    progress: s.progress.map(|(p, _)| *p),
                    color: s.color,
                    pinned: s.pinned,
                    folder: s.folder.clone(),
                    running: s.running,
                    title: groups::extra_title(s.label, s.title).map(String::from),
                    who: s.who.clone(),
                    place: where_of(s),
                })
            }
        })
        .collect()
}

/// The line under a workspace's name, from its most urgent terminal: "not live" for a lost
/// one; a waiting one's question; else a script's progress label and note.
fn sub(s: &WorkspaceFacts) -> Option<Sub> {
    if s.lost {
        return Some(Sub::NotLive);
    }
    if s.status == Status::Waiting {
        return Some(match s.question {
            Some(q) => Sub::Question(q.to_string()),
            None => Sub::NeedsInput,
        });
    }
    sub_line(s.progress, s.note).map(Sub::Note)
}

/// A script's line under the name: `label · note`, or whichever of them there is.
fn sub_line(progress: Option<&(u8, Option<String>)>, note: Option<&str>) -> Option<String> {
    let label = progress.and_then(|(_, label)| label.as_deref());
    match (label, note) {
        (Some(l), Some(n)) => Some(format!("{l} · {n}")),
        (Some(t), None) | (None, Some(t)) => Some(t.to_string()),
        (None, None) => None,
    }
}

/// `path` as a row shows it: under your home folder (`home`) it starts with `~`.
pub fn home_relative(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if rest.as_os_str().is_empty() => "~".into(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

/// The place line, `branch • folder`, fitted to its room (`fits` says whether a line does).
/// As it is when it fits; else the branch loses its end first (down to `BRANCH_KEEP`
/// characters), then the folder its start, down to its own name; past that the line is cut at
/// its end as drawn.
pub fn fit_place(
    branch: Option<&str>,
    folder: Option<&str>,
    fits: impl Fn(&str) -> bool,
) -> String {
    let line = |b: Option<&str>, f: Option<&str>| {
        [b, f]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(PLACE_SEP)
    };
    let fits = |b: Option<&str>, f: Option<&str>| fits(&line(b, f));
    if fits(branch, folder) {
        return line(branch, folder);
    }
    // The longest `cut(n)` (n from `least` up to `most`) that fits, if any: shorter ones are
    // narrower, so a binary search finds it.
    let longest = |least: usize, most: usize, ok: &dyn Fn(usize) -> bool| {
        let (mut lo, mut hi) = (least, most);
        if !ok(lo) {
            return None;
        }
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            if ok(mid) { lo = mid } else { hi = mid - 1 }
        }
        Some(lo)
    };
    // The branch: its first n characters and an ellipsis.
    let branch_len = branch.map_or(0, |b| b.chars().count());
    let cut_branch = |n: usize| {
        branch.map(|b| match b.chars().count() > n {
            true => format!("{}…", b.chars().take(n).collect::<String>()),
            false => b.to_string(),
        })
    };
    if branch_len > BRANCH_KEEP {
        let ok = |n: usize| fits(cut_branch(n).as_deref(), folder);
        if let Some(n) = longest(BRANCH_KEEP, branch_len - 1, &ok) {
            return line(cut_branch(n).as_deref(), folder);
        }
    }
    let branch = cut_branch(BRANCH_KEEP);
    // The folder: an ellipsis and its last n characters, never fewer than its own name's.
    let Some(folder) = folder else {
        return line(branch.as_deref(), None);
    };
    let folder_len = folder.chars().count();
    let name_len = folder
        .rsplit('/')
        .next()
        .map_or(0, |n| n.chars().count())
        .max(1);
    let cut_folder = |n: usize| {
        let tail: String = folder.chars().skip(folder_len - n).collect();
        format!("…{tail}")
    };
    if folder_len <= name_len {
        return line(branch.as_deref(), Some(folder));
    }
    let ok = |n: usize| fits(branch.as_deref(), Some(&cut_folder(n)));
    let n = longest(name_len, folder_len - 1, &ok).unwrap_or(name_len);
    line(branch.as_deref(), Some(&cut_folder(n)))
}

/// Whether a waiting row `row_width` wide has room for its question after "Needs input" (else
/// "Needs input" shows alone: the question is in ⌘P and the notification).
pub fn shows_question(row_width: f32) -> bool {
    row_width >= QUESTION_MIN_ROW
}

/// Whether `row` gets a group's gap above it: the first unpinned row after the pinned ones
/// (a header has its own).
pub fn gap_before(previous: Option<&SidebarRow>, row: &SidebarRow) -> bool {
    matches!(
        (previous, row),
        (Some(SidebarRow::Workspace(p)), SidebarRow::Workspace(r)) if p.pinned && !r.pinned
    )
}

/// An SSH workspace's place: its host, and the folder there once its shell has said (no git
/// branch: the folder is on another machine).
pub fn remote_place(host: &str, folder: Option<&Path>) -> String {
    match folder {
        Some(folder) => format!("{host}:{}", folder.display()),
        None => host.to_string(),
    }
}

/// A row's second line (M11i), the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum LineTwo {
    /// A lost background session.
    NotLive,
    /// Waiting: "Needs input", then the question when one was found.
    Waiting(Option<String>),
    /// A script's note or progress label.
    Note(String),
    /// The program's own title (M11r).
    Title(String),
    /// Nothing else to say: who is in front and where (M11al §2.4; it replaced the place, the
    /// folder in a group and the status words).
    WhoWhere { who: Who, place: Option<String> },
}

/// What a row shows under its name (M11i), the first that applies: "not live" for a lost
/// background session; waiting, "Needs input" and its question; a script's note; the program's
/// own title; else who is in front and where (M11al).
pub fn line_two(row: &WorkspaceRow) -> Option<LineTwo> {
    Some(match &row.sub {
        Some(Sub::NotLive) => LineTwo::NotLive,
        Some(Sub::Question(q)) => LineTwo::Waiting(Some(q.clone())),
        Some(Sub::NeedsInput) => LineTwo::Waiting(None),
        Some(Sub::Note(note)) => LineTwo::Note(note.clone()),
        None => match &row.title {
            Some(title) => LineTwo::Title(title.clone()),
            None => LineTwo::WhoWhere {
                who: row.who.clone(),
                place: row.place.clone(),
            },
        },
    })
}

/// A workspace's where: an SSH one's host, else the last part of the folder it is in now (in a
/// folder's group, `here`), else of its folder.
fn where_of(s: &WorkspaceFacts) -> Option<String> {
    if let Some(host) = s.ssh_host {
        return Some(host.to_string());
    }
    let folder = s.here.as_deref().or(s.folder.as_deref())?;
    let last = folder.rsplit('/').find(|part| !part.is_empty());
    Some(last.unwrap_or(folder).to_string())
}

/// A workspace's avatar letters (M11r): the first letter (or digit) of its first two words,
/// split at spaces, `-`, `_`, `.` and `/`, capitalised; one for a one-word name. A name with no
/// letter or digit shows its first character; a blank one, nothing.
pub fn initials(label: &str) -> String {
    let words = label
        .split(|c: char| c.is_whitespace() || matches!(c, '-' | '_' | '.' | '/'))
        .filter(|w| !w.is_empty());
    let firsts: String = words
        .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
        .take(2)
        .flat_map(char::to_uppercase)
        .collect();
    if firsts.is_empty() {
        label.trim().chars().take(1).collect()
    } else {
        firsts
    }
}

/// A workspace's avatar colour (M11r; back in part 10 of the chores after M11q): its tab colour
/// when you set one, else one of the tab colours but grey, picked from its name (FNV-1a), so a
/// name keeps its colour across restarts.
pub fn avatar_color(color: Option<TabColor>, label: &str) -> TabColor {
    color.unwrap_or_else(|| {
        let hash = label.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        let picks: Vec<TabColor> = TabColor::ALL
            .into_iter()
            .filter(|&c| c != TabColor::Grey)
            .collect();
        picks[(hash % picks.len() as u64) as usize]
    })
}

/// How many lines a row has under its name: the one `line_two` says (since M11r every row
/// has one).
pub fn lines_under(row: &WorkspaceRow) -> usize {
    usize::from(line_two(row).is_some())
}

/// What a dragged row shows under its name: the words of its line two (`line_two`), one line.
pub fn place_lines(row: &WorkspaceRow) -> Vec<String> {
    let line = match line_two(row) {
        None => return Vec::new(),
        Some(LineTwo::NotLive) => NOT_LIVE.to_string(),
        Some(LineTwo::Waiting(q)) => q.unwrap_or_else(|| NEEDS_INPUT.into()),
        Some(LineTwo::Note(t) | LineTwo::Title(t)) => t,
        Some(LineTwo::WhoWhere { who, place }) => who_where(&who, place.as_deref()),
    };
    vec![line]
}

/// A row's height: its name line alone, or with the line under it (`lines_under`); both 56
/// since M11al.
pub fn row_height(row: &WorkspaceRow) -> f32 {
    match lines_under(row) {
        0 => SIDEBAR_ROW,
        _ => SIDEBAR_ROW_TWO,
    }
}

/// A workspace with no terminal (only browser tabs) is called this until you name it.
pub const BROWSER_NAME: &str = "Browser";

/// Each workspace in display order with what its row is about: its terminal rollup, the most
/// urgent terminal (`Model::rollup`; `index_of` gives a terminal's place in the session list;
/// none for a workspace with no terminal, which still gets its row), and the agent tab (of
/// `agents`, its tabs in reading order with their statuses) when one is more urgent (R3,
/// `row_winner`: a tie goes to the terminal).
pub fn row_subjects(
    model: &Model,
    index_of: impl Fn(u64) -> Option<usize>,
    status: impl Fn(u64) -> Status,
    agents: impl Fn(WorkspaceId) -> Vec<(TabId, Status)>,
) -> Vec<(WorkspaceId, Option<usize>, Option<TabId>)> {
    model
        .display_order()
        .into_iter()
        .map(|ws| {
            let rollup = model
                .rollup(ws, &status)
                .and_then(|(id, s)| Some((index_of(id)?, s)));
            let agent = match row_winner(rollup, &agents(ws)) {
                Some(RowWinner::Agent(tab)) => Some(tab),
                _ => None,
            };
            (ws, rollup.map(|(i, _)| i), agent)
        })
        .collect()
}

/// A row's tooltip (note 60 §2): its name, then the program's own title when it says more
/// (`extra_title`), then, while the row waits, its whole `question` on its own line (the row
/// shows it cut to one); none when there is nothing past the name.
pub fn row_tip(label: &str, title: Option<&str>, question: Option<&str>) -> Option<String> {
    let lines: Vec<&str> = [
        groups::extra_title(label, title),
        question.filter(|q| !q.trim().is_empty()),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!lines.is_empty()).then(|| format!("{label}\n{}", lines.join("\n")))
}

/// Whether a row's idle mark is a dot (a program runs there) rather than a ring: for an idle
/// row, terminal `named`'s (the one it is named after), so its mark and its name describe the
/// same terminal; otherwise the rollup `subject`'s (its mark isn't the idle one then).
pub fn row_running(
    status: Status,
    subject: Option<u64>,
    named: Option<u64>,
    running: impl Fn(u64) -> bool,
) -> bool {
    let id = if status == Status::Idle {
        named
    } else {
        subject
    };
    id.is_some_and(running)
}

/// The shortcut that selects the workspace in sidebar place `index` (0-based): "⌘1" to "⌘9" for the first nine, none
/// after.
pub fn shortcut_label(index: usize) -> Option<String> {
    (index < 9).then(|| format!("⌘{}", index + 1))
}

/// Whether a row `row_width` wide has room for the age right of the name (else it's left out).
pub fn shows_age(row_width: f32) -> bool {
    row_width >= AGE_MIN_ROW
}

/// A width the sidebar can take: within 180–400 px (the default for a missing or odd one).
pub fn clamp_width(width: Option<f32>) -> f32 {
    match width {
        Some(w) if w.is_finite() => w.clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH),
        _ => SIDEBAR_DEFAULT_WIDTH,
    }
}

/// How far each item of the sidebar list is drawn from its place while the row at `own` is
/// dragged within its run (`run`: whether each item is a row of it): a gap as tall as the row,
/// `height`, and the gap after it, opens at slot `slot` among the run's other rows (none: at its
/// own place); rows outside the run (and headers) stay.
pub fn row_offsets(run: &[bool], own: usize, slot: Option<usize>, height: f32) -> Vec<f32> {
    let members: Vec<usize> = (0..run.len()).filter(|&i| run[i]).collect();
    let mut offsets = vec![0.0; run.len()];
    let Some(at) = members.iter().position(|&i| i == own) else {
        return offsets;
    };
    let gap = slot.unwrap_or(at);
    let moved = drag_gap::gap_offsets(members.len(), Some(at), Some(gap), height + ROW_GAP);
    for (i, offset) in members.into_iter().zip(moved) {
        offsets[i] = offset;
    }
    offsets
}

/// The slot a row dragged within its run lands in (the gap nearest its copy: `landing_slot`),
/// from its copy's `centre` and the run's rows' `(top, bottom)` as laid out (scrolled), its own at `own`, `size` the room it takes (its height
/// and the gap after it); none while its centre is off the run by more than half of it (a drop
/// there would put it back).
pub fn row_slot(centre: f32, spans: &[(f32, f32)], own: usize, size: f32) -> Option<usize> {
    let (first, last) = (spans.first()?, spans.last()?);
    let reach = size / 2.0;
    (first.0 - reach..=last.1 + reach)
        .contains(&centre)
        .then(|| drag_gap::landing_slot(centre, spans, Some(own), size))
}

/// How far each of the list's `count` items is drawn from its place while the row at `own` is
/// dragged into another run, to land before item `at` (`insert_point`): the items between
/// slide by `size` (its height and the gap after it) towards its own place, which closes up.
pub fn cross_offsets(count: usize, own: usize, at: usize, size: f32) -> Vec<f32> {
    (0..count)
        .map(|i| {
            if at <= own && (at..own).contains(&i) {
                size
            } else if at > own && (own + 1..at).contains(&i) {
                -size
            } else {
                0.0
            }
        })
        .collect()
}

/// How far from its place the dragged row (item `own`, laid out at `spans`) is drawn: at the
/// gap that opens before item `at`, `size` tall with the gap after it (`cross_offsets`).
pub fn gap_offset(spans: &[(f32, f32)], own: usize, at: usize, size: f32) -> f32 {
    let top = |i: usize| match spans.get(i) {
        Some(span) => span.0,
        None => spans.last().map_or(0.0, |last| last.1 + ROW_GAP),
    };
    let gap = if at <= own { top(at) } else { top(at) - size };
    gap - top(own)
}

/// An item of the sidebar list (`listed`).
#[derive(Clone, Debug, PartialEq)]
pub enum Listed {
    Row(WorkspaceId),
    Header(GroupKey),
}

/// An item of the sidebar list, as a drag sees it.
#[derive(Clone, Debug, PartialEq)]
pub enum ListItem {
    /// A pinned row (unpinned rows never land among them).
    Pinned,
    Row,
    Header(GroupKey),
}

/// Where an unpinned row (item `own` of `items`, laid out at `spans`: top and bottom) dragged
/// with its copy's centre at `centre` lands (2026-11-10, your call): before item `at`, in the
/// group of the nearest header above that (none: out of every group, above the first header),
/// at slot `slot` among that group's other rows. None where it would stay as it is.
pub fn drop_place(
    items: &[ListItem],
    spans: &[(f32, f32)],
    own: usize,
    centre: f32,
) -> Option<(usize, Option<GroupKey>, usize)> {
    let first = items
        .iter()
        .position(|i| *i != ListItem::Pinned)
        .unwrap_or(items.len());
    let mid = |i: usize| (spans[i].0 + spans[i].1) / 2.0;
    let at = (first..items.len())
        .filter(|&i| i != own)
        .find(|&i| mid(i) > centre)
        .unwrap_or(items.len());
    // The group a place `p` is in, and its slot there among the rows other than `own`.
    let place = |p: usize| {
        let header = (first..p).rev().find_map(|i| match &items[i] {
            ListItem::Header(key) => Some((i, key.clone())),
            _ => None,
        });
        let (start, group) = header.map_or((first, None), |(i, key)| (i + 1, Some(key)));
        let slot = (start..p)
            .filter(|&i| i != own && items[i] == ListItem::Row)
            .count();
        (group, slot)
    };
    let (group, slot) = place(at);
    (place(own) != (group.clone(), slot)).then_some((at, group, slot))
}

/// Where a row dropped at `slot` of its run goes, as `Model::move_workspace_display` takes it:
/// `in_run` says whether each workspace in display order is of the run (one stretch of it).
pub fn run_drop_index(in_run: &[bool], slot: usize) -> Option<usize> {
    let start = in_run.iter().position(|&r| r)?;
    Some(start + slot)
}

/// The unit, in seconds, an age label (`status::age_label`) of `secs` counts in.
fn age_unit(secs: u64) -> u64 {
    match secs {
        0..60 => 1,
        60..3600 => 60,
        3600..86400 => 3600,
        _ => 86400,
    }
}

/// How long until an age label (`status::age_label`) of `age` next changes.
pub fn next_age_change(age: Duration) -> Duration {
    let unit = Duration::from_secs(age_unit(age.as_secs()));
    let into = Duration::from_nanos((age.as_nanos() % unit.as_nanos()) as u64);
    unit - into
}

/// The sidebar's rows as last built (`Workspace::rows`), kept until the workspace notifies
/// (`generation`, bumped by its own observer on every notify) or an age label would read
/// differently (`age_bucket`) (M11p).
pub(crate) struct RowsCache {
    pub(crate) generation: u64,
    pub(crate) age_bucket: u64,
    pub(crate) rows: Rc<Vec<SidebarRow>>,
}

/// The ages' bucket at `now`, for sessions in their status since each of `sinces`: it
/// changes exactly when one of their age labels (`status::age_label`) would, at the
/// granularity `next_age_change` uses (and when a session gains or loses an age).
pub fn age_bucket(now: Instant, sinces: impl IntoIterator<Item = Instant>) -> u64 {
    let mut hash = DefaultHasher::new();
    for since in sinces {
        let secs = now.saturating_duration_since(since).as_secs();
        let unit = age_unit(secs);
        (unit, secs / unit).hash(&mut hash);
    }
    hash.finish()
}

/// Whether rows built as `cached` (its generation and age bucket; none yet) must be built
/// again for the workspace's `generation` and the ages' `age_bucket` now.
pub fn rows_stale(cached: Option<(u64, u64)>, generation: u64, age_bucket: u64) -> bool {
    cached != Some((generation, age_bucket))
}

/// Whether a list item laid out at `top..bottom` (before scrolling) shows in a viewport at
/// `view_top..view_bottom`, scrolled by `offset` (0 or less, as GPUI keeps it).
pub fn in_view(top: f32, bottom: f32, view_top: f32, view_bottom: f32, offset: f32) -> bool {
    bottom + offset > view_top && top + offset < view_bottom
}

/// Layout, in pixels (row and header heights, text sizes and widths are in `ui_tokens`).
/// Rows' margin from the sidebar's sides, and their own padding each side (M11al §2.3).
pub(crate) const ROW_INSET: f32 = 10.0;
pub(crate) const ROW_PAD: f32 = 12.0;
/// Above and below each row; the list's gap between rows is both.
const ROW_MARGIN: f32 = 2.0;
const ROW_GAP: f32 = 2.0 * ROW_MARGIN;
/// Under the pinned rows, before the first unpinned one, more.
const GROUP_GAP: f32 = 10.0;
/// Above the list, under the top band (the title isn't crowded by the first group).
const LIST_TOP: f32 = 10.0;
/// Above and below a row's avatar: `ui_tokens`' row height is the avatar plus twice this.
#[cfg(test)]
const ROW_PAD_Y: f32 = 11.0;
/// A workspace's avatar (M11r; roomier in M11al): its side, corners and letters.
pub(crate) const AVATAR: f32 = 34.0;
const AVATAR_RADIUS: f32 = 10.0;
const AVATAR_TEXT: f32 = 12.0;
/// Between the avatar and the name.
pub(crate) const AVATAR_GAP: f32 = 12.0;
/// The status badge (M11al §2.3): a mark this wide in a ring of the row's own fill this thick,
/// reaching this far past the avatar's bottom-right corner; Working's dot in its halo.
pub(crate) const BADGE: f32 = 10.0;
pub(crate) const BADGE_RING: f32 = 2.5;
pub(crate) const BADGE_OUT: f32 = 3.0;
const BADGE_DOT: f32 = 6.0;
/// The selected row's accent bar at the sidebar's very left edge: its width, and how far in
/// from the row's top and bottom it stops.
pub(crate) const SELECTED_BAR: f32 = 3.0;
pub(crate) const SELECTED_BAR_INSET: f32 = 12.0;
/// A row's corners (M11al §2.3).
const ROW_RADIUS: f32 = 12.0;
/// The slot a status mark (or a header's chevron) sits in; a waiting mark fills it.
pub(crate) const MARK_SLOT: f32 = 14.0;
/// A group heading (M11al §2.5, quiet text): room above and below its words and at the
/// sidebar's sides; its count's size.
pub(crate) const HEADING_ABOVE: f32 = 16.0;
const HEADING_BELOW: f32 = 8.0;
pub(crate) const HEADING_SIDE: f32 = 20.0;
const HEADER_COUNT: f32 = 12.0;
/// The space between the mark and the name, and before the age.
const SLOT_GAP: f32 = 8.0;
/// A row's name line, and the small line under it (M11i), 3 px under it (M11al §2.3).
pub(crate) const NAME_GAP: f32 = 3.0;
pub(crate) const NAME_LINE: f32 = 18.0;
pub(crate) const SUB_LINE: f32 = 16.0;
/// A row's age (and, on hover, its shortcut and pin), top right (M11al §2.3).
const AGE_TEXT: f32 = 12.0;
/// A header's + (a new workspace in the group), shown on hover.
const ADD_BUTTON: f32 = 18.0;
/// The footer under the rows; the resize strip along the right edge.
pub(crate) const FOOTER: f32 = 48.0;
const RESIZE_STRIP: f32 = 4.0;
/// A row narrower than this leaves the age out, so the name keeps its room (220 before
/// M11al's wider avatar).
pub(crate) const AGE_MIN_ROW: f32 = 240.0;
/// The tab colour dot, and the space before it and before the shortcut.
const COLOR_DOT: f32 = 8.0;
const META_GAP: f32 = 6.0;
/// Between a row's branch and folder (`fit_place`, the right panel's).
const PLACE_SEP: &str = " • ";
/// Between line two's who and where.
const WHO_SEP: &str = " \u{b7} ";
/// A shell whose name isn't known.
const SHELL_NAME: &str = "shell";
/// A long branch keeps this many characters before the folder gives way.
const BRANCH_KEEP: usize = 8;
/// A waiting row narrower than this leaves the question out ("Needs input" alone).
const QUESTION_MIN_ROW: f32 = 200.0;
/// A pinned row's mark, right of its name.
const PIN: &str = "📌";
/// A waiting row's line 2 starts with this (in the waiting colour), and a lost one's says
/// the other (M11i).
const NEEDS_INPUT: &str = "Needs input";
const NOT_LIVE: &str = "not live";
/// A waiting row's button to its terminal (M11r).
const OPEN: &str = "Open";
/// The search button above the list (M11r): its height, words and keys.
pub(crate) const SEARCH: f32 = 38.0;
/// The margins around the search box: above, at the sides, below (M11al 2.2).
pub(crate) const SEARCH_TOP: f32 = 4.0;
pub(crate) const SEARCH_SIDE: f32 = 14.0;
pub(crate) const SEARCH_BOTTOM: f32 = 10.0;
const SEARCH_TEXT: &str = "Jump to a workspace\u{2026}";
const SEARCH_KEYS: &str = "\u{2318}P";
/// The footer's New button (M11r).
const NEW_TEXT: &str = "New Fuxxpace";
const NEW_KEYS: &str = "\u{2318}N";
/// The rows' hover group.
const ROW_GROUP: &str = "sidebar-row";
/// A row's avatar's hover group: its × shows only while the pointer is on the avatar.
const AVATAR_GROUP: &str = "sidebar-avatar";
/// The + menu's width.
const MENU_WIDTH: f32 = 230.0;
/// The + menu's first items (the presets follow): label and shortcut.
const NEW_MENU: [(&str, &str); 2] = [("New Workspace", "⌘N"), ("New Workspace in Folder…", "⌘O")];
/// How long a header's chevron takes to turn.
const CHEVRON_TURN: Duration = Duration::from_millis(120);
/// The first-run hint card.
const HINT_TITLE: &str = "Three things to know";
const HINT_LINES: [&str; 3] = [
    "⌘N workspace · ⌘T tab · ⇧⌘S SSH · ⇧⌘B browser",
    "Badges: yellow = working, red = needs you, green = done",
    "⇧⌘U jumps to what needs you",
];

/// The sidebar's own state: what's saved (width, hidden, the hint closed) and what isn't.
pub(crate) struct SidebarState {
    pub width: f32,
    pub hidden: bool,
    pub hint_dismissed: bool,
    /// The rows' scroll position (and their last laid-out bounds).
    pub scroll: ScrollHandle,
    /// Scroll the active row into view on the next frame: it just changed.
    pub reveal_active: bool,
    /// The right edge is being dragged.
    pub resizing: bool,
    /// The footer's + menu is open.
    pub new_menu: bool,
    /// A row's tab menu is open (right-click).
    pub tab_menu: Option<TabMenu>,
    /// While a row is dragged: the slot of its run it would land in (`row_slot`). Only where
    /// the drop would move it; none: its gap is at its own place.
    pub drop_slot: Option<usize>,
    /// While an unpinned row is dragged where a drop would move it (`drop_place`): before
    /// which list item, into which group (none: out of every group), at which slot there.
    pub drop_at: Option<(usize, Option<GroupKey>, usize)>,
    /// The row being dragged and where it was taken, noted as its drag starts.
    pub drag_source: Rc<Cell<Option<RowGrab>>>,
    /// The group last opened or closed, and that toggle's number: its chevron turns.
    pub turned: Option<(GroupKey, u64)>,
    turns: u64,
    /// Redraws the chrome when an age on it next changes (`refresh_ages`), and when that is
    /// (none once it has fired).
    age_refresh: Option<Task<()>>,
    age_due: Rc<Cell<Option<Instant>>>,
}

impl SidebarState {
    pub fn new() -> Self {
        Self {
            width: SIDEBAR_DEFAULT_WIDTH,
            hidden: false,
            hint_dismissed: false,
            scroll: ScrollHandle::new(),
            reveal_active: false,
            resizing: false,
            new_menu: false,
            tab_menu: None,
            drop_slot: None,
            drop_at: None,
            drag_source: Rc::new(Cell::new(None)),
            turned: None,
            turns: 0,
            age_refresh: None,
            age_due: Rc::default(),
        }
    }

    /// Take the width, hidden and hint state from the sessions file.
    pub fn load(&mut self, saved: &SavedState) {
        self.width = clamp_width(saved.sidebar_width);
        self.hidden = saved.sidebar_hidden;
        self.hint_dismissed = saved.hint_dismissed;
    }

    /// Whether a drag's pointer is over a row drawn at `row`: inside it, and where the list
    /// shows it (a row partly scrolled under the band or the footer is cut there; its bounds
    /// aren't).
    fn pointer_on_row(&self, event: &MouseMoveEvent, row: Bounds<Pixels>) -> bool {
        row.contains(&event.position) && self.scroll.bounds().contains(&event.position)
    }

    /// Whether row `i` was in the scrolled view when last laid out (yes before any layout).
    fn row_in_view(&self, i: usize) -> bool {
        let Some(row) = self.scroll.bounds_for_item(i) else {
            return true;
        };
        let view = self.scroll.bounds();
        in_view(
            f32::from(row.top()),
            f32::from(row.bottom()),
            f32::from(view.top()),
            f32::from(view.bottom()),
            f32::from(self.scroll.offset().y),
        )
    }
}

/// What a sidebar row carries while it's dragged: the workspace and the run of rows it moves
/// within (`Workspace::sidebar_run`).
pub(crate) struct DraggedWorkspace {
    workspace: WorkspaceId,
    run: (bool, Option<GroupKey>),
}

/// A row's drag as it started: the workspace, and how far below the row's top the pointer took
/// it (GPUI's cursor offset).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RowGrab {
    pub workspace: WorkspaceId,
    pub at: f32,
}

/// The row that follows the pointer during a drag: the row itself, lifted.
struct DragPreview {
    label: SharedString,
    /// Its place lines (`place_lines`): none, one, or its branch and its folder.
    place: Vec<SharedString>,
    status: Status,
    /// Idle, its mark is a dot (a program runs) or a ring.
    running: bool,
    width: f32,
    /// As tall as the row (`row_height`), so it fills the gap the row leaves and opens.
    height: f32,
    /// Its avatar's colour (M11r).
    color: Option<TabColor>,
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = cx.global::<Appearance>().theme.ui();
        let badge = badge(self.status, self.running, ui, ui.row_active, None);
        let face = avatar(&self.label, self.color, ui, AVATAR)
            .flex()
            .items_center()
            .justify_center()
            .child(initials(&self.label))
            .child(badge);
        let name_line = div().flex().items_center().h(px(NAME_LINE)).child(
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(self.label.clone()),
        );
        let place = self.place.iter().cloned().map(|place| {
            div()
                .h(px(SUB_LINE))
                .text_size(px(text::META))
                .line_height(px(SUB_LINE))
                .text_color(hsla(ui.text_faint))
                .truncate()
                .child(place)
        });
        let lines = div().flex_1().min_w(px(0.0)).flex().flex_col();
        div()
            .flex()
            .items_center()
            .gap(px(AVATAR_GAP))
            .w(px(self.width - 2.0 * ROW_INSET))
            .h(px(self.height))
            .px(px(ROW_PAD))
            .rounded(px(ROW_RADIUS))
            .opacity(0.95)
            .shadow_md()
            .bg(hsla(ui.row_active))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .text_size(px(text::NAME))
            .text_color(hsla(ui.text))
            .child(face)
            .child(
                lines.child(name_line).children(
                    place
                        .enumerate()
                        .map(|(i, line)| line.when(i == 0, |l| l.mt(px(NAME_GAP)))),
                ),
            )
    }
}

/// Tabular figures, so numbers and times line up.
pub(crate) fn tabular() -> FontFeatures {
    FontFeatures(Arc::new(vec![("tnum".into(), 1)]))
}

/// A waiting mark is drawn bigger than the others.
pub(crate) fn mark_size(status: Status) -> f32 {
    if status == Status::Waiting {
        MARK_SLOT
    } else {
        STATUS_MARK
    }
}

pub(crate) fn mark_slot(mark: impl IntoElement) -> Div {
    div()
        .flex_none()
        .size(px(MARK_SLOT))
        .flex()
        .items_center()
        .justify_center()
        .child(mark)
}

/// An avatar's square (M11r; its colour back in part 10 of the chores after M11q): `side`
/// across, on its colour (`avatar_color`), its letters' colour and weight set for the children.
pub(crate) fn avatar(label: &str, color: Option<TabColor>, ui: UiColors, side: f32) -> Div {
    let (top, bottom, ink) = ui.avatars[avatar_color(color, label) as usize];
    let radius = if side >= AVATAR { AVATAR_RADIUS } else { 4.0 };
    div()
        .flex_none()
        .relative()
        .size(px(side))
        .rounded(px(radius))
        // Lit at its top left (M11r, as the mockup).
        .bg(linear_gradient(
            135.0,
            linear_color_stop(hsla(top), 0.0),
            linear_color_stop(hsla(bottom), 1.0),
        ))
        .text_color(hsla(ink))
        .text_size(px(AVATAR_TEXT))
        .font_weight(FontWeight::BOLD)
}

/// The place of a closed group's header mark among the mark views (`Workspace::marks`), keyed
/// by `group_hash`.
pub(crate) const HEADER_MARK: &str = "header";
/// The place of an agent tab's mark among the mark views, keyed by its `aN` number (R2: apart
/// from the terminals' `sN`).
pub(crate) const AGENT_MARK: &str = "agent-tab";

/// A group's key as a mark view's key.
pub(crate) fn group_hash(key: &GroupKey) -> u64 {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

/// What a row's badge shows (chore, 2026-11-17: colour means activity).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BadgeLook {
    /// A dot in `color`, with a soft halo while working.
    Dot { color: Rgb, halo: bool },
    /// A small muted ✓: it finished, nothing runs.
    Check(Rgb),
}

/// A row's badge for `status` (`running`: a program other than the shell is in front).
pub fn badge_look(status: Status, running: bool, ui: &UiColors) -> BadgeLook {
    let color = match status {
        Status::Working => ui.ring_working,
        Status::Waiting => ui.ring_waiting,
        Status::Done => return BadgeLook::Check(ui.text_dim),
        Status::Idle if running => ui.text_dim,
        Status::Idle => ui.text_faint,
    };
    BadgeLook::Dot {
        color,
        halo: status == Status::Working,
    }
}

/// What a closed group's header shows after its name.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ClosedMark {
    /// "N waiting".
    Waiting(usize),
    /// Working's live mark: one in it works (never hidden behind a finished one's ✓).
    Live(Status),
    /// A small muted ✓: one in it finished and none works.
    Done,
}

/// A header's `ClosedMark`: none while it's open or when all in it idle.
pub fn closed_mark(header: &HeaderRow) -> Option<ClosedMark> {
    if !header.collapsed {
        return None;
    }
    if header.waiting > 0 {
        return Some(ClosedMark::Waiting(header.waiting));
    }
    if header.working {
        return Some(ClosedMark::Live(Status::Working));
    }
    match header.mark? {
        Status::Idle => None,
        Status::Done => Some(ClosedMark::Done),
        live => Some(ClosedMark::Live(live)),
    }
}

/// A badge's own fill for its `look` on a row of `surface`, and whether that fill is the row's
/// (it then follows the row's hover): working's soft halo of its colour; any other dot, and
/// Done's ✓, on the row's own colour, the disc that parts the mark from the avatar (part 10 of
/// the chores after M11q, as before M11al: "the dot … is too big and no gap").
fn badge_fill(look: BadgeLook, surface: Rgb) -> (Rgb, bool) {
    match look {
        BadgeLook::Dot { color, halo: true } => (mix(surface, color, 0.35), false),
        BadgeLook::Dot { halo: false, .. } | BadgeLook::Check(_) => (surface, true),
    }
}

/// A row's status badge (M11r; M11al §2.3): a `BADGE` disc in a `BADGE_RING` ring of the row's
/// own fill (`surface`; `hover` while the row is hovered), set `BADGE_OUT` past the avatar's
/// bottom-right corner, its fill `badge_fill`, holding `badge_look`: a `BADGE_DOT` dot in the
/// status colour (working: in its soft halo; idle: dim while a program runs, fainter at the
/// prompt), or Done's muted ✓. Drawn still: no animation, so no redraws.
fn badge(status: Status, running: bool, ui: UiColors, surface: Rgb, hover: Option<Rgb>) -> Div {
    let dot = |color: Rgb| {
        div()
            .size(px(BADGE_DOT))
            .rounded_full()
            .bg(hsla(color))
            .into_any_element()
    };
    let look = badge_look(status, running, &ui);
    // The mark's own fill, what it holds, and whether its fill is the row's (it follows hover).
    let (fill, on_row) = badge_fill(look, surface);
    let (fill, inside, on_row) = match look {
        BadgeLook::Dot { color, .. } => (fill, Some(dot(color)), on_row),
        BadgeLook::Check(color) => (
            fill,
            Some(status_mark::done_check(color, px(BADGE)).into_any_element()),
            on_row,
        ),
    };
    div()
        .absolute()
        .right(px(-BADGE_OUT))
        .bottom(px(-BADGE_OUT))
        .size(px(BADGE + 2.0 * BADGE_RING))
        .rounded_full()
        .bg(hsla(fill))
        .border(px(BADGE_RING))
        .border_color(hsla(surface))
        .when_some(hover, |ring, hover| {
            ring.group_hover(ROW_GROUP, move |s| {
                let s = s.border_color(hsla(hover));
                if on_row { s.bg(hsla(hover)) } else { s }
            })
        })
        .flex()
        .items_center()
        .justify_center()
        .children(inside)
}

/// A shortcut's keys in a small cap (the search and New buttons, M11r).
fn keycap(keys: &'static str, ui: UiColors) -> Div {
    div()
        .flex_none()
        .px(px(6.0))
        .py(px(1.0))
        .flex()
        .items_center()
        .rounded(px(6.0))
        .border_1()
        .border_color(hsla(ui.card_border))
        .text_size(px(text::KEYS))
        .text_color(hsla(ui.text_faint))
        .child(keys)
}

/// A tab colour's dot.
pub(crate) fn color_dot(color: TabColor, ui: UiColors) -> Div {
    div()
        .flex_none()
        .size(px(COLOR_DOT))
        .rounded_full()
        .bg(hsla(ui.tab(color)))
}

/// A header's thin line chevron (M11v part 4: › turning ⌄, was a filled triangle; the icon
/// set's since 2026-11-20), `angle` radians clockwise from pointing right (a quarter turn: down),
/// in its `CHEVRON` box.
fn chevron(angle: f32, color: Rgb) -> impl IntoElement {
    let side = px(crate::right_sidebar::CHEVRON);
    crate::icons::icon(crate::icons::Icon::ChevronRight, side, hsla(color))
        .with_transformation(gpui::Transformation::rotate(gpui::radians(angle)))
}

impl Workspace {
    /// The terminal a row's (and a header's) place and shell are read from: the workspace's
    /// focused terminal, else its first (as `sidebar_rows` reads it).
    pub(crate) fn branch_terminal(&self, ws: WorkspaceId) -> Option<u64> {
        self.named_terminal(ws)
    }

    /// The sidebar's rows as they are now: one per workspace, in display order.
    fn sidebar_rows(&self, now: Instant) -> Vec<SidebarRow> {
        crate::chrome_cache::bump(crate::chrome_cache::Counted::SidebarRows);
        let items = self.sessions.items();
        let status = |id: u64| {
            items
                .iter()
                .find(|s| s.id == id)
                .map_or(Status::Idle, |s| s.status)
        };
        // Each workspace's agent tabs, in reading order, with their statuses (a tab whose view
        // isn't made yet: Idle).
        let agents = |ws: WorkspaceId| {
            (self.model.agent_tabs(ws).into_iter())
                .map(|tab| {
                    (
                        tab,
                        self.agents.get(&tab).map_or(Status::Idle, |a| a.status),
                    )
                })
                .collect::<Vec<_>>()
        };
        let subjects = row_subjects(&self.model, |id| self.index_of(id), status, agents);
        let labels: Vec<SharedString> = subjects
            .iter()
            .map(|(ws, _, _)| self.workspace_label(*ws))
            .collect();
        // Where each is: its first terminal's folder (as last looked up, else the one it started
        // in); an SSH one's host.
        let mut heres: Vec<Option<String>> = Vec::with_capacity(subjects.len());
        let places: Vec<Option<String>> = subjects
            .iter()
            .map(|&(ws, _, _)| {
                // Its focused terminal's (2026-11-10, your report: the place didn't follow the
                // terminal you were in), as `branch_terminal`.
                let first = self.branch_terminal(ws);
                let Some(s) = first.and_then(|id| items.iter().find(|s| s.id == id)) else {
                    heres.push(None);
                    return None;
                };
                let found = self.places.folder(s.id);
                if let Some(ssh) = &s.ssh {
                    heres.push(None);
                    return Some(remote_place(&ssh.host, found));
                }
                let Some(folder) = found.or(s.project.as_deref()) else {
                    heres.push(None);
                    return None;
                };
                let home = self.places.home.as_deref();
                heres.push(match self.workspace_group(ws) {
                    // The real folder, as the prompt says it (2026-11-11, your call: "./" said
                    // nothing).
                    Some(GroupKey::Folder(_)) => Some(home_relative(folder, home)),
                    _ => None,
                });
                Some(home_relative(folder, home))
            })
            .collect();
        let facts: Vec<WorkspaceFacts> = subjects
            .iter()
            .zip(&labels)
            .zip(places)
            .enumerate()
            .map(|(i, ((&(ws, subject, agent), label), folder))| {
                let s = subject.map(|i| &items[i]);
                // The row's mark, age and question: its agent tab's when it wins (R3), else its
                // terminal rollup's.
                let slot = agent.and_then(|tab| self.agents.get(&tab));
                let (status, since, question) = match (agent, slot) {
                    (Some(_), slot) => (
                        slot.map_or(Status::Idle, |a| a.status),
                        slot.map_or(now, |a| a.since),
                        slot.and_then(|a| a.question.as_deref()),
                    ),
                    (None, _) => (
                        s.map_or(Status::Idle, |s| s.status),
                        s.map_or(now, |s| s.status_since),
                        s.and_then(|s| s.question.as_deref()),
                    ),
                };
                WorkspaceFacts {
                    workspace: ws,
                    label,
                    subject,
                    agent,
                    status,
                    since,
                    question,
                    group: self.workspace_group(ws),
                    progress: s.and_then(|s| s.progress.as_ref()),
                    note: s.and_then(|s| s.note.as_deref()),
                    lost: s.is_some_and(|s| s.lost),
                    color: self.model.workspace(ws).and_then(|w| w.color),
                    pinned: self.model.workspace(ws).is_some_and(|w| w.pinned),
                    folder,
                    running: row_running(status, s.map(|s| s.id), self.named_terminal(ws), |id| {
                        matches!(self.programs.state(id), ProgramState::Running(_))
                    }),
                    title: self
                        .named_terminal(ws)
                        .and_then(|id| items.iter().find(|s| s.id == id))
                        .and_then(|s| s.title.as_deref()),
                    here: heres.get(i).cloned().flatten(),
                    working: (self.model.terminals(ws).iter())
                        .filter_map(|&id| items.iter().find(|s| s.id == id))
                        .any(|s| s.status == Status::Working)
                        || (self.model.agent_tabs(ws).iter())
                            .filter_map(|tab| self.agents.get(tab))
                            .any(|a| a.status == Status::Working),
                    who: self.row_who(ws),
                    ssh_host: (self.branch_terminal(ws))
                        .and_then(|id| items.iter().find(|s| s.id == id))
                        .and_then(|s| s.ssh.as_ref())
                        .map(|ssh| ssh.host.as_str()),
                }
            })
            .collect();
        rows(
            &facts,
            &self.collapsed,
            self.model.focused_workspace(),
            &[],
            now,
        )
    }

    /// Who is in front in workspace `ws` (`who_of`, Task 8b: its active tab, from what is
    /// already known: no lookup of its own): its focused pane's active tab when that is an agent
    /// tab; else its named terminal (the active tab's, else its first) with the agent seen in it,
    /// the command running at its prompt, the program in front and its shell (`ssh` for an SSH one, else the file name of the program
    /// it was started with, else `$SHELL`'s name). A change of
    /// active tab notifies the workspace, which rebuilds the rows (`rows_generation`).
    fn row_who(&self, ws: WorkspaceId) -> Who {
        let items = self.sessions.items();
        let active = (self.model.workspace(ws))
            .and_then(|w| self.model.pane(w.focused))
            .and_then(|p| self.model.tab(p.active));
        let active_agent = match active.map(|t| &t.kind) {
            Some(TabKind::Agent { provider, .. }) => Some(provider.as_str()),
            _ => None,
        };
        let terminal = (self.named_terminal(ws)).and_then(|id| items.iter().find(|s| s.id == id));
        let program = terminal.and_then(|s| match self.programs.state(s.id) {
            ProgramState::Running(name) => Some(name),
            _ => None,
        });
        who_of(&WhoFacts {
            active_agent,
            terminal_agent: terminal
                .and_then(|s| self.agents_now.get(&s.id))
                .map(String::as_str),
            program: program.as_deref(),
            command: terminal.and_then(|s| s.command.as_deref()),
            shell: match terminal {
                Some(s) if s.ssh.is_some() => "ssh",
                Some(s) => s.launched.as_deref().unwrap_or(local_shell()),
                None => local_shell(),
            },
        })
    }

    /// The sidebar's rows as they are now (`sidebar_rows`), built once per change: kept until
    /// the workspace notifies (its own observer bumps `rows_generation`) or an age label on
    /// them would read differently at `now` (`age_bucket`) (M11p). Every row user reads this.
    pub(crate) fn rows(&self, now: Instant) -> Rc<Vec<SidebarRow>> {
        let sinces = self
            .sessions
            .items()
            .iter()
            .filter(|s| s.status != Status::Idle)
            .map(|s| s.status_since);
        // And the agent tabs' (a row may be about one, R3).
        let agents = (self.agents.values())
            .filter(|a| a.status != Status::Idle)
            .map(|a| a.since);
        let bucket = age_bucket(now, sinces.chain(agents));
        let generation = self.rows_generation;
        if let Some(cache) = self.rows_cache.borrow().as_ref() {
            let built = Some((cache.generation, cache.age_bucket));
            if !rows_stale(built, generation, bucket) {
                return cache.rows.clone();
            }
        }
        let rows = Rc::new(self.sidebar_rows(now));
        *self.rows_cache.borrow_mut() = Some(RowsCache {
            generation,
            age_bucket: bucket,
            rows: rows.clone(),
        });
        rows
    }

    /// The workspaces (by place in the sidebar) that have a row: all but those folded in a
    /// closed group (scrolled out of view or not).
    pub(crate) fn workspaces_with_rows(&self) -> Vec<usize> {
        self.rows(Instant::now())
            .iter()
            .filter_map(|row| match row {
                SidebarRow::Workspace(s) => Some(s.index),
                SidebarRow::Header(_) => None,
            })
            .collect()
    }

    /// The status marks on screen that are their own views (`mark_view`), by their key in
    /// `Workspace::marks`: a closed group's header in the scrolled view (its live mark,
    /// `ClosedMark::Live`; none with the sidebar hidden), each terminal tab
    /// and each agent tab (R2: `AGENT_MARK`, its `aN`) in the panes' tab bars, and the status
    /// bar's terminal (the followed one, M11i); none for Idle (a glyph or dot is drawn then). A
    /// workspace's row draws a still badge (M11r): none.
    pub(crate) fn marks_on_screen(&self) -> Vec<((&'static str, u64), Status)> {
        let sessions = self.sessions.items();
        let headers = self
            .rows_in_view(Instant::now())
            .into_iter()
            .filter_map(|row| match row {
                SidebarRow::Header(h) => match closed_mark(&h) {
                    Some(ClosedMark::Live(status)) => {
                        Some(((HEADER_MARK, group_hash(&h.key)), status))
                    }
                    _ => None,
                },
                _ => None,
            });
        let tabs = self
            .tab_sessions()
            .into_iter()
            .map(|i| &sessions[i])
            .map(|s| (("tab", s.id), s.status));
        let followed = self
            .right_sidebar
            .followed
            .and_then(|id| sessions.iter().find(|s| s.id == id))
            .map(|s| (("status-bar", s.id), s.status));
        let agents =
            (self.tab_agents().into_iter()).map(|(_, id, status)| ((AGENT_MARK, id), status));
        // The status bar's agent tab, when it follows one (else its terminal).
        let bar_agent = self
            .right_sidebar
            .followed_agent
            .and_then(|tab| self.agents.get(&tab))
            .map(|slot| {
                (
                    (crate::status_bar::STATUS_BAR_AGENT_MARK, slot.id),
                    slot.status,
                )
            });
        let followed = followed.filter(|_| bar_agent.is_none());
        headers
            .chain(tabs)
            .chain(agents)
            .chain(followed)
            .chain(bar_agent)
            .filter(|(_, status)| *status != Status::Idle)
            .collect()
    }

    /// The statuses of `marks_on_screen`: what the marks' ticker looks at (it runs while one
    /// of them moves).
    pub(crate) fn visible_statuses(&self) -> Vec<Status> {
        self.marks_on_screen()
            .into_iter()
            .map(|(_, status)| status)
            .collect()
    }

    /// The sessions whose tabs are on screen: every terminal tab of each pane of the focused
    /// workspace, in layout then bar order (sessions by place in the list).
    pub(crate) fn tab_sessions(&self) -> Vec<usize> {
        let Some(tree) = self.shown_layout() else {
            return Vec::new();
        };
        tree.leaves()
            .into_iter()
            .filter_map(|pane| self.model.pane(pane))
            .flat_map(|p| &p.tabs)
            .filter_map(|t| match t.kind {
                TabKind::Terminal(id) => self.index_of(id),
                TabKind::Browser { .. } | TabKind::File { .. } | TabKind::Agent { .. } => None,
            })
            .collect()
    }

    /// A waiting row's Open (M11r): to what its mark is about, its agent tab (R3) or its
    /// terminal, with the keyboard.
    pub(crate) fn open_waiting(
        &mut self,
        row: &WorkspaceRow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (row.agent, row.subject) {
            (Some(tab), _) => self.select_tab(tab, window, cx),
            (None, Some(index)) => self.select(index, window, cx),
            (None, None) => return,
        }
        self.close_menus();
        self.focus_active(window, cx);
    }

    /// Whether session `index`'s workspace's row is on screen: the sidebar is shown, its
    /// group open, and the row in the scrolled view.
    pub(crate) fn row_on_screen(&self, index: usize) -> bool {
        self.workspace_of(index)
            .is_some_and(|ws| self.workspace_row_on_screen(ws))
    }

    /// Whether workspace `ws`'s row is on screen (as `row_on_screen`).
    pub(crate) fn workspace_row_on_screen(&self, ws: WorkspaceId) -> bool {
        self.rows_in_view(Instant::now())
            .iter()
            .any(|row| matches!(row, SidebarRow::Workspace(s) if s.workspace == ws))
    }

    /// The sidebar's rows in the scrolled view; none with the sidebar hidden.
    pub(crate) fn rows_in_view(&self, now: Instant) -> Vec<SidebarRow> {
        if self.sidebar.hidden {
            return Vec::new();
        }
        self.rows(now)
            .iter()
            .enumerate()
            .filter(|(i, _)| self.sidebar.row_in_view(*i))
            .map(|(_, row)| row.clone())
            .collect()
    }

    /// What each item of the list is now, in order: a workspace's row or a group's header (a
    /// row drag lays it over the items' last drawn bounds). Built when asked, not kept by the
    /// frame: nothing is written while drawing (M11p).
    fn listed(&self) -> Vec<Listed> {
        self.rows(Instant::now())
            .iter()
            .map(|row| match row {
                SidebarRow::Workspace(s) => Listed::Row(s.workspace),
                SidebarRow::Header(h) => Listed::Header(h.key.clone()),
            })
            .collect()
    }

    /// Redraw once when an age on screen next changes ("59s" to "1m"), so every age stays true.
    /// Nothing while the window can't be seen: showing it again redraws. `render` calls it each
    /// frame; a timer already set for that change or sooner is kept (each frame setting a new one
    /// would push it back for ever while the marks tick, M11p: their ticks draw frames but
    /// redraw no age).
    pub(crate) fn refresh_ages(&mut self, cx: &mut Context<Self>) {
        let seen = cx.try_global::<WindowVisible>().is_none_or(|w| w.visible);
        let now = Instant::now();
        let next = if !seen {
            None
        } else {
            // Each row's age: its agent tab's when it is about one (R3), else its terminal's.
            let rows = self
                .rows_in_view(now)
                .into_iter()
                .filter_map(|row| match row {
                    SidebarRow::Workspace(s) if s.age.is_some() => match s.agent {
                        Some(tab) => self.agents.get(&tab).map(|a| a.since),
                        None => s
                            .subject
                            .and_then(|i| self.sessions.items().get(i))
                            .map(|s| s.status_since),
                    },
                    _ => None,
                });
            // (A tab shows its age only in its tooltip, read when it opens.) And the status
            // bar's terminal (M11i), unless idle (its word has no age then).
            let followed = self
                .right_sidebar
                .followed
                .and_then(|id| self.sessions.items().iter().find(|s| s.id == id))
                .filter(|s| s.status != Status::Idle)
                .map(|s| s.status_since);
            // And the Activity header's, when it is a focused agent tab's (R9: the status bar's
            // terminal isn't it).
            let sinces = rows.chain(followed).chain(self.activity_agent_since());
            // And the palette's workspace rows, while it's open.
            let palette = self
                .palette_shown(cx)
                .into_iter()
                .filter(|(status, _)| *status != Status::Idle)
                .map(|(_, since)| since);
            // And the 🔔 popover's entries, while it's open (each says how long ago).
            let notifications = self
                .notifications_popover
                .iter()
                .flat_map(|_| self.notifications.shown(|_| true))
                .map(|(entry, _)| entry.at);
            sinces
                .chain(palette)
                .chain(notifications)
                .map(|since| next_age_change(now.saturating_duration_since(since)))
                .min()
        };
        let Some(wait) = next else {
            self.sidebar.age_refresh = None;
            self.sidebar.age_due.set(None);
            return;
        };
        // Just past the change, so the label has turned when it's drawn.
        let due = now + wait + Duration::from_millis(20);
        if self.sidebar.age_due.get().is_some_and(|set| set <= due) {
            return;
        }
        self.sidebar.age_due.set(Some(due));
        let fired = self.sidebar.age_due.clone();
        self.sidebar.age_refresh = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(due.saturating_duration_since(Instant::now()))
                .await;
            fired.set(None);
            this.update(cx, |_, cx| cx.notify()).ok();
        }));
    }

    /// The sidebar: the top band (under the traffic lights), the rows (scrolling), the
    /// background service's notice, the first-run hint, and the footer; its right edge resizes it.
    pub(crate) fn render_sidebar(
        &mut self,
        ui: UiColors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        crate::chrome_cache::bump(crate::chrome_cache::Counted::Sidebar);
        let rows = self.rows(Instant::now());
        if self.sidebar.reveal_active && !rows.is_empty() {
            if self.sidebar.scroll.children_count() == 0 {
                // Not laid out yet, so a scroll asked for now would be lost: once it is.
                let this = cx.entity().downgrade();
                window.on_next_frame(move |_, cx| {
                    this.update(cx, |_, cx| cx.notify()).ok();
                });
            } else {
                self.sidebar.reveal_active = false;
                let active = rows
                    .iter()
                    .position(|r| matches!(r, SidebarRow::Workspace(s) if s.active));
                if let Some(i) = active {
                    self.sidebar.scroll.scroll_to_item(i);
                }
            }
        }
        let targets = self.row_drag_offsets(&rows, cx);
        let (now, animate) = (Instant::now(), !cx.reduce_motion());
        let elements: Vec<AnyElement> = rows
            .iter()
            .zip(targets)
            .enumerate()
            .map(|(i, (row, target))| match row {
                SidebarRow::Header(h) => {
                    let offset = self.drag_slides.borrow_mut().offset(
                        Slid::Header(group_id(&h.key)),
                        target,
                        now,
                        animate,
                    );
                    self.render_header(h, offset, ui, cx)
                }
                SidebarRow::Workspace(s) => {
                    let gap = gap_before(i.checked_sub(1).map(|p| &rows[p]), row);
                    let offset = self.drag_slides.borrow_mut().offset(
                        Slid::Row(s.workspace),
                        target,
                        now,
                        animate,
                    );
                    self.render_workspace_row(s, gap, offset, ui, cx)
                }
            })
            .collect();
        // The band holds the app's title in its middle and the sidebar button at its right edge
        // (M11m): both ride the sidebar when it slides. In a window narrower than the sidebar
        // the button comes in to the window's edge (`open_button_at`), so it stays clickable.
        let label = div()
            .relative()
            .size_full()
            .children(self.render_app_title(ui, window))
            .child(self.render_sidebar_button(
                ui,
                open_button_at(self.sidebar.width, window.viewport_size().width.as_f32()),
                cx,
            ))
            .into_any_element();
        let band = self.render_top_band("sidebar-band", Some(label), window, cx);
        // Jump to a workspace (M11r): the ⌘P list, from the top of the sidebar.
        let search = div()
            .id("sidebar-search")
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.0))
            .mx(px(SEARCH_SIDE))
            .mt(px(SEARCH_TOP))
            .mb(px(SEARCH_BOTTOM))
            .h(px(SEARCH))
            .px(px(12.0))
            .rounded(px(10.0))
            .bg(hsla(ui.raised))
            .border_1()
            .border_color(hsla(ui.card_border))
            .text_size(px(text::UI))
            .text_color(hsla(ui.text_faint))
            .cursor_pointer()
            .hover(|s| s.bg(hsla(ui.row_hover)).text_color(hsla(ui.text_dim)))
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                this.open_palette(Scope::Workspaces, window, cx)
            }))
            .child(glyph(Glyph::Search, ui.text_faint))
            .child(div().flex_1().min_w(px(0.0)).truncate().child(SEARCH_TEXT))
            .child(keycap(SEARCH_KEYS, ui));
        let list = div()
            .id("sidebar-rows")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .gap(px(ROW_GAP))
            .pt(px(LIST_TOP))
            .pb(px(8.0))
            .overflow_y_scroll()
            .track_scroll(&self.sidebar.scroll)
            // Scrolling changes which marks are on screen, so the ticker re-checks (`render`).
            .on_scroll_wheel(cx.listener(|_, _, _, cx| cx.notify()))
            .children(elements);
        let notice = self.notice.clone().map(|notice| {
            div()
                .flex_none()
                .mx(px(8.0))
                .mb(px(8.0))
                .px(px(8.0))
                .py(px(6.0))
                .rounded(px(6.0))
                .text_size(px(text::META))
                .bg(hsla(ui.row_active))
                .text_color(hsla(ui.text))
                .child(notice)
        });
        let hint = (!self.sidebar.hint_dismissed).then(|| self.render_hint(ui, cx));
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(self.sidebar.width))
            .h_full()
            // On the canvas, no line at its right (M11i): the floating card's own edge, flush
            // against it since M11al, does that job.
            .bg(hsla(ui.sidebar_background))
            // A click in the sidebar gives focus back to the terminal, which cancels a rename
            // (the rename box keeps its own clicks).
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| this.focus_active(window, cx)),
            )
            // A dragged row's gap follows it over the list, and a drop anywhere on the sidebar
            // (its title band too: the top of the list) puts it where the gap is (2026-11-10).
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedWorkspace>, _, cx| {
                    this.drag_row_over_list(event, cx)
                }),
            )
            .on_drop(cx.listener(|this, dragged: &DraggedWorkspace, _, cx| {
                this.drop_workspace(dragged.workspace, cx)
            }))
            .children(band)
            .child(search)
            .child(list)
            .children(notice)
            .children(hint)
            .child(self.render_footer(ui, cx))
            .child(self.render_resize_edge(ui, cx))
            .into_any_element()
    }

    /// A group's header: chevron, name, then (closed) its status (`closed_mark`), open its count,
    /// and on hover a + for a new workspace in it. Click opens or closes it.
    fn render_header(
        &self,
        header: &HeaderRow,
        offset: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key = header.key.clone();
        let add = header.key.clone();
        let (open, closed) = (TAU / 4.0, 0.0);
        let angle = if header.collapsed { closed } else { open };
        let color = ui.text_faint;
        let chevron = match &self.sidebar.turned {
            Some((turned, n)) if *turned == header.key => {
                let from = if header.collapsed { open } else { closed };
                div()
                    .flex_none()
                    .size(px(crate::right_sidebar::CHEVRON))
                    .with_animation(
                        ("chevron", *n),
                        Animation::new(CHEVRON_TURN),
                        move |slot, t| slot.child(chevron(from + (angle - from) * t, color)),
                    )
                    .into_any_element()
            }
            _ => chevron(angle, color).into_any_element(),
        };
        // Closed: its status, not who's inside (chore, 2026-11-17: the small avatars' colours
        // read as status lights): how many wait, else Working's mark, else Done's muted ✓.
        let closed_marks = closed_mark(header).map(|closed| {
            let mark = match closed {
                ClosedMark::Waiting(n) => div()
                    .px(px(6.0))
                    .h(px(16.0))
                    .flex()
                    .items_center()
                    .rounded_full()
                    .whitespace_nowrap()
                    .bg(hsla(ui.waiting_tint))
                    .text_size(px(HEADER_COUNT))
                    .text_color(hsla(ui.ring_waiting))
                    .child(format!("{n} waiting"))
                    .into_any_element(),
                ClosedMark::Live(status) => {
                    let key = group_hash(&header.key);
                    let size = px(STATUS_MARK);
                    self.mark_view(HEADER_MARK, key, status, size, ui.sidebar_background, cx)
                }
                ClosedMark::Done => {
                    status_mark::done_check(ui.text_dim, px(STATUS_MARK)).into_any_element()
                }
            };
            div().flex_none().ml(px(6.0)).child(mark)
        });
        // What the group is: a folder (open while the group is), or a host's globe (2026-11-10,
        // your call: "ganti avatar group title jadi ikon folder"); no tile behind it (M11al).
        let icon = div().flex_none().flex().items_center().child(glyph(
            match (&header.key, header.collapsed) {
                (GroupKey::Host(_), _) => Glyph::Globe,
                (GroupKey::Folder(_), true) => Glyph::Folder,
                (GroupKey::Folder(_), false) => Glyph::FolderOpen,
            },
            ui.text_faint,
        ));
        // Quiet text on the canvas (M11al §2.5): no card, no fill; 16 above the words, 8 below,
        // 20 from the sidebar's sides. Hovered, the words come up a step. (GPUI has no letter
        // spacing: the mockup's 0.04 em, half a pixel at 12, is left out.)
        let header_row = div()
            .id(("group", group_id(&header.key)))
            .group("sidebar-header")
            .relative()
            .top(px(offset))
            .flex()
            .items_center()
            .h(px(GROUP_HEADER))
            .pt(px(HEADING_ABOVE))
            .pb(px(HEADING_BELOW))
            .px(px(HEADING_SIDE))
            .text_color(hsla(ui.text_faint))
            .cursor_pointer()
            .hover(|style| style.text_color(hsla(ui.text_dim)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_group(&key, cx)))
            .child(icon)
            .child(
                div()
                    .flex_shrink(1.0)
                    .min_w(px(0.0))
                    .ml(px(8.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_start()
                    .text_size(px(text::GROUP_HEADER))
                    .line_height(px(text::GROUP_HEADER + 4.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(heading_words(&header.label)),
            )
            .child(div().flex_1())
            .children(closed_marks)
            // The count, flush right; on hover the + takes its place.
            .child(
                div()
                    .flex_none()
                    .relative()
                    .ml(px(6.0))
                    .min_w(px(ADD_BUTTON))
                    .h(px(ADD_BUTTON))
                    .flex()
                    .items_center()
                    .justify_end()
                    .child(
                        div()
                            .text_size(px(HEADER_COUNT))
                            .font_features(tabular())
                            .text_color(hsla(ui.text_faint))
                            .group_hover("sidebar-header", |style| style.invisible())
                            // Closed, its status says it (chore, 2026-11-17).
                            .when(!header.collapsed, |count| {
                                count.child(header.count.to_string())
                            }),
                    )
                    .child(
                        div()
                            .id("group-add")
                            .absolute()
                            .top_0()
                            .right(px(-3.0))
                            .size(px(ADD_BUTTON))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.0))
                            .text_size(px(14.0))
                            .text_color(hsla(ui.text_dim))
                            .invisible()
                            .group_hover("sidebar-header", |style| style.visible())
                            .hover(|style| style.bg(hsla(ui.row_active)).text_color(hsla(ui.text)))
                            .child("+")
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation(); // not also a click on the header
                                this.add_to_group(&add, window, cx)
                            })),
                    ),
            )
            // The thin chevron at the far right, after the count (part 4).
            .child(div().flex_none().ml(px(6.0)).child(chevron));
        // While a row is dragged past it into another group, it slides with the rows.
        div().flex_none().child(header_row).into_any_element()
    }

    /// A workspace's row (M11al §2.3: 56 tall on the canvas): its avatar with its status badge
    /// (a × over the letters on hover), its name in semibold (or the rename box), age top right
    /// (when the row is wide enough), 📌 when pinned, on-screen pip and, on hover, its ⌘N
    /// shortcut; under them one line (`line_two`): "not live", "Needs input · question", a
    /// script's note, the program's title, or who is in front and where; a script's progress
    /// along the bottom. The selected row is a soft tint of the accent with a 3 px accent bar
    /// at the sidebar's left edge, its text and marks in their own colours. Click selects,
    /// double-click renames, the avatar's × or a middle-click closes, a right-click opens its
    /// menu; it can be dragged within its run (`sidebar_run`).
    fn render_workspace_row(
        &self,
        row: &WorkspaceRow,
        gap: bool,
        offset: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ws = row.workspace;
        let waiting = row.status == Status::Waiting;
        // The selected row is a soft tint of the accent (waiting or not); an unselected waiting
        // one keeps its waiting tint. Hover deepens an unselected one a little; the selected
        // one stays as it is.
        let fill = if row.active {
            Some(ui.row_selected)
        } else if waiting {
            Some(ui.waiting_tint)
        } else {
            None
        };
        let hover = match fill {
            _ if row.active => None,
            Some(_) => Some(ui.waiting_hover),
            None => Some(ui.row_hover),
        };
        let surface = fill.unwrap_or(ui.sidebar_background);
        let rename_box = self
            .renaming
            .as_ref()
            .filter(|(r, _)| *r == Renaming::Workspace(ws))
            .map(|(_, input)| input.clone());
        let run = self.sidebar_run(ws);
        // While it's dragged, its place shows empty: its copy is it.
        let lifted = self.dragged_row(cx) == Some(ws);
        // A pane tab dragged over it: dropping moves the tab into this workspace.
        let tab_target =
            self.dragged_tab(cx).is_some() && self.tab_drop == Some(TabDrop::Workspace(ws));

        let name: AnyElement = match rename_box {
            Some(input) => input.into_any_element(),
            None => div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(row.label.clone())
                .into_any_element(),
        };
        let meta = |child: AnyElement| {
            div()
                .flex_none()
                .ml(px(META_GAP))
                .text_size(px(AGE_TEXT))
                .font_features(tabular())
                .text_color(hsla(ui.text_faint))
                .child(child)
        };
        // The age only where the name keeps its room.
        let age = row
            .age
            .clone()
            .filter(|_| shows_age(self.sidebar.width - 2.0 * ROW_INSET));
        let name_line = div()
            .flex()
            .items_center()
            .h(px(NAME_LINE))
            .child(div().flex_1().min_w(px(0.0)).flex().child(name))
            // The age, at the row's right edge; while the row is hovered its shortcut shows in
            // its place (M11v part 4, your call: "remove the hidden cmd + #, the timer looks
            // floating"). Only visibility changes on hover, never the layout: a hover style
            // that changes what takes room (`hidden` → `flex`) makes GPUI paint an element it
            // never prepainted. ⌘1–⌘9 work either way.
            // With no age (a narrow sidebar), an empty slot at the right edge: the shortcut
            // shows there on hover, over the name's end, on the hovered row's own fill (M11al:
            // the name's end goes under it, nothing overlaps).
            .when(
                age.is_some() || shortcut_label(row.index).is_some(),
                |line| {
                    let keys = shortcut_label(row.index);
                    let has_keys = keys.is_some();
                    line.child(
                        div()
                            .flex_none()
                            .relative()
                            .when(age.is_some(), |slot| slot.ml(px(SLOT_GAP)))
                            .children(age.map(|age| {
                                meta(age.into_any_element())
                                    .when(has_keys, |a| a.group_hover(ROW_GROUP, |s| s.invisible()))
                            }))
                            .children(keys.map(|keys| {
                                div()
                                    .absolute()
                                    .right(px(0.0))
                                    .top(px(0.0))
                                    .bottom(px(0.0))
                                    .flex()
                                    .items_center()
                                    .bg(hsla(hover.unwrap_or(surface)))
                                    .invisible()
                                    .group_hover(ROW_GROUP, |s| s.visible())
                                    .child(meta(keys.into_any_element()))
                            })),
                    )
                },
            )
            .when(row.pinned, |line| line.child(meta(PIN.into_any_element())))
            .when(row.on_screen, |line| {
                line.child(
                    div()
                        .flex_none()
                        .ml(px(6.0))
                        .size(px(4.0))
                        .rounded(px(1.0))
                        .bg(hsla(ui.text_dim)),
                )
            });
        // Under the name, level with it: one line, the first that applies (`line_two`), in the
        // terminal's font (M11r, as the mockup).
        let mono = cx.global::<Appearance>().font.family.clone();
        let under = || {
            div()
                .flex()
                .items_center()
                .h(px(SUB_LINE))
                .font_family(mono.clone())
                .text_size(px(text::META))
                .line_height(px(SUB_LINE))
        };
        let text = |line: String, color: Rgb| {
            div()
                .flex_1()
                .min_w(px(0.0))
                .truncate()
                .text_color(hsla(color))
                .child(line)
        };
        let row_width = self.sidebar.width - 2.0 * ROW_INSET;
        let second = line_two(row).map(|line| match line {
            LineTwo::NotLive => under().child(text(NOT_LIVE.into(), ui.text_faint)),
            // The question in the waiting colour (cut at its end; "Needs input" when none was
            // found, or the row is too narrow: it's in ⌘P and the notification), then Open.
            LineTwo::Waiting(question) => under()
                .child(text(
                    question
                        .filter(|_| shows_question(row_width))
                        .unwrap_or_else(|| NEEDS_INPUT.into()),
                    ui.ring_waiting,
                ))
                // Open (M11r): to the terminal (or agent tab, R3) that waits, as ⇧⌘U would.
                .when(row.subject.is_some() || row.agent.is_some(), |line| {
                    let row = row.clone();
                    line.child(
                        div()
                            .id(("row-open", ws.0 as usize))
                            .flex_none()
                            .ml(px(META_GAP))
                            .px(px(7.0))
                            .h(px(SUB_LINE + 2.0))
                            .flex()
                            .items_center()
                            .rounded(px(6.0))
                            .bg(hsla(ui.ring_waiting))
                            .text_color(hsla(ui.sidebar_background))
                            .font_family(SharedString::from(".SystemUIFont"))
                            .font_weight(FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .hover(|s| s.opacity(0.85))
                            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                                cx.stop_propagation()
                            })
                            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                cx.stop_propagation();
                                this.open_waiting(&row, window, cx);
                            }))
                            .child(OPEN),
                    )
                }),
            LineTwo::Note(note) => under().child(text(note, ui.text_faint)),
            LineTwo::Title(title) => under().child(text(title, ui.text_faint)),
            // Who is in front and where (M11al §2.4), cut at its end.
            // An agent's mark before its name (the icons chore), else its glyph.
            LineTwo::WhoWhere { who, place } => match match &who {
                Who::Agent { logo: Some(l), .. } => crate::logos::image(*l, text::META, cx),
                _ => None,
            } {
                Some(mark) => under()
                    .gap(px(4.0))
                    .child(gpui::img(mark).flex_none().size(px(text::META)))
                    .child(text(
                        who_where_marked(&who, place.as_deref()),
                        ui.text_faint,
                    )),
                None => under().child(text(who_where(&who, place.as_deref()), ui.text_faint)),
            },
        });
        let (source, tab_source) = (self.sidebar.drag_source.clone(), self.tab_drag.clone());
        let preview = DragPreview {
            label: row.label.clone().into(),
            place: place_lines(row).into_iter().map(Into::into).collect(),
            status: row.status,
            running: row.running,
            width: self.sidebar.width,
            height: row_height(row),
            color: row.color,
        };
        // The program's own title, under the name, when it says more (M11i).
        let tip = self.workspace_tip(ws);
        let row_el = div()
            .id(("workspace", ws.0 as usize))
            .group(ROW_GROUP)
            .absolute()
            .top(px(offset))
            .left_0()
            .right_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(AVATAR_GAP))
            .px(px(ROW_PAD))
            .rounded(px(ROW_RADIUS))
            .text_size(px(text::NAME))
            .text_color(hsla(ui.text))
            .when_some(fill, |row, fill| row.bg(hsla(fill)))
            // Selected: the accent bar at the sidebar's very left edge (M11al §2.3), inset from
            // the row's top and bottom, its right corners rounded; it rides the row's slide.
            .when(row.active, |row| {
                row.child(
                    div()
                        .absolute()
                        .left(px(-ROW_INSET))
                        .top(px(SELECTED_BAR_INSET))
                        .bottom(px(SELECTED_BAR_INSET))
                        .w(px(SELECTED_BAR))
                        .rounded_r(px(SELECTED_BAR))
                        .bg(hsla(ui.accent)),
                )
            })
            // Waiting: edged in the waiting colour too (M11r).
            .when(waiting, |row| {
                row.border_1()
                    .border_color(hsla(mix(ui.waiting_tint, ui.ring_waiting, 0.45)))
            })
            .when_some(hover, |row, hover| {
                row.hover(move |style| style.bg(hsla(hover)))
            })
            .when(lifted, |row| row.opacity(0.0))
            .when_some(tip, |row, tip| {
                row.tooltip(move |_, cx| -> AnyView { cx.new(|_| Tip(tip.clone().into())).into() })
            })
            // During any drag the closed hand shows instead (`hold_closed_hand`).
            .cursor_pointer()
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.select_workspace(ws, window, cx);
                if event.click_count() == 2 {
                    this.start_rename(ws, window, cx);
                }
            }))
            // A middle-click closes it, like its ×; it never selects or drags (both left only).
            .on_aux_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.is_middle_click() {
                    this.close_workspace(ws, window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.open_tab_menu(ws, event.position, window, cx)
                }),
            )
            .on_drag(
                DraggedWorkspace {
                    workspace: ws,
                    run: run.clone(),
                },
                move |dragged, at, window, cx| {
                    source.set(Some(RowGrab {
                        workspace: dragged.workspace,
                        at: f32::from(at.y),
                    }));
                    tab_source.set(None); // not a tab's drag any more
                    hold_closed_hand(window, cx);
                    cx.new(|_| DragPreview {
                        label: preview.label.clone(),
                        place: preview.place.clone(),
                        ..preview
                    })
                },
            )
            // Every row takes a pane tab (moved into its workspace, not a reorder); a dragged row
            // is the list's (`drag_row_over_list`).
            .on_drag_move(
                cx.listener(move |this, event: &DragMoveEvent<DraggedTab>, _, cx| {
                    this.drag_tab_over_row(ws, event, cx)
                }),
            )
            .on_drop(cx.listener(move |this, dragged: &DraggedTab, window, cx| {
                let here = |at| at == TabDrop::Workspace(ws);
                this.drop_tab(dragged.tab, here, window, cx);
            }))
            .child(self.avatar_slot(ws, row, ui, surface, hover, cx))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .flex()
                    .flex_col()
                    .child(name_line)
                    .children(second.map(|lines| lines.mt(px(NAME_GAP)))),
            )
            // The progress bar: along the bottom edge (a compact row has 1 pt under its line 2),
            // as wide as the percent.
            .when_some(row.progress, |row_el, percent| {
                row_el.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left(px(ROW_PAD))
                        .right(px(ROW_PAD))
                        .h(px(2.0))
                        .child(
                            div()
                                .h_full()
                                .w(relative(f32::from(percent.min(100)) / 100.0))
                                .rounded(px(1.0))
                                .bg(hsla(ui.ring_working)),
                        ),
                )
            })
            // A pane tab over it: lit as on hover (GPUI draws no hover during a drag) and ringed
            // in the accent.
            .when(tab_target, |row_el| {
                let ring = ui.accent;
                row_el.when_some(hover, |r, hover| r.bg(hsla(hover))).child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .rounded(px(ROW_RADIUS))
                        .border(px(DIVIDER_ACTIVE))
                        .border_color(hsla(ring)),
                )
            });
        // Its place in the list: the room the list gives it, where the row is drawn from.
        div()
            .flex_none()
            .relative()
            .h(px(row_height(row)))
            // Under the pinned rows, a group's gap sets the rest apart.
            .when(gap, |place| place.mt(px(GROUP_GAP - ROW_GAP)))
            .mx(px(ROW_INSET))
            .child(row_el)
            .into_any_element()
    }

    /// While a row is dragged: how far each item of the list `rows` is drawn from its place
    /// (`row_offsets`), its gap at the slot it would land in, or at its own place.
    fn row_drag_offsets(&self, rows: &[SidebarRow], cx: &App) -> Vec<f32> {
        let dragged = self.dragged_row(cx).and_then(|ws| {
            rows.iter().enumerate().find_map(|(i, row)| match row {
                SidebarRow::Workspace(s) if s.workspace == ws => Some((i, s)),
                _ => None,
            })
        });
        let Some((own, dragged)) = dragged else {
            return vec![0.0; rows.len()];
        };
        // An unpinned row: everything between its place and where it lands slides, headers too.
        // The dragged row itself (unseen) goes to the gap (`gap_offset`).
        if let Some((at, _, _)) = &self.sidebar.drop_at {
            let size = row_height(dragged) + ROW_GAP;
            let mut offsets = cross_offsets(rows.len(), own, *at, size);
            let spans: Option<Vec<(f32, f32)>> = (0..rows.len())
                .map(|i| {
                    let b = self.sidebar.scroll.bounds_for_item(i)?;
                    Some((f32::from(b.top()), f32::from(b.bottom())))
                })
                .collect();
            if let Some(spans) = spans {
                offsets[own] = gap_offset(&spans, own, *at, size);
            }
            return offsets;
        }
        let run = self.sidebar_run(dragged.workspace);
        let in_run: Vec<bool> = rows
            .iter()
            .map(|row| {
                matches!(row, SidebarRow::Workspace(s) if self.sidebar_run(s.workspace) == run)
            })
            .collect();
        row_offsets(&in_run, own, self.sidebar.drop_slot, row_height(dragged))
    }

    /// A session's mark in a `size` box on its surface's `fill` (the status bar's, M11i;
    /// `place` keeps its animations and views apart from the tab bars'); a Done one that just
    /// arrived pops (keyed by its pop, so it plays once; after it, the mark is drawn plain, in
    /// its own view).
    pub(crate) fn session_mark_sized(
        &self,
        place: &'static str,
        session: &Session,
        ui: UiColors,
        fill: Rgb,
        size: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.status_mark(
            place,
            session.id,
            session.status,
            session.pop,
            ui,
            fill,
            size,
            cx,
        )
    }

    /// The mark drawing of `session_mark_sized`, by parts: `place` and `key` pick its
    /// `MarkView` (a session's `sN`, an agent tab's `aN`), `pop` its Done pop (it plays once,
    /// keyed by its number; after it, the mark is drawn plain, in its own view).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn status_mark(
        &self,
        place: &'static str,
        key: u64,
        status: Status,
        pop: Option<(u64, Instant)>,
        ui: UiColors,
        fill: Rgb,
        size: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let size = px(size);
        let popping = pop.filter(|(_, at)| status == Status::Done && at.elapsed() < POP_SHOWN);
        match popping {
            Some((pop, _)) => {
                let phase = self.phase(cx);
                div()
                    .flex_none()
                    .size(size)
                    .with_animation(
                        (place, pop),
                        Animation::new(status_mark::POP),
                        move |slot, t| {
                            slot.child(status_mark::mark_on(
                                Status::Done,
                                &ui,
                                phase,
                                Some(t),
                                size,
                                fill,
                            ))
                        },
                    )
                    .into_any_element()
            }
            None => self.mark_view(place, key, status, size, fill, cx),
        }
    }

    /// The marks' clock now (`status_mark`'s phase).
    pub(crate) fn phase(&self, cx: &App) -> f32 {
        self.clock.read(cx).phase
    }

    /// The mark at (`place`, `key`) as its own view (M11p, `mark_view`): made the first time,
    /// else given what it shows now (its part is being drawn, and draws it after this). The
    /// marks' ticker then turns it by notifying the clock, not the workspace.
    pub(crate) fn mark_view(
        &self,
        place: &'static str,
        key: u64,
        status: Status,
        size: Pixels,
        fill: Rgb,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let view = self.marks.borrow().get(&(place, key)).cloned();
        let view = match view {
            Some(view) => {
                view.update(cx, |v, _| v.set(status, size, fill));
                view
            }
            None => {
                let clock = self.clock.clone();
                let view = cx.new(|cx| MarkView::new(&clock, status, size, fill, cx));
                self.marks.borrow_mut().insert((place, key), view.clone());
                view
            }
        };
        view.into_any_element()
    }

    /// A row's avatar (M11r): its letters on its colour, its status mark (its terminal's, or its
    /// agent tab's, R3) as a badge on the bottom-right corner (idle: a dot while a program runs,
    /// else none), and while the row is hovered a × over the letters that closes the workspace
    /// (asking first when it has 2+ terminals).
    fn avatar_slot(
        &self,
        ws: WorkspaceId,
        row: &WorkspaceRow,
        ui: UiColors,
        surface: Rgb,
        hover: Option<Rgb>,
        cx: &mut Context<Self>,
    ) -> Div {
        let badge = badge(row.status, row.running, ui, surface, hover);
        let (fill, _, ink) = ui.avatars[avatar_color(row.color, &row.label) as usize];
        let close = div()
            .id(("row-close", ws.0 as usize))
            .absolute()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(AVATAR_RADIUS))
            .text_size(px(16.0))
            .text_color(hsla(ink))
            .hover(move |s| s.bg(hsla(mix(fill, ink, 0.18))))
            .child("×")
            .invisible()
            // Only over the avatar itself (2026-11-11, your call), not the whole row.
            .group_hover(AVATAR_GROUP, |s| s.visible())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation(); // not also a click on the row
                this.close_workspace(ws, window, cx)
            }));
        avatar(&row.label, row.color, ui, AVATAR)
            .group(AVATAR_GROUP)
            .child(
                div()
                    .absolute()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(initials(&row.label))
                    .group_hover(AVATAR_GROUP, |s| s.invisible()),
            )
            .child(close)
            .child(badge)
    }

    /// The pointer moved during a row drag: while it's over the list and the row's copy is over
    /// its run, it lands in the gap nearest the copy's centre among the run's other rows as laid
    /// out with it taken out (`row_slot`); elsewhere, its gap goes back to its own place.
    fn drag_row_over_list(
        &mut self,
        event: &DragMoveEvent<DraggedWorkspace>,
        cx: &mut Context<Self>,
    ) {
        let dragged = event.drag(cx);
        let (ws, run) = (dragged.workspace, dragged.run.clone());
        let grab = self.sidebar.drag_source.get().filter(|g| g.workspace == ws);
        let pointer = event.event.position;
        let bounds = self.sidebar.scroll.bounds();
        let over = bounds.contains(&pointer);
        // Above the list (the title band, over the sidebar): the very top of it.
        let above =
            pointer.y < bounds.top() && pointer.x >= bounds.left() && pointer.x <= bounds.right();
        let scroll = &self.sidebar.scroll;
        let dy = f32::from(scroll.offset().y);
        let span = |i: usize| {
            scroll
                .bounds_for_item(i)
                .map(|b| (f32::from(b.top()) + dy, f32::from(b.bottom()) + dy))
        };
        if !run.0 {
            // Unpinned: anywhere among the unpinned rows, into any group or out of every one
            // (2026-11-10, your call).
            let next = grab.filter(|_| over || above).and_then(|grab| {
                let (mut items, mut spans, mut own) = (Vec::new(), Vec::new(), None);
                for (i, item) in self.listed().iter().enumerate() {
                    spans.push(span(i)?);
                    items.push(match item {
                        Listed::Header(key) => ListItem::Header(key.clone()),
                        Listed::Row(w) => {
                            if *w == ws {
                                own = Some(i);
                            }
                            if self.model.workspace(*w).is_some_and(|w| w.pinned) {
                                ListItem::Pinned
                            } else {
                                ListItem::Row
                            }
                        }
                    });
                }
                let own = own?;
                let height = spans[own].1 - spans[own].0;
                let centre = if above {
                    f32::MIN
                } else {
                    f32::from(pointer.y) - grab.at + height / 2.0
                };
                drop_place(&items, &spans, own, centre)
            });
            if self.sidebar.drop_at != next {
                self.sidebar.drop_at = next;
                cx.notify();
            }
            return;
        }
        // Pinned: within the pinned rows.
        let next = grab.filter(|_| over).and_then(|grab| {
            let (mut own, mut spans) = (None, Vec::new());
            for (i, item) in self.listed().iter().enumerate() {
                let Listed::Row(w) = *item else { continue };
                if self.sidebar_run(w) != run {
                    continue;
                }
                if w == ws {
                    own = Some(spans.len());
                }
                spans.push(span(i)?);
            }
            let own = own?;
            let height = spans[own].1 - spans[own].0;
            let centre = f32::from(pointer.y) - grab.at + height / 2.0;
            let slot = row_slot(centre, &spans, own, height + ROW_GAP)?;
            (slot != own).then_some(slot)
        });
        if self.sidebar.drop_slot != next {
            self.sidebar.drop_slot = next;
            cx.notify();
        }
    }

    /// The pointer moved during a pane tab's drag: if it's over this row (`ws`) and dropping there
    /// would move the tab (`Model::drop_place`), the row is lit.
    fn drag_tab_over_row(
        &mut self,
        ws: WorkspaceId,
        event: &DragMoveEvent<DraggedTab>,
        cx: &mut Context<Self>,
    ) {
        let over = self.sidebar.pointer_on_row(&event.event, event.bounds);
        let at = TabDrop::Workspace(ws);
        if !over && self.tab_drop != Some(at) {
            return; // not this row's business
        }
        let next = Some(at)
            .filter(|_| over)
            .filter(|at| self.model.drop_place(event.drag(cx).tab, *at).is_some());
        if self.tab_drop != next {
            self.tab_drop = next;
            cx.notify();
        }
    }

    /// The first-run hint card, until its × closes it for good.
    fn render_hint(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        // A line of "·"-separated phrases wraps between phrases, never inside one.
        let lines = HINT_LINES.map(|line| {
            let phrases: Vec<&str> = line.split(" · ").collect();
            let last = phrases.len() - 1;
            div()
                .mt(px(4.0))
                .text_size(px(text::META))
                .line_height(px(15.0))
                .text_color(hsla(ui.text_dim))
                .when(last == 0, |plain| plain.child(line))
                .when(last > 0, |wrapped| {
                    wrapped
                        .flex()
                        .flex_wrap()
                        .children(phrases.into_iter().enumerate().map(|(i, phrase)| {
                            let phrase = if i < last {
                                format!("{phrase} ·\u{a0}")
                            } else {
                                phrase.to_string()
                            };
                            div().whitespace_nowrap().child(phrase)
                        }))
                })
        });
        div()
            .flex_none()
            .relative()
            .mx(px(8.0))
            .mb(px(8.0))
            .p(px(10.0))
            .rounded(px(8.0))
            .bg(hsla(ui.panel))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .child(
                div()
                    .pr(px(16.0))
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(hsla(ui.text))
                    .child(HINT_TITLE),
            )
            .children(lines)
            .child(
                div()
                    .id("hint-close")
                    .absolute()
                    .top(px(6.0))
                    .right(px(6.0))
                    .size(px(18.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.0))
                    .text_size(px(14.0))
                    .text_color(hsla(ui.text_faint))
                    .cursor_pointer()
                    .hover(|style| style.bg(hsla(ui.row_hover)).text_color(hsla(ui.text)))
                    .child("×")
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.dismiss_hint(cx))),
            )
            .into_any_element()
    }

    /// The footer: a + (a menu of ways to start a session), then, at the right, the 🔔 (this
    /// run's notifications, with a dot while some are unseen) beside a gear for Preferences.
    fn render_footer(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let open = self.sidebar.new_menu;
        let popover = self.notifications_popover.is_some();
        let unseen = self.notifications.unseen() > 0;
        let button = |id: &'static str| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .w(px(FOOTER_BUTTON))
                .h(px(FOOTER_BUTTON))
                .rounded(px(6.0))
                .cursor_pointer()
                .hover(|style| style.bg(hsla(ui.row_hover)).text_color(hsla(ui.text)))
        };
        // New's words while the sidebar has room for them whole (never cut short).
        let words = self.sidebar.width >= FOOTER_WORDS_MIN;
        let dot_ring = if popover {
            ui.row_hover
        } else {
            ui.sidebar_background
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .relative()
            .h(px(FOOTER))
            .px(px(FOOTER_SIDE))
            // The line on top (it separates the footer from the scrolling rows).
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .h(px(1.0))
                    .bg(hsla(ui.card_border)),
            )
            // "+ New Fuxxpace" (M11r): the + menu. Its box hugs its words; ⌘N is in its
            // tooltip; lit like the others while its menu is open.
            .child(
                button("sidebar-new")
                    .group("sidebar-new")
                    .when(words, |b| {
                        b.w_auto()
                            .justify_start()
                            .gap(px(8.0))
                            .pl(px((FOOTER_BUTTON - 15.0) / 2.0))
                            .pr(px(10.0))
                    })
                    .when(open, |b| b.bg(hsla(ui.row_hover)))
                    .text_size(px(text::UI))
                    .text_color(hsla(if open { ui.text } else { ui.text_dim }))
                    .group_hover("sidebar-new", |s| s.text_color(hsla(ui.text)))
                    .child(footer_icon(Glyph::Plus, ui, "sidebar-new", open))
                    .when(words, |b| {
                        b.child(div().whitespace_nowrap().child(NEW_TEXT))
                    })
                    .tooltip(|_, cx| -> AnyView {
                        cx.new(|_| Tip(format!("{NEW_TEXT} ({NEW_KEYS})").into()))
                            .into()
                    })
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.sidebar.new_menu = !this.sidebar.new_menu;
                        cx.notify();
                    })),
            )
            .child(div().flex_1().min_w(px(FOOTER_GAP)))
            .child(
                button("sidebar-notifications")
                    .group(BELL_GROUP)
                    .relative()
                    .when(popover, |b| b.bg(hsla(ui.row_hover)))
                    .child(footer_icon(Glyph::Bell, ui, BELL_GROUP, popover))
                    // Its ring the colour under it, the hover fill's too (no dark halo).
                    .when(unseen, |b| {
                        b.child(
                            unseen_dot(ui, dot_ring, FOOTER_DOT_INSET)
                                .group_hover(BELL_GROUP, |s| s.border_color(hsla(ui.row_hover))),
                        )
                    })
                    .tooltip(|_, cx| -> AnyView {
                        cx.new(|_| Tip(NOTIFICATIONS_TIP.into())).into()
                    })
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                        this.open_notifications(window, cx)
                    })),
            )
            .child(div().flex_none().w(px(BAND_GAP)))
            .child(
                button("sidebar-preferences")
                    .group(PREFERENCES_GROUP)
                    .child(footer_icon(Glyph::Gear, ui, PREFERENCES_GROUP, false))
                    .tooltip(|_, cx| -> AnyView { cx.new(|_| Tip(PREFERENCES_TIP.into())).into() })
                    .on_click(|_: &ClickEvent, _, cx| preferences::open_or_activate(cx)),
            )
            .into_any_element()
    }

    /// The + menu, over the window above the footer: a new workspace, here or in a folder
    /// (presets left it, chore 2026-11-23: ⌃⌘1–9, ⌘K and Welcome still launch them). A click
    /// anywhere else closes it.
    pub(crate) fn render_new_menu(
        &self,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.sidebar.new_menu || self.sidebar.hidden {
            return None;
        }
        let hover = ui.panel_hover;
        let item = |id: (&'static str, usize), label: String, keys: String| {
            div()
                .id(id)
                .flex()
                .items_center()
                .h(px(26.0))
                .px(px(8.0))
                .rounded(px(5.0))
                .text_size(px(text::NAME))
                .text_color(hsla(ui.text))
                .cursor_pointer()
                .hover(move |style| style.bg(hsla(hover)))
                .child(div().flex_1().min_w(px(0.0)).truncate().child(label))
                .child(
                    div()
                        .flex_none()
                        .ml(px(12.0))
                        .text_size(px(text::META))
                        .text_color(hsla(ui.text_faint))
                        .child(keys),
                )
        };
        let [(new, new_keys), (in_folder, in_folder_keys)] = NEW_MENU;
        let items = [
            item(("new-menu", 0), new.into(), new_keys.into())
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.close_new_menu(cx);
                    this.new_session(window, cx)
                }))
                .into_any_element(),
            item(("new-menu", 1), in_folder.into(), in_folder_keys.into())
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.close_new_menu(cx);
                    this.new_session_in_folder(window, cx)
                }))
                .into_any_element(),
        ];
        let menu = div()
            .absolute()
            .left(px(ROW_INSET))
            // Above the footer, which sits on the status bar (M11i).
            .bottom(px(crate::status_bar::status_bar_room(cx) + FOOTER + 4.0))
            .w(px(MENU_WIDTH))
            .p(px(4.0))
            .rounded(px(8.0))
            .bg(hsla(ui.panel))
            .border_1()
            .border_color(hsla(ui.panel_border))
            .shadow(vec![BoxShadow {
                color: Hsla {
                    a: 0.25,
                    ..hsla(ui.shadow)
                },
                offset: point(px(0.0), px(4.0)),
                blur_radius: px(16.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            // Its own clicks don't reach the backdrop under it.
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .children(items);
        Some(
            div()
                .id("new-menu-backdrop")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| this.close_new_menu(cx)),
                )
                .child(menu)
                .into_any_element(),
        )
    }

    fn close_new_menu(&mut self, cx: &mut Context<Self>) {
        self.sidebar.new_menu = false;
        cx.notify();
    }

    /// The hint card's ×: gone, and remembered.
    fn dismiss_hint(&mut self, cx: &mut Context<Self>) {
        self.sidebar.hint_dismissed = true;
        self.save();
        cx.notify();
    }

    /// Preferences' "Show the tips card again": back, and remembered.
    pub(crate) fn show_hint(&mut self, cx: &mut Context<Self>) {
        self.sidebar.hint_dismissed = false;
        self.save();
        cx.notify();
    }

    /// Help → Show Tips Card: the tips card back and remembered (`show_hint`), and the sidebar
    /// it lives in shown if it was hidden (as ⌘\ would).
    pub(crate) fn show_welcome_tips(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar.hidden {
            self.toggle_sidebar(window, cx);
        }
        self.show_hint(cx);
    }

    /// The strip along the sidebar's right edge: drag it to resize the sidebar. A 2 px accent
    /// line shows on hover and while dragging. While dragging, the whole window follows the
    /// mouse until release.
    fn render_resize_edge(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let resizing = self.sidebar.resizing;
        let this = cx.entity().downgrade();
        let follow = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                if !resizing {
                    return;
                }
                // Window-wide, not tied to the strip, so a fast move off it keeps resizing.
                let moved = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    moved
                        .update(cx, |this, cx| {
                            // Released where no mouse-up reached us (e.g. outside the window).
                            if event.dragging() {
                                this.resize_sidebar(f32::from(event.position.x), cx)
                            } else {
                                this.end_resize(cx)
                            }
                        })
                        .ok();
                });
                let released = this.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        released.update(cx, |this, cx| this.end_resize(cx)).ok();
                    }
                });
            },
        )
        .absolute()
        .size_0();
        div()
            .id("sidebar-resize")
            .group("sidebar-edge")
            .absolute()
            .top_0()
            .bottom_0()
            .right(px(-1.0))
            .w(px(RESIZE_STRIP))
            .cursor_col_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation(); // not a click in the sidebar
                    this.sidebar.resizing = true;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right(px(1.0))
                    .w(px(DIVIDER_ACTIVE))
                    .bg(crate::panes::resize_line(&ui))
                    .when(!resizing, |line| {
                        line.invisible()
                            .group_hover("sidebar-edge", |style| style.visible())
                    }),
            )
            .child(follow)
            .into_any_element()
    }

    /// The sidebar's right edge follows the mouse (the sidebar starts at the window's left).
    fn resize_sidebar(&mut self, x: f32, cx: &mut Context<Self>) {
        let width = clamp_width(Some(x));
        if width != self.sidebar.width {
            self.sidebar.width = width;
            cx.notify();
        }
    }

    fn end_resize(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.sidebar.resizing) {
            self.save(); // once per drag, not on every move
            cx.notify();
        }
    }

    /// Open or close a group from its header; its chevron turns.
    pub(crate) fn toggle_group(&mut self, key: &GroupKey, cx: &mut Context<Self>) {
        match self.collapsed.iter().position(|c| c == key) {
            Some(i) => {
                self.collapsed.remove(i);
            }
            None => self.collapsed.push(key.clone()),
        }
        self.sidebar.turns += 1;
        self.sidebar.turned = Some((key.clone(), self.sidebar.turns));
        self.save();
        cx.notify();
    }
}

/// A header's element id: stable while its workspaces are reordered or closed.
fn group_id(key: &GroupKey) -> u64 {
    let mut hasher = DefaultHasher::new();
    key.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn the_hint_and_the_new_menu_say_n_makes_a_workspace_and_t_a_tab() {
        assert_eq!(
            HINT_LINES[0],
            "⌘N workspace · ⌘T tab · ⇧⌘S SSH · ⇧⌘B browser"
        );
        assert_eq!(
            NEW_MENU,
            [("New Workspace", "⌘N"), ("New Workspace in Folder…", "⌘O")]
        );
    }

    fn folder(p: &str) -> GroupKey {
        GroupKey::Folder(PathBuf::from(p))
    }

    fn facts(
        label: &str,
        status: Status,
        since: Instant,
        group: Option<GroupKey>,
    ) -> WorkspaceFacts<'_> {
        WorkspaceFacts {
            workspace: WorkspaceId(0),
            label,
            subject: Some(0),
            agent: None,
            status,
            since,
            question: None,
            group,
            progress: None,
            note: None,
            lost: false,
            color: None,
            pinned: false,
            folder: None,
            running: false,
            title: None,
            here: None,
            working: false,
            who: Who::Shell("zsh".into()),
            ssh_host: None,
        }
    }

    /// Each row's workspace is its place (as `rows` takes them).
    fn numbered(mut rows: Vec<WorkspaceFacts<'_>>) -> Vec<WorkspaceFacts<'_>> {
        for (i, f) in rows.iter_mut().enumerate() {
            f.workspace = WorkspaceId(i as u64);
        }
        rows
    }
    fn w(i: u64) -> WorkspaceId {
        WorkspaceId(i)
    }

    fn session(row: &SidebarRow) -> &WorkspaceRow {
        match row {
            SidebarRow::Workspace(s) => s,
            SidebarRow::Header(h) => panic!("a header: {h:?}"),
        }
    }

    fn header(row: &SidebarRow) -> &HeaderRow {
        match row {
            SidebarRow::Header(h) => h,
            SidebarRow::Workspace(s) => panic!("a session: {s:?}"),
        }
    }

    #[test]
    fn rows_build_from_sessions() {
        let now = Instant::now();
        let ago = |s: u64| now - Duration::from_secs(s);
        let api = folder("/w/api");
        let bar = (40, Some("tests".to_string()));
        let mut sessions = vec![
            facts("shell", Status::Idle, ago(900), None),
            facts("claude", Status::Waiting, ago(240), Some(api.clone())),
            facts("codex", Status::Working, ago(32), Some(api.clone())),
            facts("tests", Status::Done, ago(7200), Some(api.clone())),
            facts("agent", Status::Waiting, ago(5), Some(api.clone())),
        ];
        sessions[1].question = Some("Do you want to make this edit to auth.rs?");
        // A note and a bar: the waiting question wins over the note; others show it.
        sessions[1].note = Some("ignored while waiting");
        sessions[2].progress = Some(&bar);
        sessions[2].note = Some("3 of 7");
        sessions[2].color = Some(TabColor::Teal);
        let sessions = numbered(sessions);
        let rows = rows(&sessions, &[], Some(w(1)), &[w(1), w(3)], now);
        assert_eq!(rows.len(), 6, "{rows:?}");

        let shell = session(&rows[0]);
        assert_eq!((shell.index, shell.label.as_str()), (0, "shell"));
        assert!(!shell.grouped && !shell.active && !shell.on_screen);
        // Idle shows no age; the others how long they've been in their status.
        assert_eq!(shell.age, None);
        assert_eq!(shell.sub, None);

        assert_eq!(header(&rows[1]).label, "api");

        let claude = session(&rows[2]);
        assert!(claude.grouped && claude.active);
        // The active session isn't also marked as on screen.
        assert!(!claude.on_screen);
        assert_eq!(claude.age.as_deref(), Some("4m"));
        assert_eq!(
            claude.sub,
            Some(Sub::Question(
                "Do you want to make this edit to auth.rs?".into()
            ))
        );

        let codex = session(&rows[3]);
        assert_eq!(codex.age.as_deref(), Some("32s"));
        assert_eq!(codex.sub, Some(Sub::Note("tests · 3 of 7".into())));
        assert_eq!(codex.progress, Some(40));
        assert_eq!(codex.color, Some(TabColor::Teal));
        assert!(!codex.on_screen);

        let tests = session(&rows[4]);
        assert!(tests.on_screen && !tests.active);
        assert_eq!(tests.age.as_deref(), Some("2h"));

        // Waiting with no question found: says it needs you.
        let agent = session(&rows[5]);
        assert_eq!(agent.sub, Some(Sub::NeedsInput));
        assert_eq!(agent.index, 4);
        assert_eq!(shell.color, None);
    }

    #[test]
    fn a_lost_session_says_not_live() {
        let now = Instant::now();
        let mut s = facts("api", Status::Waiting, now, None);
        s.question = Some("Proceed? (y/n)");
        s.lost = true;
        let rows = rows(&numbered(vec![s]), &[], None, &[], now);
        assert_eq!(session(&rows[0]).sub, Some(Sub::NotLive));
    }

    #[test]
    fn headers_count_and_roll_up_only_when_collapsed() {
        let now = Instant::now();
        let (api, web) = (folder("/w/api"), folder("/w/web"));
        let sessions = [
            facts("a", Status::Working, now, Some(api.clone())),
            facts("b", Status::Waiting, now, Some(api.clone())),
            facts("c", Status::Done, now, Some(api.clone())),
            facts("d", Status::Done, now, Some(web.clone())),
            facts("e", Status::Idle, now, Some(web.clone())),
        ];
        let rows = rows(&numbered(sessions.into()), &[web.clone()], None, &[], now);
        // api open (header + 3 rows), web closed (its header only).
        assert_eq!(rows.len(), 5, "{rows:?}");
        let open = header(&rows[0]);
        assert_eq!((open.count, open.first, open.collapsed), (3, 0, false));
        assert_eq!(open.mark, None);
        let closed = header(&rows[4]);
        assert_eq!((closed.count, closed.first, closed.collapsed), (2, 3, true));
        assert_eq!(closed.label, "web");
        assert_eq!(closed.mark, Some(Status::Done));
    }

    #[test]
    fn the_line_under_the_name_joins_label_and_note() {
        let bar = |l: Option<&str>| (40, l.map(String::from));
        assert_eq!(sub_line(None, None), None);
        assert_eq!(sub_line(Some(&bar(None)), None), None);
        assert_eq!(sub_line(None, Some("n")), Some("n".into()));
        assert_eq!(sub_line(Some(&bar(Some("l"))), None), Some("l".into()));
        assert_eq!(
            sub_line(Some(&bar(Some("l"))), Some("n")),
            Some("l · n".into())
        );
    }

    #[test]
    fn the_first_nine_rows_show_their_shortcut() {
        assert_eq!(shortcut_label(0).as_deref(), Some("⌘1"));
        assert_eq!(shortcut_label(4).as_deref(), Some("⌘5"));
        assert_eq!(shortcut_label(8).as_deref(), Some("⌘9"));
        assert_eq!(shortcut_label(9), None);
        assert_eq!(shortcut_label(23), None);
    }

    #[test]
    fn the_age_shows_only_on_rows_240_px_or_wider() {
        assert!(shows_age(240.0));
        assert!(shows_age(380.0));
        assert!(!shows_age(239.0));
        assert!(!shows_age(160.0)); // the narrowest sidebar's row
    }

    #[test]
    fn width_clamps() {
        assert_eq!(clamp_width(None), SIDEBAR_DEFAULT_WIDTH);
        assert_eq!(clamp_width(Some(250.0)), 250.0);
        assert_eq!(clamp_width(Some(10.0)), SIDEBAR_MIN_WIDTH);
        assert_eq!(clamp_width(Some(9000.0)), SIDEBAR_MAX_WIDTH);
        assert_eq!(clamp_width(Some(180.0)), 180.0);
        assert_eq!(clamp_width(Some(400.0)), 400.0);
        // A hand-edited file can hold anything.
        assert_eq!(clamp_width(Some(f32::NAN)), SIDEBAR_DEFAULT_WIDTH);
        assert_eq!(clamp_width(Some(f32::INFINITY)), SIDEBAR_DEFAULT_WIDTH);
    }

    #[test]
    fn the_dragged_row_is_drawn_at_its_gap() {
        // Rows 40 tall with 4 between: tops at 0, 44, 88, 132.
        let spans = [(0.0, 40.0), (44.0, 84.0), (88.0, 128.0), (132.0, 172.0)];
        // Up, before item 0: where item 0 was.
        assert_eq!(gap_offset(&spans, 2, 0, 44.0), -88.0);
        // Down, before item 3: the items between closed up by its size.
        assert_eq!(gap_offset(&spans, 0, 3, 44.0), 88.0);
        // To the end: after the last one.
        assert_eq!(gap_offset(&spans, 0, 4, 44.0), 132.0);
        // Where it is: no move.
        assert_eq!(gap_offset(&spans, 1, 1, 44.0), 0.0);
    }

    #[test]
    fn a_row_dragged_into_another_run_slides_everything_between() {
        // Items: 0 an ungrouped row, 1 a header, 2 a row, 3 the dragged row, 4 a row.
        // Up, before item 0: items 0–2 slide down by its size; it and item 4 stay.
        assert_eq!(cross_offsets(5, 3, 0, 40.0), [40.0, 40.0, 40.0, 0.0, 0.0]);
        // Up, before item 1 (after the ungrouped row): only the header and row 2.
        assert_eq!(cross_offsets(5, 3, 1, 40.0), [0.0, 40.0, 40.0, 0.0, 0.0]);
        // Down from item 0, before item 4: items 1–3 slide up; at the end, item 4 too.
        assert_eq!(
            cross_offsets(5, 0, 4, 40.0),
            [0.0, -40.0, -40.0, -40.0, 0.0]
        );
        assert_eq!(
            cross_offsets(5, 0, 5, 40.0),
            [0.0, -40.0, -40.0, -40.0, -40.0]
        );
    }

    #[test]
    fn a_row_lands_in_the_group_of_the_header_above_where_it_is_dropped() {
        use ListItem::{Header, Pinned, Row};
        let (a, b) = (folder("/w/a"), folder("/w/b"));
        // 0 pinned, 1 an ungrouped row, 2 header a, 3 a row, 4 the dragged row, 5 header b,
        // 6 a row; each 40 tall from the top (middles at 20, 60, 100…).
        let items = [
            Pinned,
            Row,
            Header(a.clone()),
            Row,
            Row,
            Header(b.clone()),
            Row,
        ];
        let spans: Vec<(f32, f32)> = (0..7)
            .map(|i| (i as f32 * 40.0, i as f32 * 40.0 + 40.0))
            .collect();
        let at = |centre| drop_place(&items, &spans, 4, centre);
        // Above everything (or the title band): out of every group, first; never among the
        // pinned rows.
        assert_eq!(at(f32::MIN), Some((1, None, 0)));
        assert_eq!(at(10.0), Some((1, None, 0)));
        // Above header a: out of every group, after the ungrouped row.
        assert_eq!(at(70.0), Some((2, None, 1)));
        // Under header a, before its row: first in a.
        assert_eq!(at(110.0), Some((3, Some(a.clone()), 0)));
        // Where it is (second in a): stays.
        assert_eq!(at(150.0), None);
        // Under header b: into another folder's group.
        assert_eq!(at(250.0), Some((6, Some(b.clone()), 0)));
        assert_eq!(at(1000.0), Some((7, Some(b), 1)));
    }

    #[test]
    fn a_dragged_row_opens_a_gap_in_its_run_only() {
        // A header, then a run of four rows (the second, 57 px tall, dragged), then another
        // header and a row of another run.
        let run = [false, true, true, true, true, false, false];
        let shift = 57.0 + ROW_GAP;
        // At its own place (or no slot yet): nothing moves.
        assert_eq!(row_offsets(&run, 2, Some(1), 57.0), [0.0; 7]);
        assert_eq!(row_offsets(&run, 2, None, 57.0), [0.0; 7]);
        // To the top of the run: the row above slides down by its height and the gap.
        assert_eq!(
            row_offsets(&run, 2, Some(0), 57.0),
            [0.0, shift, 0.0, 0.0, 0.0, 0.0, 0.0]
        );
        // To the end: the two below slide up; the header and the other run stay.
        assert_eq!(
            row_offsets(&run, 2, Some(3), 57.0),
            [0.0, 0.0, 0.0, -shift, -shift, 0.0, 0.0]
        );
        // A shorter row opens a shorter gap: its own height, not its neighbours'.
        let short = 36.0 + ROW_GAP;
        assert_eq!(
            row_offsets(&run, 2, Some(2), 36.0),
            [0.0, 0.0, 0.0, -short, 0.0, 0.0, 0.0]
        );
    }

    #[test]
    fn a_dragged_row_lands_in_the_gap_nearest_its_copy_within_its_run() {
        // Three 40 px rows 2 px apart from y = 100; the middle one (42 px with its gap) dragged:
        // closed up, the others' centres are 120 and (the third, moved up) 162, passed half a
        // gap later (141, 183).
        let rows = [(100.0, 140.0), (142.0, 182.0), (184.0, 224.0)];
        let size = 42.0;
        assert_eq!(row_slot(110.0, &rows, 1, size), Some(0));
        assert_eq!(row_slot(140.0, &rows, 1, size), Some(0));
        assert_eq!(row_slot(142.0, &rows, 1, size), Some(1));
        assert_eq!(row_slot(182.0, &rows, 1, size), Some(1));
        assert_eq!(row_slot(184.0, &rows, 1, size), Some(2));
        // A shaky start: a few px up or down of its own centre (162) is its own place.
        for y in [155.0, 159.0, 162.0, 165.0, 169.0] {
            assert_eq!(row_slot(y, &rows, 1, size), Some(1), "{y}");
        }
        // Half the row's room past the run's ends still counts; further off, nowhere.
        assert_eq!(row_slot(100.0 - 20.0, &rows, 1, size), Some(0));
        assert_eq!(row_slot(224.0 + 20.0, &rows, 1, size), Some(2));
        assert_eq!(row_slot(100.0 - 22.0, &rows, 1, size), None);
        assert_eq!(row_slot(224.0 + 22.0, &rows, 1, size), None);
        assert_eq!(row_slot(f32::NAN, &rows, 1, size), None);
        assert_eq!(row_slot(120.0, &[], 0, size), None);
    }

    #[test]
    fn a_tall_row_s_copy_over_any_gap_of_its_run_lands_there() {
        // 40 px rows around a 56 px one (58 px with its gap), dragged.
        let rows = [
            (100.0, 140.0),
            (142.0, 198.0),
            (200.0, 240.0),
            (242.0, 282.0),
        ];
        let size = 58.0;
        // Each gap as it opens (closed up, the gap at the slot): its centre lands there.
        for (slot, centre) in [(0, 128.0), (1, 170.0), (2, 212.0), (3, 254.0)] {
            assert_eq!(row_slot(centre, &rows, 1, size), Some(slot), "{centre}");
        }
    }

    #[test]
    fn a_dropped_row_goes_exactly_where_its_gap_was() {
        use crate::layout_model::TabKind;
        // Two pinned workspaces, then four unpinned: every unpinned one to every slot of its run.
        let mut m = Model::new();
        let ids: Vec<WorkspaceId> = (0..6)
            .map(|i| {
                m.new_workspace(i, TabKind::Terminal(i as u64 + 1))
                    .unwrap()
                    .workspace
            })
            .collect();
        for id in &ids[..2] {
            m.set_pinned(*id, true);
        }
        let order = m.display_order();
        let in_run: Vec<bool> = order.iter().map(|id| !ids[..2].contains(id)).collect();
        let run: Vec<WorkspaceId> = order[2..].to_vec();
        for (at, &dragged) in run.iter().enumerate() {
            for slot in 0..run.len() {
                let mut moved = m.clone();
                let to = run_drop_index(&in_run, slot).unwrap();
                assert!(moved.move_workspace_display(dragged, to) || slot == at);
                let after = moved.display_order();
                assert_eq!(after[..2], order[..2], "{at} to {slot}: the pinned stay");
                assert_eq!(after[2 + slot], dragged, "{at} to {slot}");
                let others = |o: &[WorkspaceId]| -> Vec<WorkspaceId> {
                    o.iter().copied().filter(|w| *w != dragged).collect()
                };
                assert_eq!(others(&after), others(&order), "{at} to {slot}");
            }
        }
        // The pinned run: from its start.
        let pinned: Vec<bool> = in_run.iter().map(|r| !r).collect();
        assert_eq!(run_drop_index(&pinned, 1), Some(1));
        assert_eq!(run_drop_index(&[false, false], 0), None);
    }

    #[test]
    fn ages_change_at_their_next_label() {
        let s = Duration::from_secs;
        let ms = Duration::from_millis;
        assert_eq!(next_age_change(ms(12_300)), ms(700));
        assert_eq!(next_age_change(s(12)), s(1));
        assert_eq!(next_age_change(s(59)), s(1));
        assert_eq!(next_age_change(s(4 * 60 + 10)), s(50));
        assert_eq!(next_age_change(s(2 * 3600 + 60)), s(3540));
        assert_eq!(next_age_change(s(3 * 86400)), s(86400));
        // The labels say what `age_label` says just after.
        for age in [ms(12_300), s(59), s(4 * 60 + 10), s(2 * 3600 + 60)] {
            let next = age + next_age_change(age);
            assert_ne!(status::age_label(age), status::age_label(next), "{age:?}");
            assert_eq!(
                status::age_label(age),
                status::age_label(next - ms(1)),
                "{age:?}"
            );
        }
    }

    #[test]
    fn rows_cache_rebuilds_on_change_and_on_age_bucket() {
        let s = Duration::from_secs;
        let ms = Duration::from_millis;
        let start = Instant::now();
        // Two non-idle sessions: "12s" (12.3 s along) and "4m" (4 min 59.8 s along).
        let sinces = [start - ms(12_300), start - ms(299_800)];
        let bucket = |at: Duration| age_bucket(start + at, sinces);
        let built = Some((7, bucket(Duration::ZERO)));
        // Nothing changed, the same labels: the cached rows stand.
        assert!(!rows_stale(built, 7, bucket(Duration::ZERO)));
        assert!(!rows_stale(built, 7, bucket(ms(199))));
        // The workspace notified since: built again.
        assert!(rows_stale(built, 8, bucket(Duration::ZERO)));
        // Nothing built yet.
        assert!(rows_stale(None, 7, bucket(Duration::ZERO)));
        // The second's "4m" turns "5m" 200 ms on; the first's "12s" turns "13s" 700 ms on.
        assert!(rows_stale(built, 7, bucket(ms(200))));
        assert!(rows_stale(built, 7, bucket(ms(700))));
        // A label's bucket changes exactly when `next_age_change` says, at every scale.
        for age in [
            ms(12_300),
            s(59),
            s(4 * 60 + 10),
            s(2 * 3600 + 60),
            s(3 * 86400),
        ] {
            let since = start - age;
            let next = next_age_change(age);
            let at = |d: Duration| age_bucket(start + d, [since]);
            assert_eq!(at(Duration::ZERO), at(next - ms(1)), "{age:?}");
            assert_ne!(at(Duration::ZERO), at(next), "{age:?}");
        }
        // One more session with an age (its status left Idle): a different bucket.
        assert_ne!(
            age_bucket(start, [start - s(5)]),
            age_bucket(start, [start - s(5), start - s(5)])
        );
    }

    #[test]
    fn rows_scrolled_out_of_view_are_not_in_view() {
        // A 100 px viewport at y 50, rows 28 px tall from y 50.
        let row = |i: f32| (50.0 + 28.0 * i, 50.0 + 28.0 * (i + 1.0));
        let shows = |i: f32, offset: f32| {
            let (top, bottom) = row(i);
            in_view(top, bottom, 50.0, 150.0, offset)
        };
        assert!(shows(0.0, 0.0) && shows(3.0, 0.0));
        assert!(!shows(4.0, 0.0));
        // Scrolled down by 3 rows: the first three are gone, rows 3-6 show.
        assert!(!shows(2.0, -84.0));
        assert!(shows(3.0, -84.0) && shows(6.0, -84.0));
        assert!(!shows(7.0, -84.0));
    }

    #[test]
    fn a_workspace_without_a_terminal_keeps_its_row_and_the_rows_below_keep_theirs() {
        use crate::layout_model::{Model, TabKind};
        let mut m = Model::new();
        let a = m.new_workspace(0, TabKind::Terminal(1)).unwrap();
        let web = TabKind::Browser {
            url: Some("http://localhost:3000".into()),
        };
        let b = m.new_workspace(1, web).unwrap();
        let c = m.new_workspace(2, TabKind::Terminal(2)).unwrap();
        m.focus_workspace(c.workspace);
        // Sessions s1 and s2 are at places 0 and 1 of the session list.
        let index_of = |id: u64| Some(id as usize - 1);
        let status = |id: u64| {
            if id == 2 {
                Status::Waiting
            } else {
                Status::Idle
            }
        };
        let subjects = row_subjects(&m, index_of, status, |_| Vec::new());
        assert_eq!(
            subjects,
            [
                (a.workspace, Some(0), None),
                (b.workspace, None, None),
                (c.workspace, Some(1), None)
            ]
        );
        // Its row: idle, named after the workspace (else "Browser"); c's row is still c's.
        let now = Instant::now();
        let mut browser = facts(BROWSER_NAME, Status::Idle, now, None);
        browser.subject = None;
        let mut list = vec![
            facts("api", Status::Idle, now, None),
            browser,
            facts("agent", Status::Waiting, now, None),
        ];
        for (f, (ws, subject, _)) in list.iter_mut().zip(&subjects) {
            f.workspace = *ws;
            f.subject = *subject;
        }
        let rows = rows(&list, &[], m.focused_workspace(), &[], now);
        let picked: Vec<(WorkspaceId, usize, Option<usize>, bool)> = rows
            .iter()
            .map(session)
            .map(|r| (r.workspace, r.index, r.subject, r.active))
            .collect();
        assert_eq!(
            picked,
            [
                (a.workspace, 0, Some(0), false),
                (b.workspace, 1, None, false),
                (c.workspace, 2, Some(1), true)
            ]
        );
        assert_eq!(session(&rows[1]).label, "Browser");
        assert_eq!(session(&rows[1]).status, Status::Idle);
    }

    /// R3: a row whose agent tab is more urgent than its terminals is about that agent tab: its
    /// status, its age and (waiting) its question; its terminal rollup stays its subject.
    #[test]
    fn an_agent_winner_row_reads_its_status_age_and_question() {
        let now = Instant::now();
        let mut f = facts(
            "api",
            Status::Waiting,
            now - Duration::from_secs(5 * 60),
            None,
        );
        f.agent = Some(TabId(7));
        f.question = Some("Claude wants to run: ls");
        let rows = rows(&[f], &[], None, &[], now);
        let row = session(&rows[0]);
        assert_eq!(row.agent, Some(TabId(7)));
        assert_eq!(
            row.subject,
            Some(0),
            "the terminal rollup stays the subject"
        );
        assert_eq!(row.status, Status::Waiting);
        assert_eq!(row.age.as_deref(), Some("5m"));
        assert_eq!(
            row.sub,
            Some(Sub::Question("Claude wants to run: ls".into()))
        );
    }

    /// R3: each workspace's row subject is its terminal rollup, and its agent tab when one is
    /// more urgent (a tie goes to the terminal); a workspace of agent tabs only is about its
    /// first.
    #[test]
    fn row_subjects_take_an_agent_tab_more_urgent_than_the_terminals() {
        use crate::layout_model::{Model, TabKind};
        use std::path::PathBuf;
        let agent = || TabKind::Agent {
            provider: "claude".into(),
            cwd: PathBuf::from("/w"),
            conversation: None,
            mode: None,
            title: None,
            model: None,
            effort: None,
        };
        let mut m = Model::new();
        let a = m.new_workspace(0, TabKind::Terminal(1)).unwrap();
        let b = m.new_workspace(1, TabKind::Terminal(2)).unwrap();
        let c = m.new_workspace(2, agent()).unwrap();
        let a_tab = m.add_tab(a.pane, agent()).unwrap().tab;
        m.add_tab(b.pane, agent()).unwrap();
        let c_tab = c.tab;
        let index_of = |id: u64| Some(id as usize - 1);
        // s1 idle, s2 done.
        let status = |id: u64| if id == 2 { Status::Done } else { Status::Idle };
        let agents = |ws: WorkspaceId| {
            m.agent_tabs(ws)
                .into_iter()
                .map(|t| {
                    (
                        t,
                        if ws == c.workspace {
                            Status::Idle
                        } else {
                            Status::Done
                        },
                    )
                })
                .collect::<Vec<_>>()
        };
        let subjects = row_subjects(&m, index_of, status, agents);
        assert_eq!(
            subjects,
            [
                (a.workspace, Some(0), Some(a_tab)),
                (b.workspace, Some(1), None),
                (c.workspace, None, Some(c_tab)),
            ]
        );
    }

    #[test]
    fn a_row_says_where_its_workspace_is() {
        let now = Instant::now();
        let mut api = facts("api", Status::Idle, now, Some(folder("/w/api")));
        api.folder = Some("~/w/api".into());
        let mut notes = facts("notes", Status::Idle, now, None);
        notes.folder = Some("~/notes".into());
        // Nowhere known (a browser-only workspace).
        let bare = facts("Browser", Status::Idle, now, None);
        let rows = rows(&numbered(vec![notes, bare, api]), &[], None, &[], now);
        let picked: Vec<Option<&str>> = rows
            .iter()
            .filter_map(|r| match r {
                SidebarRow::Workspace(w) => Some(w.folder.as_deref()),
                SidebarRow::Header(_) => None,
            })
            .collect();
        assert_eq!(picked, [Some("~/notes"), None, Some("~/w/api")]);
    }

    #[test]
    fn pinned_rows_come_first_out_of_their_groups_with_their_pin() {
        let now = Instant::now();
        let (api, web) = (folder("/w/api"), folder("/w/web"));
        // Display order (the model's): pinned ones first, whatever their groups.
        let mut list = vec![
            facts("deploy", Status::Idle, now, Some(web.clone())),
            facts("review", Status::Waiting, now, Some(api.clone())),
            facts("shell", Status::Idle, now, None),
            facts("claude", Status::Working, now, Some(api.clone())),
            facts("site", Status::Idle, now, Some(web.clone())),
        ];
        list[0].pinned = true;
        list[1].pinned = true;
        let rows = rows(&numbered(list), &[web.clone()], Some(w(1)), &[], now);
        let shape: Vec<String> = rows
            .iter()
            .map(|r| match r {
                SidebarRow::Header(h) => format!("[{}]", h.label),
                SidebarRow::Workspace(w) => {
                    format!(
                        "{}{}{}",
                        w.label,
                        ["", " pin"][w.pinned as usize],
                        ["", " g"][w.grouped as usize]
                    )
                }
            })
            .collect();
        // web is closed, but its pinned workspace still shows (it's not in the group now).
        assert_eq!(
            shape,
            [
                "deploy pin",
                "review pin",
                "shell",
                "[api]",
                "claude g",
                "[web]"
            ]
        );
        // ⌘1 and ⌘2 are the pinned ones; the header counts only the unpinned.
        assert_eq!(session(&rows[1]).index, 1);
        assert!(session(&rows[1]).active);
        assert_eq!((header(&rows[3]).first, header(&rows[3]).count), (3, 1));
        assert_eq!((header(&rows[5]).first, header(&rows[5]).count), (4, 1));
    }

    #[test]
    fn an_ssh_workspace_shows_its_host_and_a_folder_only_once_reported() {
        assert_eq!(remote_place("devbox", None), "devbox");
        assert_eq!(
            remote_place("devbox", Some(Path::new("/home/me/api"))),
            "devbox:/home/me/api"
        );
    }

    #[test]
    fn under_home_a_folder_starts_with_a_tilde() {
        let home = Some(Path::new("/Users/me"));
        assert_eq!(home_relative(Path::new("/Users/me"), home), "~");
        assert_eq!(
            home_relative(Path::new("/Users/me/code/api"), home),
            "~/code/api"
        );
        // Only whole folder names: /Users/meow isn't under /Users/me.
        assert_eq!(
            home_relative(Path::new("/Users/meow/x"), home),
            "/Users/meow/x"
        );
        assert_eq!(home_relative(Path::new("/tmp"), home), "/tmp");
        assert_eq!(home_relative(Path::new("/Users/me/x"), None), "/Users/me/x");
    }

    /// Every row has one line under its name (M11r, as the mockup): what it waits on, a note,
    /// the program's title, else who is in front and where (M11al §2.4). So every row is 56.
    #[test]
    fn every_row_has_one_line_under_its_name() {
        let now = Instant::now();
        let under = |f: WorkspaceFacts| {
            let rows = rows(&numbered(vec![f]), &[], None, &[], now);
            let row = session(&rows[0]);
            (line_two(row), lines_under(row), row_height(row))
        };
        let zsh = Who::Shell("zsh".into());
        let mut both = facts("api", Status::Idle, now, None);
        both.folder = Some("~/api".into());
        let api = Some("api".to_string());
        let here = LineTwo::WhoWhere {
            who: zsh.clone(),
            place: api.clone(),
        };
        assert_eq!(under(both), (Some(here), 1, SIDEBAR_ROW_TWO));
        let mut waiting = facts("claude", Status::Waiting, now, None);
        waiting.folder = Some("~/api".into());
        let two = SIDEBAR_ROW_TWO;
        assert_eq!(under(waiting), (Some(LineTwo::Waiting(None)), 1, two));
        // No status words any more (the badge says it): who, whatever the status.
        for status in [Status::Idle, Status::Working, Status::Done] {
            let line = under(facts("shell", status, now, None)).0;
            let who = zsh.clone();
            assert_eq!(line, Some(LineTwo::WhoWhere { who, place: None }));
        }
        assert_eq!(under(facts("shell", Status::Idle, now, None)).2, two);
    }

    /// M11al §2.4: who is in front ("✳ Claude", "› npm", "›_ zsh") and where (the last part of
    /// the folder it is in now; an SSH row: its host), in and out of a folder's group.
    #[test]
    fn line_two_says_who_and_where() {
        let now = Instant::now();
        let said = |f: WorkspaceFacts| {
            let rows = rows(&numbered(vec![f]), &[], None, &[], now);
            let row = rows
                .iter()
                .find_map(|r| match r {
                    SidebarRow::Workspace(s) => Some(s.clone()),
                    SidebarRow::Header(_) => None,
                })
                .expect("a row");
            match line_two(&row) {
                Some(LineTwo::WhoWhere { who, place }) => who_where(&who, place.as_deref()),
                other => panic!("not who · where: {other:?}"),
            }
        };
        let claude = Who::Agent {
            glyph: "\u{2733}",
            name: "Claude",
            logo: Some(crate::logos::Logo::Claude),
        };
        let npm = Who::Program("npm".into());
        let zsh = Who::Shell("zsh".into());
        assert_eq!(claude.label(), "\u{2733} Claude");
        // The icons chore: with its mark drawn, line two drops the glyph.
        assert_eq!(who_where_marked(&claude, Some("api")), "Claude · api");
        assert_eq!(
            who_where_marked(&zsh, Some("api")),
            who_where(&zsh, Some("api"))
        );
        assert_eq!(npm.label(), "\u{203a} npm");
        assert_eq!(zsh.label(), "\u{203a}_ zsh");
        assert_eq!(who_where(&zsh, None), "\u{203a}_ zsh");
        let at = |who: &Who, folder: Option<&str>| {
            let mut f = facts("x", Status::Working, now, None);
            f.who = who.clone();
            f.folder = folder.map(String::from);
            f
        };
        assert_eq!(
            said(at(&claude, Some("~/code/api"))),
            "\u{2733} Claude \u{b7} api"
        );
        assert_eq!(
            said(at(&npm, Some("~/my-app"))),
            "\u{203a} npm \u{b7} my-app"
        );
        assert_eq!(
            said(at(&zsh, Some("~/my-app"))),
            "\u{203a}_ zsh \u{b7} my-app"
        );
        // No folder known: who alone. Home and the root are their own last part.
        assert_eq!(said(at(&zsh, None)), "\u{203a}_ zsh");
        assert_eq!(said(at(&zsh, Some("~"))), "\u{203a}_ zsh \u{b7} ~");
        assert_eq!(said(at(&zsh, Some("/"))), "\u{203a}_ zsh \u{b7} /");
        assert_eq!(
            said(at(&zsh, Some("/tmp/scratch/"))),
            "\u{203a}_ zsh \u{b7} scratch"
        );
        // An SSH row: its host, not the folder there.
        let mut ssh = at(&Who::Shell("ssh".into()), Some("devbox:/home/me/api"));
        ssh.ssh_host = Some("devbox");
        assert_eq!(said(ssh), "\u{203a}_ ssh \u{b7} devbox");
        // In a folder's group: where it is now, not the group's folder.
        let grouped = |here: Option<&str>| {
            let mut f = at(&claude, Some("~/w/api"));
            f.group = Some(folder("/w/api"));
            f.here = here.map(String::from);
            f
        };
        assert_eq!(
            said(grouped(Some("~/w/api/src"))),
            "\u{2733} Claude \u{b7} src"
        );
        assert_eq!(said(grouped(Some("~/w/api"))), "\u{2733} Claude \u{b7} api");
        assert_eq!(said(grouped(None)), "\u{2733} Claude \u{b7} api");
        // A pinned one is out of its group: the same.
        let mut pinned = grouped(Some("~/w/api/src"));
        pinned.pinned = true;
        assert_eq!(said(pinned), "\u{2733} Claude \u{b7} src");
    }

    /// As `who_where`, an agent without its glyph: its mark is drawn before it.
    pub fn who_where_marked(who: &Who, place: Option<&str>) -> String {
        match (who, place) {
            (Who::Agent { name, .. }, Some(place)) => format!("{name}{WHO_SEP}{place}"),
            (Who::Agent { name, .. }, None) => name.to_string(),
            _ => who_where(who, place),
        }
    }

    /// Who is in front (plan-time call 6): the first agent fuxx has a provider for (the row's
    /// agent tab, the agent in its terminal, the workspace's agent tabs), else the program in
    /// front, else the shell; an agent with no provider is just a program.
    #[test]
    fn who_is_the_agent_then_the_program_then_the_shell() {
        let claude = Who::Agent {
            glyph: "\u{2733}",
            name: "Claude",
            logo: Some(crate::logos::Logo::Claude),
        };
        let agy = Who::Agent {
            glyph: "A",
            name: "agy",
            logo: Some(crate::logos::Logo::Antigravity),
        };
        assert_eq!(who_in_front([Some("claude")], Some("npm"), "zsh"), claude);
        assert_eq!(who_in_front([None, Some("agy")], None, "zsh"), agy);
        assert_eq!(
            who_in_front([Some("aider"), Some("claude")], None, "zsh"),
            claude
        );
        assert_eq!(
            who_in_front([Some("aider")], Some("aider"), "zsh"),
            Who::Program("aider".into())
        );
        assert_eq!(
            who_in_front([None], Some("npm"), "zsh"),
            Who::Program("npm".into())
        );
        assert_eq!(
            who_in_front([None, None], None, "zsh"),
            Who::Shell("zsh".into())
        );
        assert_eq!(who_in_front([], Some(""), "ssh"), Who::Shell("ssh".into()));
        // The shell's name: the file name of `$SHELL`, else "shell".
        assert_eq!(shell_name(Some("/bin/zsh".as_ref())), "zsh");
        assert_eq!(shell_name(Some("-bash".as_ref())), "bash");
        assert_eq!(shell_name(Some("".as_ref())), "shell");
        assert_eq!(shell_name(None), "shell");
    }

    /// Plan call 6: the shell's name is the file name of the program the terminal was started
    /// with; none for the default shell (its name is `$SHELL`'s).
    #[test]
    fn a_launch_program_names_the_shell() {
        let argv = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
        assert_eq!(
            launch_name(Some(&argv(&["/usr/bin/fish", "-l"]))),
            Some("fish".into())
        );
        assert_eq!(launch_name(Some(&argv(&["-bash"]))), Some("bash".into()));
        assert_eq!(launch_name(Some(&argv(&["htop"]))), Some("htop".into()));
        assert_eq!(launch_name(Some(&argv(&[]))), None);
        assert_eq!(launch_name(Some(&argv(&[""]))), None);
        assert_eq!(launch_name(None), None, "the default shell: `$SHELL`'s");
    }

    /// Task 8b (the user's ruling): who follows the workspace's active tab. Its Claude tab
    /// active: Claude, though its terminal runs npm.
    #[test]
    fn who_follows_the_active_agent_tab() {
        let f = WhoFacts {
            active_agent: Some("claude"),
            program: Some("npm"),
            shell: "zsh",
            ..WhoFacts::default()
        };
        let claude = Who::Agent {
            glyph: "\u{2733}",
            name: "Claude",
            logo: Some(crate::logos::Logo::Claude),
        };
        assert_eq!(who_of(&f), claude);
    }

    /// Its terminal running npm active: npm, though the workspace has a Claude tab.
    #[test]
    fn who_follows_the_active_terminal_program() {
        let f = WhoFacts {
            active_agent: None,
            program: Some("npm"),
            shell: "zsh",
            ..WhoFacts::default()
        };
        assert_eq!(who_of(&f), Who::Program("npm".into()));
        // Claude itself running in the active terminal is still Claude.
        let running = WhoFacts {
            terminal_agent: Some("claude"),
            program: Some("claude"),
            ..f
        };
        let claude = Who::Agent {
            glyph: "\u{2733}",
            name: "Claude",
            logo: Some(crate::logos::Logo::Claude),
        };
        assert_eq!(who_of(&running), claude);
    }

    /// M11q Task 6: a command running at the prompt is who: its short form, `› pnpm dev`, not
    /// just the program in front.
    #[test]
    fn who_reads_the_running_commands_short_form() {
        let f = WhoFacts {
            command: Some("pnpm dev"),
            program: Some("pnpm"),
            shell: "zsh",
            ..WhoFacts::default()
        };
        let who = who_of(&f);
        assert_eq!(who, Who::Program("pnpm dev".into()));
        assert_eq!(who.label(), "› pnpm dev");
        // No program seen yet (the lookup is late): the command still says it.
        let early = WhoFacts { program: None, ..f };
        assert_eq!(who_of(&early), Who::Program("pnpm dev".into()));
    }

    /// An agent seen in the terminal wins over the command (the agent's own name, not its line).
    #[test]
    fn an_agent_in_the_terminal_wins_over_the_command() {
        let f = WhoFacts {
            terminal_agent: Some("claude"),
            command: Some("claude"),
            program: Some("claude"),
            shell: "zsh",
            ..WhoFacts::default()
        };
        let claude = Who::Agent {
            glyph: "\u{2733}",
            name: "Claude",
            logo: Some(crate::logos::Logo::Claude),
        };
        assert_eq!(who_of(&f), claude);
    }

    /// An active agent tab wins over the command too.
    #[test]
    fn an_active_agent_tab_wins_over_the_command() {
        let f = WhoFacts {
            active_agent: Some("claude"),
            command: Some("pnpm dev"),
            program: Some("pnpm"),
            shell: "zsh",
            ..WhoFacts::default()
        };
        let claude = Who::Agent {
            glyph: "\u{2733}",
            name: "Claude",
            logo: Some(crate::logos::Logo::Claude),
        };
        assert_eq!(who_of(&f), claude);
    }

    /// Its terminal at its prompt active: its shell, though the workspace has a Claude tab.
    #[test]
    fn who_is_the_shell_when_the_active_terminal_is_at_its_prompt() {
        let f = WhoFacts {
            active_agent: None,
            program: None,
            shell: "zsh",
            ..WhoFacts::default()
        };
        assert_eq!(who_of(&f), Who::Shell("zsh".into()));
    }

    /// A dragged row's copy shows its line two's words (`place_lines`), who · where included.
    #[test]
    fn place_lines_follow_who_where() {
        let now = Instant::now();
        let lines = |f: WorkspaceFacts| {
            let rows = rows(&numbered(vec![f]), &[], None, &[], now);
            place_lines(session(&rows[0]))
        };
        let mut both = facts("api", Status::Idle, now, None);
        both.folder = Some("~/api".into());
        assert_eq!(lines(both), ["\u{203a}_ zsh \u{b7} api"]);
        let mut npm = facts("api", Status::Idle, now, None);
        npm.who = Who::Program("npm".into());
        npm.folder = Some("/tmp/scratch".into());
        assert_eq!(lines(npm), ["\u{203a} npm \u{b7} scratch"]);
        let mut waiting = facts("claude", Status::Waiting, now, None);
        waiting.question = Some("Proceed?");
        assert_eq!(lines(waiting), ["Proceed?"]);
        let mut asking = facts("claude", Status::Waiting, now, None);
        asking.folder = Some("~/api".into());
        assert_eq!(lines(asking), [NEEDS_INPUT]);
        assert_eq!(
            lines(facts("shell", Status::Idle, now, None)),
            ["\u{203a}_ zsh"]
        );
    }

    /// M11al §2.3: every row 56 (34 avatar, 11 above and below it), roomier text and avatar.
    #[test]
    fn every_row_is_56() {
        assert_eq!((SIDEBAR_ROW, SIDEBAR_ROW_TWO), (56.0, 56.0));
        assert_eq!(NAME_GAP, 3.0);
        assert_eq!((NAME_LINE, SUB_LINE), (18.0, 16.0));
        assert_eq!(
            (AVATAR, AVATAR_RADIUS, AVATAR_TEXT, AVATAR_GAP),
            (34.0, 10.0, 12.0, 12.0)
        );
        assert_eq!(SIDEBAR_ROW - AVATAR, 2.0 * ROW_PAD_Y);
        // The two lines fit with 9.5 above and below them.
        assert_eq!(SIDEBAR_ROW - (NAME_LINE + NAME_GAP + SUB_LINE), 2.0 * 9.5);
        assert_eq!(
            (ROW_INSET, ROW_PAD, ROW_RADIUS, ROW_MARGIN),
            (10.0, 12.0, 12.0, 2.0)
        );
        assert_eq!(ROW_GAP, 2.0 * ROW_MARGIN);
        assert_eq!((BADGE, BADGE_RING, BADGE_OUT), (10.0, 2.5, 3.0));
        assert_eq!((SELECTED_BAR, SELECTED_BAR_INSET), (3.0, 12.0));
        assert_eq!(AGE_MIN_ROW, 240.0);
        let now = Instant::now();
        let height = |f: WorkspaceFacts| {
            let rows = rows(&numbered(vec![f]), &[], None, &[], now);
            row_height(session(&rows[0]))
        };
        assert_eq!(height(facts("shell", Status::Idle, now, None)), 56.0);
        let mut placed = facts("api", Status::Idle, now, Some(folder("/api")));
        placed.folder = Some("~/api".into());
        placed.pinned = true;
        assert_eq!(height(placed), 56.0);
        let mut waiting = facts("claude", Status::Waiting, now, None);
        waiting.folder = Some("~/api".into());
        waiting.question = Some("Proceed? (y/n)");
        assert_eq!(height(waiting), 56.0);
        let mut lost = facts("api", Status::Idle, now, None);
        lost.lost = true;
        assert_eq!(height(lost), 56.0);
        let mut noted = facts("api", Status::Working, now, None);
        noted.note = Some("3 of 7");
        assert_eq!(height(noted), 56.0);
    }

    #[test]
    fn the_list_has_room_under_the_title_between_rows_and_above_groups() {
        assert_eq!(LIST_TOP, 10.0);
        assert_eq!(ROW_GAP, 4.0);
        assert_eq!(GROUP_GAP, 10.0);
        // A heading: 16 above its words, 8 below, 20 from the sidebar's sides (M11al §2.5).
        assert_eq!(GROUP_HEADER, 36.0);
        assert_eq!(
            (HEADING_ABOVE, HEADING_BELOW, HEADING_SIDE),
            (16.0, 8.0, 20.0)
        );
        assert_eq!(
            GROUP_HEADER,
            HEADING_ABOVE + text::GROUP_HEADER + HEADING_BELOW
        );
    }

    /// M11al §2.3, §2.5 and §11: names 14, line two 12.5, ages and headings 12.
    #[test]
    fn rows_and_headings_take_the_comfortable_text_sizes() {
        assert_eq!(
            (text::NAME, text::META, text::GROUP_HEADER),
            (14.0, 12.5, 12.0)
        );
        assert_eq!((AGE_TEXT, HEADER_COUNT), (12.0, 12.0));
        // Quiet headings: the name in capitals.
        assert_eq!(heading_words("my-app"), "MY-APP");
        assert_eq!(heading_words("devbox"), "DEVBOX");
    }

    /// Precedence unchanged (M11al §2.4): not live, then waiting (its question, or "Needs
    /// input"), then a script's note, then the program's own title; else who · where.
    #[test]
    fn line_two_keeps_not_live_waiting_note_and_title_first() {
        let now = Instant::now();
        let line = |f: WorkspaceFacts| {
            let rows = rows(&numbered(vec![f]), &[], None, &[], now);
            line_two(session(&rows[0]))
        };
        let base = |status| {
            let mut f = facts("api", status, now, None);
            f.folder = Some("~/api".into());
            f.note = Some("3 of 7");
            f.question = Some("Proceed? (y/n)");
            f.title = Some("vim");
            f
        };
        // Lost beats everything, waiting included.
        let mut lost = base(Status::Waiting);
        lost.lost = true;
        assert_eq!(line(lost), Some(LineTwo::NotLive));
        // Waiting beats the note, the title and who · where; with its question, or without one.
        assert_eq!(
            line(base(Status::Waiting)),
            Some(LineTwo::Waiting(Some("Proceed? (y/n)".into())))
        );
        let mut asking = base(Status::Waiting);
        asking.question = None;
        assert_eq!(line(asking), Some(LineTwo::Waiting(None)));
        // A script's note beats the title.
        assert_eq!(
            line(base(Status::Working)),
            Some(LineTwo::Note("3 of 7".into()))
        );
        // The title beats who · where.
        let mut titled = base(Status::Idle);
        titled.note = None;
        assert_eq!(line(titled), Some(LineTwo::Title("vim".into())));
        // Else who · where.
        let mut plain = base(Status::Idle);
        plain.note = None;
        plain.title = None;
        let who = Who::Shell("zsh".into());
        let place = Some("api".into());
        assert_eq!(line(plain), Some(LineTwo::WhoWhere { who, place }));
    }

    #[test]
    fn an_idle_row_knows_whether_a_program_runs() {
        let now = Instant::now();
        let mut server = facts("server", Status::Idle, now, None);
        server.running = true;
        let shell = facts("shell", Status::Idle, now, None);
        let rows = rows(&numbered(vec![server, shell]), &[], None, &[], now);
        assert!(session(&rows[0]).running);
        assert!(!session(&rows[1]).running);
    }

    #[test]
    fn the_place_line_fits_by_cutting_the_branch_then_the_folder_start() {
        // One unit per character.
        let fit = |b: Option<&str>, f: Option<&str>, w: f32| {
            fit_place(b, f, |s: &str| s.chars().count() as f32 <= w)
        };
        let (branch, folder) = (Some("feature/payments-retry"), Some("~/code/shop/payments"));
        // Room for all of it ("feature/payments-retry • ~/code/shop/payments" is 45).
        assert_eq!(
            fit(branch, folder, 45.0),
            "feature/payments-retry • ~/code/shop/payments"
        );
        // The branch gives way first, down to 8 characters and an ellipsis.
        assert_eq!(
            fit(branch, folder, 35.0),
            "feature/pay… • ~/code/shop/payments"
        );
        assert_eq!(
            fit(branch, folder, 32.0),
            "feature/… • ~/code/shop/payments"
        );
        // Then the folder loses its start, keeping its own name.
        assert_eq!(fit(branch, folder, 26.0), "feature/… • …shop/payments");
        assert_eq!(fit(branch, folder, 21.0), "feature/… • …payments");
        // Past that, as short as it goes (the drawn line cuts its end).
        assert_eq!(fit(branch, folder, 10.0), "feature/… • …payments");
        // A short branch is never cut; a folder alone, a branch alone.
        assert_eq!(fit(Some("main"), folder, 16.0), "main • …payments");
        assert_eq!(fit(None, Some("/tmp/scratch"), 30.0), "/tmp/scratch");
        assert_eq!(
            fit(None, Some("~/code/shop/payments"), 12.0),
            "…op/payments"
        );
        assert_eq!(fit(Some("main"), None, 2.0), "main");
        assert_eq!(fit(None, None, 50.0), "");
        // Characters, not bytes.
        assert_eq!(
            fit(Some("café-branché-x"), Some("~/é"), 15.0),
            "café-bra… • ~/é"
        );
    }

    #[test]
    fn a_narrow_waiting_row_shows_the_pill_alone() {
        assert!(shows_question(228.0));
        assert!(shows_question(200.0));
        assert!(!shows_question(199.0));
        assert!(!shows_question(168.0)); // the narrowest sidebar's row
    }

    #[test]
    fn the_first_unpinned_row_after_the_pinned_ones_has_a_gap() {
        let now = Instant::now();
        let mut list = vec![
            facts("deploy", Status::Idle, now, None),
            facts("review", Status::Idle, now, None),
            facts("shell", Status::Idle, now, None),
            facts("claude", Status::Idle, now, Some(folder("/w/api"))),
        ];
        list[0].pinned = true;
        list[1].pinned = true;
        let rows = rows(&numbered(list), &[], None, &[], now);
        let gaps: Vec<bool> = rows
            .iter()
            .enumerate()
            .map(|(i, r)| gap_before(i.checked_sub(1).map(|p| &rows[p]), r))
            .collect();
        // deploy, review | shell (gap), [api] (its own), claude.
        assert_eq!(gaps, [false, false, true, false, false]);
    }

    /// Note 60 §2: a waiting row shows its question cut to one line; the whole question is in
    /// the row's tooltip, on its own line under the name (and the title, when it says more).
    #[test]
    fn a_waiting_rows_tooltip_has_its_whole_question() {
        let question = "Do you want to make this edit to src/auth/session_store.rs? (y/n)";
        assert_eq!(
            row_tip("api", None, Some(question)).as_deref(),
            Some(format!("api\n{question}").as_str())
        );
        assert_eq!(
            row_tip("api", Some("Editing auth"), Some(question)).as_deref(),
            Some(format!("api\nEditing auth\n{question}").as_str())
        );
        // Not waiting (no question): as before, the title only when it says more.
        assert_eq!(
            row_tip("fuxx-cli", Some("zsh \u{2014} fuxx-cli"), None).as_deref(),
            Some("fuxx-cli\nzsh \u{2014} fuxx-cli")
        );
        assert_eq!(row_tip("fuxx-cli", Some("fuxx-cli"), None), None);
        assert_eq!(
            row_tip("fuxx-cli", None, Some("  ")),
            None,
            "a blank question"
        );
    }

    /// An idle row's mark (dot or ring) and its name describe the same terminal: the one it is
    /// named after, not the rollup's (any idle one); a busier row's mark is the rollup's.
    #[test]
    fn an_idle_rows_dot_is_its_named_terminals() {
        // Terminal 1 (the rollup's pick, at its prompt) and 2 (focused, named after, runs a
        // server) are both idle.
        let running = |id: u64| id == 2;
        assert!(row_running(Status::Idle, Some(1), Some(2), running));
        assert!(!row_running(Status::Idle, Some(2), Some(1), running));
        // Not idle: the subject's (the mark there isn't the idle one).
        assert!(row_running(Status::Working, Some(2), Some(1), running));
        assert!(!row_running(Status::Waiting, Some(1), Some(2), running));
        assert!(
            !row_running(Status::Idle, None, None, running),
            "no terminal"
        );
    }

    #[test]
    fn initials_are_the_first_letters_of_the_first_two_words() {
        assert_eq!(initials("New Fuxxpace"), "NF");
        assert_eq!(initials("John Cena"), "JC");
        assert_eq!(initials("api-server"), "AS");
        assert_eq!(initials("web_blog.v2 extra"), "WB");
        assert_eq!(initials("fuxx"), "F");
        assert_eq!(initials("  my   app  "), "MA");
        assert_eq!(initials("éclair"), "É");
        // No letters or digits: its first character; nothing: nothing.
        assert_eq!(initials("╭∩╮"), "╭");
        assert_eq!(initials("   "), "");
    }

    /// M11r, back since part 10 of the chores after M11q (your words: "it has colorful avatars,
    /// why we dont do that?").
    #[test]
    fn an_avatar_takes_the_tab_colour_else_a_stable_one_from_the_name() {
        assert_eq!(avatar_color(Some(TabColor::Red), "api"), TabColor::Red);
        assert_eq!(avatar_color(Some(TabColor::Grey), "api"), TabColor::Grey);
        assert_eq!(avatar_color(None, "api"), avatar_color(None, "api"));
        let names = [
            "a",
            "b",
            "c",
            "api",
            "web",
            "John Cena",
            "New Fuxxpace",
            "x1",
            "x2",
            "x3",
        ];
        let picks: Vec<TabColor> = names.iter().map(|n| avatar_color(None, n)).collect();
        assert!(picks.iter().all(|&c| c != TabColor::Grey), "never grey");
        let mut distinct = picks.clone();
        distinct.sort_by_key(|&c| c as usize);
        distinct.dedup();
        assert!(
            distinct.len() >= 4,
            "names spread over the colours: {picks:?}"
        );
    }

    /// Part 10 of the chores after M11q (your words: "the dot (on left) is too big and no gap
    /// just like in right"): an idle dot is the small dot in a disc of the row's own colour (the
    /// gap), as before M11al; working keeps its halo, Done its check on the row's colour.
    #[test]
    fn an_idle_badge_is_a_small_dot_in_the_rows_colour() {
        let (row, grey, green) = (
            Rgb {
                r: 20,
                g: 20,
                b: 30,
            },
            Rgb {
                r: 150,
                g: 150,
                b: 150,
            },
            Rgb {
                r: 80,
                g: 200,
                b: 90,
            },
        );
        let idle = BadgeLook::Dot {
            color: grey,
            halo: false,
        };
        assert_eq!(badge_fill(idle, row), (row, true), "the disc is the row's");
        let working = BadgeLook::Dot {
            color: green,
            halo: true,
        };
        assert_eq!(
            badge_fill(working, row),
            (crate::theme::mix(row, green, 0.35), false)
        );
        assert_eq!(badge_fill(BadgeLook::Check(grey), row), (row, true));
    }

    #[test]
    fn the_title_says_what_it_does_under_the_name_after_the_note_and_before_who_and_where() {
        let now = Instant::now();
        let line = |f: WorkspaceFacts| {
            let rows = rows(&numbered(vec![f]), &[], None, &[], now);
            line_two(session(&rows[0]))
        };
        let mut f = facts("claude", Status::Working, now, None);
        f.title = Some("✳ Fix the sidebar drag");
        f.folder = Some("~/api".into());
        assert_eq!(
            line(f),
            Some(LineTwo::Title("✳ Fix the sidebar drag".into()))
        );
        // The same as the name: nothing more to say, so who · where.
        let mut same = facts("claude", Status::Idle, now, None);
        same.title = Some("claude");
        same.folder = Some("~/api".into());
        let (who, place) = (Who::Shell("zsh".into()), Some("api".into()));
        assert_eq!(line(same), Some(LineTwo::WhoWhere { who, place }));
        // A note and a question still come first.
        let mut noted = facts("build", Status::Working, now, None);
        noted.title = Some("cargo");
        noted.note = Some("3 of 7");
        assert_eq!(line(noted), Some(LineTwo::Note("3 of 7".into())));
        let mut asking = facts("claude", Status::Waiting, now, None);
        asking.title = Some("✳ Fix");
        asking.question = Some("Proceed?");
        assert_eq!(
            line(asking),
            Some(LineTwo::Waiting(Some("Proceed?".into())))
        );
    }

    /// M11al §2.4: a row says who and where in a folder's group too (where it is now; the
    /// header no longer stands in for it), in a host's group and out of any; its title still
    /// comes first.
    #[test]
    fn rows_in_and_out_of_groups_say_who_and_where() {
        let now = Instant::now();
        let row = |f: WorkspaceFacts| {
            let rows = rows(&numbered(vec![f]), &[], None, &[], now);
            rows.into_iter()
                .find_map(|r| match r {
                    SidebarRow::Workspace(s) => Some(s),
                    _ => None,
                })
                .unwrap()
        };
        let placed = |group| {
            let mut f = facts("api", Status::Idle, now, group);
            f.folder = Some("~/api".into());
            f
        };
        let api = LineTwo::WhoWhere {
            who: Who::Shell("zsh".into()),
            place: Some("api".into()),
        };
        let in_folder = row(placed(Some(folder("/api"))));
        assert_eq!(line_two(&in_folder), Some(api.clone()));
        assert_eq!(row_height(&in_folder), SIDEBAR_ROW_TWO);
        let in_host = row(placed(Some(GroupKey::Host("box".into()))));
        assert_eq!(line_two(&in_host), Some(api.clone()));
        let out = row(placed(None));
        assert_eq!(line_two(&out), Some(api.clone()));
        let mut pinned = placed(Some(folder("/api")));
        pinned.pinned = true;
        assert_eq!(line_two(&row(pinned)), Some(api));
        // Its title still shows in the group.
        let mut titled = placed(Some(folder("/api")));
        titled.title = Some("vim");
        assert_eq!(line_two(&row(titled)), Some(LineTwo::Title("vim".into())));
    }

    /// A header says who waits inside; its branch moved to the Changes tab's bar (M11v).
    #[test]
    fn a_header_knows_who_waits_inside() {
        let now = Instant::now();
        let mut a = facts("a", Status::Waiting, now, Some(folder("/api")));
        a.color = Some(TabColor::Teal);
        let b = facts("b", Status::Waiting, now, Some(folder("/api")));
        let c = facts("c", Status::Idle, now, Some(folder("/api")));
        let d = facts("d", Status::Idle, now, Some(folder("/api")));
        let rows = rows(
            &numbered(vec![a, b, c, d]),
            &[folder("/api")],
            None,
            &[],
            now,
        );
        let h = header(&rows[0]);
        assert_eq!(h.waiting, 2);
        // Closed, it says how many wait (no avatars: their colours read as status lights).
        assert_eq!(closed_mark(h), Some(ClosedMark::Waiting(2)));
    }

    /// Chore (2026-11-17, "nothings running but sidebar is clored like somehting is actively
    /// running"): colour means activity. Only Working keeps a bright dot (with its halo) and
    /// Waiting its own colour; Done is a muted ✓, never a green dot; Idle is unchanged.
    #[test]
    fn a_badge_is_bright_only_while_something_happens() {
        let ui = crate::theme::Theme::default().ui();
        assert_eq!(
            badge_look(Status::Working, true, &ui),
            BadgeLook::Dot {
                color: ui.ring_working,
                halo: true
            }
        );
        assert_eq!(
            badge_look(Status::Waiting, true, &ui),
            BadgeLook::Dot {
                color: ui.ring_waiting,
                halo: false
            }
        );
        for running in [true, false] {
            assert_eq!(
                badge_look(Status::Done, running, &ui),
                BadgeLook::Check(ui.text_dim)
            );
        }
        assert_eq!(
            badge_look(Status::Idle, true, &ui),
            BadgeLook::Dot {
                color: ui.text_dim,
                halo: false
            }
        );
        assert_eq!(
            badge_look(Status::Idle, false, &ui),
            BadgeLook::Dot {
                color: ui.text_faint,
                halo: false
            }
        );
    }

    /// A closed group shows its status, not who's inside: "N waiting", else Working's live mark
    /// when one works, else Done's muted ✓, else nothing; open, nothing (its rows say it).
    #[test]
    fn a_closed_header_shows_its_status_and_nothing_when_all_idle() {
        let now = Instant::now();
        let closed = |statuses: &[Status]| {
            let facts: Vec<_> = statuses
                .iter()
                .enumerate()
                .map(|(i, &s)| {
                    let mut f = facts("x", s, now, Some(folder("/api")));
                    f.color = Some(TabColor::ALL[i % TabColor::ALL.len()]);
                    f
                })
                .collect();
            let rows = rows(&numbered(facts), &[folder("/api")], None, &[], now);
            closed_mark(header(&rows[0]))
        };
        use Status::*;
        assert_eq!(closed(&[Idle, Waiting, Done]), Some(ClosedMark::Waiting(1)));
        assert_eq!(closed(&[Idle, Working]), Some(ClosedMark::Live(Working)));
        // Work in progress is never hidden behind a finished one's ✓ (Done is muted now).
        assert_eq!(
            closed(&[Idle, Working, Done]),
            Some(ClosedMark::Live(Working))
        );
        assert_eq!(closed(&[Done, Working]), Some(ClosedMark::Live(Working)));
        assert_eq!(closed(&[Idle, Done]), Some(ClosedMark::Done));
        assert_eq!(closed(&[Idle, Idle]), None);
        // Open: nothing after its name.
        let f = facts("x", Working, now, Some(folder("/api")));
        let rows = rows(&numbered(vec![f]), &[], None, &[], now);
        assert_eq!(closed_mark(header(&rows[0])), None);
    }

    /// In a folder's group, where it is now, whatever its status (M11al: a working one no
    /// longer says "Cultivating…", its badge does).
    #[test]
    fn a_grouped_row_with_nothing_else_to_say_shows_where_it_is() {
        let now = Instant::now();
        let line = |status, here: Option<&str>| {
            let mut f = facts("shell", status, now, Some(folder("/api")));
            f.here = here.map(String::from);
            let rows = rows(&numbered(vec![f]), &[], None, &[], now);
            line_two(session(&rows[1]))
        };
        let at = |place: Option<&str>| {
            Some(LineTwo::WhoWhere {
                who: Who::Shell("zsh".into()),
                place: place.map(String::from),
            })
        };
        assert_eq!(line(Status::Idle, Some("~/api/src")), at(Some("src")));
        assert_eq!(line(Status::Done, Some("~/api")), at(Some("api")));
        assert_eq!(line(Status::Working, Some("~/api/src")), at(Some("src")));
        assert_eq!(line(Status::Idle, None), at(None));
    }
}
