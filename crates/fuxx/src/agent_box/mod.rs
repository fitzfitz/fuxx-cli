//! The agent box (M11ak): the chips under an agent tab's conversation that choose its model,
//! effort, mode and folder. This file holds the pure part: what a choice is (`Change`), when it
//! reaches the agent (`step_for`), the line a restart leaves (`switched_notice`) and what the
//! chips say (`chip_model_label`, `model_chip_text`, `mode_chip_text`, `usage_line`); and the
//! box's drawing and its menus (the folder picker: Task 6). The tab (`agent_tab.rs`) carries a
//! choice out.

use fuxx_ui::components::list;
use fuxx_ui::theme::ActiveTheme;
use fuxx_workspace::drag::{PathDrag, PathDrop};
use std::path::{Path, PathBuf};

use gpui::{
    Anchor, AnimationExt, AnyElement, App, ClickEvent, Context, Div, Entity, Focusable,
    MouseButton, MouseDownEvent, SharedString, Stateful, Subscription, Window, div, point,
    prelude::*, px,
};

use crate::agent_catalog::{Catalogs, Lookup};
use crate::agent_tab::{AgentTab, AgentTabEvent, Colors, chip, tab_pills::tab_query};
use crate::folder_picker::{
    FolderChecks, KnownFolders, NEW_PROJECT, NO_PROJECT, PickerRow, THIS_COMPUTER,
    computer_folders, folder_row, picker_rows, still_at,
};
use crate::palette_items::FileHit;
pub use crate::shared_commands::{SlashRow, slash_rows};
use fuxx_agent::providers::{
    AgentCommand, Applies, Catalog, ChangeKind, CommandKind, LimitState, ModeChoice, ModelChoice,
    Provider, RateLimit, Reset, Start, UsageGroup, UsageLimit,
};
use fuxx_text::fuzzy::fuzzy;
use fuxx_ui::components::name_input::{NameInput, NameInputEvent};
use fuxx_ui::components::pick_rows::name_cell;
use fuxx_ui::theme::UiColors;
use fuxx_ui::theme::hsla;
use fuxx_ui::theme::tokens::text;
use fuxx_ui::typeface::Typeface;

/// The box's sizes, named here so the UI uplift (M11al) restyles them in one place.
/// The room around the box: at its sides, above the folder row, under the box.
/// (`pub(crate)`: the conversation above keeps the same side room.)
pub(crate) const AREA_X: f32 = 28.0;
const AREA_TOP: f32 = 8.0;
pub(crate) const AREA_BOTTOM: f32 = 20.0;
/// The box (the folder tab's inner box since the chores: its corners are 12): its inner room,
/// the gap between its rows (attachments, text, chips).
const BOX_X: f32 = 14.0;
const BOX_Y: f32 = 12.0;
const BOX_GAP: f32 = 10.0;
/// A chip's height.
const CHIP_H: f32 = 28.0;
/// A box control's icon (`+`, the gauge) and a control pill's room round its words: with no
/// fill at rest, the room is the gap you see (6 + 6 between neighbours).
const CONTROL_ICON: f32 = 16.0;
const PILL_ROOM: f32 = 6.0;
/// The box's controls' room from its sides and bottom (the designer's details).
const CONTROL_INSET: f32 = 3.0;
/// The send circle in the box's bottom-right notch (the designer's details): its size, its
/// inset from the outer box's inside edges, the notch's square (the circle, 3 around it), the
/// joints' radius, the outer box's bottom corners.
const SEND: f32 = 34.0;
/// As the inner box's gap (`folder_tab::OUTER_INSET`), so the curves stay concentric.
const SEND_INSET: f32 = fuxx_ui::components::folder_tab::OUTER_INSET;
/// The cut's distance round the circle (your words: "add gap between chatbox with button"; the
/// designer: 6, twice the box's 3 pt step).
/// 8 since your note (2026-11-22, "add more" round the circle).
const NOTCH_GAP: f32 = 8.0;
/// The room right of the bottom row's last pill, from the box's inside: it ends 8 before the cut
/// round the circle (the circle flush with the box's corner, chore 33).
const MODE_ROOM: f32 = SEND + NOTCH_GAP + 8. - CONTROL_INSET;
/// The inner box's corners where it meets the cut: 14, as round as your reference's
/// (2026-11-22: one smooth wave round the button). The cut is one shape under the box's text
/// (`notch`), so a round joint covers nothing.
const JOINT: f32 = 14.0;
/// Round the circle with the same centre (your words: "add more radius on the right bottom chat
/// box so the radius rounded and the button circle match"): its radius and the inset round it
/// (the outer box's 1 pt edge is drawn over its padding, so it adds nothing: chore 33).
const OUTER_BOTTOM_RADIUS: f32 = SEND / 2.0 + SEND_INSET;
/// More room between the clock and the gauge (chore 33, measured): their round glyphs fill their
/// boxes, so their ink met 2 pt closer than the rest of the row's.
const CLOCK_GAUGE_GAP: f32 = 2.0;
/// The `+` and send buttons' side.
const BUTTON: f32 = 28.0;
/// A menu: its width, and the gap between it and the chip it opens up from.
const MENU_WIDTH: f32 = 260.0;
/// The folder picker's width: room for a folder's name over its place (the 2026-11-25 chores).
const PICKER_WIDTH: f32 = 320.0;
const MENU_GAP: f32 = 4.0;
/// How far from the window's edges a menu keeps.
const MENU_EDGE: f32 = 8.0;
/// A menu row's height and corners; the most a menu's list grows before it scrolls.
const ROW_H: f32 = 32.0;
/// The turn ledger's popover's width (the agent activity chore).
pub(crate) const LEDGER_MENU_WIDTH: f32 = 320.0;
const ROW_RADIUS: f32 = 8.0;
const MENU_LIST_MAX: f32 = 360.0;
/// The `/` list's tallest height (it scrolls) and the width its names have before their lines.
const SLASH_MAX_H: f32 = 340.0;
const SLASH_NAME_W: f32 = 180.0;
/// The id of This Computer's rows, beside the picker.
const COMPUTER_ROWS: &str = "box-computer";

/// The folder picker's words (§2), and the choice it asks after the first message.
const SEARCH: &str = "Search projects";
pub const NEW_CONVERSATION: &str = "New conversation";

/// The model menu's words (§4).
const MODEL_HEADING: &str = "Model";
/// The mode menu's heading (§6).
const MODE_HEADING: &str = "Mode";
pub const LOADING: &str = "Loading\u{2026}";
/// The `/` list's group headings, and its notes.
pub const SLASH_LIST_FAILED: &str = "Couldn't read the list";
/// The `@` list's group headings, and the most agents or skills it shows of each.
pub const AT_HEADINGS: [&str; 4] = ["Files", "Agents", "Skills", "Tabs"];
pub const AT_NAMED_LIMIT: usize = 5;
pub const SLASH_NONE: &str = "No command matches";
pub const MODEL_LIST_FAILED: &str = "Couldn't read the model list";
pub const DEFAULT_LIST: &str = "(default list)";
pub const NEXT_CONVERSATION_NOTE: &str = "applies to a new conversation";
/// The id of the effort list's rows, beside the model menu, and the width of its panel.
const EFFORT_ROWS: &str = "box-effort";
const EFFORT_WIDTH: f32 = 128.0;
/// The model menu (the lead designer's second pass, 2026-11-22, "one list, one light"): its
/// width, its list's tallest (12 rows; it scrolls), its rows' height and corners, the check
/// column and the chevron's; how long a pointer rests on another row before its efforts swap
/// in while some are open.
const MODEL_MENU_WIDTH: f32 = 240.0;
const MODEL_LIST_MAX: f32 = 312.0;
const MODEL_ROW_H: f32 = 26.0;
const MODEL_ROW_RADIUS: f32 = 6.0;
const CHECK_COL: f32 = 16.0;
const CHEVRON_COL: f32 = 12.0;
pub(crate) const EFFORT_SWITCH_DELAY: std::time::Duration = std::time::Duration::from_millis(150);
/// The usage view's width.
pub(crate) const USAGE_WIDTH: f32 = 300.0;
/// The clock's cost and context panel.
const CLOCK_WIDTH: f32 = 280.0;

/// How far left of its button a panel `width` wide starts so its middle sits over the button's
/// middle (`anchor` wide): the clock's panel (the 2026-11-25 chores: "in the middle").
pub(crate) fn centred_dx(anchor: f32, width: f32) -> f32 {
    (anchor - width) / 2.
}
/// The plan tab's popover's width.
/// The least room between the folder tab's step and the plan tab.
const PLAN_TAB_GAP: f32 = 8.0;
pub(crate) const PLAN_WIDTH: f32 = 340.0;
/// The usage view's tallest; it scrolls past it.
pub(crate) const USAGE_MAX_H: f32 = 480.0;
/// The mode menu's width (its rows carry a description).
const MODE_MENU_WIDTH: f32 = 300.0;

/// The warning dot on the clock and the gauge, and the ring round it (chore 33).
const LIMIT_DOT: f32 = 6.0;
const BADGE_RING: f32 = 2.0;
const SEND_GLYPH: &str = "\u{27a4}";
/// The send circle while a question waits (batch 3, chore 8; the lead designer): a check (Enter
/// answers, it doesn't send), its words in the tooltip.
pub(crate) const ANSWER_GLYPH: &str = "\u{2713}";
/// The lanes chore: the relay's send while an image waits, and the closing bar's notch.
pub(crate) const RELAY_IMAGES_TIP: &str = "Images can't be passed on: send them to Main";
pub(crate) const BACK_TIP: &str = "Back to Main (\u{23ce})";
pub(crate) const ANSWER_TIP: &str = "Answer with what you typed (\u{23ce})";
pub(crate) const ANSWER_EMPTY_TIP: &str = "Type an answer, or pick one above";

/// Where each part of the box was laid out, by name (scenes read it: `shot_part`).
#[cfg(feature = "ui-shots")]
pub type Parts = std::rc::Rc<
    std::cell::RefCell<std::collections::HashMap<&'static str, gpui::Bounds<gpui::Pixels>>>,
>;

/// Where each row of the open menu was laid out, by its words (scenes click them).
#[cfg(feature = "ui-shots")]
pub type MenuRows =
    std::rc::Rc<std::cell::RefCell<std::collections::HashMap<String, gpui::Bounds<gpui::Pixels>>>>;

/// The folder picker while it is open: its search box, the rows for what is typed in it, and
/// This Computer's folders beside it while that is open (with whether the agent's own list is
/// still being read).
pub(crate) struct FolderPicker {
    search: Entity<NameInput>,
    rows: Vec<PickerRow>,
    computer: Option<(Vec<PickerRow>, bool)>,
    /// The search the rows are for: another one starts from the top.
    query: String,
    /// The row ↑/↓ moved to (the 2026-11-25 chores); none: ↵ takes the first folder.
    selected: Option<usize>,
    /// The folders' own scroll: ↑/↓ keep the lit one in sight.
    scroll: gpui::ScrollHandle,
    /// Which of the folders it may list are there (checked off the UI thread), and the check
    /// running (it ends with the picker).
    checks: FolderChecks,
    _check: Option<gpui::Task<()>>,
    _subscriptions: Vec<Subscription>,
}

/// The attach menu's rows.
pub const FILE_ROW: &str = "File\u{2026}";
pub const IMAGE_ROW: &str = "Image\u{2026}";

/// The box's text while nothing is being asked (§1).
pub const PLACEHOLDER: &str = "Ask anything, @ to mention, / for actions";

/// A menu of the box, open over its chip: the folder picker (and, after it, Move this
/// conversation or a new one), the model menu (with one model's efforts, or View Usage, open
/// beside it), the mode menu, and `+`'s attach menu. One is open at a time.
#[derive(Clone, Debug, PartialEq)]
pub enum BoxMenu {
    Folder,
    Model {
        efforts_of: Option<usize>,
    },
    /// The usage panel, over its own button beside the model pill (your word, 2026-11-21).
    Usage,
    /// The cost and context panel, over the clock between the model pill and the gauge (the
    /// 2026-11-24 chores).
    Clock,
    /// The plan's tasks, over the burger tab at the folder-tab row's right (the 2026-11-24
    /// chores).
    Plan,
    /// The background shells, over their tab beside the plan tab (chore 16).
    Shells,
    /// The subagents, over their tab beside the shells tab (chore 19).
    Subagents,
    Mode,
    Attach,
    /// The turn ledger's popover, over the status pill (the agent activity chore).
    Ledger,
}

