//! A terminal's screen (Arch 2b split): snapshots, text, command blocks, scrolling and the
//! selection.

use super::*;

impl TerminalCore {
    /// The allowed-scheme link under `point`, if any. The point is clamped to the grid under
    /// the same lock, so one computed from a stale display offset can't index out of range.
    pub fn link_at(&self, point: Point) -> Option<Link> {
        let term = &self.shared.lock().term;
        let point = point.grid_clamp(term, Boundary::Grid);
        self.links.lock().unwrap().find(term, point)
    }

    /// The file-path-looking text under `point`, if any (whether the file exists is the
    /// caller's to check, off the UI thread). Clamped as `link_at` is.
    pub fn path_at(&self, point: Point) -> Option<Link> {
        let term = &self.shared.lock().term;
        let point = point.grid_clamp(term, Boundary::Grid);
        self.paths.lock().unwrap().find(term, point)
    }

    /// Begin a selection of kind `ty` anchored at `point` (replaces any existing one).
    /// The point is clamped to the grid under the same lock.
    pub fn start_selection(&self, ty: SelectionType, point: Point, side: Side) {
        let term = &mut self.shared.lock().term;
        let point = point.grid_clamp(term, Boundary::Grid);
        term.selection = Some(Selection::new(ty, point, side));
    }

    /// Move the selection's moving end; with no selection, starts a simple one here.
    /// The point is clamped to the grid under the same lock.
    pub fn extend_selection(&self, point: Point, side: Side) {
        let term = &mut self.shared.lock().term;
        let point = point.grid_clamp(term, Boundary::Grid);
        match term.selection.as_mut() {
            Some(sel) => sel.update(point, side),
            None => term.selection = Some(Selection::new(SelectionType::Simple, point, side)),
        }
    }

    /// Select everything: the history and the screen (the right-click menu's Select All).
    pub fn select_all(&self) {
        let term = &mut self.shared.lock().term;
        let (top, bottom) = (term.topmost_line(), term.bottommost_line());
        let mut sel = Selection::new(
            SelectionType::Lines,
            Point::new(top, alacritty_terminal::index::Column(0)),
            Side::Left,
        );
        sel.update(Point::new(bottom, term.last_column()), Side::Right);
        term.selection = Some(sel);
    }

    /// Where a menu opened from the keyboard goes (⇧F10): the selection's end while it is on
    /// screen, else the cursor; a cell of the screen as (column, row).
    pub fn menu_cell(&self) -> (usize, usize) {
        let term = &self.shared.lock().term;
        let offset = term.grid().display_offset() as i32;
        let rows = term.screen_lines() as i32;
        let on_screen = |p: Point| {
            let row = p.line.0 + offset;
            (0..rows)
                .contains(&row)
                .then_some((p.column.0, row as usize))
        };
        term.selection
            .as_ref()
            .and_then(|s| s.to_range(term))
            .and_then(|r| on_screen(r.end))
            .or_else(|| on_screen(term.grid().cursor.point))
            .unwrap_or((0, 0))
    }

    /// The selected text, or `None` when nothing is selected.
    pub fn selection_text(&self) -> Option<String> {
        self.shared.lock().term.selection_to_string()
    }

    /// Scroll the view through history (positive `Delta` = up).
    pub fn scroll(&self, scroll: Scroll) {
        self.shared.lock().term.scroll_display(scroll);
    }

    /// Lines the view is scrolled up from the live bottom (0 = live).
    pub fn display_offset(&self) -> usize {
        self.shared.lock().term.grid().display_offset()
    }

    /// The last `n` non-blank lines of the live screen, for the status heuristics.
    pub fn tail_text(&self, n: usize) -> String {
        grid::screen_tail_text(&self.shared.lock().term, n)
    }

    /// The terminal's text for a scripting read.
    pub fn text(&self, scope: grid::TextScope) -> String {
        grid::text_lines(&self.shared.lock().term, scope)
    }

    pub fn snapshot(&self) -> GridSnapshot {
        // Copy the theme out first so its lock is not held while the terminal is locked.
        let theme = self.theme();
        // Under one lock, so the clears match the screen.
        let shared = self.shared.lock();
        GridSnapshot {
            clears: shared.clears.count,
            ..grid::snapshot(&shared.term, &theme)
        }
    }

    /// Read the `Term` under its lock, with the clears so far (M11ab: the card view's column and
    /// the rows it paints, read in one go per frame).
    pub fn read_term<R>(&self, f: impl FnOnce(&Term<Listener>, u64) -> R) -> R {
        let shared = self.shared.lock();
        f(&shared.term, shared.clears.count)
    }

    /// `snapshot` with the command blocks to draw (M11l), under the same lock: the viewport
    /// and 8 rows below it, plus the `chosen` block wherever it is in scrollback.
    pub fn snapshot_with_blocks(&self, chosen: Option<&str>) -> GridSnapshot {
        let theme = self.theme();
        let shared = self.shared.lock();
        let blocks = blocks::visible(&shared.term, chosen);
        GridSnapshot {
            clears: shared.clears.count,
            blocks,
            ..grid::snapshot(&shared.term, &theme)
        }
    }

