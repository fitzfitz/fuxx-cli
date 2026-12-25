//! How command blocks look (M11l): the gutter bars in the terminal's left padding and the hover
//! chip's words (the hairline above each prompt was removed on 2026-11-10). Pure: `terminal_view` paints and hit-tests
//! with these.

use alacritty_terminal::index::Line;
use alacritty_terminal::vte::ansi::Rgb;

use fuxx_term::blocks::Outcome;
use fuxx_term::grid::BlockView;
use fuxx_ui::theme::UiColors;

/// A block's bar: its width, its width while hovered or chosen, and its corner radius.
pub const GUTTER_BAR: f32 = 2.0;
pub const GUTTER_BAR_ACTIVE: f32 = 3.0;
pub const BAR_RADIUS: f32 = 1.0;
/// How far left of the grid's origin the bar's centre sits (less in a split).
pub const GUTTER_INSET: f32 = 8.0;
pub const SPLIT_GUTTER_INSET: f32 = 6.0;
/// Bars stop this far short of a block's first and last rows, so stacked blocks stay apart.
pub const BAR_END_GAP: f32 = 1.0;
/// The chip (one terminal row tall): its gap right of the gutter, its corner radius and side
/// padding.
pub const CHIP_GAP: f32 = 4.0;
pub const CHIP_RADIUS: f32 = 6.0;
pub const CHIP_PAD: f32 = 8.0;
/// The command's first line is cut to this many characters (then `…`).
pub const CHIP_CMD_CHARS: usize = 40;
/// Below this grid width the buttons take their short names.
pub const CHIP_NARROW: f32 = 220.0;
/// The chip at its narrowest: the short buttons and the outcome, the command hidden. It keeps
/// this width over a right prompt that leaves less room (it overlaps it then).
pub const CHIP_MIN_WIDTH: f32 = 197.0;
/// The least room the long buttons and the outcome fit in; with less, the buttons are short.
pub const CHIP_LONG_MIN: f32 = 282.0;
/// The chip goes this long after the pointer leaves the gutter and the chip.
pub const CHIP_HIDE_MS: u64 = 150;

/// A block's bar colour: red for a failed command, the working colour while it runs, quiet
/// otherwise (exit 0, or not reported).
pub fn bar_color(outcome: Outcome, ui: &UiColors) -> Rgb {
    match outcome {
        Outcome::Ok | Outcome::Unknown => ui.block_ok,
        Outcome::Failed(_) => ui.block_failed,
        Outcome::Running => ui.block_running,
    }
}

/// How far left of the grid's origin the bars' centre sits.
pub fn gutter_x(split: bool) -> f32 {
    if split {
        SPLIT_GUTTER_INSET
    } else {
        GUTTER_INSET
    }
}

/// The chip's first words: the exit code, `running`, or nothing when it wasn't reported.
pub fn chip_outcome(outcome: Outcome) -> Option<String> {
    match outcome {
        Outcome::Ok => Some("exit 0".into()),
        Outcome::Failed(n) => Some(format!("exit {n}")),
        Outcome::Running => Some("running".into()),
        Outcome::Unknown => None,
    }
}

/// The command as the chip shows it: its first line, cut to `CHIP_CMD_CHARS` with `…`.
pub fn chip_command(cmd: &str) -> String {
    let first = cmd.lines().next().unwrap_or("");
    if first.chars().count() <= CHIP_CMD_CHARS {
        return first.to_string();
    }
    let mut cut: String = first.chars().take(CHIP_CMD_CHARS).collect();
    cut.push('…');
    cut
}

/// The chip's three buttons: short in a grid narrower than `CHIP_NARROW`, or when the chip has
/// less `room` (to a right prompt, or the grid's edge) than the long ones need.
pub fn chip_buttons(grid_width: f32, room: f32) -> [&'static str; 3] {
    if grid_width < CHIP_NARROW || room < CHIP_LONG_MIN {
        ["Cmd", "Output", "Rerun"]
    } else {
        ["Copy command", "Copy output", "Rerun"]
    }
}

/// The chip's left side as one line: the outcome, ` · `, and the command, whichever of them
/// there are (the chip lays the parts out side by side; the shots read them this way, and a
/// dragged block's chip says it, M11aa Task 11).
pub fn chip_label(outcome: Outcome, cmd: Option<&str>) -> String {
    let parts: Vec<String> = [chip_outcome(outcome), cmd.map(chip_command)]
        .into_iter()
        .flatten()
        .collect();
    parts.join(" · ")
}