/// What the box's chips and the top line say, as drawn (scenes read it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoxTexts {
    pub folder: String,
    /// The branch chip, when the folder is in a repo.
    pub branch: Option<String>,
    pub model: String,
    pub mode: Option<String>,
    /// `➤`, or the Stop button's label in its place.
    pub send: String,
    /// The top line's cost and context.
    pub usage: Option<String>,
    /// The warning dot on the model chip: a limit is close or reached.
    pub limit_warning: bool,
}

/// The catalog model (its place) and effort level that `start`'s flags name: a model whose id,
/// or one of whose efforts' `model_id`, is `model_flag` (agy's ids carry the effort).
pub fn choice_of(
    catalog: &Catalog,
    model_flag: &str,
    effort_flag: Option<&str>,
) -> Option<(usize, Option<String>)> {
    if let Some(at) = catalog.models.iter().position(|m| m.id == model_flag) {
        return Some((at, effort_flag.map(String::from)));
    }
    catalog.models.iter().enumerate().find_map(|(at, m)| {
        m.efforts
            .iter()
            .find(|e| e.model_id.as_deref() == Some(model_flag))
            .map(|e| (at, Some(e.level.clone())))
    })
}

/// The model chip's name: the chosen model's label (`choice_of`); else the catalog model the
/// agent reports running (its `resolves_to`, or its id), one that names a model rather than
/// the agent's default; else the provider's name for the reported model; else `Model`.
pub fn chip_model_label(
    catalog: Option<&Catalog>,
    start: &Start,
    reported: Option<&str>,
    provider: &dyn Provider,
) -> String {
    let chosen = catalog
        .zip(start.model.as_deref())
        .and_then(|(catalog, flag)| {
            choice_of(catalog, flag, start.effort.as_deref()).map(|(at, _)| &catalog.models[at])
        });
    if let Some(model) = chosen {
        return model.label.clone();
    }
    let Some(reported) = reported else {
        return "Model".into();
    };
    let running = catalog.and_then(|catalog| {
        let names = |m: &&fuxx_agent::providers::ModelChoice| {
            m.resolves_to.as_deref().unwrap_or(&m.id) == reported || m.id == reported
        };
        let mut matches = catalog.models.iter().filter(names);
        let first = matches.clone().next();
        matches
            .find(|m| !provider.stands_for_default(&m.id))
            .or(first)
    });
    match running {
        Some(model) => model.label.clone(),
        None => provider.model_label(reported),
    }
}

/// An effort level as the chip says it: `high` → `High`, `xhigh` → `XHigh`.
pub fn effort_word(level: &str) -> String {
    match level.strip_prefix('x') {
        Some(rest) if !rest.is_empty() => format!("X{}", effort_word(rest)),
        _ => {
            let mut chars = level.chars();
            match chars.next() {
                Some(c) => c.to_uppercase().chain(chars).collect(),
                None => String::new(),
            }
        }
    }
}

/// The model chip: `<label>  <Effort> ▾`, or `<label> ▾` with no effort known.
pub fn model_chip_text(label: &str, effort: Option<&str>) -> String {
    match effort {
        Some(level) => format!("{label}  {}", effort_word(level)),
        None => label.to_string(),
    }
}

/// The effort the chip shows: the one `start`'s model flag carries (agy), else its effort flag.
pub fn chip_effort(catalog: Option<&Catalog>, start: &Start) -> Option<String> {
    let carried = catalog
        .zip(start.model.as_deref())
        .and_then(|(catalog, flag)| choice_of(catalog, flag, None))
        .and_then(|(_, effort)| effort);
    carried.or_else(|| start.effort.clone())
}

/// The mode in force: the chosen one, else the one the agent reports, else the provider's default.
pub fn current_mode<'a>(
    chosen: Option<&'a str>,
    reported: Option<&'a str>,
    default: Option<&'a str>,
) -> Option<&'a str> {
    chosen.or(reported).or(default)
}

/// The mode ⇧Tab moves to: the one after `current` in `modes`, wrapping to the first; the
/// first when none is known or `current` isn't one of them; None when there are no modes.
pub fn next_mode(modes: &[ModeChoice], current: Option<&str>) -> Option<&'static str> {
    let at = modes.iter().position(|m| Some(m.id) == current);
    let next = list::step(at, modes.len(), 1, &list::WRAP)?;
    modes.get(next).map(|m| m.id)
}

/// The mode chip: `🛡 <label> ▾` for the chosen mode, else the one the agent reports, else the
/// provider's default (an id not in `modes` as it is); None when the provider has no modes or
/// none is known.
pub fn mode_chip_text(
    modes: &[ModeChoice],
    chosen: Option<&str>,
    reported: Option<&str>,
    default: Option<&str>,
) -> Option<String> {
    if modes.is_empty() {
        return None;
    }
    let id = current_mode(chosen, reported, default)?;
    let label = modes.iter().find(|m| m.id == id).map_or(id, |m| m.label);
    Some(label.to_string())
}

/// The mode pill's and the mode menu's icon for mode `id` (the designer's details): shield to
/// ask before edits, a pen to accept them, a checklist to plan, a bolt for auto; else the shield.
pub fn mode_icon(id: &str) -> fuxx_ui::icons::Icon {
    use fuxx_ui::icons::Icon;
    match id {
        "acceptEdits" => Icon::FilePen,
        "plan" => Icon::ListChecks,
        "auto" => Icon::Zap,
        _ => Icon::Shield,
    }
}

/// The folder pill's words: the folder's name (the app's folder icon draws beside it; before
/// the first message it opens the picker).
pub fn folder_chip_text(folder: &Path) -> String {
    folder
        .file_name()
        .map_or_else(|| folder.to_string_lossy(), |n| n.to_string_lossy())
        .into_owned()
}

/// The branch pill's words: the branch (the app's branch icon beside it; it opens the branch
/// switcher on the folder).
pub fn branch_chip_text(branch: &str) -> String {
    branch.to_string()
}

/// Whether the folder can still change: an agent to start there, and nothing said yet (your
/// words: "when we already make a prompt, disabled the change project/folder").
pub fn folder_changeable(has_agent: bool, spoken: bool) -> bool {
    has_agent && !spoken
}

/// What the pane's top line says after the status: `$0.21 · context 18%`, either part alone,
/// or nothing.
pub fn usage_line(cost_usd: Option<f64>, context_pct: Option<u8>) -> Option<String> {
    let parts: Vec<String> = [
        cost_usd.map(|usd| format!("${usd:.2}")),
        context_pct.map(|p| format!("context {p}%")),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!parts.is_empty()).then(|| parts.join(" \u{b7} "))
}

/// What the View Usage panel says while a reading is made, when one failed, and when the agent
/// has none.
pub const CHECKING: &str = "Checking\u{2026}";
pub const USAGE_FAILED: &str = "Couldn't read usage";

/// `Usage isn't available for Claude`.
pub fn usage_unavailable(label: &str) -> String {
    format!("Usage isn't available for {label}")
}

/// `Resets in 3d 16h`, `Resets in 2h 5m`, `Resets in 59m`, `Resets now`: the time left, to the
/// minute (cut, never rounded up, but at least `1m` while any is left), with the day and hour
/// parts only when they are not nil (`1d`, `1h`).
pub fn resets_in(secs: i64) -> String {
    if secs <= 0 {
        return "Resets now".into();
    }
    let (days, hours, mins) = (secs / 86_400, secs % 86_400 / 3600, secs % 3600 / 60);
    let words = if days > 0 {
        match hours {
            0 => format!("{days}d"),
            h => format!("{days}d {h}h"),
        }
    } else if hours > 0 {
        match mins {
            0 => format!("{hours}h"),
            m => format!("{hours}h {m}m"),
        }
    } else {
        format!("{}m", mins.max(1))
    };
    format!("Resets in {words}")
}

/// A limit's reset line at `now_unix`: a moment counts down (`resets_in`); the agent's own words
/// (Claude's `Nov 17 at 8:10pm`) stay its words.
pub fn reset_text(reset: &Reset, now_unix: i64) -> String {
    match reset {
        Reset::At(at) => resets_in(at - now_unix),
        Reset::Words(words) => format!("Resets {words}"),
    }
}

/// What the agent said of a limit that is close or reached (`Fine`: nothing), the time of day
/// (24-hour) at `utc_offset` seconds east of UTC.
pub fn limit_line(limit: &RateLimit, utc_offset: i64) -> Option<String> {
    match limit.state {
        LimitState::Fine => None,
        LimitState::Close => Some("Close to limit".into()),
        LimitState::Reached => Some(match limit.resets_at {
            Some(at) => format!(
                "Limit reached \u{b7} resets {}",
                fuxx_base::clock::clock_hm(at, utc_offset)
            ),
            None => "Limit reached".into(),
        }),
    }
}

/// Whether the model chip carries the warning dot: any limit the agent said is close or reached
/// (and has not reset since).
/// A limit the agent said is close or reached counts until its reset moment has passed.
pub fn limits_warn(limits: &[RateLimit], now_unix: i64) -> bool {
    limits.iter().any(|l| is_live(l, now_unix))
}

/// Whether the agent's word on `limit` still stands: close or reached, and its reset (if it
/// said one) not yet come.
fn is_live(limit: &RateLimit, now_unix: i64) -> bool {
    limit.state != LimitState::Fine && limit.resets_at.is_none_or(|at| at > now_unix)
}

/// One line of the View Usage panel, top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub enum UsageRow {
    /// A group's name (agy names its groups; Claude's lines have none).
    Heading(String),
    /// A limit: how much is left (none: the agent only said it is close or reached), when it
    /// resets, and what the agent said of its state.
    Limit {
        name: String,
        used_pct: Option<u8>,
        resets: Option<String>,
        note: Option<String>,
    },
    /// A line fuxx couldn't read, as the agent wrote it.
    Text(String),
    /// Checking, failed, or not available.
    Quiet(String),
}

/// A "Top …" line of the agent's usage text (`Top skills: a 8%, b 3%, …`) as its title and its
/// first three items, each a name and its percentage; none for any other line.
pub fn top_list(text: &str) -> Option<(String, Vec<(String, String)>)> {
    let (title, rest) = text.split_once(':')?;
    if !title.starts_with("Top ") {
        return None;
    }
    let items: Vec<(String, String)> = rest
        .split(", ")
        .filter_map(|item| {
            let (name, pct) = item.trim().rsplit_once(' ')?;
            pct.ends_with('%')
                .then(|| (name.trim().to_string(), pct.to_string()))
        })
        .take(3)
        .collect();
    (!items.is_empty()).then(|| (title.trim().to_string(), items))
}

/// The View Usage panel's lines (§5). `found` is the reading (none: not asked yet, as loading);
/// `limits` what the agent said of its limits while it ran, shown under the limit of that name,
/// or on their own when the reading has none of that name (or none was read).
pub fn usage_rows(
    found: Option<&Lookup<Vec<UsageGroup>>>,
    limits: &[RateLimit],
    available: Option<&str>,
    now_unix: i64,
    utc_offset: i64,
) -> Vec<UsageRow> {
    let said = |name: &str| limits.iter().find(|l| l.limit == name);
    // The agent's moment, while it is still ahead (a Fine limit's old one is not a reset).
    let ahead = |l: &RateLimit| l.resets_at.filter(|at| *at > now_unix);
    let mut rows = Vec::new();
    let mut shown: Vec<&str> = Vec::new();
    match (available, found) {
        (Some(label), _) => rows.push(UsageRow::Quiet(usage_unavailable(label))),
        (None, None | Some(Lookup::Loading)) => rows.push(UsageRow::Quiet(CHECKING.into())),
        (None, Some(Lookup::Failed(_))) => rows.push(UsageRow::Quiet(USAGE_FAILED.into())),
        (None, Some(Lookup::Ready(groups))) => {
            for group in groups {
                if !group.name.is_empty() {
                    rows.push(UsageRow::Heading(group.name.clone()));
                }
                for limit in &group.limits {
                    // Claude's "Top skills / subagents / plugins …" lists: not limits; left out
                    // (your words, 2026-11-22: "i dont need that").
                    if matches!(limit, UsageLimit::Text(text) if top_list(text).is_some()) {
                        continue;
                    }
                    rows.push(match limit {
                        UsageLimit::Text(text) => UsageRow::Text(text.clone()),
                        UsageLimit::Read {
                            name,
                            left_pct,
                            resets,
                        } => {
                            let told = said(name).filter(|l| is_live(l, now_unix));
                            shown.push(name);
                            let resets = match resets {
                                Some(reset) => Some(reset_text(reset, now_unix)),
                                None => told.and_then(ahead).map(|at| resets_in(at - now_unix)),
                            };
                            UsageRow::Limit {
                                name: name.clone(),
                                used_pct: Some(100 - (*left_pct).min(100)),
                                resets,
                                note: told.and_then(|l| limit_line(l, utc_offset)),
                            }
                        }
                    });
                }
            }
            if rows.is_empty() {
                rows.push(UsageRow::Quiet(USAGE_FAILED.into()));
            }
        }
    }
    for limit in limits
        .iter()
        .filter(|l| !shown.contains(&l.limit.as_str()) && is_live(l, now_unix))
    {
        if let Some(note) = limit_line(limit, utc_offset) {
            rows.push(UsageRow::Limit {
                name: limit.limit.clone(),
                used_pct: None,
                resets: ahead(limit).map(|at| resets_in(at - now_unix)),
                note: Some(note),
            });
        }
    }
    rows
}