    /// The top row of the prompt shown now, if it is tagged, counted from the top of the
    /// scrollback (stable while it scrolls). For tests: the view no longer draws anything there.
    #[cfg(test)]
    pub fn live_prompt_from_top(&self) -> Option<i64> {
        let shared = self.shared.lock();
        let history = shared.term.grid().history_size() as i64;
        blocks::live_prompt(&shared.term).map(|line| i64::from(line.0) + history)
    }

    /// Every command block in the grid, oldest first (none on the alternate screen). Reads the
    /// whole scrollback under the Term lock: on a keypress or off the UI thread only, never per
    /// frame (`snapshot_with_blocks` is the per-frame read).
    pub fn blocks(&self) -> Vec<Block> {
        blocks::list(&self.shared.lock().term)
    }

    /// Block `id`'s output text; none when it is gone. Finds it with a column-0 scan, then
    /// reads its rows: call it off the UI thread.
    pub fn block_output(&self, id: &str) -> Option<String> {
        blocks::output_text(&self.shared.lock().term, id)
    }

    /// Block `id`'s output text and its outcome now (one scan); none when it is gone. Off the
    /// UI thread, as `block_output`.
    pub fn block_output_and_outcome(&self, id: &str) -> Option<(String, crate::blocks::Outcome)> {
        blocks::output_and_outcome(&self.shared.lock().term, id)
    }

    /// Block `id`'s command line, if it is still in the grid and was recorded (one column-0
    /// scan; only the matching tag is decoded).
    pub fn block_cmd(&self, id: &str) -> Option<String> {
        blocks::block_cmd(&self.shared.lock().term, id)
    }

    /// A prompt is shown and where typing starts at it is known (false after a reattach until
    /// the next prompt). The view reads it for ⌘Z (the 2026-11-24 chores) and through
    /// `rerun_facts`.
    pub fn prompt_ready(&self) -> bool {
        self.shared.lock().tagger.prompt_ready()
    }

    /// The cursor is where typing started at the shown prompt: nothing has been typed there.
    #[cfg(any(test, feature = "test-support"))]
    pub fn cursor_at_input_start(&self) -> bool {
        let shared = self.shared.lock();
        shared.tagger.input_start() == Some(shared.term.grid().cursor.point)
    }

    /// What Rerun of block `id` depends on, under one lock: whether this terminal's tagger
    /// wrote the block in this run, the prompt, the cursor and the modes. Cheap (no scan).
    /// Whether the shell is at an empty prompt (and its paste mode), for typing a command
    /// into it (a folder's `cd` from Files): `rerun_facts` without a block.
    pub fn prompt_facts(&self) -> blocks::RerunFacts {
        Self::facts(&self.shared.lock(), "")
    }

    pub fn rerun_facts(&self, id: &str) -> blocks::RerunFacts {
        Self::facts(&self.shared.lock(), id)
    }

    /// `rerun_facts` with block `id`'s command, under the same lock (one column-0 scan: on a
    /// click or a keypress only).
    pub fn rerun_facts_and_cmd(&self, id: &str) -> (blocks::RerunFacts, Option<String>) {
        let shared = self.shared.lock();
        let facts = Self::facts(&shared, id);
        (facts, blocks::block_cmd(&shared.term, id))
    }

    fn facts(shared: &Shared, id: &str) -> blocks::RerunFacts {
        let mode = *shared.term.mode();
        blocks::RerunFacts {
            ours: shared.tagger.issued(id),
            prompt_ready: shared.tagger.prompt_ready(),
            at_input_start: shared.tagger.input_start() == Some(shared.term.grid().cursor.point),
            bracketed: mode.contains(TermMode::BRACKETED_PASTE),
            alt_screen: mode.contains(TermMode::ALT_SCREEN),
        }
    }

    /// Every block (as `blocks`) and the grid lines at the top and bottom of the view, under
    /// one lock: on a keypress only.
    pub fn blocks_and_view(&self) -> (Vec<Block>, (Line, Line)) {
        let shared = self.shared.lock();
        let grid = shared.term.grid();
        let top = Line(-(grid.display_offset() as i32));
        let bottom = top + (grid.screen_lines() as i32 - 1);
        (blocks::list(&shared.term), (top, bottom))
    }

    /// Scroll the view so grid line `line` is at its top, as far as the history allows.
    pub fn scroll_to_line(&self, line: Line) {
        let term = &mut self.shared.lock().term;
        let history = i32::try_from(term.grid().history_size()).unwrap_or(i32::MAX);
        let target = line.0.saturating_neg().clamp(0, history);
        let now = i32::try_from(term.grid().display_offset()).unwrap_or(i32::MAX);
        term.scroll_display(Scroll::Delta(target - now));
    }
}
