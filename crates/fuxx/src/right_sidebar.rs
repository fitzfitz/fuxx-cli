//! The right sidebar (M11g): one per window, on the right of the panes, showing the focused
//! terminal's files.
//!
//! It opens and closes with ⌥⌘\, View → Toggle Right Sidebar, or its icon
//! (`tab_bar::BarButton::RightSidebar`): at the far right of the top-right pane's tab bar while
//! it's closed, at the right end of its own top strip, lit, while it's open (chore 2026-12-08),
//! sliding like
//! the left sidebar (`sidebar_toggle::Slide`, not with Reduce motion on) in from the card's
//! right edge, clipped by it. It sits inside the one floating card (M11al §3.2, §6.1), right of
//! the panes behind a 1 px `card_border` hairline, the card's full height, filled `side` and
//! rounding the card's top-right and bottom-right corners; a 6 pt strip centred on the hairline
//! resizes it (220–560 pt, 300 by default: from the hairline to the card's outer right).
//! Open state and width live in `sessions.json`. A narrow window draws it narrower
//! (`drawn_width`) so the panes keep 200 pt inside the card's 1 px edges.
//!
//! It follows the focused terminal (with a browser or file tab focused, the last terminal it
//! followed; none yet, as after a relaunch, the focused workspace's first terminal): that
//! terminal's folder, found like a sidebar row's (`git_branch::refresh_places`: its OSC 7
//! report, else the kernel's answer, else the folder it started in; an SSH terminal's only as
//! reported). The lookup runs off the UI thread, on a focus change and every 2 s while the
//! sidebar can be seen (`tick_right_sidebar`, which stops once it can't).
//!
//! M11h: the panel's top strip, level with the pane tab bars, holds Files · Changes · Activity
//! (`Panel`; the last one shown is saved), since M11al one segmented switch. Only the shown
//! panel does any work: Files lists and marks, Changes (`changes_panel`) asks git, Activity
//! asks nothing; switching brings the new one up to date at once, and leaving Files while it has
//! the keyboard gives the keyboard to the focused tab (`show_right_panel`).
//!
//! The Files panel: the tree of that folder's
//! repo (`file_tree::FileTree`), rooted at the repo's top folder with the terminal's folder
//! open and selected, else at the folder itself. Folders are listed one at a time as they open,
//! each with one `git check-ignore` batch; marks come from `git status`. All of it runs on the
//! background executor, again when the sidebar is shown, when the terminal or its folder
//! changes, and every 2 s while it can be seen (`back_off`: longer, up to 30 s, while git status
//! fails or hits its cap; a failed git answer keeps the marks and ignored files shown). Above it
//! (M11v part 4, "Files A") the root header: the root's name (its whole path in the tooltip; a
//! click folds the whole tree away, remembered per root for the run, its thin chevron turning
//! › ), and collapse all as an icon button; then a borderless filter field; ↑ ↓ → ← Return and
//! Esc in it (key context `FileTree`); a click on a file opens it in a file tab. Rows have no
//! triangles: a folder's open or closed icon says it, all icons one quiet grey, only changed
//! files in colour (`mark_look`), hairline indent guides (`guides`). The panel has its own
//! focus: closing the sidebar while it has the keyboard gives the keyboard to the focused tab.
//! An SSH terminal's files aren't shown. M11ac: the tree follows the focused pane's file tab (its row
//! selected, its folders opened, scrolled into view; a file outside the root changes nothing; a
//! terminal focused keeps the selection). The sizes all three panels share are here (`TEXT`,
//! `HEADER`, …; the Files tree's own `FILE_ROW`, `FILE_NAME`, `FILE_ICON`).
//!
//! `Panel`, `clamp`, `drawn_width`, `width_for_edge`, `resolve_folder`, `lookup_due`, `back_off`,
//! `guides`, `mark_look` and `root_path_line`
//! (the status bar's) are pure and tested, as is the tree.

#[cfg(feature = "ui-shots")]
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use alacritty_terminal::vte::ansi::Rgb;
use gpui::{
    AnyElement, AnyView, App, ClickEvent, Context, DispatchPhase, Entity, FocusHandle, Focusable,
    FontWeight, ListAlignment, ListState, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ScrollStrategy, SharedString, Subscription, UniformListScrollHandle, Window,
    actions, canvas, div, prelude::*, px, uniform_list,
};

#[cfg(feature = "ui-shots")]
use gpui::{Bounds, Pixels};

use crate::appearance::Appearance;
use crate::changes_panel::ChangesPanel;
use crate::file_tree::{self, FileTree, Row, RowCache, TreeMemory, Want};
use crate::name_input::{NameInput, NameInputEvent};
use crate::panes;
use crate::reduce_motion::WindowVisible;
use crate::restore::SavedState;
use crate::sidebar_toggle::{self, Slide, Tip};
use crate::tab_bar::{self, Glyph};
use crate::terminal_view::hsla;
use crate::theme::{Theme, UiColors, readable};
use crate::ui_tokens::MARK_MIN;
use crate::ui_tokens::size::{
    CARD_INSET, CARD_RADIUS, DIVIDER_ACTIVE, HAIRLINE, RIGHT_SIDEBAR_DEFAULT_WIDTH,
    RIGHT_SIDEBAR_MAX_WIDTH, RIGHT_SIDEBAR_MIN_WIDTH, TAB_BAR,
};
use crate::workspace::Workspace;
use crate::workspace_git::is_this_mac;
use fuxx_git::run::find_git;
use fuxx_git::status::{self as git_status, DirEntry, Mark};
use fuxx_term::process_cwd::process_cwd;

// Bound in main.rs with the "FileTree" key context (the panel, its filter box included).
actions!(
    file_tree,
    [
        SelectPrev,
        SelectNext,
        ExpandSelected,
        CollapseSelected,
        OpenSelected,
        BackToPane,
        /// Batch 3, chore 7: the selected row's path (⌥⌘C), from the root (⌥⇧⌘C), to the Trash
        /// (⌘⌫), and the last one trashed put back (⌘Z).
        CopyPath,
        CopyRelativePath,
        TrashSelected,
        PutBack
    ]
);

/// How often the followed terminal's folder is looked up again while the sidebar can be seen,
/// and the shown panel (Files or Changes) refreshed.
pub const REFRESH: Duration = Duration::from_secs(2);
/// The panel tabs in the card's strip (the designer's redesign; your words: "yes build it"):
/// no track, icon tabs as the pane tabs, `SWITCH_SEGMENT` square with `SWITCH_SEGMENT_RADIUS`
/// corners, `SWITCH_GAP` apart, left-aligned `SWITCH_SIDE` from the strip's side; each an
/// outline icon (`SWITCH_ICON`) with its panel's name in its tooltip (your call of 2026-11-20).
pub(crate) const SWITCH_SIDE: f32 = 8.0;
pub(crate) const SWITCH_GAP: f32 = 2.0;
pub(crate) const SWITCH_SEGMENT: f32 = crate::tab_bar::TAB;
const SWITCH_SEGMENT_RADIUS: f32 = 8.0;
const SWITCH_ICON: f32 = 16.0;
/// The folder's name in the Files header is a button padded `TITLE_PAD`, so its words land on
/// the 12 pt `EDGE` (the header row starts `EDGE - TITLE_PAD` in).
pub(crate) const TITLE_PAD: f32 = 6.0;
/// A section heading (§6.4): its side padding, the room under its words, its count pill's
/// padding and corners.
pub(crate) const SECTION_SIDE: f32 = 20.0;
pub(crate) const SECTION_BELOW: f32 = 8.0;
pub(crate) const COUNT_PAD_X: f32 = 8.0;
pub(crate) const COUNT_PAD_Y: f32 = 1.0;
pub(crate) const COUNT_RADIUS: f32 = 10.0;
/// M11v part 4 (note 73): one system for the three panels, Files, Changes and Activity. A
/// row's height; its text and its small text (marks, counts, times); a header's height and
/// its title; an icon; the 12 pt left edge everything lines up on: a row's hover and
/// selection are pills (`PILL_RADIUS` corners) inset `PILL_INSET` from the card's sides, with
/// `PILL_PAD` inside them; a header's icon buttons (`HEADER_BUTTON`, their icons `HEADER_ICON`)
/// and its room right of them.
/// The Files and Activity tabs at the Git tab's sizes (your words, 2026-11-22: "resize the font
/// and icon to match what we have done on git tab"): its rows, names, small text and icons.
pub(crate) const TEXT: f32 = crate::changes_panel::GIT_NAME;
/// A row's name (M11al §6.5; the Git tab's since 2026-11-22).
pub(crate) const NAME: f32 = crate::changes_panel::GIT_NAME;
pub(crate) const SMALL: f32 = crate::changes_panel::GIT_SMALL;
/// The Files tree's rows, names and icons, slightly bigger than the others' (the fold motion chore, 2026-12-08).
pub(crate) const FILE_ROW: f32 = 26.0;
pub(crate) const FILE_NAME: f32 = 13.0;
pub(crate) const FILE_ICON: f32 = 14.0;
/// A panel's header row: plain since the designer's redesign (was the 54 pt repo card).
pub(crate) const HEADER: f32 = 36.0;
pub(crate) const TITLE: f32 = 14.0;
pub(crate) const ICON: f32 = 12.0;
pub(crate) const EDGE: f32 = 12.0;
pub(crate) const PILL_INSET: f32 = 10.0;
pub(crate) const PILL_PAD: f32 = 12.0;
pub(crate) const PILL_RADIUS: f32 = 9.0;
pub(crate) const HEADER_BUTTON: f32 = 26.0;
pub(crate) const HEADER_ICON: f32 = 15.0;
pub(crate) const HEADER_PAD_RIGHT: f32 = 8.0;
/// A thin chevron's box (› / ⌄, part 4).
pub(crate) const CHEVRON: f32 = 12.0;
/// The filter field under the Files header: its height, its corners, its room from the panel's
/// sides, its padding and the room under it; its search icon (a quiet field since the
/// designer's redesign: 30, corners 8, 8 from the sides).
pub(crate) const FILTER: f32 = 30.0;
const FILTER_RADIUS: f32 = 8.0;
pub(crate) const FILTER_SIDE: f32 = 8.0;
const FILTER_PAD: f32 = 10.0;
pub(crate) const FILTER_BELOW: f32 = 8.0;
const FILTER_ICON: f32 = 14.0;
const FILTER_TEXT: f32 = 13.0;
/// The band holding the filter field, under the header.
pub(crate) const FILTER_BAND: f32 = FILTER + FILTER_BELOW;
/// How far each level of the tree is indented (part 4: 16, was 14).
const INDENT: f32 = 16.0;
/// Between a row's icon and its name.
const ICON_GAP: f32 = 7.0;
/// The room left of a row's mark letter.
const MARK_GAP: f32 = 6.0;
/// The tree's room above its first row and below its last.
pub(crate) const LIST_TOP: f32 = 2.0;
const COLLAPSE_ALL_TIP: &str = "Collapse all folders";
const FILTER_PLACEHOLDER: &str = "Filter files";
const SSH_NOTE: &str = "Files aren't shown for SSH terminals.";
pub(crate) const NO_FOLDER: &str = "No terminal folder to show.";
const NO_MATCH: &str = "No file matches.";

/// What a focused tab gives the right sidebar to follow: a terminal (its folder looked up), an
/// agent tab's folder (your report: "agent tab doesnt update the right panel"), or nothing new
/// (a browser or file tab keeps what was followed).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Follow {
    Terminal(u64),
    Folder(PathBuf),
    Keep,
}

impl Follow {
    pub(crate) fn of(kind: &crate::layout_model::TabKind) -> Follow {
        use crate::layout_model::TabKind;
        match kind {
            TabKind::Terminal(id) => Follow::Terminal(*id),
            TabKind::Agent { cwd, .. } => Follow::Folder(cwd.clone()),
            TabKind::Browser { .. } | TabKind::File { .. } => Follow::Keep,
        }
    }
}