/// One row of the model menu, top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub enum ModelRow {
    Heading,
    Model {
        ix: usize,
        label: String,
        effort: Option<String>,
        current: bool,
        has_efforts: bool,
        /// It wasn't listed before (M11bk).
        new: bool,
    },
    Note(&'static str),
    NewConversation,
}

/// The model menu's rows (§4): the heading, then the models (or `Loading…`, or that the list
/// couldn't be read, or the `(default list)` note), a New conversation row when the provider
/// takes a model only in a new conversation, a divider and View Usage. The chosen model (by
/// `choice_of`, from `start`'s flags) is current and shows its effort; those in `news` (ids) are new.
pub fn model_rows(
    catalog: &Lookup<Catalog>,
    start: &Start,
    applies: Applies,
    news: &[String],
) -> Vec<ModelRow> {
    let next = applies == Applies::NextConversation;
    let mut rows = vec![ModelRow::Heading];
    if next {
        rows.push(ModelRow::Note(NEXT_CONVERSATION_NOTE));
    }
    match catalog {
        Lookup::Loading => rows.push(ModelRow::Note(LOADING)),
        Lookup::Failed(_) => rows.push(ModelRow::Note(MODEL_LIST_FAILED)),
        Lookup::Ready(catalog) => {
            if catalog.fallback_models {
                rows.push(ModelRow::Note(DEFAULT_LIST));
            }
            let chosen = start
                .model
                .as_deref()
                .and_then(|flag| choice_of(catalog, flag, start.effort.as_deref()));
            for (ix, model) in catalog.models.iter().enumerate() {
                let current = chosen.as_ref().is_some_and(|(at, _)| *at == ix);
                rows.push(ModelRow::Model {
                    ix,
                    label: model.label.clone(),
                    effort: chosen.clone().filter(|_| current).and_then(|(_, e)| e),
                    current,
                    has_efforts: !model.efforts.is_empty(),
                    new: news.contains(&model.id),
                });
            }
        }
    }
    if next {
        rows.push(ModelRow::NewConversation);
    }
    rows
}

/// A model's label as the menu shows it: its family (the first word) and its version (the
/// rest), none when it is one word.
pub fn split_label(label: &str) -> (&str, Option<&str>) {
    match label.split_once(' ') {
        Some((family, version)) if !version.is_empty() => (family, Some(version)),
        _ => (label, None),
    }
}

/// The model menu's groups (the lead designer's spec, 2026-11-22), by place in `labels`: each
/// family's first in catalog order ("Latest"), and the rest ("Older"). None (a flat list) under
/// 7 models or with nothing older.
pub fn group_models(labels: &[&str]) -> Option<(Vec<usize>, Vec<usize>)> {
    if labels.len() < 7 {
        return None;
    }
    let mut seen: Vec<&str> = Vec::new();
    let (mut latest, mut older) = (Vec::new(), Vec::new());
    for (i, label) in labels.iter().enumerate() {
        let family = split_label(label).0;
        if seen.contains(&family) {
            older.push(i);
        } else {
            seen.push(family);
            latest.push(i);
        }
    }
    (!older.is_empty()).then_some((latest, older))
}

/// `group_models` with the current model (`current`, by place in `labels`) always shown (the
/// lead designer's second pass, 2026-11-22): an older one moves into the top group, right after
/// its family's newest.
pub fn model_groups(labels: &[&str], current: Option<usize>) -> Option<(Vec<usize>, Vec<usize>)> {
    let (mut top, mut older) = group_models(labels)?;
    if let Some(c) = current
        && let Some(at) = older.iter().position(|&o| o == c)
    {
        older.remove(at);
        let family = split_label(labels[c]).0;
        let newest = top
            .iter()
            .position(|&t| split_label(labels[t]).0 == family)
            .map_or(top.len(), |p| p + 1);
        top.insert(newest, c);
    }
    Some((top, older))
}

/// One row of the mode menu, top to bottom.
#[derive(Clone, Debug, PartialEq)]
pub enum ModeRow {
    Heading,
    Note(&'static str),
    Mode {
        id: &'static str,
        label: &'static str,
        about: &'static str,
        current: bool,
    },
    NewConversation,
}

/// The mode menu's rows (§6): the heading, `applies to a new conversation` when a mode takes
/// effect only then, each of the provider's modes (the one in force ticked), and a New
/// conversation row in that case.
pub fn mode_rows(modes: &[ModeChoice], current: Option<&str>, applies: Applies) -> Vec<ModeRow> {
    let next = applies == Applies::NextConversation;
    let mut rows = vec![ModeRow::Heading];
    if next {
        rows.push(ModeRow::Note(NEXT_CONVERSATION_NOTE));
    }
    rows.extend(modes.iter().map(|m| ModeRow::Mode {
        id: m.id,
        label: m.label,
        about: m.about,
        current: current == Some(m.id),
    }));
    if next {
        rows.push(ModeRow::NewConversation);
    }
    rows
}

/// The effort to ask for when `model` is picked while the agent runs at `current`: the same
/// level when the model has it. A model whose ids carry the effort (agy's) needs one named: its
/// `medium`, else its first. Otherwise none (the agent keeps or clamps its own).
pub fn effort_on_switch(model: &ModelChoice, current: Option<&str>) -> Option<String> {
    if let Some(level) = current.filter(|c| model.efforts.iter().any(|e| e.level == *c)) {
        return Some(level.to_string());
    }
    if model.efforts.iter().any(|e| e.model_id.is_some()) {
        let pick = model
            .efforts
            .iter()
            .find(|e| e.level == "medium")
            .or(model.efforts.first());
        return pick.map(|e| e.level.clone());
    }
    None
}

/// The effort list of the model at `ix`: only the levels it has, the running one ticked when
/// the model is the one `start` names.
pub fn effort_rows(catalog: &Catalog, ix: usize, start: &Start) -> Vec<(String, bool)> {
    let running = start
        .model
        .as_deref()
        .and_then(|flag| choice_of(catalog, flag, start.effort.as_deref()))
        .filter(|(at, _)| *at == ix)
        .and_then(|(_, effort)| effort);
    catalog.models.get(ix).map_or_else(Vec::new, |model| {
        model
            .efforts
            .iter()
            .map(|e| {
                (
                    e.level.clone(),
                    running.as_deref() == Some(e.level.as_str()),
                )
            })
            .collect()
    })
}

/// A choice made in the box. An effort alone is a `Model` change with the current model's id.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Model { id: String, effort: Option<String> },
    Mode(String),
    Folder(PathBuf),
}

/// When a change reaches the agent: now on its running process (`Live`), now by starting it
/// again on the same conversation (`RestartNow`), held for the current turn's end or your next
/// message (`Held`, M11ba), or only when it next starts (`NextStart`: the tab keeps it in its
/// start flags).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Live,
    RestartNow,
    Held,
    NextStart,
}

/// The step for a change the provider takes as `applies`, the agent's process `running`, a
/// message `spoken` in the tab, a turn `working`; `mid_turn`: the agent takes it mid-turn
/// (Claude's mode, chore 27), so a live one goes at once even while a turn runs; `sending`: your
/// message is going now (M11ba) — without it, nothing reaches a running agent between turns.
pub fn step_for(
    applies: Applies,
    running: bool,
    spoken: bool,
    working: bool,
    mid_turn: bool,
    sending: bool,
) -> Step {
    match (applies, spoken) {
        (Applies::Live, true) if running && mid_turn && working => Step::Live,
        (Applies::Live, true) if running && mid_turn && sending => Step::Live,
        // A pick on its own between turns waits for your message.
        (Applies::NextConversation, true) => Step::NextStart,
        _ if running && !sending && !working => Step::Held,
        // Nothing said yet: live on a running agent, else it starts again with the change (no
        // process: only its start flags change).
        (Applies::Live, false) if running => Step::Live,
        (_, false) => Step::RestartNow,
        _ if working => Step::Held,
        (Applies::Live, true) if running => Step::Live,
        (Applies::Restart, true) if running => Step::RestartNow,
        _ => Step::NextStart,
    }
}

/// The quiet line a restart leaves in the conversation: `Switched to <model label> · <effort>`
/// (no effort part when none), `Switched to <mode label>`, `Moved to <~/path>`. A label not
/// given falls back to the id.
pub fn switched_notice(
    change: &Change,
    model_label: Option<&str>,
    mode_label: Option<&str>,
    home: Option<&Path>,
) -> String {
    match change {
        Change::Model { id, effort } => {
            let label = model_label.unwrap_or(id);
            match effort {
                Some(effort) => format!("Switched to {label} \u{b7} {effort}"),
                None => format!("Switched to {label}"),
            }
        }
        Change::Mode(id) => format!("Switched to {}", mode_label.unwrap_or(id)),
        Change::Folder(path) => {
            format!("Moved to {}", fuxx_base::paths::home_relative(path, home))
        }
    }
}

/// The most rows one group of the `/` list shows.
pub const SLASH_LIMIT: usize = 8;

/// What follows the `/` the text starts with, up to the caret, while the caret is still in that
/// first word; else None (no list).
pub fn slash_query(text: &str, cursor: usize) -> Option<&str> {
    let rest = text.strip_prefix('/')?;
    let word_end = 1 + rest.find(char::is_whitespace).unwrap_or(rest.len());
    if cursor < 1 || cursor > word_end {
        return None;
    }
    text.get(1..cursor)
}

/// A row of the `@` list: a section's heading, a file (its place among the hits), or a sub-agent
/// or skill (its place in the catalog's list, and the chars of its name the query matched).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AtRow {
    Heading(&'static str),
    File(usize),
    Named {
        ix: usize,
        positions: Vec<usize>,
    },
    /// The way to the open agent tabs: `@tab:` (M11bf).
    Tabs,
    /// One of them: its place in `OpenTabs`, and the chars of its handle the query matched.
    Tab {
        ix: usize,
        positions: Vec<usize>,
    },
}

/// The `@` list for `query`: the ranked file `files` as they are, then the sub-agents, then the
/// skills that match it (fuzzy, best first, at most `AT_NAMED_LIMIT` of each), each section under
/// its heading; a section with nothing in it is left out. Last, the way to the tabs, while `query` could become `tab:`.
pub fn at_rows(files: &[FileHit], commands: &[AgentCommand], query: &str) -> Vec<AtRow> {
    let mut rows = Vec::new();
    if !files.is_empty() {
        rows.push(AtRow::Heading(AT_HEADINGS[0]));
        rows.extend((0..files.len()).map(AtRow::File));
    }
    for (kind, heading) in [
        (CommandKind::Agent, AT_HEADINGS[1]),
        (CommandKind::Skill, AT_HEADINGS[2]),
    ] {
        let mut found: Vec<(i32, usize, Vec<usize>)> = commands
            .iter()
            .enumerate()
            .filter(|(_, c)| c.kind == kind)
            .filter_map(|(ix, c)| fuzzy(query, &c.name).map(|m| (m.score, ix, m.positions)))
            .collect();
        found.sort_by_key(|(score, ..)| std::cmp::Reverse(*score));
        found.truncate(AT_NAMED_LIMIT);
        if found.is_empty() {
            continue;
        }
        rows.push(AtRow::Heading(heading));
        rows.extend(
            found
                .into_iter()
                .map(|(_, ix, positions)| AtRow::Named { ix, positions }),
        );
    }
    if "tab".starts_with(query) {
        rows.extend([AtRow::Heading(AT_HEADINGS[3]), AtRow::Tabs]);
    }
    rows
}

/// What the `@` list says of its Agents and Skills while the agent's list is unknown (the files
/// are listed regardless).
pub fn at_list_note(lookup: &Lookup<Catalog>) -> Option<&'static str> {
    match lookup {
        Lookup::Loading => Some(LOADING),
        Lookup::Failed(_) => Some(SLASH_LIST_FAILED),
        Lookup::Ready(_) => None,
    }
}

/// The line the `/` list says in place of rows: while the commands load or could not be read,
/// or when nothing matches.
pub fn slash_note(lookup: &Lookup<Catalog>, rows: &[SlashRow]) -> Option<&'static str> {
    match lookup {
        Lookup::Loading => Some(LOADING),
        Lookup::Failed(_) => Some(SLASH_LIST_FAILED),
        Lookup::Ready(_) => rows.is_empty().then_some(SLASH_NONE),
    }
}