/// The outcome's colour on the chip: a failure in the red bar's colour held to text contrast
/// on the chip's `panel`, anything else in `text_dim`.
pub fn outcome_ink(outcome: Outcome, ui: &UiColors) -> Rgb {
    match outcome {
        Outcome::Failed(_) => fuxx_ui::theme::tokens::ensure_contrast(
            ui.block_failed,
            ui.panel,
            fuxx_ui::theme::tokens::TEXT_MIN,
        ),
        _ => ui.text_dim,
    }
}

/// A disabled chip button: `text_dim` at this opacity.
pub const DISABLED_ALPHA: f32 = 0.5;

/// A disabled chip button's colour: `text_dim` at `DISABLED_ALPHA` over the chip's `panel`.
/// Disabled controls are exempt from the text floor; this keeps them apart from enabled ones on
/// every theme (Latte's `text_dim` and `text_faint` are nearly the same colour).
pub fn disabled_ink(ui: &UiColors) -> Rgb {
    fuxx_ui::theme::mix(ui.panel, ui.text_dim, DISABLED_ALPHA)
}

/// Where a block's gutter can be pointed at, in window points (`top..bottom`): its prompt and
/// command rows, or the whole block when chosen. `id_index` points into the list of ids painted
/// with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GutterHit {
    pub id_index: usize,
    pub top: f32,
    pub bottom: f32,
}

/// The hit under window `y`, if any.
pub fn hit_at(hits: &[GutterHit], y: f32) -> Option<GutterHit> {
    hits.iter().copied().find(|h| h.top <= y && y < h.bottom)
}

/// The viewport rows a block's bar covers, clamped to the `rows` shown: its prompt and command,
/// or, chosen, the whole block. None when they are all off the screen.
pub fn bar_rows(block: &BlockView, rows: usize) -> Option<(i32, i32)> {
    let (top, mut bottom) = block.prompt;
    if block.chosen
        && let Some((_, last)) = block.output
    {
        bottom = bottom.max(last);
    }
    let (top, bottom) = (top.max(0), bottom.min(rows as i32 - 1));
    (top <= bottom).then_some((top, bottom))
}

/// The chip's words in a row `height` tall: their size, their line (the row inside the panel's
/// 1 pt edges) and the buttons' hover fill.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChipText {
    pub size: f32,
    pub line: f32,
    pub button: f32,
}

/// The chip's text: 11 pt, `text::META` until M11al made that 12.5 for the sidebar; the chip
/// sits in a terminal row, sized by the terminal's font, so it keeps its 11 (as the status bar
/// keeps its own 12, plan-time call 8).
const CHIP_TEXT: f32 = 11.0;

/// `CHIP_TEXT` (11 pt) on the row's inside; in a row too short for it (a terminal font under
/// about 11 pt), smaller, so the glyphs stay inside the row. The hover fill is the row less 2 pt
/// a side, and never shorter than the text (nor taller than the inside).
pub fn chip_text(height: f32) -> ChipText {
    let line = (height - 2.0).max(0.0);
    let size = CHIP_TEXT.min(line * 0.75);
    let button = (height - 4.0).max(size + 2.0).min(line);
    ChipText { size, line, button }
}

/// The chip's top: the command row's top, moved up so the chip (`height`, one row) stays above
/// `grid_bottom` (and no higher than `grid_top`).
pub fn chip_top(cmd_top: f32, grid_top: f32, grid_bottom: f32, height: f32) -> f32 {
    cmd_top.min(grid_bottom - height).max(grid_top)
}

/// Where a row's right prompt starts: the column of its last run of text when two or more
/// blank cells come before it (zsh's RPROMPT, drawn at the right with a gap). None when the
/// row's text runs from its start with at most one blank between words, or there is none.
pub fn right_run<T>(cells: &[T], blank: impl Fn(&T) -> bool) -> Option<usize> {
    let end = cells.iter().rposition(|c| !blank(c))?;
    let mut col = end;
    loop {
        // `col` is the run's first cell so far; look at the two before it.
        match col {
            0 | 1 => return None,
            _ if blank(&cells[col - 1]) && blank(&cells[col - 2]) => return Some(col),
            _ => col -= 1,
        }
    }
}

/// The furthest right the chip may reach: a cell before a right prompt starting at column
/// `run`, else the grid's right edge (and never past it).
pub fn chip_limit(grid_left: f32, grid_right: f32, cell_width: f32, run: Option<usize>) -> f32 {
    match run {
        Some(col) => (grid_left + cell_width * (col as f32 - 1.0)).min(grid_right),
        None => grid_right,
    }
}