/// A panel the right sidebar shows (M11h), chosen with the tabs in its strip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Panel {
    #[default]
    Files,
    Changes,
    Activity,
    /// The followed agent tab's sessions (chore 2026-12-19); only while an agent tab fuxx records is followed.
    Agents,
}

impl Panel {
    /// Every panel, in the strip's order.
    pub const ALL: [Panel; 4] = [Panel::Files, Panel::Changes, Panel::Activity, Panel::Agents];

    /// Its segment's icon in the switch (since 2026-11-20 the switch shows icons only).
    pub fn icon(self) -> crate::icons::Icon {
        match self {
            Panel::Files => crate::icons::Icon::Folder,
            Panel::Changes => crate::icons::Icon::GitCompare,
            Panel::Activity => crate::icons::Icon::Activity,
            Panel::Agents => crate::icons::Icon::Users,
        }
    }

    /// Its name: its segment's tooltip.
    pub fn label(self) -> &'static str {
        match self {
            Panel::Files => "Files",
            Panel::Changes => "Changes",
            Panel::Activity => "Activity",
            Panel::Agents => "Agents",
        }
    }

    /// How the sessions file names it (`right_sidebar_panel`).
    pub fn key(self) -> &'static str {
        match self {
            Panel::Files => "files",
            Panel::Changes => "changes",
            Panel::Activity => "activity",
            Panel::Agents => "agents",
        }
    }

    /// The tabs the strip shows: no Changes (git) tab once the folder is known not to be in a
    /// repo (`repo`: none while unknown), and Agents only while an agent tab is followed.
    pub fn shown(repo: Option<bool>, agents: bool) -> Vec<Panel> {
        Panel::ALL
            .into_iter()
            .filter(|&p| p.shown_as(repo, agents) == p)
            .collect()
    }

    /// The panel that shows for this choice: Files when it's Changes and the folder is known not
    /// to be in a repo, or Agents with no agent tab followed.
    pub fn shown_as(self, repo: Option<bool>, agents: bool) -> Panel {
        if (self == Panel::Changes && repo == Some(false)) || (self == Panel::Agents && !agents) {
            Panel::Files
        } else {
            self
        }
    }

    /// The panel saved as `key`; missing or unknown: Files.
    pub fn from_key(key: Option<&str>) -> Panel {
        Panel::ALL
            .into_iter()
            .find(|p| Some(p.key()) == key)
            .unwrap_or_default()
    }
}

/// A mark's colour on the Files tree: the theme's ANSI blue (M), green (A) or red (D), pushed
/// to read as status marks do (`on_rows`).
// (The tree draws from `RowInks`; the tests and the screenshots read it one colour at a time.)
#[cfg(any(test, feature = "ui-shots"))]
pub(crate) fn mark_color(mark: Mark, theme: &Theme) -> Rgb {
    mark_ink(mark, theme, &theme.ui())
}

/// `mark_color` with the theme's chrome colours (`ui`) already worked out.
pub(crate) fn mark_ink(mark: Mark, theme: &Theme, ui: &UiColors) -> Rgb {
    let ansi = match mark {
        Mark::Modified => theme.palette[4],
        Mark::Added => theme.palette[2],
        Mark::Deleted => theme.palette[1],
    };
    on_rows(ansi, ui)
}

/// `colour` pushed (hue kept) to `MARK_MIN` on each fill a Files row has (M11i; M11al §6.5: the panel's
/// `side`, and `side_hover` / `side_selected` under a hovered or selected row, M11al §6.5), so a git mark
/// or a type tint reads on all of them.
fn on_rows(colour: Rgb, ui: &UiColors) -> Rgb {
    readable(
        colour,
        &[ui.side, ui.side_hover, ui.side_selected],
        MARK_MIN,
    )
}

/// Where a row `depth` levels down draws its indent guides (part 4): the x (from its pill's
/// left) of each level above it, down the middle of that level's icon.
pub fn guides(depth: usize) -> Vec<f32> {
    (0..depth)
        .map(|d| PILL_PAD + d as f32 * INDENT + FILE_ICON / 2.0)
        .collect()
}

/// The root's path as the header's second line shows it: home-relative; if it doesn't `fit`,
/// its start cut at a folder boundary (`…/proj/fuxx-cli`, as many whole folders as fit); when
/// not even `…/<name>` fits, cut by characters, never shorter than the folder's own name.
pub fn root_path_line(root: &Path, home: Option<&Path>, fits: impl Fn(&str) -> bool) -> String {
    let path = fuxx_base::paths::home_relative(root, home);
    if fits(&path) {
        return path;
    }
    let length = path.chars().count();
    // From the most folders kept to the fewest; only cuts shorter than the path (not `~`'s or
    // the leading `/`'s).
    let cuts = path
        .match_indices('/')
        .map(|(at, _)| format!("\u{2026}{}", &path[at..]))
        .filter(|cut| cut.chars().count() < length);
    let mut last = None;
    for cut in cuts {
        if fits(&cut) {
            return cut;
        }
        last = Some(cut);
    }
    match last {
        // Not even `…/<name>`: by characters (`fit_place`, its own name kept).
        Some(_) => crate::sidebar::fit_place(None, Some(&path), fits),
        None => path,
    }
}

/// The colours the tree's rows are drawn in, worked out once per frame (not per row): the
/// chrome's, and each git mark's (`mark_color`).
struct RowInks {
    ui: UiColors,
    marks: [Rgb; 3],
}

impl RowInks {
    /// Worked out from one `theme.ui()` (not one per mark).
    fn of(theme: &Theme) -> Self {
        let ui = theme.ui();
        Self {
            marks: [Mark::Modified, Mark::Added, Mark::Deleted].map(|m| mark_ink(m, theme, &ui)),
            ui,
        }
    }

    fn mark(&self, mark: Mark) -> Rgb {
        let at = match mark {
            Mark::Modified => 0,
            Mark::Added => 1,
            Mark::Deleted => 2,
        };
        self.marks[at]
    }
}

/// How a tree row shows its git mark (part 4, Files A): what sits at its right (a file's
/// letter, a folder's dot), whether its name takes the mark's colour (a file's only) and
/// whether the name is struck through (a deleted file).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct MarkLook {
    pub tail: Option<&'static str>,
    pub name_marked: bool,
    pub struck: bool,
}

/// `MarkLook` for an entry (`is_dir`) with `mark`.
pub(crate) fn mark_look(is_dir: bool, mark: Option<Mark>) -> MarkLook {
    match (is_dir, mark) {
        (_, None) => MarkLook::default(),
        (true, Some(_)) => MarkLook {
            tail: Some("\u{2022}"),
            name_marked: false,
            struck: false,
        },
        (false, Some(m)) => MarkLook {
            tail: Some(mark_letter(m)),
            name_marked: true,
            struck: m == Mark::Deleted,
        },
    }
}

fn mark_letter(mark: Mark) -> &'static str {
    match mark {
        Mark::Modified => "M",
        Mark::Added => "A",
        Mark::Deleted => "D",
    }
}

/// Tree row `i` (part 4, Files A, no triangles): a pill inset from the card's sides, indented
/// 16 pt a level (a hairline guide for each level above it), the icon (a folder, open while
/// expanded, or a file's page; all in one quiet grey), its name and, at the right, its mark
/// (`mark_look`: a file's letter, its name in the mark's colour, struck through when deleted;
/// a folder's dot); filled while `selected`, else on hover. A click on it is `files_click` (a
/// folder opens or closes). A `… N more` row is only its text (and its guides).
/// An inline box drawn in a Files row (batch 3, chore 7): the box, and what is wrong with its
/// name (shown floating under the row).
type RowBox<'a> = (&'a Entity<NameInput>, Option<&'a str>);

/// What is wrong with a box's name, floating just under its row (the rows below keep their
/// places), in the danger colour.
fn box_problem(problem: Option<&str>, ui: &UiColors) -> Option<AnyElement> {
    let problem = problem?.to_string();
    let ink = ui.menu_danger;
    let tip = crate::sidebar_toggle::tip_box(problem.into(), ui).text_color(hsla(ink));
    Some(
        div()
            .absolute()
            .left(px(0.0))
            .bottom(px(0.0))
            .size(px(0.0))
            .child(gpui::deferred(gpui::anchored().snap_to_window().child(tip)))
            .into_any_element(),
    )
}

/// The New File / New Folder box's row (batch 3, chore 7): at `depth`, its icon, the box.
/// A tree row's icon: the logo of `name` (a folder's open when `open`), else today's outline.
pub(crate) fn file_icon(
    name: &str,
    is_dir: bool,
    open: bool,
    size: f32,
    ui: &UiColors,
    cx: &App,
) -> AnyElement {
    use crate::file_icons::{Entry, file_logo, logo_for};
    use crate::icons::Icon;
    let (entry, fallback) = match (is_dir, open) {
        (true, true) => (Entry::Folder { open }, Icon::FolderOpen),
        (true, false) => (Entry::Folder { open }, Icon::Folder),
        (false, _) => (Entry::File, Icon::File),
    };
    file_logo(
        logo_for(name, entry),
        size,
        fallback,
        hsla(ui.text_faint),
        cx,
    )
}

fn new_entry_row(depth: usize, is_dir: bool, edit: RowBox, ui: &UiColors, cx: &App) -> AnyElement {
    let left = PILL_PAD + depth as f32 * INDENT;
    div()
        .h(px(FILE_ROW))
        .w_full()
        .px(px(PILL_INSET))
        .child(
            div()
                .relative()
                .flex()
                .items_center()
                .h_full()
                .w_full()
                .pl(px(left))
                .pr(px(PILL_PAD))
                .text_size(px(FILE_NAME))
                .child(
                    div()
                        .flex_none()
                        .size(px(FILE_ICON))
                        .mr(px(ICON_GAP))
                        .child(file_icon("", is_dir, false, FILE_ICON, ui, cx)),
                )
                .child(div().flex_1().min_w(px(0.0)).child(edit.0.clone()))
                .children(box_problem(edit.1, ui)),
        )
        .into_any_element()
}