impl AgentTab {
    /// The catalog the chips read (the tab's agent and folder), once it is read.
    pub(crate) fn catalog<'a>(&self, cx: &'a App) -> Option<&'a Catalog> {
        let provider = self.provider?;
        match cx
            .try_global::<Catalogs>()?
            .catalog(&provider.catalog_key(), &self.start.cwd)?
        {
            Lookup::Ready(catalog) => Some(catalog),
            _ => None,
        }
    }

    /// What the box's chips and the top line say.
    pub(crate) fn box_texts(&self, cx: &App) -> BoxTexts {
        let catalog = self.catalog(cx);
        // A held pick shows as chosen (M11ba), as the menu shows it.
        let start = self.shown_start(cx);
        let model = self.provider.map(|provider| {
            let label = chip_model_label(catalog, &start, self.conversation.model(), provider);
            model_chip_text(&label, chip_effort(catalog, &start).as_deref())
        });
        let mode = self.provider.and_then(|provider| {
            let info = provider.info();
            mode_chip_text(
                info.modes,
                self.mode_chosen(),
                catalog.and_then(|c| c.mode.as_deref()),
                info.default_mode,
            )
        });
        BoxTexts {
            folder: folder_chip_text(&self.start.cwd),
            branch: self.branch.as_deref().map(branch_chip_text),
            model: model.unwrap_or_default(),
            mode,
            send: self
                .stop_label()
                .or(self.asking().then_some(ANSWER_GLYPH))
                .unwrap_or(SEND_GLYPH)
                .to_string(),
            usage: usage_line(
                self.conversation.cost_usd(),
                self.conversation.context_pct(),
            ),
            limit_warning: self.limit_warning(cx),
        }
    }

    /// Whether the agent said a limit is close or reached (`Event::RateLimit`, kept in
    /// `Catalogs`); the model chip's warning dot.
    fn limit_warning(&self, cx: &App) -> bool {
        self.provider
            .zip(cx.try_global::<Catalogs>())
            .is_some_and(|(p, catalogs)| {
                limits_warn(
                    catalogs.limits(p.info().name),
                    fuxx_base::clock::now_unix() as i64,
                )
            })
    }

    /// `el`, and under `ui-shots` a probe that keeps where it was laid out as `part`.
    pub(crate) fn marked<E: ParentElement>(&self, part: &'static str, el: E) -> E {
        #[cfg(feature = "ui-shots")]
        {
            let parts = self.parts.clone();
            el.child(
                gpui::canvas(
                    move |bounds, _, _| {
                        parts.borrow_mut().insert(part, bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
        }
        #[cfg(not(feature = "ui-shots"))]
        {
            let _ = part;
            el
        }
    }

    /// The box (§1): the folder row above it; in it the attachments, the text and, along the
    /// bottom, `+`, the model chip, then the mode chip and send (Stop while the turn runs). The
    /// open menu hangs above its chip.
    pub(crate) fn box_area(
        &self,
        c: &Colors,
        mono: SharedString,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let texts = self.box_texts(cx);
        // The typing on the terminal's cells, after a `❯` (the shell box's, the designer).
        let cells =
            fuxx_ui::components::cell_metrics::CellMetrics::measure(Typeface::get(cx), window);
        let menu = self.menu.clone();
        let menu_on = |chip: fn(&BoxMenu) -> bool| menu.as_ref().is_some_and(chip);
        // The context as pills in a folder tab, as the shell tab's composer (chores: "redesign
        // the chat on agent tab to be more likely in terminal tab"): the app's icons, the
        // name ending in "…" past `PILL_MAX`.
        use fuxx_ui::components::folder_tab::{PILL_H, PILL_MAX};
        use fuxx_ui::icons::{Icon, icon};
        let pill = |id: &'static str, glyph: Icon, words: String| {
            div()
                .id(id)
                .flex()
                .flex_shrink(1.0)
                .min_w(px(0.))
                .max_w(px(PILL_MAX))
                .items_center()
                .gap(px(5.))
                .h(px(PILL_H))
                .px(px(8.))
                .rounded(px(PILL_H / 2.))
                // No fill at rest (your words, 2026-11-22: "remove background for these pills
                // as well"); the hover fill stays on the ones you can press.
                .text_size(px(12.))
                .text_color(hsla(c.dim))
                .child(icon(glyph, px(13.), hsla(c.dim)))
                .child(
                    div()
                        .min_w(px(0.))
                        .truncate()
                        .child(SharedString::from(words)),
                )
        };
        let (pill_hover, ink) = (hsla(c.pill_hover), hsla(c.text));
        let changeable = folder_changeable(self.provider.is_some(), self.spoken());
        let home = fuxx_base::paths::home();
        let path_tip = fuxx_base::paths::home_relative(&self.start.cwd, home.as_deref());
        let at = self.folder_chip_at.clone();
        let chip_at = gpui::canvas(move |b, _, _| at.set(Some(b)), |_, _, _, _| {})
            .absolute()
            .size_full();
        let folder = self
            .marked(
                "folder",
                pill("agent-folder", Icon::Folder, texts.folder.clone())
                    .child(chip_at)
                    .tooltip(move |_, cx| {
                        cx.new(|_| fuxx_ui::components::tip::Tip(path_tip.clone().into()))
                            .into()
                    }),
            )
            // Before the first message it opens the picker; after it the folder is fixed.
            .when(changeable, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.bg(pill_hover).text_color(ink))
                    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
                        let pressed = match event {
                            ClickEvent::Mouse(click) => Some(click.down.position),
                            _ => None,
                        };
                        // This press already closed the open picker (from outside it).
                        if !this.chip_closed_at.just_closed(pressed) {
                            this.folder_clicked(window, cx)
                        }
                    }))
            })
            .when(menu_on(|m| matches!(m, BoxMenu::Folder)), |d| {
                let (menu, side) = self.folder_menu(cx);
                d.child(self.menu_frame(Some(menu), side, PICKER_WIDTH, cx))
            });
        // The agent's status before the folder, as a shell's running command (`status_pill`).
        let theme = *cx.theme();
        // (The turn ledger's popover hangs from the status row's chips since chore 22.)
        let status = self
            .status_pill(&theme, c, cx)
            .map(|el| div().flex_none().child(el).into_any_element());
        let branch = texts.branch.clone().map(|text| {
            let tip = text.clone();
            self.marked("branch", pill("agent-branch", Icon::Branch, text))
                .tooltip(move |_, cx| {
                    cx.new(|_| fuxx_ui::components::tip::Tip(tip.clone().into()))
                        .into()
                })
                .cursor_pointer()
                .hover(move |s| s.bg(pill_hover).text_color(ink))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.close_menu(cx);
                    cx.emit(AgentTabEvent::OpenBranchSwitcher(this.start.cwd.clone()))
                }))
        });
        let attach = self
            .marked(
                "attach",
                div()
                    .id("agent-attach")
                    .flex_none()
                    .size(px(BUTTON))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    // No fill until hovered (your words, 2026-11-22: "only show background when
                    // hover"), as the pills and the usage button.
                    .child(fuxx_ui::icons::icon(
                        fuxx_ui::icons::Icon::Plus,
                        px(CONTROL_ICON),
                        hsla(c.dim),
                    )),
            )
            .when(self.provider.is_some(), |d| {
                let hover = c.control_hover;
                d.cursor_pointer()
                    .hover(move |s| s.bg(hsla(hover)))
                    .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                        let pressed = match event {
                            ClickEvent::Mouse(click) => Some(click.down.position),
                            _ => None,
                        };
                        // This press already closed the open menu (from outside it).
                        if !this.chip_closed_at.just_closed(pressed) {
                            this.attach_clicked(cx)
                        }
                    }))
            })
            .when(menu_on(|m| matches!(m, BoxMenu::Attach)), |d| {
                d.child(self.menu_frame(Some(self.attach_menu(cx)), None, MENU_WIDTH, cx))
            });
        let model_hover = c.control_hover;
        let ink_on_hover = c.text;
        let warn = c.ask_edge;
        let model = self
            .marked(
                "model",
                // On a narrow footer the model's name gives way first (the 2026-11-24 chores):
                // the clock and the gauge keep their room.
                control_pill("agent-model", None, texts.model.clone(), c)
                    .flex_shrink(1.)
                    .min_w(px(0.)),
            )
            .when(self.provider.is_some(), |d| {
                d.cursor_pointer()
                    // Its words full under the pointer (the designer's details).
                    .hover(move |s| s.bg(hsla(model_hover)).text_color(hsla(ink_on_hover)))
                    .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                        let pressed = match event {
                            ClickEvent::Mouse(click) => Some(click.down.position),
                            _ => None,
                        };
                        // This press already closed the open menu (from outside it).
                        if !this.chip_closed_at.just_closed(pressed) {
                            this.model_clicked(cx)
                        }
                    }))
            })
            .when(menu_on(|m| matches!(m, BoxMenu::Model { .. })), |d| {
                let menu = self.model_menu(cx);
                d.child(self.menu_frame(Some(menu), None, MODEL_MENU_WIDTH, cx))
            });
        // Usage, its own button beside the model pill (your word, 2026-11-21: "take out usage
        // … from model popover to outside"): the gauge, round like +; its panel opens over it;
        // the warning dot when a limit is close or reached.
        // The clock between the model pill and the gauge (the 2026-11-24 chores): a rest on it
        // shows the cost and the context; its dot past 80 % context.
        let clock_hover_fill = c.control_hover;
        let context_warn = crate::agent_top::context_warning(self.conversation.context_pct());
        // Its panel is built only while open (the review's finding 10).
        let known =
            self.conversation.cost_usd().is_some() || self.conversation.context_pct().is_some();
        let clock = known.then(|| {
            self.marked(
                "clock-button",
                div()
                    .id("agent-clock-button")
                    .relative()
                    .flex_none()
                    .mr(px(CLOCK_GAUGE_GAP))
                    .size(px(BUTTON))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .child(fuxx_ui::icons::icon(
                        fuxx_ui::icons::Icon::Clock,
                        px(CONTROL_ICON),
                        hsla(c.dim),
                    )),
            )
            .when(context_warn, |d| {
                d.child(self.marked("context-warning", badge(warn, c.box_fill)))
            })
            .hover(move |s| s.bg(hsla(clock_hover_fill)))
            .on_hover(cx.listener(|this, on: &bool, _, cx| {
                this.clock_hovered(fuxx_ui::components::hover_delay::Part::Anchor, *on, cx)
            }))
            .when(menu_on(|m| matches!(m, BoxMenu::Clock)), |d| {
                let panel = div()
                    .id("agent-clock-panel")
                    .p(px(12.))
                    .on_hover(cx.listener(|this, on: &bool, _, cx| {
                        this.clock_hovered(fuxx_ui::components::hover_delay::Part::Panel, *on, cx)
                    }))
                    .children(self.cost_context(c))
                    .into_any_element();
                d.child(self.menu_frame_at(
                    Some(panel),
                    None,
                    CLOCK_WIDTH,
                    menus::MenuPlace::Left(centred_dx(BUTTON, CLOCK_WIDTH)),
                    cx,
                ))
            })
        });
        let usage_hover = c.control_hover;
        let usage = self
            .marked(
                "usage-button",
                div()
                    .id("agent-usage-button")
                    .relative()
                    .flex_none()
                    .size(px(BUTTON))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .child(fuxx_ui::icons::icon(
                        fuxx_ui::icons::Icon::Gauge,
                        px(CONTROL_ICON),
                        hsla(c.dim),
                    )),
            )
            .when(texts.limit_warning, |d| {
                d.child(self.marked("limit-warning", badge(warn, c.box_fill)))
            })
            // A rest on it opens its panel (the 2026-11-24 chores: hover, not click; the panel
            // says more than a "Usage" tip would, so it has none).
            .when(self.provider.is_some(), |d| {
                d.hover(move |s| s.bg(hsla(usage_hover)))
                    .on_hover(cx.listener(|this, on: &bool, _, cx| {
                        this.usage_hovered(fuxx_ui::components::hover_delay::Part::Anchor, *on, cx)
                    }))
            })
            .when(menu_on(|m| matches!(m, BoxMenu::Usage)), |d| {
                let ui = cx.theme().ui();
                let panel = div()
                    .id("agent-usage-panel")
                    .on_hover(cx.listener(|this, on: &bool, _, cx| {
                        this.usage_hovered(fuxx_ui::components::hover_delay::Part::Panel, *on, cx)
                    }))
                    .child(self.usage_panel(&ui, cx))
                    .into_any_element();
                d.child(self.menu_frame(None, Some(panel), USAGE_WIDTH, cx))
            });
        let mode_glyph = self.mode_now(cx).map(mode_icon);
        let mode = texts.mode.clone().map(|text| {
            let hover = c.control_hover;
            self.marked("mode", control_pill("agent-mode", mode_glyph, text, c))
                .cursor_pointer()
                .hover(move |s| s.bg(hsla(hover)).text_color(hsla(ink_on_hover)))
                .on_click(cx.listener(|this, event: &ClickEvent, _, cx| {
                    let pressed = match event {
                        ClickEvent::Mouse(click) => Some(click.down.position),
                        _ => None,
                    };
                    // This press already closed the open menu (from outside it).
                    if !this.chip_closed_at.just_closed(pressed) {
                        this.mode_clicked(cx)
                    }
                }))
                .when(menu_on(|m| matches!(m, BoxMenu::Mode)), |d| {
                    d.child(self.menu_frame(Some(self.mode_menu(cx)), None, MODE_MENU_WIDTH, cx))
                })
        });
        // Send (or stop) in the box's bottom-right notch, a 34 circle (the designer's details):
        // ready, the accent; empty, a piece of the box (no hover); while the agent works, stop's
        // square (Stopping…: quiet and not pressable; Force stop: in the waiting colour).
        let empty = self.composer.read(cx).text().trim().is_empty();
        let circle = |id: &'static str| {
            div()
                .id(id)
                .absolute()
                // (Placed from the outer box's outside: its 1 px edge, then 3.)
                .right(px(SEND_INSET))
                .bottom(px(SEND_INSET))
                .size(px(SEND))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
        };
        // The lanes chore: what the box is for in a lane (the closing bar, a relay, about it).
        let box_mode = self.box_mode(cx);
        let bar = match &box_mode {
            crate::agent_tab::BoxMode::Bar(why) => self.bar_rows(
                why,
                c,
                cells.line_height,
                (
                    BOX_X - CONTROL_INSET,
                    BOX_X - CONTROL_INSET - (BUTTON - CONTROL_ICON) / 2.,
                    MODE_ROOM,
                ),
                cx,
            ),
            _ => None,
        };
        let relay_tip = match &box_mode {
            crate::agent_tab::BoxMode::Relay { images, ready } => {
                let label = self
                    .shown_lane()
                    .map(|l| l.label.clone())
                    .unwrap_or_default();
                Some(if *images {
                    (RELAY_IMAGES_TIP.to_string(), false)
                } else if empty {
                    (format!("Type a message for {label}"), false)
                } else {
                    (format!("Send to {label} via Main (\u{23ce})"), *ready)
                })
            }
            _ => None,
        };
        let send = match self.stop_label() {
            // The closing bar's notch: Back to Main (⏎ does the same).
            _ if bar.is_some() => {
                let hover = c.send_hover;
                let lane = self.shown_lane().map(|l| l.id.clone()).unwrap_or_default();
                self.marked("send", circle("agent-back"))
                    .bg(hsla(c.send_fill))
                    .child(fuxx_ui::icons::icon(
                        fuxx_ui::icons::Icon::Back,
                        px(18.),
                        hsla(c.send_ink),
                    ))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hsla(hover)))
                    .tooltip(|_, cx| {
                        cx.new(|_| fuxx_ui::components::tip::Tip(BACK_TIP.into()))
                            .into()
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.back_to_main(&lane, cx)))
                    .into_any_element()
            }
            Some(label) => {
                // Chore 33: solid, the square light on it (dark on a dark theme); Stopping… as
                // quiet as the empty send.
                let (fill, square, pressable) = match label {
                    "Stopping\u{2026}" => (c.send_empty, c.dim, false),
                    "Force stop" => (c.stop_fill, c.force_square, true),
                    _ => (c.stop_fill, c.stop_square, true),
                };
                let tip =
                    SharedString::from(label.replace("  esc", " (esc)").replace("\u{25a0} ", ""));
                let control = c.stop_hover;
                self.marked("send", circle("agent-stop"))
                    .bg(hsla(fill))
                    .child(div().size(px(12.)).rounded(px(2.)).bg(hsla(square)))
                    .tooltip(move |_, cx| {
                        cx.new(|_| fuxx_ui::components::tip::Tip(tip.clone()))
                            .into()
                    })
                    .when(pressable, |d| {
                        d.cursor_pointer()
                            .hover(move |s| s.bg(hsla(control)))
                            .on_click(cx.listener(|this, _, _, cx| this.stop_pressed(cx)))
                    })
                    .into_any_element()
            }
            // A question waits (batch 3, chore 8): the box answers it, so the button is ready
            // even empty (Enter takes the card's choice) and says so.
            None if self.asking() => {
                let hover = c.send_hover;
                let tip = if empty { ANSWER_EMPTY_TIP } else { ANSWER_TIP };
                self.marked("send", circle("agent-answer"))
                    .bg(hsla(if empty { c.send_empty } else { c.send_fill }))
                    .child(fuxx_ui::icons::icon(
                        fuxx_ui::icons::Icon::Check,
                        px(18.),
                        hsla(if empty { c.dim } else { c.send_ink }),
                    ))
                    .when(!empty, |d| {
                        d.cursor_pointer().hover(move |s| s.bg(hsla(hover)))
                    })
                    .tooltip(move |_, cx| {
                        cx.new(|_| fuxx_ui::components::tip::Tip(tip.into())).into()
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.send_pressed(cx)))
                    .into_any_element()
            }
            // A relay (the lanes chore): ready only while it can go; its tooltip says where.
            None if relay_tip.is_some() => {
                let (tip, ready) = relay_tip.unwrap_or_default();
                let hover = c.send_hover;
                self.marked("send", circle("agent-send"))
                    .bg(hsla(if ready { c.send_fill } else { c.send_empty }))
                    .child(fuxx_ui::icons::icon(
                        fuxx_ui::icons::Icon::ArrowUp,
                        px(18.),
                        hsla(if ready { c.send_ink } else { c.dim }),
                    ))
                    .when(ready, |d| {
                        d.cursor_pointer()
                            .hover(move |s| s.bg(hsla(hover)))
                            .on_click(cx.listener(|this, _, _, cx| this.send_pressed(cx)))
                    })
                    .tooltip(move |_, cx| {
                        cx.new(|_| fuxx_ui::components::tip::Tip(tip.clone().into()))
                            .into()
                    })
                    .into_any_element()
            }
            None => {
                // Ready, the accent (your words: "the button background should back to the first
                // one the blue one"); empty, a control like `+` (the designer's review, your "go
                // with the designer, grey when empty"): turning blue says it can send.
                // Your reference (2026-11-22): ready, the accent's circle with its arrow — the
                // one strong thing in the box; empty, a quiet control.
                let hover = c.send_hover;
                self.marked("send", circle("agent-send"))
                    .bg(hsla(if empty { c.send_empty } else { c.send_fill }))
                    .child(fuxx_ui::icons::icon(
                        fuxx_ui::icons::Icon::ArrowUp,
                        px(18.),
                        hsla(if empty { c.dim } else { c.send_ink }),
                    ))
                    .when(!empty, |d| {
                        d.cursor_pointer().hover(move |s| s.bg(hsla(hover)))
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.send_pressed(cx)))
                    .into_any_element()
            }
        };
        // The box's contents (the lanes chore: the closing bar in their place, same height),
        // fading in when they change between the two (still with reduce motion or Animations
        // off).
        let contents: Vec<AnyElement> = match bar {
            Some((row1, row2)) => vec![row1, row2],
            None => {
                let typing = div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(BOX_GAP))
                    .child(
                        div()
                            .when(self.at_open() || self.slash_has_picks(cx), |d| {
                                d.key_context("AtPopup")
                            })
                            .w_full()
                            .pl(px(BOX_X - CONTROL_INSET))
                            // The text cursor over where you type (your report, 2026-11-22: "the
                            // cursor is still arrow"); the controls under it keep theirs.
                            .cursor_text()
                            .flex()
                            .font_family(mono.clone())
                            .text_size(cells.font_size)
                            .line_height(cells.line_height)
                            // No mark before the typing (your words, 2026-11-22: "I don't think we
                            // need the icon … so that the chat box loosen").
                            .child(div().flex_1().min_w_0().child(self.composer.clone())),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            // Clean with no fills (your words, 2026-11-22: "make it clean!"): `+`'s
                            // glyph on the typing's left edge, then 12 between what shows (the
                            // buttons' and pills' own room, no gap between them).
                            .pl(px(BOX_X - CONTROL_INSET - (BUTTON - CONTROL_ICON) / 2.))
                            .child(attach)
                            .child(model)
                            .children(clock)
                            // No usage icon when there's nothing to show (Gemini, an added agent).
                            .when(self.provider.is_some_and(|p| p.has_usage()), |d| {
                                d.child(usage)
                            })
                            .child(div().flex_1())
                            .children(mode)
                            // The mode pill ends 8 before the notch's edge.
                            .child(div().flex_none().w(px(MODE_ROOM))),
                    );
                let mut v: Vec<AnyElement> = Vec::new();
                v.extend(
                    self.attachment_chips(c, cx)
                        .map(IntoElement::into_any_element),
                );
                v.push(typing.into_any_element());
                v
            }
        };
        let still =
            cx.reduce_motion() || !fuxx_ui::platform::reduce_motion::Motion::get(cx).animations;
        let fading = !still
            && self
                .bar_changed_at
                .is_some_and(|at| at.elapsed() < crate::agent_tab::BAR_FADE);
        let contents: Vec<AnyElement> = if fading {
            vec![
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .gap(px(BOX_GAP))
                    .children(contents)
                    .with_animation(
                        ("box-bar-fade", self.bar_changes),
                        gpui::Animation::new(crate::agent_tab::BAR_FADE),
                        |d, t| d.opacity(t),
                    )
                    .into_any_element(),
            ]
        } else {
            contents
        };
        let target = self.target_pill(&box_mode, c, cx);
        let drop_fill = cx.theme().ui().drop_card;
        let the_box = self.marked(
            "box",
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(BOX_GAP))
                // The controls 8 in from its sides and bottom; the text keeps its 14 (the
                // designer's details); no border and no focus ring (the caret shows it).
                .px(px(CONTROL_INSET))
                .pt(px(BOX_Y))
                .pb(px(CONTROL_INSET))
                // Its bottom-right cut by the send notch (its corner round about the send
                // circle's centre, so it never pokes past the outer box's round corner); the
                // bottom-left 3 round `+`.
                .rounded_t(px(12.))
                .rounded_bl(px(BUTTON / 2. + CONTROL_INSET))
                .rounded_br(px(
                    SEND / 2. + SEND_INSET - fuxx_ui::components::folder_tab::OUTER_INSET
                ))
                // A press on the box's own room (not a chip or button: theirs act as well)
                // puts the keyboard in its text, as the framed text box did.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        this.composer.read(cx).focus_handle(cx).focus(window, cx)
                    }),
                )
                .relative()
                .child(notch(c))
                // Once each time the tab is shown: a light round the rim (`agent_sweep`).
                .children(self.sweep_layer(c, cx))
                .bg(hsla(c.box_fill))
                // Files dropped on it become pills (batch 3, chore 5; tinted while one is
                // over it); while files are over the tab, its edge is ringed (drawn over it:
                // nothing moves).
                .drag_over::<gpui::ExternalPaths>(move |s, _, _, _| s.bg(hsla(drop_fill)))
                .drag_over::<PathDrag>(move |s, _, _, _| s.bg(hsla(drop_fill)))
                .on_drop(
                    cx.listener(|this, paths: &gpui::ExternalPaths, window, cx| {
                        this.drop_on_tab(PathDrop::External(paths.paths().to_vec()), window, cx)
                    }),
                )
                .on_drop(cx.listener(|this, drag: &PathDrag, window, cx| {
                    this.drop_on_tab(PathDrop::Tree(drag.paths.clone()), window, cx)
                }))
                .when(self.dropping(cx), |d| {
                    d.child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .rounded_t(px(12.))
                            .rounded_bl(px(BUTTON / 2. + CONTROL_INSET))
                            .rounded_br(px(SEND / 2. + SEND_INSET
                                - fuxx_ui::components::folder_tab::OUTER_INSET))
                            .border_2()
                            .border_color(hsla(c.focus_ring)),
                    )
                })
                .children(contents),
        );
        // As wide as the conversation's column and centred under it (your words, 2026-11-22:
        // "make it like this but put it at center" — on a wide screen the box ran the full width
        // under a narrow column at the left). Centred in a flex row, so the composer is measured
        // at the column's width, not the pane's (your report, 2026-12-07: a box of long typing
        // was laid out a row short in a wide tab, its bottom and Send cut off).
        div()
            .flex_none()
            .w_full()
            .px(px(AREA_X))
            .pt(px(AREA_TOP))
            .pb(px(AREA_BOTTOM))
            .flex()
            .flex_col()
            .child(crate::agent_tab::centred(
                div()
                    .w_full()
                    .max_w(px(fuxx_ui::theme::tokens::chat::COLUMN_MAX))
                    .flex()
                    .flex_col()
                    .children(self.at_list(c, mono.clone(), cx))
                    .children(self.slash_list(c, mono, cx))
                    .child(self.folder_tab(
                        target,
                        status,
                        folder,
                        branch,
                        (the_box, send, self.corner_tabs(c, cx)),
                        c,
                    )),
            ))
            .into_any_element()
    }

    /// The folder-tab composer round `the_box` (as the shell tab's, `paint_cards`): the outer box
    /// a shade over the page, its top edge `TAB_RISE` down; at its left a tab rising to hold the
    /// pills, its top corners 14, the box's 15, a concave 8 where the tab steps down; the box
    /// you type in `OUTER_INSET` in.
    #[allow(clippy::too_many_arguments)]
    fn folder_tab(
        &self,
        target: Option<AnyElement>,
        status: Option<AnyElement>,
        folder: impl IntoElement,
        branch: Option<impl IntoElement>,
        (the_box, send, corner): (impl IntoElement, impl IntoElement, Vec<AnyElement>),
        c: &Colors,
    ) -> Div {
        use fuxx_ui::components::folder_tab::{EDGE, OUTER_INSET, PILL_GAP, TAB_PAD, TAB_RISE};
        let (outer, edge) = (hsla(c.outer), hsla(c.outer_edge));
        // Your reference (2026-11-21, "the FEELS"): the inner box's edge lit from above — a 1 pt
        // rim behind it, brightest along its top, fading down its sides (the send notch covers
        // it at the bottom right); and the box resting on the page with a soft shadow.
        let rim = div()
            .absolute()
            .top(px(OUTER_INSET - 1.))
            .left(px(OUTER_INSET - 1.))
            .right(px(OUTER_INSET - 1.))
            .bottom(px(OUTER_INSET - 1.))
            .rounded_t(px(13.))
            .rounded_bl(px(BUTTON / 2. + CONTROL_INSET + 1.))
            // Concentric with the send notch's corner, so the notch hides it there.
            .rounded_br(px(OUTER_BOTTOM_RADIUS - (OUTER_INSET - 1.)))
            .bg(gpui::linear_gradient(
                180.,
                gpui::linear_color_stop(hsla(c.glow_top), 0.),
                gpui::linear_color_stop(hsla(c.glow_bottom), 0.6),
            ));
        let shadow = gpui::BoxShadow {
            color: gpui::Hsla {
                a: if c.page_is_dark { 0.35 } else { 0.10 },
                ..gpui::black()
            },
            offset: gpui::point(px(0.), px(4.)),
            blur_radius: px(12.),
            spread_radius: px(0.),
            inset: false,
        };
        let body = div()
            .relative()
            .w_full()
            .mt(px(TAB_RISE))
            .p(px(OUTER_INSET))
            .bg(outer)
            .border_1()
            .border_color(edge)
            // Square under the plan tab, as the top-left is under the folder tab (the 2026-11-25
            // chores: the plan tab flush with the right edge).
            .rounded_tr(px(if corner.is_empty() { 15. } else { 0. }))
            .rounded_b(px(OUTER_BOTTOM_RADIUS))
            .shadow(vec![shadow])
            .child(rim)
            .child(the_box)
            .child(send);
        let body = self.marked("outer", body);
        // The tab: no bottom edge, down over the body's top line (its fill hides it there).
        // It gives way (its pills cut with "…") before it would meet the plan tab at the row's
        // right (the review's finding 12).
        let tab = div()
            .flex()
            .flex_shrink(1.0)
            .min_w(px(0.))
            .overflow_hidden()
            .items_start()
            .gap(px(PILL_GAP))
            .h(px(TAB_RISE + EDGE))
            .pt(px(TAB_PAD - EDGE))
            .px(px(TAB_PAD))
            .bg(outer)
            .border_t_1()
            .border_l_1()
            .border_r_1()
            .border_color(edge)
            .rounded_t(px(14.))
            // The lanes chore: where the box's message goes, first.
            .children(target)
            .children(status)
            .child(folder)
            .children(branch);
        // The step: the box's fill under a page-coloured square whose rounded corner (its left
        // and bottom edges drawn) carves the concave curve; 1 pt over the tab's right edge.
        // The concave corner where the tab steps down: only the wedge inside the curve and its
        // edge (`folder_tab::paint_tab_step`), so the box's shadow beside it falls freely.
        let step = div().flex_none().ml(px(-EDGE)).size(px(16.)).child(
            gpui::canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    fuxx_ui::components::folder_tab::paint_tab_step(
                        window,
                        (f32::from(bounds.left()), f32::from(bounds.bottom())),
                        outer,
                        edge,
                        cx,
                    )
                },
            )
            .size_full(),
        );
        div().relative().w_full().child(body).child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .flex()
                .items_end()
                .child(tab)
                .child(step)
                .child(div().flex_1().min_w(px(PLAN_TAB_GAP)))
                .children(corner),
        )
    }

    /// The tabs at the folder-tab row's right, flush with the box's edge (the folder tab
    /// mirrored, its step on their left): the subagents tab (chore 19), the shells tab (chore
    /// 16) and the plan tab, in one
    /// tab, with the popover of any of them hung from its right edge: the tab with its step, or
    /// nothing without either.
    fn corner_tabs(&self, c: &Colors, cx: &mut Context<Self>) -> Vec<AnyElement> {
        use fuxx_ui::components::folder_tab::{EDGE, PILL_GAP, TAB_PAD};
        let pills: Vec<AnyElement> = [
            self.subagents_tab(c, cx),
            self.shells_tab(c, cx),
            self.plan_tab(c, cx),
        ]
        .into_iter()
        .flatten()
        .collect();
        if pills.is_empty() {
            return Vec::new();
        }
        let (outer, edge) = (hsla(c.outer), hsla(c.outer_edge));
        // Drawn after the tab (chore 18: "the line is offside"), as the folder tab's step is
        // after its tab: its wedge covers the tab's straight left edge where the curve leaves
        // it. It hangs at the wrapper's left, its right 1 pt over the tab's edge.
        let step = div().absolute().left_0().bottom_0().size(px(16.)).child(
            gpui::canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    fuxx_ui::components::folder_tab::paint_tab_step_left(
                        window,
                        (f32::from(bounds.right()), f32::from(bounds.bottom())),
                        outer,
                        edge,
                        cx,
                    )
                },
            )
            .size_full(),
        );
        // Over the chat, its right edge on the box's: hung inside the tab (inside its 1 pt
        // edge) at the pills' top, so it sits where the plan's always did.
        let popover = match self.menu {
            Some(BoxMenu::Plan) => Some(self.plan_popover(c, cx)),
            Some(BoxMenu::Shells) => Some(self.shells_popover(c, cx)),
            Some(BoxMenu::Subagents) => Some(self.subagents_popover(c, cx)),
            _ => None,
        };
        let shell = self
            .plan_tab_shell(
                div()
                    .flex()
                    .gap(px(PILL_GAP))
                    .children(pills)
                    .into_any_element(),
                outer,
                edge,
            )
            .relative()
            .children(popover.map(|p| div().absolute().top(px(TAB_PAD - EDGE)).right_0().child(p)));
        vec![
            div()
                .relative()
                .flex_none()
                .pl(px(16. - EDGE))
                .child(self.marked("corner-tabs", shell))
                .child(step)
                .into_any_element(),
        ]
    }

    /// One pill of the corner tabs (the plan's `☰ 4/6`, the shells' `▣ 1/3`, the subagents'
    /// `🤖 1/2`): `icon` and `words` in `ink`, lit while its popover (`menu`) is open, `tip` on
    /// hover; a click toggles it (not the click that just closed it; one that closed another
    /// pill's popover opens this one's).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn corner_pill(
        &self,
        id: &'static str,
        part: &'static str,
        icon: fuxx_ui::icons::Icon,
        words: String,
        ink: alacritty_terminal::vte::ansi::Rgb,
        menu: BoxMenu,
        tip: impl Into<SharedString>,
        toggle: fn(&mut Self, &mut Window, &mut Context<Self>),
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let hover = c.pill_hover;
        let open = self.menu.as_ref() == Some(&menu);
        let tip: SharedString = tip.into();
        self.marked(
            part,
            div()
                .id(id)
                .relative()
                .flex()
                .items_center()
                .gap(px(5.))
                .h(px(fuxx_ui::components::folder_tab::PILL_H))
                .px(px(7.))
                .rounded(px(fuxx_ui::components::folder_tab::PILL_H / 2.))
                .text_size(px(12.))
                .text_color(hsla(ink))
                .cursor_pointer()
                .hover(move |s| s.bg(hsla(hover)))
                .when(open, |d| d.bg(hsla(hover)))
                .child(fuxx_ui::icons::icon(icon, px(13.), hsla(ink)))
                // A finished tab has no words (chore 34): its icon alone.
                .when(!words.is_empty(), |d| d.child(SharedString::from(words)))
                .tooltip(move |_, cx| {
                    cx.new(|_| fuxx_ui::components::tip::Tip(tip.clone()))
                        .into()
                })
                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                    let pressed = match event {
                        ClickEvent::Mouse(click) => Some(click.down.position),
                        _ => None,
                    };
                    let closed = this.chip_closed_at.just_closed(pressed);
                    let closed_own = this.chip_closed_menu.take().as_ref() == Some(&menu);
                    if !closed || !closed_own {
                        toggle(this, window, cx);
                    }
                })),
        )
    }

    /// The plan tab at the folder-tab row's right (the 2026-11-24 chores, your pick "burger +
    /// count"): a small tab in the folder tab's look round its pill.
    fn plan_tab_shell(&self, plan: AnyElement, outer: gpui::Hsla, edge: gpui::Hsla) -> Div {
        use fuxx_ui::components::folder_tab::{EDGE, TAB_PAD, TAB_RISE};
        div()
            .flex_none()
            .h(px(TAB_RISE + EDGE))
            .pt(px(TAB_PAD - EDGE))
            .px(px(TAB_PAD))
            .bg(outer)
            .border_t_1()
            .border_l_1()
            .border_r_1()
            .border_color(edge)
            .rounded_t(px(10.))
            .child(plan)
    }

    /// The burger tab's pill (`☰ 4/6`, its green icon alone once all are done); none without a
    /// task list (`plan_progress::shows`).
    fn plan_tab(&self, c: &Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        use crate::plan_progress::{counts, shows};
        if !shows(&self.plan) {
            return None;
        }
        // All done: its icon alone, green, the count in its tip (chore 34).
        let (done, all) = counts(&self.plan);
        let (words, ink, tip) = if done == all {
            let tip = crate::corner_tabs::done_tip(all, "task", "tasks");
            (String::new(), c.tool_ok, tip)
        } else {
            (format!("{done}/{all}"), c.dim, "Plan progress".to_string())
        };
        Some(
            self.corner_pill(
                "agent-plan-tab",
                "plan-tab",
                fuxx_ui::icons::Icon::Menu,
                words,
                ink,
                BoxMenu::Plan,
                format!("{tip}  \u{2325}\u{2318}P"),
                |this, window, cx| this.toggle_plan(&crate::agent_tab::TogglePlan, window, cx),
                c,
                cx,
            )
            .into_any_element(),
        )
    }

    /// The `/` list, over the box while it is open: the agent's commands, skills and sub-agents
    /// that match what is typed, under their headings, each with its one-line description.
    fn slash_list(&self, c: &Colors, mono: SharedString, cx: &mut Context<Self>) -> Option<Div> {
        let list = self.slash.as_ref()?;
        let lookup = self.catalog_lookup(cx);
        // fuxx's own commands show whatever the agent's list is doing (M11ay).
        let commands = match &lookup {
            Lookup::Ready(catalog) => catalog.commands.clone(),
            _ => Vec::new(),
        };
        let rows = self.slash_rows_now(cx);
        let note = slash_note(&lookup, &rows);
        let rows = self.slash_row_els(&commands, &rows, list.selected, c, cx);
        let panel = div()
            .w_full()
            .mb(px(8.))
            .p(px(4.))
            .rounded(px(7.))
            .bg(hsla(c.panel))
            .border_1()
            .border_color(hsla(c.panel_border))
            .font_family(mono)
            .text_size(px(text::META + 0.5))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("agent-slash")
                    .flex()
                    .flex_col()
                    .max_h(px(SLASH_MAX_H))
                    .overflow_y_scroll()
                    .track_scroll(&self.slash_scroll)
                    .children(rows),
            )
            .when_some(note, |d, n| {
                d.child(
                    div()
                        .px(px(8.))
                        .py(px(3.))
                        .text_color(hsla(c.panel_dim))
                        .child(n),
                )
            });
        Some(self.marked("slash", div().w_full().child(panel)))
    }

    /// The `@` list, over the box while it is open: the files ranked for what follows the `@`,
    /// then the agent's sub-agents and skills that match, each section under its heading.
    pub(crate) fn at_list(
        &self,
        c: &Colors,
        mono: SharedString,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let at = self.at.as_ref()?;
        let lookup = self.catalog_lookup(cx);
        let commands: &[AgentCommand] = match &lookup {
            Lookup::Ready(catalog) => &catalog.commands,
            _ => &[],
        };
        let mut pick = 0;
        let mut rows: Vec<AnyElement> = Vec::new();
        for row in self.at_rows_from(at, cx) {
            if let AtRow::Tab { ix, positions } = &row {
                rows.extend(self.tab_row(*ix, positions, pick, at.selected, c, cx));
                pick += 1;
                continue;
            }
            let (this, label, positions, about) = match &row {
                AtRow::Heading(heading) => {
                    rows.push(
                        div()
                            .px(px(8.))
                            .pt(px(4.))
                            .pb(px(1.))
                            .text_size(px(text::META))
                            .text_color(hsla(c.panel_dim))
                            .child(*heading)
                            .into_any_element(),
                    );
                    continue;
                }
                AtRow::File(i) => {
                    let Some(hit) = at.hits.get(*i) else {
                        continue;
                    };
                    (pick, hit.rel.clone(), Vec::new(), None)
                }
                AtRow::Tab { .. } => continue,
                AtRow::Tabs => {
                    let about = "Another agent tab, to read or ask".to_string();
                    (pick, "@tab:".to_string(), Vec::new(), Some(about))
                }
                AtRow::Named { ix, positions } => {
                    let Some(command) = commands.get(*ix) else {
                        continue;
                    };
                    // The matched letters are the name's; the `@` shifts them by one.
                    let shifted = positions.iter().map(|p| p + 1).collect();
                    let about = command.about.lines().next().unwrap_or("").to_string();
                    (pick, format!("@{}", command.name), shifted, Some(about))
                }
            };
            pick += 1;
            let selected = this == at.selected;
            let el = div()
                .id(("agent-at", this))
                .px(px(8.))
                .py(px(3.))
                .gap(px(10.))
                .flex()
                .rounded(px(4.))
                .when(selected, |d| d.bg(hsla(c.panel_hover)))
                .text_color(hsla(c.panel_text))
                .cursor_pointer()
                .on_click(cx.listener(move |t, _, _, cx| t.pick_at(Some(this), cx)));
            rows.push(match about {
                None => el.child(SharedString::from(label)).into_any_element(),
                Some(about) => el
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .w(px(SLASH_NAME_W))
                            .child(name_cell(&label, &positions, selected)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(hsla(c.panel_dim))
                            .child(SharedString::from(about)),
                    )
                    .into_any_element(),
            });
        }
        let for_tabs = tab_query(&at.query);
        let file_note = if let Some(query) = for_tabs {
            self.tab_note(query, cx)
        } else if self.listing {
            Some("Listing files\u{2026}")
        } else if at.query.is_empty() {
            Some("Type to find a file")
        } else if at.hits.is_empty() {
            Some("No file matches")
        } else {
            None
        };
        // Agents and skills come from the agent: its list is not made up while it is unknown.
        let list_note = at_list_note(&lookup).filter(|_| for_tabs.is_none());
        let note = |n: &'static str| {
            div()
                .px(px(8.))
                .py(px(3.))
                .text_color(hsla(c.panel_dim))
                .child(n)
        };
        let panel = div()
            .w_full()
            .mb(px(8.))
            .p(px(4.))
            .rounded(px(7.))
            .bg(hsla(c.panel))
            .border_1()
            .border_color(hsla(c.panel_border))
            .font_family(mono)
            .text_size(px(text::META + 0.5))
            .flex()
            .flex_col()
            .child(
                div()
                    .id("agent-at")
                    .flex()
                    .flex_col()
                    .max_h(px(SLASH_MAX_H))
                    .overflow_y_scroll()
                    .track_scroll(&self.slash_scroll)
                    .children(rows),
            )
            .children(file_note.map(note))
            .children(list_note.map(note));
        Some(self.marked("at", div().w_full().child(panel)))
    }

    /// The `/` list's rows as elements: a heading, or a command (its pick number is how many
    /// commands come before it).
    fn slash_row_els(
        &self,
        commands: &[AgentCommand],
        rows: &[SlashRow],
        selected: usize,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut pick = 0;
        let mut els = Vec::new();
        for row in rows {
            match row {
                SlashRow::Heading(section) => {
                    els.push(
                        div()
                            .px(px(8.))
                            .pt(px(4.))
                            .pb(px(1.))
                            .text_size(px(text::META))
                            .text_color(hsla(c.panel_dim))
                            .child(section.heading())
                            .into_any_element(),
                    );
                }
                SlashRow::Shared { .. } | SlashRow::Item { .. } => {
                    let (about, positions) = match row {
                        SlashRow::Shared { which, positions } => (which.about(), positions),
                        SlashRow::Item { ix, positions } => {
                            let Some(command) = commands.get(*ix) else {
                                continue;
                            };
                            (command.about.lines().next().unwrap_or(""), positions)
                        }
                        SlashRow::Heading(_) => continue,
                    };
                    // What picking it inserts (`/model`, Codex's `$tidy`).
                    let Some(name) = self
                        .provider
                        .and_then(|p| crate::shared_commands::slash_label(row, commands, p))
                    else {
                        continue;
                    };
                    let this = pick;
                    pick += 1;
                    // The matched letters are the name's; the `/` shifts them by one.
                    let shifted: Vec<usize> = positions.iter().map(|p| p + 1).collect();
                    let about = about.to_string();
                    els.push(
                        div()
                            .id(("agent-slash-row", this))
                            .px(px(8.))
                            .py(px(3.))
                            .gap(px(10.))
                            .flex()
                            .rounded(px(4.))
                            .when(this == selected, |d| d.bg(hsla(c.panel_hover)))
                            .text_color(hsla(c.panel_text))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this_tab, _, _, cx| {
                                this_tab.pick_slash(Some(this), cx);
                            }))
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .w(px(SLASH_NAME_W))
                                    .child(name_cell(&name, &shifted, this == selected)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_color(hsla(c.panel_dim))
                                    .child(SharedString::from(about)),
                            )
                            .into_any_element(),
                    );
                }
            }
        }
        els
    }

    /// What goes with your next message (a dropped command block), on top inside the box until
    /// it is sent; each chip's × takes it off.
    fn attachment_chips(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        // A pasted image is a pill in the text, not a chip.
        let shows = |a: &crate::agent_tab::Attachment| {
            !matches!(a, crate::agent_tab::Attachment::Image { inline: true, .. })
        };
        if !self.attachments.iter().any(shows) {
            return None;
        }
        let chips = self
            .attachments
            .iter()
            .enumerate()
            .filter(|(_, a)| shows(a))
            .map(|(i, a)| {
                let (dim, text, hover) = (c.panel_dim, c.panel_text, c.panel_hover);
                let remove = div()
                    .id(("attachment-remove", i))
                    .size(px(14.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(3.))
                    .text_color(hsla(dim))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hsla(hover)).text_color(hsla(text)))
                    .child("\u{d7}")
                    .tooltip(|_, cx| -> gpui::AnyView {
                        cx.new(|_| fuxx_ui::components::tip::Tip("Remove".into()))
                            .into()
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        // Only the ×: the chip under it opens an image.
                        cx.stop_propagation();
                        this.remove_attachment_at(i, cx)
                    }));
                #[cfg(feature = "ui-shots")]
                let remove = {
                    let removes = self.removes.clone();
                    removes.borrow_mut().resize(self.attachments.len(), None);
                    remove.child(
                        gpui::canvas(
                            move |b, _, _| {
                                if let Some(slot) = removes.borrow_mut().get_mut(i) {
                                    *slot = Some(b);
                                }
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    )
                };
                let label = a.label();
                let tip = a.tip();
                // An image chip opens the image in the viewer (your words, 2026-11-22).
                let image = a.shown_picture().map(|(name, _)| name.clone());
                chip(
                    format!("{} {}", a.glyph(), label.lines().next().unwrap_or("")),
                    true,
                    c,
                )
                .id(("attachment", i))
                .when_some(image, |d, name| {
                    d.cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| this.view_image(&name, cx)))
                })
                .when_some(tip, |d, tip| {
                    d.tooltip(move |_, cx| -> gpui::AnyView {
                        cx.new(|_| fuxx_ui::components::tip::Tip(tip.clone().into()))
                            .into()
                    })
                })
                .pr(px(4.))
                .flex()
                .items_center()
                .gap(px(4.))
                .child(remove)
            });
        Some(self.marked(
            "attachments",
            div().flex().flex_wrap().gap(px(6.)).children(chips),
        ))
    }
}