/// The chip's widest: its `room` (from its left edge to `chip_limit`), but never under
/// `CHIP_MIN_WIDTH` (it overlaps a right prompt then), and never past the grid's edge (`grid_room`
/// from its left edge).
pub fn chip_max_width(room: f32, grid_room: f32) -> f32 {
    room.max(CHIP_MIN_WIDTH).min(grid_room).max(0.0)
}

/// What ⇧⌘↑ / ⇧⌘↓ do (M11l §4): pick block `To(i)`, clear the choice and go to the bottom,
/// or nothing.
#[derive(Debug, PartialEq, Eq)]
pub enum Jump {
    To(usize),
    Bottom,
    Stay,
}

/// ⇧⌘↑ (`up`) or ⇧⌘↓ over `blocks` (each one's first prompt row and whether it is all in
/// view, oldest first) from the `chosen` one. The caller scrolls to a `To` block's prompt
/// unless it is all in view.
pub fn jump(blocks: &[(Line, bool)], chosen: Option<usize>, up: bool) -> Jump {
    let chosen = chosen.filter(|&i| i < blocks.len());
    match (chosen, up) {
        // Nothing chosen: ⇧⌘↑ picks the newest block, ⇧⌘↓ has nowhere to go.
        (None, true) if !blocks.is_empty() => Jump::To(blocks.len() - 1),
        (None, _) => Jump::Stay,
        (Some(0), true) => Jump::Stay,
        (Some(i), true) => Jump::To(i - 1),
        // Past the newest: back to the bottom, nothing chosen.
        (Some(i), false) if i + 1 == blocks.len() => Jump::Bottom,
        (Some(i), false) => Jump::To(i + 1),
    }
}

/// The block an action applies to: the chosen one, else the newest finished one.
pub fn target(
    blocks_len: usize,
    chosen: Option<usize>,
    newest_done: Option<usize>,
) -> Option<usize> {
    chosen.or(newest_done).filter(|&i| i < blocks_len)
}

/// Why Rerun won't type a block's command (M11l §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The shell isn't at a prompt (or isn't known to be), or the alternate screen is up.
    NotAtPrompt,
    /// Something is typed at the prompt already.
    Typed,
    /// The block has no recorded command.
    NoCommand,
    /// The command holds control characters (other than tab and newline).
    Control,
    /// A multi-line command, and the shell didn't ask for bracketed paste.
    MultiLineUnbracketed,
    /// The block's tag wasn't written by this terminal's tagger since it started (a forged
    /// tag, or one from a snapshot).
    NotThisRun,
}

/// The text Rerun pastes for `cmd`, never with a `\r`, or why it won't.
pub fn rerun_text(
    cmd: Option<&str>,
    prompt_ready: bool,
    at_input_start: bool,
    bracketed: bool,
    alt_screen: bool,
) -> Result<String, Refusal> {
    if !prompt_ready || alt_screen {
        return Err(Refusal::NotAtPrompt);
    }
    if !at_input_start {
        return Err(Refusal::Typed);
    }
    let cmd = cmd.filter(|c| !c.is_empty()).ok_or(Refusal::NoCommand)?;
    // `char::is_control` is C0, DEL and C1: ESC (so no `ESC [201~` ending a bracketed paste
    // early), BEL, and `\r` (so it never runs), among them.
    if cmd
        .chars()
        .any(|c| c.is_control() && c != '\t' && c != '\n')
    {
        return Err(Refusal::Control);
    }
    // Unbracketed, the shell would take each newline as Return.
    if cmd.contains('\n') && !bracketed {
        return Err(Refusal::MultiLineUnbracketed);
    }
    Ok(cmd.to_string())
}

/// What a double-click on a folder in Files types into the terminal (2026-11-10, your call):
/// `cd -- '<folder>'` and Return, the folder single-quoted (a `'` in it closed, escaped and
/// reopened), only at an empty prompt, as Rerun (`rerun_text`'s rules).
pub fn cd_bytes(folder: &str, facts: fuxx_term::blocks::RerunFacts) -> Result<Vec<u8>, Refusal> {
    let quoted = format!("'{}'", folder.replace('\'', r"'\''"));
    let cmd = rerun_text(
        Some(&format!("cd -- {quoted}")),
        facts.prompt_ready,
        facts.at_input_start,
        facts.bracketed,
        facts.alt_screen,
    )?;
    if cmd.contains('\n') {
        return Err(Refusal::Control); // one line only: a newline would run part of it
    }
    Ok(format!("{cmd}\r").into_bytes())
}

