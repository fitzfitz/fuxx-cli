# The Agents panel, redesigned — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (the user's build mode: every task built
> in this session, test first, `scripts/gate.sh` after each; the full scenes and one whole-change review at the end).
> Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rebuild the right sidebar's Agents panel as the approved mockup A (quiet rows, actions on hover, ⌘-click
picks) and add Go to tab and Open in Classic View for a recorded session.

**Architecture:** The rules stay GPUI-free in `agent_sessions/side.rs` (click action, picks, words) and
`context_menu.rs` (the menu per case). A new `workspace_sessions.rs` gives the workspace its reach to a recorded
session — find the tab that shows it (this window or another), go there, or open its classic view — and the note of
classic terminals opened from the panel. The panel's drawing (`views/sidebar.rs`, a new `views/side_row.rs`,
`right_sidebar_agents.rs`) uses both; Settings' list keeps its own tick boxes and foot.

**Tech Stack:** Rust, GPUI (pinned git dep), the repo's ui-shots scenes, plain unit tests in sibling files.

**Spec:** `docs/superpowers/specs/2026-12-21-agents-panel-redesign-design.md` (approved 2026-12-21). Mockup:
`.superpowers/brainstorm/94670-1797804653/content/agents-panel-a2.html`.

## Global Constraints

- Words, verbatim from the spec: switch "This project" · "All projects" (saved keys `project` / `all` unchanged);
  header count "4 sessions" (All), "3 in fuxx-cli" (This project, the folder's name), "0 in <folder>"; meta
  "Open now · " (green) in front, " · your setup" behind; empty "No sessions here yet" / "No sessions yet" over
  "Sessions fuxx starts for <Agent> in this folder show up here." / "Sessions fuxx starts for <Agent> show up here.";
  foot "<size> on disk" + "Clean up…"; picked foot "<n> selected · <size>" + "Clear" + "Delete…"; question
  "Delete 2 sessions (16.4 MB)?" / "They can't be resumed afterwards." with Cancel · Delete (danger, right).
- Menu labels: "Resume", "Open in Classic View", "Select" / "Deselect", "Delete…", "Go to Tab",
  "Delete <n> Sessions…", "Clear Selection".
- Row 46 px, lead column 8 px (green dot when open), title one line with "…"; fold header chevron · name · "this tab"
  pill · count (no brackets); hover icons Lucide `rotate-ccw` (Resume), `trash-2` (Delete…), `arrow-up-right`
  (Go to tab), each with a tooltip.
- Colours from `UiColors`: dim text `text_dim`, open dot and "Open now" `ring_done`, picked rows `row_selected`,
  Delete `menu_danger`; both themes.
- Never notify or update another entity while drawing; anything the panel runs inside a workspace update is deferred
  (`window.defer` / `cx.defer`); a window can't be read while it draws or handles a click.
- New files ≤ 800 lines, an existing file grows ≤ 50 lines net (`cargo xtask size`, against the merge base); tests in
  sibling files; no "ACP" in user-facing words; provider specifics stay in provider files.
- Settings → Agents → Sessions fuxx started is unchanged (its tick boxes, foot, Clean of every project).

## Review Focus

1. **A session open in two places** (an agent tab and a classic terminal, or tabs in two windows): Go to tab picks
   one deterministically — this window first, an agent tab before a terminal. → Task 2's
   `reach_prefers_this_window_and_agent_tab`.
2. **A pick that falls out of sight** (scope switch, another folder, a fold shut, the session opening in a tab while
   picked): the pick never deletes what isn't listed. → Task 1's `pick_trims_to_shown_closed_rows`.
3. **The tab closed between draw and click** (Go to tab on a stale "Open now"): it resumes, never a dead focus. →
   Task 2's `reach_none_when_classic_terminal_gone` plus the `-goto` scene in Task 5.
4. **A classic view asked for a session another process already runs** (a `claude --resume` typed in some shell):
   no second one; the panel says so. → the `-classic-held` scene in Task 5.
5. **Clean up… in This project** takes nothing from other folders, even ones with old sessions. → Task 1's
   `clean_ids_are_the_folders_rows`.

---

### Task 1: The panel's rules — click, picks, words, menu cases

**Files:**
- Modify: `crates/fuxx/src/agent_sessions/side.rs` (add the rules below; `sidebar_empty` replaced)
- Modify: `crates/fuxx/src/agent_sessions/scope.rs` (labels)
- Modify: `crates/fuxx/src/context_menu.rs` (`session_menu` by case, new actions)
- Test: `crates/fuxx/src/agent_sessions/tests/side.rs`, `crates/fuxx/src/context_menu/tests.rs`

**Interfaces:**
- Produces (in `agent_sessions::side`, re-exported where Task 4 needs them):
  - `enum RowClick { GoTo, Resume }`; `fn row_click(open: bool) -> RowClick`
  - `fn pick_toggle(pick: &mut HashSet<String>, row: &ListRow) -> bool` (refuses an open row; whether picked now)
  - `fn trim_pick(pick: &mut HashSet<String>, shown: &[&ListRow])` (keeps ids that are shown and not open)
  - `fn clean_ids(shown: &[&ListRow]) -> Vec<String>` (This project's Clean: the listed rows' ids)
  - `fn header_count(scope: Scope, n: usize, folder: &str) -> String`
  - `fn empty_words(label: &str, scope: Scope) -> (&'static str, String)` (title, line)
  - `fn disk_text(rows: &[&ListRow]) -> Option<String>` (known sizes summed, "<size> on disk"; None when none known)
- Produces (in `context_menu`): `enum SessionCase { Closed { picked: bool }, Open, Picked(usize) }`;
  `fn session_menu(case: SessionCase) -> Vec<Entry>`; `MenuAction::{GoToSession, ClassicSession, SelectSession,
  ClearSessions, DeletePicked}` (icons `ArrowUpRight` (svg added in Task 4), `Terminal`, `Check`, none, `Trash`);
  `ResumeSession`, `DeleteSession` kept.

- [ ] **Step 1: Write the failing tests** in `tests/side.rs`:
  - `row_click_goes_to_an_open_session`: `row_click(true) == RowClick::GoTo`, `row_click(false) == RowClick::Resume`.
  - `pick_refuses_open_rows`: toggling an open row returns false and leaves the set empty; a closed row toggles in,
    then out.
  - `pick_trims_to_shown_closed_rows`: pick {a, b, c}; shown rows a (closed), b (open) → pick == {a}.
  - `clean_ids_are_the_folders_rows`: two shown rows → exactly their ids, in order.
  - `header_count_words`: `(All, 4, "fuxx-cli") → "4 sessions"`, `(All, 1, _) → "1 session"`,
    `(Project, 3, "fuxx-cli") → "3 in fuxx-cli"`, `(Project, 0, "empty") → "0 in empty"`.
  - `empty_words_per_scope`: Project → ("No sessions here yet", "Sessions fuxx starts for Claude in this folder show
    up here."); All → ("No sessions yet", "Sessions fuxx starts for Claude show up here.").
  - `disk_text_sums_known_sizes`: sizes Some(2 400 000), None, Some(860 000) → `size_label(3 260 000)` + " on disk";
    all None → None.
  - `scope_labels`: `Scope::Project.label() == "This project"`, `Scope::All.label() == "All projects"`, keys unchanged.
  In `context_menu/tests.rs`:
  - `session_menu_closed`: labels `["Resume", "Open in Classic View", "Select", —, "Delete…"]`, all enabled, Delete
    danger; with `picked: true` the third reads "Deselect".
  - `session_menu_open`: `["Go to Tab", "Open in Classic View", —, "Delete…"]`, Delete disabled.
  - `session_menu_picked`: `Picked(2)` → `["Delete 2 Sessions…", "Clear Selection"]`, Delete danger.
- [ ] **Step 2: Run them** — `cargo test -p fuxx side:: context_menu::` → FAIL (names undefined).
- [ ] **Step 3: Implement** the functions above; `open_session_menu`'s caller passes `SessionCase::Open` /
  `Closed { picked: false }` for now. Remove `sidebar_empty` and its test.
- [ ] **Step 4: Run** — the same command → PASS; then `scripts/gate.sh` → all PASS.
- [ ] **Step 5: Commit** — `feat(sessions): the redesigned panel's rules — row click, picks, words, menu cases`.

### Task 2: The workspace's reach to a session — find, go to, classic view

**Files:**
- Create: `crates/fuxx/src/workspace_sessions.rs` (module doc: the spec's goals 3 and 6)
- Create: `crates/fuxx/src/workspace_sessions_tests.rs`
- Modify: `crates/fuxx/src/main.rs` (`mod workspace_sessions;`), `crates/fuxx/src/workspace.rs` (field
  `pub(crate) session_classics: HashMap<String, u64>`, initialised empty), `crates/fuxx/src/workspace_agent.rs`
  (`with_ps` → `pub(crate)`), `crates/fuxx/src/agent_sessions/mod.rs` (`open_ids` reads `open_session_ids`),
  `crates/fuxx/src/agent_sessions/views/group.rs` (`open_here` reads `open_session_ids`)

**Interfaces:**
- Consumes: `agent_conversation_tabs`, `index_of`, `select`, `select_tab`, `open_classic`, `classic_command`,
  `conversation_holder`, `accounts::with_env`, `open_session_then(launch, At::Tab(pane), Some(then), …)`,
  `resume_session`, the record's `Entry { agent, env, id, project, .. }` via `agent_sessions::entries`.
- Produces:
  - `enum Reach { Agent(TabId), Classic(u64) }`
  - `fn reach_of(agent_tabs: &[(TabId, String)], classics: &HashMap<String, u64>, live: impl Fn(u64) -> bool,
    id: &str) -> Option<Reach>` (pure: an agent tab showing `id` first, else a live classic terminal)
  - `Workspace::open_session_ids(&self, cx: &App) -> Vec<String>` (agent tabs' sessions + live classic terminals')
  - `Workspace::go_to_session(&mut self, agent: &str, project: PathBuf, id: String, window, cx)` — this window's
    reach → show it (`select_tab` for Agent, `select(index_of(sid))` for Classic) and activate; else the first other
    fuxx window with a reach, deferred: `handle.update(cx, |ws, window, cx| { window.activate_window();
    cx.activate(true); ws.show_reach(reach, window, cx) })`; none → `resume_session`.
  - `Workspace::open_session_classic(&mut self, agent: &str, project: PathBuf, id: String, window, cx)` — Agent reach →
    `open_classic(tab)`; Classic reach → show it; in another window → go there first, same; none → id shape check
    (`classic_command`), `with_ps` holder check (`conversation_holder(table, p, id, &[], &Classic::Closed)`), held or
    unchecked → the group's `set_problem(HELD)`, deferred; free → a terminal tab in the focused pane, cwd `project`,
    preset command `with_env(&entry.env, &command)`, `run_preset: true`; once opened, `session_classics.insert(id, sid)`.
  - `const HELD: &str = "Another process already runs this session, so no classic view opened.";`
  - `SessionsGroup::set_problem(&mut self, text: String, cx: &mut Context<Self>)` (in `views/sidebar.rs`).

- [ ] **Step 1: Write the failing tests** in `workspace_sessions_tests.rs`:
  - `reach_prefers_this_window_and_agent_tab`: tabs [(t1, "s1")], classics {"s1": 7}, live all → `Agent(t1)`.
  - `reach_falls_back_to_a_live_classic`: no tab shows "s2", classics {"s2": 9}, live(9) → `Classic(9)`.
  - `reach_none_when_classic_terminal_gone`: classics {"s2": 9}, live(9) false → None.
  - `reach_none_for_unknown`: → None.
- [ ] **Step 2: Run** — `cargo test -p fuxx workspace_sessions` → FAIL.
- [ ] **Step 3: Implement** `reach_of` and the `Workspace` methods; prune dead entries of `session_classics` only
  outside drawing (in `go_to_session` / `open_session_classic`), never in `open_session_ids`.
- [ ] **Step 4: Run** — same → PASS; `scripts/gate.sh` → all PASS.
- [ ] **Step 5: Commit** — `feat(sessions): go to a session's tab, open its classic view, classic terminals count as open`.

### Task 3: The menu, wired

**Files:**
- Modify: `crates/fuxx/src/workspace_menu.rs` (arms for the new actions), `crates/fuxx/src/right_sidebar_agents.rs`
  (`open_session_menu(agent, project, id, case: SessionCase, at, window, cx)`),
  `crates/fuxx/src/agent_sessions/views/sidebar.rs` (the pick ops the menu calls)

**Interfaces:**
- Consumes: Task 1's `SessionCase`, `MenuAction`s; Task 2's `go_to_session`, `open_session_classic`.
- Produces: `SessionsGroup::{toggle_pick(id: String, cx), clear_pick(cx), ask_picked(cx)}`; `MenuFrom::AgentSession`
  unchanged.

- [ ] **Step 1:** Arms in `run_menu_action`: `GoToSession` → `go_to_session`; `ClassicSession` → `open_session_classic`;
  `SelectSession` / `ClearSessions` / `DeletePicked` → deferred `group.update(…)` with `toggle_pick` / `clear_pick` /
  `ask_picked` (as `DeleteSession` defers `ask_one` today).
- [ ] **Step 2:** `side_row`'s right-click works out the case (`Open` if `row.open`; `Picked(n)` if the row is picked
  and `n ≥ 2`; else `Closed { picked }`) and defers `open_session_menu`.
- [ ] **Step 3: Run** `scripts/gate.sh` → all PASS (the scene assertions for these come in Task 5).
- [ ] **Step 4: Commit** — `feat(sessions): the session menu's Go to Tab, Open in Classic View, Select and picked Delete`.

### Task 4: The panel's look — header, switch, rows, folds, foot, empty

**Files:**
- Create: `crates/fuxx/src/agent_sessions/views/side_row.rs` (a row, its hover buttons, its clicks; ≤ 300 lines)
- Create: `assets/icons/lucide/arrow-up-right.svg` and `assets/icons/lucide/rotate-ccw.svg` (Lucide, the set's
  stroke); `crates/fuxx/src/icons.rs` (`ArrowUpRight`, `RotateCcw`)
- Modify: `crates/fuxx/src/agent_sessions/views/sidebar.rs` (body, fold header, foot, empty, pick trimming, Clean
  scoped), `views/mod.rs` (`mod side_row;`), `views/shared.rs` (the `clean` branch of `foot` removed: Settings only),
  `crates/fuxx/src/right_sidebar_agents.rs` (header: `agent_badge` 18 px + name + `header_count`; full-width
  two-column segmented switch)

**Interfaces:**
- Consumes: Task 1's rules; Task 2's `go_to_session`; Task 3's pick ops.
- Produces: element ids `sessions-row-<id>`, hover buttons `sessions-resume-<id>`, `sessions-delete-<id>`,
  `sessions-go-<id>`; foot buttons `sessions-side-clean`, `sessions-side-clear`, `sessions-side-delete`;
  `SessionsGroup::{shot_hover(id), shot_pick(ids)}` for scenes.

- [ ] **Step 1:** `side_row`: lead dot, title, meta per the Global Constraints; hover (GPUI `group_hover` on the row)
  shows the buttons (open → Go only); left click: `window.modifiers().platform` → `toggle_pick`, else
  `row_click(open)` → Go (`go_to_session`, deferred) or Resume (`resume_row`).
- [ ] **Step 2:** `sidebar`: header count and empty words from Task 1; folds as today with the pill on `side.project`;
  foot: picked → "<n> selected · <size>" · Clear · Delete…; else "<size> on disk" · Clean up… (This project →
  `ask(Why::Clean, agent, Some(clean_ids(rows)))`; All → `None`); question below as today, Delete in `menu_danger`
  on the right. Drawing only reads the pick.
- [ ] **Step 3:** `set_side`: Scope and Project changes clear the pick (Agent already does); `toggle_fold` folding drops
  that project's rows from the pick (`trim_pick` against the rows still shown); the record observer trims it too.
- [ ] **Step 4: Run** `scripts/gate.sh` → all PASS; `cargo xtask size` within caps (split further if `sidebar.rs`
  passes +50 net).
- [ ] **Step 5: Commit** — `feat(sessions): the Agents panel redrawn — header, switch, quiet rows, hover actions, ⌘-click picks`.

### Task 5: Scenes, docs

**Files:**
- Modify: `crates/fuxx/src/ui_shots/agent_sessions_sidebar.rs` (+ `registry.rs` ORDER)
- Modify: `docs/04-Development/107 - Milestone 11bh - Flying fuxx.md` (a "Chores (2026-12-21)" section),
  `docs/06-Progress-Log/60 - Progress Log.md`, `docs/01-Overview/11 - Features.md` (the panel's line)

- [ ] **Step 1: Scenes** (both themes), each asserting before it shoots:
  - `agent-sessions-sidebar-all` (a closed row hovered: its Resume / Delete buttons drawn),
  - `-project` (the open row's "Open now"),
  - `-picked` (two picked: foot "2 selected · …"), `-ask` (then Delete…: the question names both),
  - `-empty`, `-menu` (an open row's menu: Go to Tab enabled, Delete… off),
  - `-goto` (a second agent tab on TICKED[0], another tab focused; Go to Tab → `focused_tab` is that tab; then that
    tab closed and Go to Tab again → a resumed tab on it),
  - `-classic` (Open in Classic View on SETUP: a terminal tab opens in the pane, its preset command contains SETUP;
    `session_classics` has it; the row now reads open),
  - `-classic-held` (a process holding TICKED[1] in the scene's ps table: no terminal opens, the problem line reads
    `HELD`).
- [ ] **Step 2: Run** `scripts/ui-shots.sh agent-sessions-sidebar --png` → all pass; compare the PNGs with the mockup.
- [ ] **Step 3: Docs** — note 107's chore section (what changed, your words, the calls), the Progress Log entry and
  snapshot, Features' line.
- [ ] **Step 4: Run** `scripts/gate.sh` → all PASS.
- [ ] **Step 5: Commit** — `test(ui-shots): the redesigned Agents panel's scenes`, then
  `docs: the Agents panel redesign (note 107, Features, Progress Log)`.

### Then (per the build mode)

- `scripts/ui-shots.sh --changed 37da52cf` (the changed scenes), one whole-change review on the most capable model,
  one fix wave, the changed scenes again; your check on the Mac (list in note 107).