mod folder_menu;
pub(crate) mod menus;
mod tab_rows;

/// The scenes' hooks for the folder picker.
#[cfg(feature = "ui-shots")]
impl AgentTab {
    /// The picker's rows as drawn (none while it is closed).
    pub fn shot_picker_rows(&self) -> Vec<PickerRow> {
        self.picker
            .as_ref()
            .map_or_else(Vec::new, |p| p.rows.clone())
    }

    /// The picker's row ↑/↓ moved to, while open.
    pub fn shot_picker_selected(&self) -> Option<usize> {
        self.picker.as_ref().and_then(|p| p.selected)
    }

    /// What a blink of its search's caret does: the search alone is drawn again (no scene's window is in front, so no
    /// caret blinks by itself).
    pub fn shot_picker_blink(&self, cx: &mut Context<Self>) {
        if let Some(picker) = &self.picker {
            picker.search.update(cx, |_, cx| cx.notify());
        }
    }

    /// This Computer's rows beside the picker, while open.
    pub fn shot_computer_rows(&self) -> Option<Vec<PickerRow>> {
        self.picker
            .as_ref()
            .and_then(|p| p.computer.as_ref().map(|(rows, _)| rows.clone()))
    }

    /// The picker's search box.
    pub fn shot_search(&self) -> Option<Entity<NameInput>> {
        self.picker.as_ref().map(|p| p.search.clone())
    }