fn file_row(
    i: usize,
    row: &Row,
    selected: Option<&Path>,
    rename: Option<RowBox>,
    root: Option<&Path>,
    inks: &RowInks,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    let ui = inks.ui;
    let left = PILL_PAD + row.depth as f32 * INDENT;
    // 1 pt lines the row's full height, so they join from row to row.
    let lines = guides(row.depth).into_iter().map(|x| {
        div()
            .absolute()
            .top_0()
            .left(px(x - 0.5))
            .w(px(1.0))
            .h_full()
            .bg(hsla(ui.guide))
    });
    let pill = div()
        .id(("file-row", i))
        .relative()
        .flex()
        .items_center()
        .h_full()
        .w_full()
        .pl(px(left))
        .pr(px(PILL_PAD))
        .rounded(px(PILL_RADIUS))
        .text_size(px(FILE_NAME))
        .children(lines);
    // The pill in its row: inset from the card's sides.
    let place = |pill: AnyElement| {
        div()
            .h(px(FILE_ROW))
            .w_full()
            .px(px(PILL_INSET))
            .child(pill)
            .into_any_element()
    };
    if let Some(more) = row.more {
        return place(
            pill
                // Under the names: past the icon and its gap.
                .pl(px(left + ICON + ICON_GAP))
                .text_color(hsla(ui.text_faint))
                .child(format!("\u{2026} {more} more"))
                .into_any_element(),
        );
    }
    let chosen = selected == Some(row.rel.as_path());
    let name = row
        .rel
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let look = mark_look(row.is_dir, row.mark);
    let mark_ink = row.mark.map(|m| inks.mark(m));
    let name_ink = match mark_ink {
        Some(ink) if look.name_marked => ink,
        _ => ui.text,
    };
    // Its kind's logo (the icons chore, 2026-12-04); a changed file's colour stays on its name.
    let kind = file_icon(&name, row.is_dir, row.expanded, FILE_ICON, &ui, cx);
    let (rel, is_dir) = (row.rel.clone(), row.is_dir);
    let hover = ui.side_hover;
    let (menu_rel, ctrl_rel) = (rel.clone(), rel.clone());
    // Batch 3, chore 5: dragged to an agent tab, it becomes a path pill (to a terminal, its
    // path typed). Not while it is being renamed.
    let drag =
        root.filter(|_| rename.is_none())
            .map(|root| crate::agent_tab::pills::DraggedPaths {
                paths: vec![crate::agent_tab::pills::PillPath {
                    path: root.join(&rel),
                    is_dir,
                }],
            });
    // Batch 3, chore 7: renaming this row: its box in place of the name.
    let name: AnyElement = match rename {
        Some((input, problem)) => div()
            .relative()
            .flex_1()
            .min_w(px(0.0))
            .child(input.clone())
            .children(box_problem(problem, &ui))
            .into_any_element(),
        None => div()
            .flex_1()
            .min_w(px(0.0))
            .truncate()
            .text_color(hsla(name_ink))
            .when(look.struck, |n| n.line_through())
            .child(name)
            .into_any_element(),
    };
    place(
        pill.when(chosen, |r| r.bg(hsla(ui.side_selected)))
            .when(!chosen, |r| r.hover(move |s| s.bg(hsla(hover))))
            .cursor_pointer()
            .child(
                div()
                    .flex_none()
                    .size(px(FILE_ICON))
                    .mr(px(ICON_GAP))
                    .child(kind),
            )
            .child(name)
            .children(look.tail.zip(mark_ink).map(|(tail, ink)| {
                div()
                    .flex_none()
                    .ml(px(MARK_GAP))
                    .text_size(px(SMALL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(hsla(ink))
                    .child(tail)
            }))
            .when_some(drag, |row, drag| {
                row.on_drag(drag, |dragged, _, window, cx| {
                    crate::agent_tab::pills::hold_drag_copy(window, cx);
                    cx.new(|_| crate::agent_tab::pills::PathsChip::of(dragged))
                })
            })
            // Batch 3, chore 7: its menu (the row selected), on a right-click or a ⌃-click.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.files_row_menu(menu_rel.clone(), is_dir, e.position, window, cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                    if e.modifiers.control {
                        cx.stop_propagation();
                        this.files_row_menu(ctrl_rel.clone(), is_dir, e.position, window, cx)
                    }
                }),
            )
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.modifiers().control {
                    return; // its press opened the menu
                }
                // A folder's double-click: the terminal goes there (its first click opened it). A
                // file's single click previews it, its double click opens it for good (M11t).
                let double = event.click_count() == 2;
                if is_dir && double {
                    this.files_cd(&rel, cx);
                } else {
                    this.files_click(&rel, is_dir, !double, window, cx)
                }
            }))
            .into_any_element(),
    )
}

/// A folder's listing as the background job hands it to the tree.
struct Listed {
    /// Shown entries, sorted, at most `file_tree::CAP`.
    entries: Vec<DirEntry>,
    more: usize,
    /// What git ignores in it (paths from the root); none: git didn't answer (the folder's last
    /// answer stays, and filtered these entries).
    ignored: Option<HashSet<PathBuf>>,
    /// Its folders holding a `.git`: nested repos and submodules (paths from the root).
    nested: HashSet<PathBuf>,
}

/// Folder `rel`'s listing (from the `root`) as the tree shows it, read off the UI thread: its
/// entries with names precomposed (as git prints them) and sorted; in a repo, what git ignores
/// in it (one batch) and which of its folders are nested repos; then `file_tree::shown_entries`
/// (the ignored and hidden left out before the cap). When git doesn't answer (slow or failing),
/// the folder's last answer (`last`) filters it, so `target/` doesn't show until the next one.
fn list_folder(
    git: Option<&Path>,
    root: &Path,
    rel: &Path,
    in_repo: bool,
    last: Option<HashSet<PathBuf>>,
) -> Listed {
    let dir = root.join(rel);
    let (entries, _) = git_status::list_dir(&dir, usize::MAX);
    let mut entries: Vec<DirEntry> = entries
        .into_iter()
        .map(|e| DirEntry {
            name: file_tree::nfc(&e.name),
            is_dir: e.is_dir,
        })
        .collect();
    file_tree::sort_entries(&mut entries);
    let ignored = match git.filter(|_| in_repo) {
        Some(git) => {
            let paths: Vec<PathBuf> = entries.iter().map(|e| rel.join(&e.name)).collect();
            git_status::ignored(git, root, &paths)
        }
        None => Some(HashSet::new()),
    };
    let filter = ignored.as_ref().or(last.as_ref());
    let none = HashSet::new();
    let (entries, more) = file_tree::shown_entries(rel, entries, filter.unwrap_or(&none), in_repo);
    let nested = entries
        .iter()
        .filter(|e| in_repo && e.is_dir && dir.join(&e.name).join(".git").exists())
        .map(|e| rel.join(&e.name))
        .collect();
    Listed {
        entries,
        more,
        ignored,
        nested,
    }
}

/// The tree's root for a terminal in `folder` (off the UI thread): the repo's top folder, else
/// the folder; both by their real paths (git prints them so: `/private/var`, not `/var`). Also
/// whether it's a repo, and the folder from the root (to open and select). None when git gave
/// no answer (`root_from`). No git at all: not a repo.
pub(crate) fn find_root(folder: &Path) -> Option<(PathBuf, bool, Option<PathBuf>)> {
    let real = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    let top = match find_git() {
        Some(git) => git_status::repo_root_at(&git, &real),
        None => Some(None),
    };
    root_from(&real, top)
}

/// What a root lookup found for a folder whose real path is `real`, from git's answer
/// (`git_status::repo_root_at`): a repo's top folder (by its real path), or "not a repo" (the
/// folder is the root); with whether it's a repo and the folder from the root. None: no answer
/// (git failed, or took longer than the cap), so the folder stays un-rooted and is asked again
/// later (`needs_root`), not taken for "not a repo" until it moves.
pub(crate) fn root_from(
    real: &Path,
    top: Option<Option<PathBuf>>,
) -> Option<(PathBuf, bool, Option<PathBuf>)> {
    let top = top?;
    let in_repo = top.is_some();
    let root = top
        .map(|t| std::fs::canonicalize(&t).unwrap_or(t))
        .unwrap_or_else(|| real.to_path_buf());
    let revealed = real.strip_prefix(&root).ok().map(Path::to_path_buf);
    Some((root, in_repo, revealed))
}

/// Whether a refresh (or a root lookup asked again) that last started at `last` (none: never)
/// is due `now`, `wait` after it.
pub(crate) fn due(last: Option<Instant>, wait: Duration, now: Instant) -> bool {
    last.is_none_or(|at| now.saturating_duration_since(at) >= wait)
}

/// The Files panel: its tree and what it was made from, its filter box, focus and scroll, and
/// the background work under way.
pub(crate) struct FilesPanel {
    pub(crate) tree: Option<FileTree>,
    /// The tree's root is a repo's.
    in_repo: bool,
    /// The terminal folder the tree was last made for.
    folder: Option<PathBuf>,
    /// Each root's open folders and whether it was folded away, for the run.
    memory: HashMap<PathBuf, TreeMemory>,
    /// What git ignores in each listed folder (all of it goes to the tree).
    ignored: HashMap<PathBuf, HashSet<PathBuf>>,
    /// The rows drawn, built again only when the tree or the filter changes.
    pub(crate) rows: Rc<Vec<Row>>,
    cache: RowCache,
    pub(crate) input: Option<Entity<NameInput>>,
    /// The panel's own focus (filter box and tree): the tree's keys, and what closing the
    /// sidebar checks.
    pub(crate) focus: Option<FocusHandle>,
    /// The filter box's text as last read.
    query: String,
    scroll: UniformListScrollHandle,
    /// Scroll the selected row into view once it's drawn (a new tree, a key).
    pub(crate) reveal: Option<ScrollStrategy>,
    /// The tree root and file last followed (M11ac: the focused pane's file tab); none while
    /// no file tab has the focus.
    followed_file: Option<(PathBuf, PathBuf)>,
    /// The UI screenshots: follows the frame's safety net had to start (a route that changes
    /// the focused tab without `note_active`).
    #[cfg(feature = "ui-shots")]
    pub(crate) late_follows: Cell<usize>,
    /// The inline Rename or New box (batch 3, chore 7), while it is open.
    pub(crate) edit: Option<crate::files_menu::TreeEdit>,
    /// What Move to Trash moved this session (where it was, where it went), the last on top:
    /// ⌘Z puts it back.
    pub(crate) trashed: Vec<(PathBuf, PathBuf)>,
    /// The scenes: "the Trash" is this folder (your own Trash is never touched), and what
    /// Reveal in Finder was asked to show.
    #[cfg(feature = "ui-shots")]
    pub(crate) fake_trash: Option<PathBuf>,
    #[cfg(feature = "ui-shots")]
    pub(crate) shot_revealed: Vec<PathBuf>,
    /// A root lookup, a refresh, and folders being listed, under way.
    rooting: bool,
    refreshing: bool,
    listing: HashSet<PathBuf>,
    /// When the last refresh started; none: refresh now.
    refreshed: Option<Instant>,
    /// How long after it the next one starts: `REFRESH`, longer while git status fails or is
    /// slow (`back_off`).
    wait: Duration,
    _subscriptions: Vec<Subscription>,
}

impl FilesPanel {
    pub(crate) fn new() -> Self {
        Self {
            tree: None,
            in_repo: false,
            folder: None,
            memory: HashMap::new(),
            ignored: HashMap::new(),
            rows: Rc::default(),
            cache: RowCache::default(),
            input: None,
            focus: None,
            query: String::new(),
            scroll: UniformListScrollHandle::new(),
            reveal: None,
            followed_file: None,
            #[cfg(feature = "ui-shots")]
            late_follows: Cell::new(0),
            edit: None,
            trashed: Vec::new(),
            #[cfg(feature = "ui-shots")]
            fake_trash: None,
            #[cfg(feature = "ui-shots")]
            shot_revealed: Vec::new(),
            rooting: false,
            refreshing: false,
            listing: HashSet::new(),
            refreshed: None,
            wait: REFRESH,
            _subscriptions: Vec::new(),
        }
    }

    /// Where row `i` of the list was last drawn: a point at its foot, a little in (⇧F10's menu
    /// goes there); none off screen or before the first frame.
    pub(crate) fn row_place(&self, i: usize) -> Option<gpui::Point<gpui::Pixels>> {
        let state = self.scroll.0.borrow();
        let b = state.base_handle.bounds();
        let y =
            b.top() + px(LIST_TOP) + state.base_handle.offset().y + px(FILE_ROW * (i as f32 + 1.0));
        (b.size.height > px(0.0) && y >= b.top() && y <= b.bottom())
            .then(|| gpui::point(b.left() + px(24.0), y))
    }