/// `rerun_text` for a block this terminal's tagger may not have written.
pub fn rerun(facts: fuxx_term::blocks::RerunFacts, cmd: Option<&str>) -> Result<String, Refusal> {
    if !facts.ours {
        return Err(Refusal::NotThisRun);
    }
    rerun_text(
        cmd,
        facts.prompt_ready,
        facts.at_input_start,
        facts.bracketed,
        facts.alt_screen,
    )
}

/// The bytes Rerun sends for `cmd`: `rerun`'s text, pasted bracketed exactly when the facts
/// that allowed it said the shell asked for bracketed paste (the mode is read once).
pub fn rerun_bytes(
    facts: fuxx_term::blocks::RerunFacts,
    cmd: Option<&str>,
) -> Result<Vec<u8>, Refusal> {
    let text = rerun(facts, cmd)?;
    Ok(fuxx_term::keys::paste_bytes(&text, facts.bracketed))
}

/// Which of the chip's three buttons (Copy command, Copy output, Rerun) are enabled: Copy
/// command needs a recorded command, Copy output some output, Rerun when `rerun` allows it.
pub fn chip_enabled(has_cmd: bool, has_output: bool, rerun: Result<(), Refusal>) -> [bool; 3] {
    [has_cmd, has_output, rerun.is_ok()]
}

/// What a copy writes to the clipboard: `text`, or nothing when it is empty (an empty copy
/// would only wipe what was there).
pub fn clipboard_text(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.is_empty())
}

/// What a disabled Rerun's tooltip says.
pub fn refusal_tip(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::NotAtPrompt => "Rerun needs the shell at its prompt",
        Refusal::Typed => "Rerun needs an empty prompt",
        Refusal::NoCommand => "No command was recorded for this block",
        Refusal::Control => "The command has control characters",
        Refusal::MultiLineUnbracketed => "The shell can't take a multi-line command pasted",
        Refusal::NotThisRun => {
            "Only commands run since fuxx connected to this session can be rerun"
        }
    }
}

/// Copy Command and Output: `$ <command>`, a newline, the output.
pub fn with_command(cmd: &str, output: &str) -> String {
    format!("$ {cmd}\n{output}")
}

/// A command block dragged by its chip's command (M11aa Task 11): which block, its command and
/// outcome as the chip showed them, and its terminal, whose grid its output is read from when
/// it is dropped on an agent tab (`Workspace::attach_block`).
#[derive(Clone)]
pub struct BlockDrag {
    pub id: String,
    pub command: Option<String>,
    pub outcome: Outcome,
    pub core: fuxx_term::terminal::TerminalCore,
}

/// Without its terminal (which has no `Debug`).
impl std::fmt::Debug for BlockDrag {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BlockDrag")
            .field("id", &self.id)
            .field("command", &self.command)
            .field("outcome", &self.outcome)
            .finish_non_exhaustive()
    }
}

/// The same block: a block id names one terminal's block (each terminal's ids start at a
/// random number, `blocks::Tagger::new`), so the terminal isn't compared.
impl PartialEq for BlockDrag {
    fn eq(&self, other: &Self) -> bool {
        (&self.id, &self.command, self.outcome) == (&other.id, &other.command, other.outcome)
    }
}

/// The most output bytes a dropped block attaches (its tail).
pub const ATTACH_CAP: usize = 64 * 1024;

/// What a dropped block attaches to your next message: `$ <command>` (none without a command),
/// `(exit <code>)` (only for a reported code: `Ok` is exit 0, `Failed(code)`), then the output;
/// over `ATTACH_CAP` bytes only its tail is kept (from a character boundary), under a first line
/// `… (earlier output cut)`.
pub fn attachment_text(command: Option<&str>, outcome: Outcome, output: &str) -> String {
    let mut body = String::new();
    let code = match outcome {
        Outcome::Ok => Some(0),
        Outcome::Failed(code) => Some(code),
        Outcome::Unknown | Outcome::Running => None,
    };
    if let Some(code) = code {
        body.push_str(&format!("(exit {code})\n"));
    }
    if output.len() > ATTACH_CAP {
        let mut start = output.len() - ATTACH_CAP;
        while !output.is_char_boundary(start) {
            start += 1;
        }
        body.push_str("… (earlier output cut)\n");
        body.push_str(&output[start..]);
    } else {
        body.push_str(output);
    }
    match command {
        Some(cmd) => with_command(cmd, &body),
        None => body,
    }
}

#[cfg(test)]
#[path = "block_view_tests.rs"]
mod tests;