    /// The `@` list's rows as drawn now (headings, files, agents and skills).
    pub fn shot_at_rows(&self, cx: &App) -> Vec<AtRow> {
        self.at_rows_now(cx)
    }

    /// The paths of the `@` list's ranked files, in order.
    pub fn shot_at_paths(&self) -> Vec<String> {
        self.at
            .as_ref()
            .map_or_else(Vec::new, |a| a.hits.iter().map(|h| h.rel.clone()).collect())
    }

    /// Whether the `@` or `/` list is scrolled off its top.
    pub fn shot_list_scrolled(&self) -> bool {
        self.slash_scroll.offset().y != gpui::px(0.)
    }

    /// The `@` list's selected pick (none: it is closed).
    pub fn shot_at_selected(&self) -> Option<usize> {
        self.at.as_ref().map(|a| a.selected)
    }

    /// What the `@` list says of its agents and skills now.
    pub fn shot_at_note(&self, cx: &App) -> Option<&'static str> {
        self.at.as_ref()?;
        at_list_note(&self.catalog_lookup(cx))
    }

    /// The `/` list's text and its selected pick (none: it is closed).
    pub fn shot_slash(&self) -> Option<(String, usize)> {
        self.slash.as_ref().map(|l| (l.query.clone(), l.selected))
    }

    /// What the `/` list says in place of rows now.
    pub fn shot_slash_note(&self, cx: &App) -> Option<&'static str> {
        self.slash.as_ref()?;
        Some(slash_note(
            &self.catalog_lookup(cx),
            &self.slash_rows_now(cx),
        ))
        .flatten()
    }

    /// The `/` list's rows as drawn now (headings and commands).
    pub fn shot_slash_rows(&self, cx: &App) -> Vec<SlashRow> {
        self.slash_rows_now(cx)
    }

    /// Where the `/` list's row number `row` (headings count) was last laid out.
    pub fn shot_slash_row(&self, row: usize) -> Option<gpui::Bounds<gpui::Pixels>> {
        self.slash_scroll.bounds_for_item(row)
    }

    /// Where the open menu's row saying `label` was last laid out.
    pub fn shot_menu_row(&self, label: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
        self.menu_rows.borrow().get(label).copied()
    }

    /// The words of the open menu's rows, top to bottom (as last laid out).
    pub fn shot_menu_labels(&self) -> Vec<String> {
        let rows = self.menu_rows.borrow();
        let mut labels: Vec<(&String, &gpui::Bounds<gpui::Pixels>)> = rows.iter().collect();
        labels.sort_by(|a, b| a.1.top().partial_cmp(&b.1.top()).expect("a number"));
        labels.into_iter().map(|(l, _)| l.clone()).collect()
    }

    /// The model menu's rows as drawn now (what `model_rows` makes of the lookup and the start
    /// the menu shows as current).
    pub fn shot_model_rows(&self, cx: &App) -> Vec<ModelRow> {
        let applies = self
            .provider
            .map_or(Applies::Live, |p| p.applies(ChangeKind::Model));
        model_rows(
            &self.catalog_lookup(cx),
            &self.shown_start(cx),
            applies,
            &self.new_models(cx),
        )
    }

    /// The mode menu's rows as drawn now (what `mode_rows` makes of the mode in force).
    pub fn shot_mode_rows(&self, cx: &App) -> Vec<ModeRow> {
        self.mode_rows_now(cx)
    }

    /// The usage the agent's View Usage shows, as if it had been read now, and what the agent
    /// said of its limits.
    pub fn shot_usage(
        &mut self,
        found: Lookup<Vec<UsageGroup>>,
        limits: Vec<RateLimit>,
        cx: &mut Context<Self>,
    ) {
        if let Some(provider) = self.provider {
            let agent = provider.info().name;
            cx.update_default_global(|c: &mut Catalogs, _| {
                c.set_usage(agent, found, std::time::Instant::now());
                for limit in limits {
                    c.note_limit(agent, limit);
                }
            });
        }
        cx.notify();
    }

    /// Make the reading `secs` old (as if it had been read that long ago).
    pub fn shot_age_usage(&mut self, secs: u64, cx: &mut Context<Self>) {
        if let Some(provider) = self.provider {
            let agent = provider.info().name;
            cx.update_default_global(|c: &mut Catalogs, _| {
                if let Some(found) = c.usage_last(agent).cloned() {
                    let then = std::time::Instant::now()
                        .checked_sub(std::time::Duration::from_secs(secs))
                        .expect("an instant that far back");
                    c.set_usage(agent, found, then);
                }
            });
        }
        cx.notify();
    }

    /// The usage lines as drawn now.
    pub fn shot_usage_rows(&self, cx: &App) -> Vec<UsageRow> {
        self.usage_rows_now(cx)
    }

    /// The usage the agent's catalog holds now (none: not asked, or stale).
    pub fn shot_usage_lookup(&self, cx: &App) -> Option<Lookup<Vec<UsageGroup>>> {
        let agent = self.provider?.info().name;
        cx.try_global::<Catalogs>()?
            .usage(agent, std::time::Instant::now())
            .cloned()
    }

    /// The folder the agent starts (or runs) in.
    pub fn shot_cwd(&self) -> PathBuf {
        self.start.cwd.clone()
    }

    /// Put the tab in `folder` on `branch` (the branch chip), as a scene sets the place without
    /// reading a disk.
    pub fn shot_place(&mut self, folder: PathBuf, branch: Option<String>, cx: &mut Context<Self>) {
        self.branch = branch;
        self.start.cwd = folder;
        self.refresh_picker(cx);
        cx.notify();
    }
}