    /// The UI screenshots: show `tree` (listed, marked) as made for a terminal in a folder
    /// outside a repo; nothing is looked up there.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn show_for_shots(&mut self, tree: FileTree) {
        self.folder = Some(tree.root().to_path_buf());
        self.tree = Some(tree);
        self.reveal = Some(ScrollStrategy::Center);
    }

    /// Re-root at `root` (a repo's, `in_repo`) for a terminal at `revealed` in it: the same root
    /// keeps its tree as it is; another remembers this one's open folders (and whether it was
    /// folded away) and starts afresh (as that root was left, if it was shown before). Work
    /// under way for the old root no longer holds the new one up (its results are dropped).
    fn rooted(&mut self, root: PathBuf, in_repo: bool, revealed: Option<PathBuf>) {
        self.in_repo = in_repo;
        if self.tree.as_ref().is_some_and(|t| t.root() == root) {
            return;
        }
        self.forget();
        let mut tree = FileTree::new(root.clone(), revealed);
        if let Some(open) = self.memory.get(&root) {
            tree.restore_expanded(open.clone());
        }
        self.tree = Some(tree);
        self.reveal = Some(ScrollStrategy::Center);
    }

    /// Follow the focused pane's file tab showing `path` (M11ac; none: no file tab has the
    /// focus). A file not followed yet under this root is revealed (`FileTree::reveal_file`),
    /// once: the folders it opened that aren't listed yet come back, to list. Otherwise none.
    pub(crate) fn follow(&mut self, path: Option<&Path>) -> Option<Vec<PathBuf>> {
        let Some(path) = path else {
            self.followed_file = None;
            return None;
        };
        let tree = self.tree.as_mut()?;
        let key = (tree.root().to_path_buf(), path.to_path_buf());
        if self.followed_file.as_ref() == Some(&key) {
            return None;
        }
        self.followed_file = Some(key);
        let before = tree.expanded_set().expanded;
        // A path spelled another way (a link in it): its real one, once per change.
        let revealed = tree.reveal_file(path)
            || std::fs::canonicalize(path).is_ok_and(|real| tree.reveal_file(&real));
        if !revealed {
            return None;
        }
        self.reveal = Some(ScrollStrategy::Nearest);
        let list = tree
            .wanted()
            .into_iter()
            .filter(|f| !before.contains(f) && !f.as_os_str().is_empty())
            .collect();
        Some(list)
    }

    /// Whether `follow(path)` would act (a read, for the frame's safety net): a tree, and a
    /// file (or none) not followed yet under its root.
    pub(crate) fn wants_follow(&self, path: Option<&Path>) -> bool {
        let Some(tree) = self.tree.as_ref() else {
            return false;
        };
        match (path, &self.followed_file) {
            (None, followed) => followed.is_some(),
            (Some(path), Some((root, file))) => root != tree.root() || file != path,
            (Some(_), None) => true,
        }
    }

    /// No tree (an SSH terminal's, or no folder): this one's memory is kept, and nothing under
    /// way for it holds a new one up.
    fn forget(&mut self) {
        if let Some(old) = self.tree.take() {
            self.memory
                .insert(old.root().to_path_buf(), old.expanded_set());
        }
        self.ignored.clear();
        self.listing.clear();
        self.refreshing = false;
        self.wait = REFRESH;
    }

    /// Whether `folder`'s root is looked up `now`: a folder other than the last one at once;
    /// the same one again only when its lookup had no answer (no tree, nothing under way) and
    /// its wait is over.
    fn needs_root(&self, folder: &Path, now: Instant) -> bool {
        self.folder.as_deref() != Some(folder)
            || (self.tree.is_none() && !self.rooting && due(self.refreshed, self.wait, now))
    }

    /// The root lookup had no answer at `now`: un-rooted (no tree, not the last folder's either),
    /// asked again after a longer wait (`back_off`).
    fn unanswered(&mut self, now: Instant) {
        let wait = back_off(self.wait, false);
        self.forget();
        self.rooting = false;
        self.refreshed = Some(now);
        self.wait = wait;
    }

    /// Folders' listings for the tree at `root` (dropped if the tree has moved on). A folder
    /// git didn't answer for keeps what it ignored last.
    fn listed(&mut self, root: &Path, listings: Vec<(PathBuf, Listed)>) {
        let Some(tree) = self.tree.as_mut().filter(|t| t.root() == root) else {
            return;
        };
        for (rel, listed) in listings {
            self.listing.remove(&rel);
            tree.relist(rel.clone(), listed.entries, listed.more);
            tree.set_nested(&rel, listed.nested);
            if let Some(ignored) = listed.ignored {
                self.ignored.insert(rel, ignored);
            }
        }
        // Once for them all.
        tree.set_ignored(self.ignored.values().flatten().cloned().collect());
    }

    /// A key or click on the tree (`key`, with the filter's text): what it asked for, and the
    /// folders to list off the UI thread. A folder the tree asks for comes with the folders
    /// under it not listed yet; one opened from its kept listing shows that at once (the tree
    /// asks for nothing) and is listed again all the same, so what changed in it while it was
    /// closed shows without waiting for the next refresh (2 s, or up to 30 s backed off).
    fn act(
        &mut self,
        key: impl FnOnce(&mut FileTree, &str) -> Option<Want>,
    ) -> (Option<Want>, Vec<PathBuf>) {
        let Some(tree) = self.tree.as_mut() else {
            return (None, Vec::new());
        };
        let before = tree.expanded_set().expanded;
        let want = key(tree, &self.query);
        let mut list = Vec::new();
        if let Some(Want::List(rel)) = &want {
            list.push(rel.clone());
            list.extend(tree.wanted().into_iter().filter(|f| f != rel));
        }
        let mut opened: Vec<PathBuf> = tree
            .expanded_set()
            .expanded
            .into_iter()
            .filter(|f| !before.contains(f) && !list.contains(f))
            .collect();
        opened.sort();
        list.extend(opened);
        (want, list)
    }

    /// What git last said it ignores in each of `folders`, for listing them again.
    fn last_ignored(&self, folders: &[PathBuf]) -> HashMap<PathBuf, HashSet<PathBuf>> {
        folders
            .iter()
            .filter_map(|rel| Some((rel.clone(), self.ignored.get(rel)?.clone())))
            .collect()
    }

    /// A refresh's answer for the tree at `root`: the listings, and git status's marks (none:
    /// git failed or was slow, so the marks shown stay and the next refresh waits longer,
    /// `back_off`). False, and nothing done, when the tree has moved on to another root.
    fn apply_refresh(
        &mut self,
        root: &Path,
        listings: Vec<(PathBuf, Listed)>,
        marks: Option<HashMap<PathBuf, Mark>>,
    ) -> bool {
        // Another root's refresh may be under way since (`forget`): not this one's to end.
        let Some(tree) = self.tree.as_mut().filter(|t| t.root() == root) else {
            return false;
        };
        self.wait = back_off(self.wait, marks.is_some());
        if let Some(marks) = marks {
            tree.set_marks(marks);
        }
        self.refreshing = false;
        self.listed(root, listings);
        true
    }
}

/// A panel's note in place of its rows (an empty state): 13 pt, dim, 12 pt in from the left.
pub(crate) fn note(ui: &UiColors, text: &'static str) -> AnyElement {
    div()
        .px(px(EDGE))
        .py(px(8.0))
        .text_size(px(TEXT))
        .text_color(hsla(ui.text_dim))
        .child(text)
        .into_any_element()
}

/// A panel's plain header row (part 4), `height` tall (Activity's own `HEADER`, 42), its content
/// from the 12 pt edge to `HEADER_PAD_RIGHT` from the right (where its icon buttons sit),
/// centred.
pub(crate) fn header_row(height: f32) -> gpui::Div {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(height))
        .w_full()
        .pl(px(EDGE))
        .pr(px(HEADER_PAD_RIGHT))
}

/// A header's row round its content (the designer's redesign: plain, no card fill): `height`
/// tall, its content from the 12 pt `EDGE` to `HEADER_PAD_RIGHT` from the right, centred.
pub(crate) fn repo_card(height: f32) -> (gpui::Div, gpui::Div) {
    let outer = div().flex_none().flex().w_full().h(px(height));
    let card = div()
        .flex()
        .flex_1()
        .min_w(px(0.0))
        .h_full()
        .items_center()
        .gap(px(8.0))
        .pl(px(EDGE))
        .pr(px(HEADER_PAD_RIGHT));
    (outer, card)
}

/// A header's icon button (part 4): `HEADER_BUTTON` square, its `HEADER_ICON` glyph dim, the
/// text colour and a `side_tab_hover` fill under the pointer (the designer's redesign); `tip` in
/// its tooltip.
pub(crate) fn header_button(
    id: &'static str,
    kind: Glyph,
    tip: &'static str,
    ui: UiColors,
) -> gpui::Stateful<gpui::Div> {
    let icon = |ink: Rgb| tab_bar::footer_glyph(kind, ink, HEADER_ICON);
    div()
        .id(id)
        // One `group_hover` per element (GPUI keeps the last): one per glyph.
        .group(id)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .relative()
        .size(px(HEADER_BUTTON))
        .rounded(px(6.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hsla(ui.side_tab_hover)))
        .tooltip(move |_, cx| -> AnyView { cx.new(|_| Tip(tip.into())).into() })
        .child(
            icon(ui.text_dim)
                .absolute()
                .group_hover(id, |s| s.invisible()),
        )
        .child(
            icon(ui.text)
                .absolute()
                .invisible()
                .group_hover(id, |s| s.visible()),
        )
}

/// A thin line chevron (part 4: every ▸ / ▾ that opens or closes something, but the Files
/// tree's): ⌄ while `open`, else ›, in `ink`, in its `CHEVRON` box.
pub(crate) fn thin_chevron(open: bool, ink: Rgb) -> gpui::Div {
    let kind = if open {
        Glyph::ChevronDown
    } else {
        Glyph::ChevronRight
    };
    tab_bar::footer_glyph(kind, ink, CHEVRON)
}

/// The wait before the next refresh, after one that waited `wait`: `REFRESH` after a good git
/// status; after a failed or slow one, twice as long, up to 30 s (2 → 4 → 8 → 16 → 30 s).
pub fn back_off(wait: Duration, ok: bool) -> Duration {
    const MOST: Duration = Duration::from_secs(30);
    if ok { REFRESH } else { (wait * 2).min(MOST) }
}

/// A width it can take: within 220–560 pt (the default for a missing or odd one).
pub fn clamp(width: Option<f32>) -> f32 {
    match width {
        Some(w) if w.is_finite() => w.clamp(RIGHT_SIDEBAR_MIN_WIDTH, RIGHT_SIDEBAR_MAX_WIDTH),
        _ => RIGHT_SIDEBAR_DEFAULT_WIDTH,
    }
}

/// The narrowest the pane cards get for the right sidebar (there's no pane minimum elsewhere).
pub const PANE_COLUMN_MIN: f32 = 200.0;

/// How wide it is drawn: its `width`, less what a window `window_width` wide needs to keep the
/// panes `PANE_COLUMN_MIN` wide beside a left sidebar `left` wide (0 when hidden), in the one
/// card (M11al §3.1): flush against a shown sidebar, else `CARD_INSET` from the window's left;
/// `CARD_INSET` from its right; less the card's 1 px left edge (inside which the panes are
/// counted) and the 1 px hairline between the panes and it. Never less than none. The saved
/// width stays as chosen.
pub fn drawn_width(width: f32, window_width: f32, left: f32) -> f32 {
    let left_inset = if left > 0.0 { 0.0 } else { CARD_INSET };
    let room = window_width - left - PANE_COLUMN_MIN - left_inset - CARD_INSET - 2.0 * HAIRLINE;
    width.min(room.max(0.0))
}

/// Its width with the pointer at `x`, on the middle of the hairline at its left, in a window
/// `window_width` wide (it ends where the card does, `CARD_INSET` short of the window's right).
pub fn width_for_edge(window_width: f32, x: f32) -> f32 {
    clamp(Some(window_width - CARD_INSET - x - HAIRLINE / 2.0))
}

/// While it slides (M11al §6.7): the canvas outside the card's `top` (else bottom) right
/// `CARD_RADIUS` curve, laid in the card over the sliding panel. The card clips its inside to a
/// rectangle (GPUI's mask has no corners), so the panel, cut square at the card's right edge,
/// would show past that curve. A ring of canvas `CARD_RADIUS` thick, its inner edge on the
/// card's outer curve, covers it; the card's own edge is drawn over it after. Placed from the
/// card's inside (its 1 px edge in), and twice its outer radius square so GPUI doesn't shrink
/// that radius to fit; its straight parts lie outside the card, where the clip hides them.
fn corner_cap(top: bool, canvas: gpui::Hsla) -> gpui::Div {
    let ring = CARD_RADIUS;
    let outer = CARD_RADIUS + ring;
    let cap = div()
        .absolute()
        .size(px(2.0 * outer))
        .right(px(-(ring + HAIRLINE)))
        .border_r(px(ring))
        .border_color(canvas);
    if top {
        cap.top(px(-(ring + HAIRLINE)))
            .border_t(px(ring))
            .rounded_tr(px(outer))
    } else {
        cap.bottom(px(-(ring + HAIRLINE)))
            .border_b(px(ring))
            .rounded_br(px(outer))
    }
}