/// A warning dot on a bottom-row button (the clock's, the gauge's): `LIMIT_DOT` of `warn` in a
/// `BADGE_RING` ring of the box's own colour (`ring`), so it reads cut out of the icon it sits
/// on (chore 33); the dot where it always was, the ring round it.
fn badge(
    warn: alacritty_terminal::vte::ansi::Rgb,
    ring: alacritty_terminal::vte::ansi::Rgb,
) -> Div {
    div()
        .absolute()
        .top(px(4. - BADGE_RING))
        .right(px(4. - BADGE_RING))
        .size(px(LIMIT_DOT + 2. * BADGE_RING))
        .rounded_full()
        .border(px(BADGE_RING))
        .border_color(hsla(ring))
        .bg(hsla(warn))
}

/// How far the send notch's shape reaches in from the box's bottom-right corner (the send
/// circle's inset and size, the gap round it and a `JOINT` corner), and how far it runs past it.
const NOTCH_REACH: f32 =
    SEND + NOTCH_GAP + JOINT + SEND_INSET - fuxx_ui::components::folder_tab::OUTER_INSET;
const NOTCH_OVER: f32 = 2.0;

/// The send notch cut from the inner box's bottom-right, one shape in the outer colour painted
/// first (under the box's text and controls): from the box's right edge round a `JOINT` corner,
/// along the cut round the send circle (`SEND / 2 + NOTCH_GAP` about its centre), round the
/// other `JOINT` corner into the box's bottom edge, then out 2 pt past the box (over its lit
/// edge) and back; then the inner box's lit edge along the same wave
/// (your report, 2026-11-22: "you're losing the border on the curve"), 1 pt in the edge's
/// lower colour, 0.5 pt outside the box. Both are SVG sprites (`assets/icons/shapes/notch-*`;
/// paths cost the GPU a whole-window pass each, 2026-11-25).
fn notch(c: &Colors) -> impl IntoElement {
    use fuxx_ui::icons::Icon;
    use gpui::{Bounds, canvas, point, size};
    let (outer, rim) = (hsla(c.outer), hsla(c.glow_bottom));
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            let side = px(NOTCH_REACH + NOTCH_OVER);
            let square = Bounds::new(
                point(
                    bounds.right() - px(NOTCH_REACH),
                    bounds.bottom() - px(NOTCH_REACH),
                ),
                size(side, side),
            );
            for (shape, color) in [(Icon::NotchFill, outer), (Icon::NotchEdge, rim)] {
                let _ = window.paint_svg(
                    square,
                    shape.path().into(),
                    None,
                    Default::default(),
                    color,
                    cx,
                );
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

impl AgentTab {
    /// The box's sweep while it runs (the lead designer's spec, 2026-11-22): one comet of the
    /// accent round the inner box's rim, or (reduce motion, or Animations off) the rim tinted
    /// and fading back. Built only while it runs: once over, nothing is drawn or asked for.
    fn sweep_layer(&self, c: &Colors, cx: &App) -> Option<AnyElement> {
        use crate::agent_sweep::{DELAY_MS, LAP_MS, STILL_MS};
        use gpui::{Animation, AnimationExt};
        let at = self.sweep_at?;
        let still =
            cx.reduce_motion() || !fuxx_ui::platform::reduce_motion::Motion::get(cx).animations;
        let total = if still { STILL_MS } else { DELAY_MS + LAP_MS };
        if at.elapsed().as_secs_f32() * 1000. > total {
            return None;
        }
        let ink = SweepInk {
            // A question waiting (batch 3, chore 8): the lap in the waiting colour.
            accent: if self.asking() { c.ask_edge } else { c.accent },
            glow: c.glow_top,
            dark: c.page_is_dark,
        };
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .with_animation(
                    ("agent-sweep", self.sweeps),
                    Animation::new(std::time::Duration::from_millis(total as u64)),
                    move |d, t| {
                        let ms = t * total;
                        d.child(
                            gpui::canvas(
                                |_, _, _| (),
                                move |bounds, _, window, _| {
                                    paint_sweep(window, bounds, ms, still, ink)
                                },
                            )
                            .size_full(),
                        )
                    },
                )
                .into_any_element(),
        )
    }
}

/// The sweep's colours: the accent, the rim's top (a light theme's tail fades toward it), and
/// whether the page is dark.
#[derive(Clone, Copy)]
struct SweepInk {
    accent: alacritty_terminal::vte::ansi::Rgb,
    glow: alacritty_terminal::vte::ansi::Rgb,
    dark: bool,
}

/// One frame of the sweep `ms` in, over the inner box (`bounds`): the comet's tail in
/// `agent_sweep::PIECES` strokes along the rim, coloured by how far behind the head each is, a
/// soft glow under the head; or, `still`, the whole rim tinted and fading.
fn paint_sweep(
    window: &mut Window,
    bounds: gpui::Bounds<gpui::Pixels>,
    ms: f32,
    still: bool,
    ink: SweepInk,
) {
    use crate::agent_sweep::{GLOW, Notch, PIECES, STILL_MS, Shape, TAIL, frame, outline};
    use fuxx_ui::components::folder_tab::OUTER_INSET;
    let (x0, y0) = (f32::from(bounds.left()), f32::from(bounds.top()));
    let (x1, y1) = (f32::from(bounds.right()), f32::from(bounds.bottom()));
    let (right, bottom) = (x1 + OUTER_INSET, y1 + OUTER_INSET);
    let rim = outline(
        x0,
        y0,
        x1,
        y1,
        Shape {
            top_left: 12.,
            top_right: 12.,
            bottom_left: BUTTON / 2. + CONTROL_INSET,
            notch: Notch {
                centre: (
                    right - SEND_INSET - SEND / 2.,
                    bottom - SEND_INSET - SEND / 2.,
                ),
                cut: SEND / 2. + NOTCH_GAP,
                joint: JOINT,
            },
        },
    );
    let length = rim.length();
    // Chore 46: no paths (each batch costs a whole-window MSAA pass every frame it runs).
    let stroke = |window: &mut Window, pts: &[(f32, f32)], width: f32, color: gpui::Hsla| {
        fuxx_ui::components::strokes::paint(window, pts, width, color);
    };
    if still {
        let alpha = 0.45 * (1. - ms / STILL_MS).max(0.);
        stroke(
            window,
            &rim.span(0., length),
            1.,
            hsla(ink.accent).opacity(alpha),
        );
        return;
    }
    let Some(f) = frame(ms).filter(|f| f.fade > 0.) else {
        return;
    };
    let (head, tail) = (f.head * length, TAIL * length);
    // The landing: the whole rim lights once as the comet comes home.
    if f.landing > 0. {
        let lit = if ink.dark { 0.45 } else { 0.35 };
        stroke(
            window,
            &rim.span(0., length),
            1.5,
            hsla(ink.accent).opacity(lit * f.landing),
        );
    }
    let width = if ink.dark { 2.0 } else { 1.75 };
    for k in 0..PIECES {
        let (near, far) = (k as f32 / PIECES as f32, (k + 1) as f32 / PIECES as f32);
        let (a, b) = (head - tail * far, head - tail * near);
        if b <= 0. {
            break;
        }
        let (color, alpha) =
            crate::agent_sweep::ink((near + far) / 2., ink.dark, ink.accent, ink.glow);
        stroke(
            window,
            &rim.span(a, b),
            width,
            hsla(color).opacity(alpha * f.fade),
        );
    }
    // The head: a glowing point, round layers (the brightest in the head's own colour).
    let (hx, hy) = rim.at(head);
    let (head_ink, _) = crate::agent_sweep::ink(0., ink.dark, ink.accent, ink.glow);
    for (i, &(r, dark_a, light_a)) in GLOW.iter().enumerate() {
        let color = if i + 1 == GLOW.len() {
            head_ink
        } else {
            ink.accent
        };
        let a = if ink.dark { dark_a } else { light_a } * f.fade;
        window.paint_quad(
            gpui::fill(
                gpui::Bounds::new(
                    point(px(hx - r), px(hy - r)),
                    gpui::size(px(r * 2.), px(r * 2.)),
                ),
                hsla(color).opacity(a),
            )
            .corner_radii(px(r)),
        );
    }
}

/// A control pill in the box's bottom row (the designer's details): `CHIP_H` tall, round, on
/// `control`; an optional icon (14, then 6), its words at 13 in `dim`, then a chevron-down (12)
/// 4 after them.
fn control_pill(
    id: &'static str,
    glyph: Option<fuxx_ui::icons::Icon>,
    text: String,
    c: &Colors,
) -> Stateful<Div> {
    use fuxx_ui::icons::{Icon, icon};
    let dim = hsla(c.dim);
    div()
        .id(id)
        .flex_none()
        .h(px(CHIP_H))
        .px(px(PILL_ROOM))
        .flex()
        .items_center()
        .rounded(px(CHIP_H / 2.))
        .text_size(px(13.))
        .text_color(dim)
        .children(glyph.map(|g| div().flex_none().mr(px(6.)).child(icon(g, px(14.), dim))))
        // Cut with "…" when the pill is let shrink (the model's, on a narrow footer).
        .child(
            div()
                .min_w(px(0.))
                .truncate()
                .child(SharedString::from(text)),
        )
        .child(
            div()
                .flex_none()
                .ml(px(4.))
                .child(icon(Icon::ChevronDown, px(12.), dim)),
        )
}

#[cfg(test)]
mod tests;