/// A terminal's folder: what it `reported` (OSC 7, already checked to be about this Mac for a
/// local one), else for a local one the kernel's answer (`cwd`, asked only then) and then the
/// folder it started in (`project`). An SSH terminal's is only what it reported: the rest are
/// this Mac's, not the far machine's.
pub fn resolve_folder(
    reported: Option<PathBuf>,
    ssh: bool,
    cwd: impl FnOnce() -> Option<PathBuf>,
    project: Option<PathBuf>,
) -> Option<PathBuf> {
    if ssh {
        return reported;
    }
    reported.or_else(cwd).or(project)
}

/// Whether terminal `id`'s folder is looked up `now`, the last lookup having been `last` (the
/// terminal and when): for a terminal not looked up last, at once; else every `REFRESH`.
pub fn lookup_due(last: Option<(u64, Instant)>, id: u64, now: Instant) -> bool {
    match last {
        Some((of, at)) if of == id => now.saturating_duration_since(at) >= REFRESH,
        _ => true,
    }
}

/// The right sidebar's state: what's saved (closed, width) and what isn't.
pub struct RightSidebarState {
    pub hidden: bool,
    pub width: f32,
    /// Its left edge is being dragged.
    pub resizing: bool,
    /// It is sliding in or out; none when it isn't moving.
    pub slide: Option<Slide>,
    /// The terminal it follows (`sN`): the focused one, or the last one focused.
    pub(crate) followed: Option<u64>,
    /// An agent tab's folder, while one is focused (or was the last followed tab): Files and
    /// Changes show it in place of the followed terminal's (`right_sidebar_folder`).
    pub(crate) agent_folder: Option<PathBuf>,
    /// That agent tab, while it is followed: the status bar describes it (your report,
    /// 2026-11-22: "it doesn't follow the active tab status").
    pub(crate) followed_agent: Option<crate::layout_model::TabId>,
    /// The Agents panel's sessions (chore 2026-12-19; `right_sidebar_agents`): made when an agent
    /// tab is first followed; and its Project / All choice.
    pub(crate) agents: Option<gpui::Entity<crate::agent_sessions::SessionsGroup>>,
    pub(crate) agents_scope: crate::agent_sessions::Scope,
    /// The last folder found: for which terminal, the folder (none: not found) and whether that
    /// terminal is an SSH one.
    pub(crate) found: Option<(u64, Option<PathBuf>, bool)>,
    /// The last lookup started: for which terminal, and when.
    looked: Option<(u64, Instant)>,
    /// Whether the 2 s refresh is running (only while the sidebar can be seen).
    ticking: bool,
    /// The panel shown (M11h; saved).
    pub(crate) panel: Panel,
    /// The Files panel.
    pub(crate) files: FilesPanel,
    /// The Changes panel (M11h).
    pub(crate) changes: ChangesPanel,
    /// The Activity panel's timeline (part 4: a `list`, its events differ in height) and what
    /// its lines were last made from (whether an agent tab, the terminal's or the tab's id, how
    /// many lines, its newest event's time): when that changes, or the key is dropped (shown
    /// again, another subject), the list starts again at its top, the newest.
    pub(crate) activity_list: ListState,
    pub(crate) activity_key: std::cell::Cell<Option<crate::activity_panel::ActivityKey>>,
    /// The panel tabs, as last drawn (the screenshots click them).
    #[cfg(feature = "ui-shots")]
    tabs_at: Rc<Cell<[Option<Bounds<Pixels>>; 4]>>,
}

impl RightSidebarState {
    /// Closed, at the default width.
    pub fn new() -> Self {
        Self {
            hidden: true,
            width: RIGHT_SIDEBAR_DEFAULT_WIDTH,
            resizing: false,
            slide: None,
            followed: None,
            found: None,
            looked: None,
            agent_folder: None,
            followed_agent: None,
            agents: None,
            agents_scope: crate::agent_sessions::Scope::Project,
            ticking: false,
            panel: Panel::Files,
            files: FilesPanel::new(),
            changes: ChangesPanel::new(),
            activity_list: ListState::new(
                0,
                ListAlignment::Top,
                px(crate::activity_panel::OVERDRAW),
            ),
            activity_key: std::cell::Cell::new(None),
            #[cfg(feature = "ui-shots")]
            tabs_at: Rc::default(),
        }
    }

    /// Take its open state, width and panel from the sessions file.
    pub fn load(&mut self, saved: &SavedState) {
        self.hidden = saved.right_sidebar_hidden;
        self.width = clamp(saved.right_sidebar_width);
        self.panel = Panel::from_key(saved.right_sidebar_panel.as_deref());
        self.agents_scope =
            crate::agent_sessions::Scope::from_key(saved.right_sidebar_agents_scope.as_deref());
        self.changes.graph.fraction = crate::graph_panel::saved_fraction(saved.graph_fraction);
    }

    /// The Files, Changes and Activity tabs, as last drawn.
    #[cfg(feature = "ui-shots")]
    pub(crate) fn panel_tab_bounds(&self) -> [Option<Bounds<Pixels>>; 4] {
        self.tabs_at.get()
    }

    /// The shown panel brings itself up to date at once (shown, another terminal); Activity
    /// starts again at its newest row.
    fn refresh_now(&mut self) {
        match self.panel {
            Panel::Files => self.files.refreshed = None,
            Panel::Changes => self.changes.refreshed = None,
            Panel::Activity => self.activity_key.set(None),
            // Files stands in while no agent tab is followed: it refreshes at once (its own refresh does nothing
            // unless it shows).
            Panel::Agents => self.files.refreshed = None,
        }
    }
}

impl Workspace {
    /// ⌥⌘\, View → Toggle Right Sidebar, a pane's icon: open or close the right sidebar. It
    /// slides unless Reduce motion is on (a slide under way turns back from where it got to).
    /// The keyboard stays where it is, unless the Files panel (its filter box or tree) has it:
    /// closing then gives it to the focused tab. (Asked of the panel's own focus, as last drawn:
    /// `Window::focused` keeps answering with a handle no longer drawn, so it can't tell.)
    /// Shown again, the shown panel refreshes.
    pub(crate) fn toggle_right_sidebar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let state = &mut self.right_sidebar;
        state.hidden = !state.hidden;
        state.resizing = false;
        let current = state.slide;
        state.slide = (!cx.reduce_motion()).then(|| Slide::start(!state.hidden, current));
        if state.hidden {
            let panel = state.files.focus.as_ref();
            if panel.is_some_and(|f| f.contains_focused(window, cx)) {
                self.focus_active(window, cx);
            }
        } else {
            state.refresh_now();
        }
        self.save();
        cx.notify();
    }

    /// A panel tab's click: show `panel` (saved), brought up to date at once. Leaving Files
    /// while its filter box or tree has the keyboard gives the keyboard to the focused tab (as
    /// closing the sidebar does): Changes and Activity take no keys.
    pub(crate) fn show_right_panel(
        &mut self,
        panel: Panel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = &mut self.right_sidebar;
        if state.panel == panel {
            return;
        }
        let files_keys = state.panel == Panel::Files
            && state
                .files
                .focus
                .as_ref()
                .is_some_and(|f| f.contains_focused(window, cx));
        state.panel = panel;
        state.refresh_now();
        if files_keys {
            self.focus_active(window, cx);
        }
        self.save();
        self.follow_terminal(cx);
        self.refresh_right_sidebar(cx);
        cx.notify();
    }

    /// The right sidebar opened (if it was closed) on `panel`: Reveal in Files, a Done card's
    /// Review (Changes).
    pub(crate) fn open_right_panel(
        &mut self,
        panel: Panel,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.right_sidebar.hidden {
            self.toggle_right_sidebar(window, cx);
        }
        self.show_right_panel(panel, window, cx);
    }

    /// Whether `panel` may do its work now: it is the one shown, in a sidebar that can be seen.
    pub(crate) fn right_panel_works(&self, panel: Panel, cx: &App) -> bool {
        self.right_sidebar.panel == panel && self.right_sidebar_wanted(cx)
    }

    /// A pane's right-sidebar icon: that pane takes the focus, then the sidebar opens or closes.
    pub(crate) fn right_sidebar_button(
        &mut self,
        pane: crate::layout_model::PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model.focus_pane(pane) {
            self.sync();
        }
        self.activate(window, cx);
        self.toggle_right_sidebar(window, cx);
    }

    /// The folder the right sidebar shows, and whether its terminal is an SSH one: the followed
    /// terminal's, as last looked up; before the first lookup for it, what is known without
    /// asking the kernel (its report, else the folder it started in). None with no terminal
    /// followed yet, or none found.
    pub(crate) fn right_sidebar_folder(&self, cx: &App) -> Option<(PathBuf, bool)> {
        // An agent tab followed: its folder (a local one, never SSH).
        if let Some(folder) = &self.right_sidebar.agent_folder {
            return Some((folder.clone(), false));
        }
        let id = self.right_sidebar.followed?;
        if let Some((of, folder, ssh)) = &self.right_sidebar.found
            && *of == id
        {
            return folder.clone().map(|f| (f, *ssh));
        }
        let session = self.sessions.items().iter().find(|s| s.id == id)?;
        let ssh = session.ssh.is_some();
        let (reported, _) = self.reported_folder(id, cx)?;
        resolve_folder(reported, ssh, || None, session.project.clone()).map(|f| (f, ssh))
    }

    /// Terminal `id`'s OSC 7 report (counted for a local terminal only when it is about this
    /// Mac) and its shell's pid; none for an unknown terminal.
    pub(crate) fn reported_folder(
        &self,
        id: u64,
        cx: &App,
    ) -> Option<(Option<PathBuf>, Option<u32>)> {
        let session = self.sessions.items().iter().find(|s| s.id == id)?;
        let ssh = session.ssh.is_some();
        let (reported, pid) = session.view.read(cx).working_folder();
        let hostname = self.places.hostname.as_deref();
        let reported = reported
            .filter(|r| ssh || is_this_mac(&r.host, hostname))
            .map(|r| r.path);
        Some((reported, pid))
    }

    /// Whether the followed terminal's folder can be looked up: the sidebar is open, the window
    /// can be seen, and nothing is frozen (the UI screenshots).
    fn right_sidebar_wanted(&self, cx: &App) -> bool {
        let seen = cx.try_global::<WindowVisible>().is_none_or(|w| w.visible);
        !self.right_sidebar.hidden && seen && !self.places.frozen
    }

    /// Follow the focused terminal (a browser or file tab focused: keep the last one) and
    /// redraw when that's another one: the status bar describes it. The focus moving calls it
    /// (`note_active`: a row or tab chosen, a session opened or closed); for any other route,
    /// so does each frame once drawn (`Workspace::render`'s deferred check), never while drawing
    /// (a redraw asked for then reaches no one).
    pub(crate) fn follow_terminal(&mut self, cx: &mut Context<Self>) {
        // An agent tab focused: its folder; a terminal focused: back to terminals.
        let tab = self.model.focused_tab();
        let focused = tab
            .and_then(|t| self.model.tab(t))
            .map(|t| Follow::of(&t.kind));
        match focused {
            Some(Follow::Folder(folder)) => {
                if self.right_sidebar.followed_agent != tab {
                    self.right_sidebar.followed_agent = tab;
                    cx.notify();
                }
                if self.right_sidebar.agent_folder.as_ref() != Some(&folder) {
                    self.right_sidebar.agent_folder = Some(folder);
                    self.right_sidebar.refresh_now();
                    cx.notify();
                }
                // The Agents panel lists this tab's agent and folder (unchanged: nothing).
                self.sync_agent_sessions(cx);
                return;
            }
            Some(Follow::Terminal(_)) if self.right_sidebar.agent_folder.is_some() => {
                self.right_sidebar.agent_folder = None;
                self.right_sidebar.followed_agent = None;
                self.right_sidebar.refresh_now();
                cx.notify();
            }
            _ => {}
        }
        // None followed yet (relaunched with a file or browser tab focused): the focused
        // workspace's first terminal, else the active one.
        let id = self.focused_terminal().or_else(|| {
            self.right_sidebar
                .followed
                .is_none()
                .then(|| self.first_terminal_to_follow())
                .flatten()
        });
        if let Some(id) = id
            && self.right_sidebar.followed.replace(id) != Some(id)
        {
            // Another terminal: its files or changes at once.
            self.right_sidebar.refresh_now();
            cx.notify();
        }
    }

    /// Look the followed terminal's folder up where due (`lookup_due`: at once for a newly
    /// followed terminal, else every 2 s) and bring the shown panel up to date (only that one:
    /// Files or Changes; Activity asks nothing). `render` calls it on every frame (the terminal
    /// followed as last found), the 2 s refresh between frames (following first).
    pub(crate) fn refresh_right_sidebar(&mut self, cx: &mut Context<Self>) {
        if !self.right_sidebar_wanted(cx) {
            return;
        }
        self.look_up_right_sidebar_folder(cx);
        // Whether the folder is a repo, whichever panel shows: the strip hides the git tab
        // outside one.
        self.root_changes(cx);
        let repo = self.right_sidebar.changes.repo_known();
        match self.right_sidebar.panel.shown_as(repo, self.agents_shown()) {
            Panel::Files => self.refresh_files(cx),
            Panel::Changes => self.refresh_changes(cx),
            Panel::Activity | Panel::Agents => {}
        }
    }

    /// The terminal to follow when none has been: the focused workspace's first, else the
    /// active session's.
    fn first_terminal_to_follow(&self) -> Option<u64> {
        let workspace = self.model.focused_workspace();
        workspace
            .and_then(|w| self.model.terminals(w).first().copied())
            .or_else(|| self.sessions.active().map(|s| s.id))
    }

    /// Look the followed terminal's folder up, where due, off the UI thread.
    fn look_up_right_sidebar_folder(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.right_sidebar.followed else {
            return;
        };
        let now = Instant::now();
        if !lookup_due(self.right_sidebar.looked, id, now) {
            return;
        }
        let Some((reported, pid)) = self.reported_folder(id, cx) else {
            return;
        };
        let Some(session) = self.sessions.items().iter().find(|s| s.id == id) else {
            return;
        };
        let (ssh, project) = (session.ssh.is_some(), session.project.clone());
        self.right_sidebar.looked = Some((id, now));
        cx.spawn(async move |this, cx| {
            // The kernel lookup (`proc_pidinfo`) off the UI thread.
            let folder = cx
                .background_executor()
                .spawn(async move {
                    resolve_folder(reported, ssh, || pid.and_then(process_cwd), project)
                })
                .await;
            this.update(cx, |this, cx| {
                // An answer for a terminal no longer followed is dropped.
                let found = Some((id, folder, ssh));
                if this.right_sidebar.followed == Some(id) && this.right_sidebar.found != found {
                    this.right_sidebar.found = found;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Start the 2 s refresh unless it's running or not wanted (`right_sidebar_wanted`); it
    /// stops once it isn't, so a closed sidebar or a hidden window is never woken. `render`
    /// calls it, so opening the sidebar or showing the window again starts it.
    pub(crate) fn tick_right_sidebar(&mut self, cx: &mut Context<Self>) {
        if self.right_sidebar.ticking || !self.right_sidebar_wanted(cx) {
            return;
        }
        self.right_sidebar.ticking = true;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REFRESH).await;
                let wanted = this
                    .update(cx, |this, cx| {
                        let wanted = this.right_sidebar_wanted(cx);
                        this.right_sidebar.ticking = wanted;
                        if wanted {
                            this.follow_terminal(cx);
                            this.refresh_right_sidebar(cx);
                        }
                        wanted
                    })
                    .unwrap_or(false);
                if !wanted {
                    break;
                }
            }
        })
        .detach();
    }

    /// The right sidebar and how it sits this frame, in the one card (M11al §3.2, §6.7): laid
    /// out beside the panes, or (while sliding) laid over the card's inside from its right edge,
    /// clipped by the card; none when it's closed and still. Ends a slide past its time; until
    /// then every frame asks for the next.
    pub(crate) fn right_sidebar_layout(
        &mut self,
        ui: UiColors,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Option<AnyElement>, Option<AnyElement>) {
        self.right_sidebar.slide = self
            .right_sidebar
            .slide
            .filter(|s| s.since.elapsed() < sidebar_toggle::SLIDE);
        let slide = self.right_sidebar.slide.map(|s| s.shown());
        if slide.is_some() {
            window.request_animation_frame();
        }
        if self.right_sidebar.hidden && slide.is_none() {
            return (None, None);
        }
        // A window too narrow for it beside the panes: no card at all (not an empty stub).
        let width = self.right_sidebar_drawn_width(window);
        if width <= 0.0 {
            return (None, None);
        }
        self.ensure_files_panel(window, cx);
        // The follow runs where the focused tab changes (`note_active`) and where a tree
        // arrives; nothing visible changes in a frame. A route that missed it is caught here,
        // after the frame (a read now, the follow deferred).
        let path = self.focused_file_tab().map(|v| v.read(cx).path.clone());
        if self.right_sidebar.files.wants_follow(path.as_deref()) {
            #[cfg(feature = "ui-shots")]
            self.right_sidebar
                .files
                .late_follows
                .set(self.right_sidebar.files.late_follows.get() + 1);
            let this = cx.entity().downgrade();
            cx.defer(move |cx| {
                this.update(cx, |this, cx| this.follow_active_file(cx)).ok();
            });
        }
        self.update_file_rows();
        let node = self.render_right_sidebar(ui, width, window, cx);
        match slide {
            Some(shown) => {
                // The panel and its hairline go out past the card's right edge together, cut
                // there by the card's clip (its inside, a rectangle). The card's rounded right
                // corners: canvas caps over what the cut leaves square there.
                let canvas = hsla(ui.sidebar_background);
                let over = div()
                    .absolute()
                    .inset_0()
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .right(px(-(1.0 - shown) * width))
                            .child(node),
                    )
                    .child(corner_cap(true, canvas))
                    .child(corner_cap(false, canvas))
                    .into_any_element();
                (None, Some(over))
            }
            None => (Some(node), None),
        }
    }

    /// Whether it is open and drawn (not too narrow a window): its toggle is then at its strip's
    /// right end, not on the top-right pane's bar (chore 2026-12-08).
    pub(crate) fn right_sidebar_drawn(&self, window: &Window) -> bool {
        !self.right_sidebar.hidden && self.right_sidebar_drawn_width(window) > 0.0
    }

    /// How wide the right sidebar is drawn this frame: as chosen, unless the window is too narrow
    /// to leave the panes `PANE_COLUMN_MIN` beside it and the left sidebar (`drawn_width`).
    pub(crate) fn right_sidebar_drawn_width(&self, window: &Window) -> f32 {
        let left = if self.sidebar.hidden {
            0.0
        } else {
            self.sidebar.width
        };
        let window_width = f32::from(window.viewport_size().width);
        drawn_width(self.right_sidebar.width, window_width, left)
    }

    /// The right sidebar in the one card (M11al §3.2, §6.1), `width` wide from the hairline to
    /// the card's outer right: the 1 px `card_border` hairline, then the panel, filled `side`
    /// and rounding the card's top-right and bottom-right corners (`CARD_RADIUS` − the edge),
    /// the card's full height. In the panel: the panel tabs on a strip drawn like the pane tab
    /// bars, level with them (M11h; its empty part drags the window), then the shown panel. The
    /// strip centred on the hairline resizes it.
    fn render_right_sidebar(
        &self,
        ui: UiColors,
        width: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let corner = px(CARD_RADIUS - HAIRLINE);
        // Whether an agent tab is followed, worked out once for the strip, its tabs and the body.
        let agents = self.agents_shown();
        // The tabs (the designer's redesign): left-aligned icon tabs, no track. A press on them
        // is theirs (the rest of the strip drags the window, below).
        let track = div()
            .id("right-sidebar-switch")
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(px(SWITCH_GAP))
            .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
                cx.stop_propagation()
            })
            .children(
                Panel::shown(self.right_sidebar.changes.repo_known(), agents)
                    .into_iter()
                    .map(|p| self.render_panel_tab(p, agents, ui, cx)),
            );
        let strip = div()
            .id("right-sidebar-band")
            .flex()
            .flex_row()
            .flex_none()
            .w_full()
            .h(px(TAB_BAR))
            // No fill of its own (M11al, as the pane tab bars): the panel's `side` shows; a
            // 1 pt `card_border` line along its bottom, level with theirs. The track clipped to
            // the strip's bounds (GPUI's mask is a rectangle, not the rounded corners).
            .relative()
            .overflow_hidden()
            .items_center()
            .px(px(SWITCH_SIDE))
            .child(track)
            .child(div().flex_1())
            // Its toggle at the strip's right end while it's open (chore 2026-12-08), lit; back
            // on the top-right pane's bar when it closes (`BarPlace::top_right`).
            .children(self.model.focused_pane().map(|pane| {
                crate::tab_bar::render_button(
                    pane,
                    crate::tab_bar::BarButton::RightSidebar,
                    true,
                    ui,
                    cx,
                )
            }))
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .h(px(HAIRLINE))
                    .bg(hsla(ui.card_border)),
            );
        // What the switch leaves of the strip, its padding, drags the window (not in full
        // screen).
        let strip = if window.is_fullscreen() {
            strip
        } else {
            self.drag_window_by(strip, cx)
        };
        let body = match self
            .right_sidebar
            .panel
            .shown_as(self.right_sidebar.changes.repo_known(), agents)
        {
            Panel::Files => self.render_files_panel(ui, width, cx),
            Panel::Changes => self.render_changes_panel(ui, width, window, cx),
            Panel::Activity => self.render_activity_panel(ui, width, cx),
            Panel::Agents => self.render_agents_panel(ui, cx),
        };
        let panel = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(0.0))
            .h_full()
            .bg(hsla(ui.side))
            .rounded_tr(corner)
            .rounded_br(corner)
            .overflow_hidden()
            .child(strip)
            .child(body);
        div()
            .id("right-sidebar")
            .relative()
            .flex()
            .flex_row()
            .flex_none()
            .w(px(width))
            .h_full()
            .child(
                div()
                    .flex_none()
                    .w(px(HAIRLINE))
                    .h_full()
                    .bg(hsla(ui.card_border)),
            )
            .child(panel)
            .child(self.render_right_resize_edge(ui, cx))
            .into_any_element()
    }

    /// `panel`'s tab (the designer's redesign): `SWITCH_SEGMENT` square, its outline icon in the
    /// middle; the shown panel's on `side_tab_selected` in the text colour, the others unfilled
    /// in `text_dim`, `side_tab_hover` and the text colour under the pointer. Its tooltip is the
    /// panel's name. A click shows its panel.
    fn render_panel_tab(
        &self,
        panel: Panel,
        agents: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let repo = self.right_sidebar.changes.repo_known();
        let active = self.right_sidebar.panel.shown_as(repo, agents) == panel;
        let i = panel as usize;
        let group: SharedString = format!("right-panel-tab-{i}").into();
        let tab = div()
            .id(("right-panel-tab", i))
            .group(group.clone())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(SWITCH_SEGMENT))
            .rounded(px(SWITCH_SEGMENT_RADIUS))
            .when(active, |t| t.bg(hsla(ui.side_tab_selected)))
            .when(!active, |t| {
                t.cursor_pointer()
                    .hover(move |s| s.bg(hsla(ui.side_tab_hover)))
            })
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.show_right_panel(panel, window, cx)
            }))
            .tooltip(move |_, cx| -> gpui::AnyView {
                cx.new(|_| crate::sidebar_toggle::Tip(panel.label().into()))
                    .into()
            })
            .child({
                let (ink, hover) = if active {
                    (ui.text, ui.text)
                } else {
                    (ui.text_dim, ui.text)
                };
                crate::icons::icon(panel.icon(), px(SWITCH_ICON), hsla(ink))
                    .group_hover(group.clone(), move |s| s.text_color(hsla(hover)))
            });
        // Where it is (the screenshots click it).
        #[cfg(feature = "ui-shots")]
        let tab = {
            let at = self.right_sidebar.tabs_at.clone();
            tab.child(
                canvas(
                    move |b, _, _| {
                        let mut all = at.get();
                        all[i] = Some(b);
                        at.set(all);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
        };
        tab.into_any_element()
    }

    /// The Files panel's focus and filter box, made once (they need a window).
    fn ensure_files_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.right_sidebar.files.focus.is_none() {
            self.right_sidebar.files.focus = Some(cx.focus_handle());
        }
        if self.right_sidebar.files.input.is_some() {
            return;
        }
        // Bare: the filter field draws its fill (part 4).
        let input = cx.new(|cx| {
            let mut input = NameInput::new(String::new(), window, cx);
            input.bare();
            input
        });
        let events = cx.subscribe_in(&input, window, |this, input, event, window, cx| {
            match event {
                NameInputEvent::Confirm(_) => this.files_open_selected(window, cx),
                // Esc while typing (not the box losing focus): back to the pane.
                NameInputEvent::Cancel => {
                    if input.read(cx).focus_handle(cx).is_focused(window) {
                        this.focus_active(window, cx);
                    }
                }
            }
        });
        let changes = cx.observe(&input, |this, input, cx| {
            let text = input.read(cx).text().to_string();
            this.files_query_changed(text, cx);
        });
        let files = &mut self.right_sidebar.files;
        files.input = Some(input);
        files._subscriptions = vec![events, changes];
    }

    /// The filter box's text changed: the selection stays if it still shows, else the first
    /// matching row.
    fn files_query_changed(&mut self, text: String, cx: &mut Context<Self>) {
        let files = &mut self.right_sidebar.files;
        if text == files.query {
            return;
        }
        files.query = text;
        if let Some(tree) = files.tree.as_mut() {
            let shown = tree
                .selected()
                .is_some_and(|s| tree.rows(&files.query).iter().any(|r| r.rel == s));
            if !shown {
                tree.select_next(&files.query);
            }
            files.reveal = Some(ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// The Files panel follows the focused pane's file tab (M11ac, `FilesPanel::follow`):
    /// called where the focused tab changes (`note_active`: a click, a key, a file opened, a
    /// tab closed) and where a new tree arrives, never inside a frame; the folders a reveal
    /// opened are listed off the UI thread.
    pub(crate) fn follow_active_file(&mut self, cx: &mut Context<Self>) {
        let path = self.focused_file_tab().map(|v| v.read(cx).path.clone());
        if let Some(list) = self.right_sidebar.files.follow(path.as_deref()) {
            self.files_list(list, cx);
            cx.notify();
        }
    }

    /// This frame's rows, and the selected one scrolled into view where asked (once it shows).
    fn update_file_rows(&mut self) {
        let files = &mut self.right_sidebar.files;
        let Some(tree) = files.tree.as_ref() else {
            files.rows = Rc::default();
            return;
        };
        // Built again only when the tree or the filter changed: not for a terminal's redraw.
        files.rows = files.cache.rows(tree, &files.query);
        let Some(strategy) = files.reveal else {
            return;
        };
        let at = tree.selected().and_then(|s| {
            files
                .rows
                .iter()
                .position(|r| r.more.is_none() && r.rel == s)
        });
        if let Some(at) = at {
            files.scroll.scroll_to_item(at, strategy);
            files.reveal = None;
        } else if !files.rows.is_empty() && tree.wanted().is_empty() {
            files.reveal = None; // it won't show
        }
    }

    /// Whether the followed terminal is an SSH one.
    pub(crate) fn followed_ssh(&self) -> bool {
        // An agent tab's folder is local.
        if self.right_sidebar.agent_folder.is_some() {
            return false;
        }
        let id = self.right_sidebar.followed;
        self.sessions
            .items()
            .iter()
            .any(|s| Some(s.id) == id && s.ssh.is_some())
    }

    /// Bring the Files panel up to date (only while the sidebar can be seen): a new terminal
    /// folder looks its root up (a new root re-roots the tree); otherwise, every 2 s (at once
    /// when asked: shown, another terminal), the open folders are listed again and the marks
    /// read. All of it off the UI thread; an SSH terminal's files aren't looked at.
    fn refresh_files(&mut self, cx: &mut Context<Self>) {
        let folder = self.right_sidebar_folder(cx);
        let files = &mut self.right_sidebar.files;
        // An SSH terminal, or none with a folder: no tree, so no key or click acts on the last
        // one's (its note shows instead).
        let Some((folder, false)) = folder else {
            if files.tree.is_some() || files.folder.is_some() {
                files.forget();
                files.folder = None;
                cx.notify();
            }
            return;
        };
        let now = Instant::now();
        if files.needs_root(&folder, now) {
            files.folder = Some(folder.clone());
            files.rooting = true;
            cx.spawn(async move |this, cx| {
                let asked = folder.clone();
                let found = cx
                    .background_executor()
                    .spawn(async move { find_root(&asked) })
                    .await;
                this.update(cx, |this, cx| {
                    let files = &mut this.right_sidebar.files;
                    // The terminal has moved on since: its own lookup is under way.
                    if files.folder.as_ref() != Some(&folder) {
                        return;
                    }
                    // No answer from git: un-rooted, asked again on a later tick.
                    let Some((root, in_repo, revealed)) = found else {
                        files.unanswered(Instant::now());
                        cx.notify();
                        return;
                    };
                    files.rooting = false;
                    files.rooted(root, in_repo, revealed);
                    files.refreshed = None;
                    // A file tab focused: the new tree shows it (M11ac).
                    this.follow_active_file(cx);
                    // Not while another panel shows: it refreshes when shown again.
                    if this.right_panel_works(Panel::Files, cx) {
                        this.refresh_files(cx);
                    }
                    cx.notify();
                })
                .ok();
            })
            .detach();
            return;
        }
        if files.rooting || files.refreshing || !due(files.refreshed, files.wait, now) {
            return;
        }
        let Some(tree) = files.tree.as_ref() else {
            return;
        };
        // While the root is folded away (no rows), its open folders are still listed and
        // marked: unfolding then shows a fresh tree at once, not one as stale as the fold.
        let (root, in_repo, folders) = (
            tree.root().to_path_buf(),
            files.in_repo,
            tree.open_folders(),
        );
        let mut last = files.last_ignored(&folders);
        files.refreshing = true;
        files.refreshed = Some(now);
        cx.spawn(async move |this, cx| {
            let at = root.clone();
            let (listings, marks) = cx
                .background_executor()
                .spawn(async move {
                    let git = in_repo.then(find_git).flatten();
                    let listings: Vec<_> = folders
                        .into_iter()
                        .map(|rel| {
                            let was = last.remove(&rel);
                            let listing = list_folder(git.as_deref(), &at, &rel, in_repo, was);
                            (rel, listing)
                        })
                        .collect();
                    // Outside a repo (or with no git): nothing to mark, an answer all the same.
                    let marks = match git {
                        Some(git) => git_status::status(&git, &at),
                        None => Some(HashMap::new()),
                    };
                    (listings, marks)
                })
                .await;
            this.update(cx, |this, cx| {
                let files = &mut this.right_sidebar.files;
                let before = files.tree.as_ref().map(FileTree::generation);
                if files.apply_refresh(&root, listings, marks)
                    && files.tree.as_ref().map(FileTree::generation) != before
                {
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// List folders `rels` of the tree (just opened), off the UI thread; one already being
    /// listed isn't asked for again.
    pub(crate) fn files_list(&mut self, rels: Vec<PathBuf>, cx: &mut Context<Self>) {
        let files = &mut self.right_sidebar.files;
        let Some(tree) = files.tree.as_ref() else {
            return;
        };
        let (root, in_repo) = (tree.root().to_path_buf(), files.in_repo);
        let rels: Vec<PathBuf> = rels
            .into_iter()
            .filter(|rel| files.listing.insert(rel.clone()))
            .collect();
        if rels.is_empty() {
            return;
        }
        let mut last = files.last_ignored(&rels);
        cx.spawn(async move |this, cx| {
            let at = root.clone();
            let listings: Vec<_> = cx
                .background_executor()
                .spawn(async move {
                    let git = in_repo.then(find_git).flatten();
                    rels.into_iter()
                        .map(|rel| {
                            let was = last.remove(&rel);
                            let listing = list_folder(git.as_deref(), &at, &rel, in_repo, was);
                            (rel, listing)
                        })
                        .collect()
                })
                .await;
            this.update(cx, |this, cx| {
                this.right_sidebar.files.listed(&root, listings);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// A key or click on the tree (`FilesPanel::act`): list the folders it opened, off the UI
    /// thread, or open a file in a tab in the focused pane (selected if that pane already has
    /// it).
    fn files_act(
        &mut self,
        key: impl FnOnce(&mut FileTree, &str) -> Option<Want>,
        preview: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.right_sidebar.files.tree.is_none() {
            return;
        }
        let (want, list) = self.right_sidebar.files.act(key);
        self.files_list(list, cx);
        if let Some(Want::Open(rel)) = want {
            let Some(root) = self.right_sidebar.files.tree.as_ref().map(|t| t.root()) else {
                return;
            };
            let path = root.join(rel);
            let mode = crate::layout_model::FileMode::Plain;
            // A single click previews it (M11t); Enter and a double click open it for good.
            if preview {
                self.preview_file_tab(path, mode, window, cx);
            } else {
                self.open_file_tab(path, mode, window, cx);
            }
        }
        self.right_sidebar.files.reveal = Some(ScrollStrategy::Nearest);
        cx.notify();
    }

    /// A tree key: move the selection, open or close, or open a file.
    fn files_key(
        &mut self,
        key: fn(&mut FileTree, &str) -> Option<Want>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.files_act(key, false, window, cx);
    }

    /// Return (in the tree or the filter box): open the selected file, or open or close the
    /// selected folder.
    fn files_open_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.files_key(|tree, query| tree.toggle_selected(query), window, cx);
    }

    /// A click on a row: it's selected; a folder opens or closes, a file opens in a tab.
    pub(crate) fn files_click(
        &mut self,
        rel: &Path,
        is_dir: bool,
        preview: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = |tree: &mut FileTree, _: &str| {
            tree.select(rel);
            if is_dir {
                tree.toggle(rel)
            } else {
                Some(Want::Open(rel.to_path_buf()))
            }
        };
        self.files_act(key, preview, window, cx);
    }

    /// A double-click on folder `rel`: the followed terminal `cd`s there, if it is a local
    /// one at an empty prompt (2026-11-10, your call). Nothing otherwise.
    fn files_cd(&mut self, rel: &Path, cx: &mut Context<Self>) {
        let Some(root) = self
            .right_sidebar
            .files
            .tree
            .as_ref()
            .map(|t| t.root().to_path_buf())
        else {
            return;
        };
        let Some(id) = self.right_sidebar.followed else {
            return;
        };
        let Some(session) = self.sessions.items().iter().find(|s| s.id == id) else {
            return;
        };
        if session.ssh.is_some() {
            return; // the tree is this Mac's; the terminal is elsewhere
        }
        let folder = root.join(rel);
        session.view.update(cx, |view, cx| view.cd_to(&folder, cx));
    }

    /// A click on the root header's name line: the root folds away (only the header shows) or
    /// comes back, remembered for the root.
    fn files_toggle_root(&mut self, cx: &mut Context<Self>) {
        let files = &mut self.right_sidebar.files;
        if let Some(tree) = files.tree.as_mut() {
            tree.set_root_collapsed(!tree.root_collapsed());
            files.reveal = Some(ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    /// The header's collapse all: every folder closes, the selection goes to its top-level
    /// folder; the filter stays.
    fn files_collapse_all(&mut self, cx: &mut Context<Self>) {
        let files = &mut self.right_sidebar.files;
        if let Some(tree) = files.tree.as_mut() {
            tree.collapse_all();
            files.reveal = Some(ScrollStrategy::Nearest);
            cx.notify();
        }
    }

    /// The root header (part 4, Files A, 42 pt): the root folder's name (14 pt semibold on the
    /// 12 pt edge; its whole path in its tooltip), a thin chevron after it (⌄, › while folded
    /// away) and, at the right, collapse all as an icon button. A click on the name folds the
    /// root away or brings it back.
    fn render_root_header(
        &self,
        tree: &FileTree,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let root = tree.root();
        let name = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.display().to_string());
        let full: SharedString = root.display().to_string().into();
        let collapse_all = header_button(
            "files-collapse-all",
            Glyph::CollapseAll,
            COLLAPSE_ALL_TIP,
            ui,
        )
        // Its press and click are its own, not the name's.
        .on_mouse_down(MouseButton::Left, |_: &MouseDownEvent, _, cx| {
            cx.stop_propagation()
        })
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            this.files_collapse_all(cx)
        }));
        // The folder's name and its chevron: one quiet button (the designer's redesign).
        let title = div()
            .id("files-root")
            .flex()
            .flex_shrink(1.0)
            .min_w(px(0.0))
            .items_center()
            .gap(px(4.0))
            .h(px(HEADER_BUTTON))
            .px(px(TITLE_PAD))
            .rounded(px(6.0))
            .hover(move |s| s.bg(hsla(ui.side_tab_hover)))
            .cursor_pointer()
            .tooltip(move |_, cx| -> AnyView { cx.new(|_| Tip(full.clone())).into() })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.files_toggle_root(cx)))
            .child(
                div()
                    .min_w(px(0.0))
                    .truncate()
                    .text_size(px(NAME))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(hsla(ui.text))
                    .child(name),
            )
            .child(thin_chevron(!tree.root_collapsed(), ui.text_dim));
        let (outer, card) = repo_card(HEADER);
        outer
            .child(
                card.pl(px(EDGE - TITLE_PAD))
                    .child(title)
                    .child(div().flex_1())
                    .child(collapse_all),
            )
            .into_any_element()
    }

    /// The Files panel under the strip: the root header, the filter box, then the tree
    /// (or what stands in for it: an SSH terminal's note, no folder, no match); with the root
    /// folded away, the header alone. It has its own focus, and the tree's keys (key context
    /// `FileTree`, the box included: ↑ ↓ move through the rows while typing).
    /// (`_width`: nothing here is cut to a measured width since part 4 took the path line away.)
    fn render_files_panel(&self, ui: UiColors, _width: f32, cx: &mut Context<Self>) -> AnyElement {
        let files = &self.right_sidebar.files;
        let note = |text: &'static str| note(&ui, text);
        let ssh = self.followed_ssh();
        let tree = files.tree.as_ref().filter(|_| !ssh);
        let folded = tree.is_some_and(FileTree::root_collapsed);
        let header = tree.map(|tree| self.render_root_header(tree, ui, cx));
        let body = if ssh {
            Some(note(SSH_NOTE))
        } else if folded {
            None
        } else if files.tree.is_none() {
            // Nothing to look at; else its tree is on its way.
            self.right_sidebar_folder(cx)
                .is_none()
                .then(|| note(NO_FOLDER))
        } else if files.rows.is_empty() && !files.query.trim().is_empty() {
            Some(note(NO_MATCH))
        } else {
            // Batch 3, chore 7: the New box is a row of its own under its folder.
            let extra = usize::from(matches!(
                files.edit.as_ref().map(|e| &e.kind),
                Some(crate::files_menu::EditKind::New { .. })
            ));
            let list = uniform_list(
                "file-rows",
                files.rows.len() + extra,
                cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
                    let inks = RowInks::of(&cx.global::<Appearance>().theme);
                    this.file_rows(range, &inks, cx)
                }),
            )
            .track_scroll(&files.scroll)
            .pt(px(LIST_TOP))
            .size_full();
            Some(list.into_any_element())
        };
        let filter = files
            .input
            .clone()
            .filter(|_| !ssh && files.tree.is_some() && !folded)
            .map(|input| {
                let empty = input.read(cx).text().is_empty();
                let focus_box = input.clone();
                // Part 4: a borderless field filled one step darker than the panel (`raised`,
                // M11al §6.5), a search icon, then the box (bare: the field is its edge).
                let field = div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .h(px(FILTER))
                    .w_full()
                    .px(px(FILTER_PAD))
                    .rounded(px(FILTER_RADIUS))
                    .bg(hsla(ui.side_field))
                    .child(tab_bar::footer_glyph(
                        Glyph::Search,
                        ui.text_dim,
                        FILTER_ICON,
                    ))
                    .child(
                        div()
                            .relative()
                            .flex()
                            .flex_1()
                            .min_w(px(0.0))
                            .text_size(px(FILTER_TEXT))
                            .text_color(hsla(ui.text))
                            .child(input)
                            .when(empty, |field| {
                                field.child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        // Clear of the caret at the start (its
                                        // width and 1 pt).
                                        .left(px(crate::cursor_look::PLACEHOLDER_IN))
                                        .text_color(hsla(ui.text_dim))
                                        .child(FILTER_PLACEHOLDER),
                                )
                            }),
                    );
                div()
                    .flex_none()
                    .h(px(FILTER_BAND))
                    .px(px(FILTER_SIDE))
                    .pb(px(FILTER_BELOW))
                    // The box keeps its clicks from reaching whatever holds it, so it takes the
                    // keyboard here, before they arrive.
                    .capture_any_mouse_down(move |_, window, cx| {
                        let focus = focus_box.read(cx).focus_handle(cx);
                        focus.focus(window, cx);
                    })
                    .child(field)
            });
        let panel = div()
            .id("files-panel")
            .key_context("FileTree")
            .flex()
            .flex_col()
            .flex_1()
            .min_h(px(0.0))
            .w_full()
            .on_action(cx.listener(|this, _: &SelectPrev, window, cx| {
                this.files_key(
                    |tree, query| {
                        tree.select_prev(query);
                        None
                    },
                    window,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &SelectNext, window, cx| {
                this.files_key(
                    |tree, query| {
                        tree.select_next(query);
                        None
                    },
                    window,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &ExpandSelected, window, cx| {
                this.files_key(|tree, query| tree.expand_selected(query), window, cx)
            }))
            .on_action(cx.listener(|this, _: &CollapseSelected, window, cx| {
                this.files_key(
                    |tree, query| {
                        tree.collapse_selected(query);
                        None
                    },
                    window,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &OpenSelected, window, cx| {
                this.files_open_selected(window, cx)
            }))
            .on_action(
                cx.listener(|this, _: &BackToPane, window, cx| this.focus_active(window, cx)),
            )
            // Batch 3, chore 7: the menu's keys, on the selected row.
            .on_action(cx.listener(|this, _: &CopyPath, window, cx| {
                this.files_key_action(crate::context_menu::MenuAction::CopyPath, window, cx)
            }))
            .on_action(cx.listener(|this, _: &CopyRelativePath, window, cx| {
                this.files_key_action(
                    crate::context_menu::MenuAction::CopyRelativePath,
                    window,
                    cx,
                )
            }))
            .on_action(cx.listener(|this, _: &TrashSelected, window, cx| {
                this.files_key_action(crate::context_menu::MenuAction::Trash, window, cx)
            }))
            .on_action(cx.listener(|this, _: &PutBack, _, cx| this.put_back_trashed(cx)))
            .on_action(
                cx.listener(|this, _: &crate::workspace_menu::ShowMenu, window, cx| {
                    this.files_show_menu(window, cx)
                }),
            )
            .children(header)
            .children(filter)
            .child(div().flex_1().min_h(px(0.0)).w_full().children(body));
        match &files.focus {
            Some(focus) => panel.track_focus(focus).into_any_element(),
            None => panel.into_any_element(),
        }
    }

    /// The Files list's rows `range` (batch 3, chore 7: with the New box's row under its
    /// folder, and the Rename box in its row).
    fn file_rows(
        &self,
        range: std::ops::Range<usize>,
        inks: &RowInks,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        use crate::files_menu::EditKind;
        let files = &self.right_sidebar.files;
        let selected = files.tree.as_ref().and_then(|t| t.selected());
        let root = files.tree.as_ref().map(|t| t.root().to_path_buf());
        let edit = files.edit.as_ref();
        let new_at = edit.and_then(|e| match &e.kind {
            EditKind::New { parent, is_dir } => {
                let at = crate::files_menu::new_row_at(&files.rows, parent);
                let depth = match at.checked_sub(1).and_then(|i| files.rows.get(i)) {
                    Some(r) if !parent.as_os_str().is_empty() => r.depth + 1,
                    _ => 0,
                };
                Some((at, depth, *is_dir, e))
            }
            EditKind::Rename { .. } => None,
        });
        let renaming = edit.and_then(|e| match &e.kind {
            EditKind::Rename { rel, .. } => Some((rel.as_path(), (&e.input, e.problem.as_deref()))),
            EditKind::New { .. } => None,
        });
        let mut out = Vec::new();
        for i in range {
            let row_i = match new_at {
                Some((at, depth, is_dir, e)) if i == at => {
                    out.push(new_entry_row(
                        depth,
                        is_dir,
                        (&e.input, e.problem.as_deref()),
                        &inks.ui,
                        cx,
                    ));
                    continue;
                }
                Some((at, ..)) if i > at => i - 1,
                _ => i,
            };
            let Some(row) = files.rows.get(row_i) else {
                continue;
            };
            let rename = renaming
                .filter(|(rel, _)| row.more.is_none() && row.rel == *rel)
                .map(|(_, b)| b);
            out.push(file_row(
                row_i,
                row,
                selected,
                rename,
                root.as_deref(),
                inks,
                cx,
            ));
        }
        out
    }

    /// The 6 pt grab strip centred on the hairline left of the right sidebar, the card's full
    /// height (M11al §6.7, as a split's): drag it to resize the sidebar. A 2 px accent line shows
    /// in its middle on hover and while dragging; while dragging, the whole window follows the
    /// mouse until release (as the left sidebar's edge does).
    fn render_right_resize_edge(&self, ui: UiColors, cx: &mut Context<Self>) -> AnyElement {
        let resizing = self.right_sidebar.resizing;
        let this = cx.entity().downgrade();
        let follow = canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                if !resizing {
                    return;
                }
                // Window-wide, not tied to the strip, so a fast move off it keeps resizing.
                let moved = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let window_width = f32::from(window.viewport_size().width);
                    moved
                        .update(cx, |this, cx| {
                            // Released where no mouse-up reached us (e.g. outside the window).
                            if event.dragging() {
                                let x = f32::from(event.position.x);
                                this.resize_right_sidebar(window_width, x, cx)
                            } else {
                                this.end_right_resize(cx)
                            }
                        })
                        .ok();
                });
                let released = this.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        released
                            .update(cx, |this, cx| this.end_right_resize(cx))
                            .ok();
                    }
                });
            },
        )
        .absolute()
        .size_0();
        div()
            .id("right-sidebar-resize")
            .group("right-sidebar-edge")
            .absolute()
            .top_0()
            .bottom_0()
            .left(px((HAIRLINE - panes::GRAB) / 2.0))
            .w(px(panes::GRAB))
            .cursor_col_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation(); // not a click in the sidebar
                    this.right_sidebar.resizing = true;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(panes::accent_offset(panes::GRAB)))
                    .w(px(DIVIDER_ACTIVE))
                    .bg(crate::panes::resize_line(&ui))
                    .when(!resizing, |line| {
                        line.invisible()
                            .group_hover("right-sidebar-edge", |style| style.visible())
                    }),
            )
            .child(follow)
            .into_any_element()
    }

    /// The right sidebar's left edge follows the mouse (it ends at the window's right).
    pub(crate) fn resize_right_sidebar(
        &mut self,
        window_width: f32,
        x: f32,
        cx: &mut Context<Self>,
    ) {
        let width = width_for_edge(window_width, x);
        if width != self.right_sidebar.width {
            self.right_sidebar.width = width;
            cx.notify();
        }
    }

    fn end_right_resize(&mut self, cx: &mut Context<Self>) {
        if std::mem::take(&mut self.right_sidebar.resizing) {
            self.save(); // once per drag, not on every move
            cx.notify();
        }
    }
}

#[cfg(test)]
#[path = "right_sidebar_tests.rs"]
mod tests;
