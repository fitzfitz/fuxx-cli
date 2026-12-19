# Agent Sessions in the Right Sidebar Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (this repo's milestone/chore mode,
> AGENTS.md) to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A fourth right-sidebar panel, Agents, that lists and manages the followed agent tab's recorded sessions
(Project / All), reusing M11az's record, Resume, Delete and Clean.

**Architecture:** The Settings group entity (`agent_sessions::SessionsGroup`) already owns sizes, ticks, the question
and the delete flow; it gains a sidebar mode (`Side`) and a second draw path (`views/sidebar.rs`). The workspace owns
one more `SessionsGroup` for the sidebar, points it at the followed agent tab from `follow_terminal` (never while
drawing), and draws the Project/All switch above it (`right_sidebar_agents.rs`). `Panel::Agents` joins the strip only
while an agent tab whose sessions fuxx records is followed.

**Tech Stack:** Rust, GPUI (pinned git rev, no new crate), Lucide icon set (lucide-static 0.460.0).

**Spec:** `docs/superpowers/specs/2026-12-19-agent-sessions-sidebar-design.md`

## Global Constraints

- No new dependency. No change to what may be deleted (`agent_sessions::model::takes`, `tidy::plan/take`).
- New files ≤ 800 lines (warn 400); an existing file may grow ≤ 50 lines net per commit (`cargo xtask size`):
  `right_sidebar.rs` (2607), `workspace_menu.rs`, `context_menu.rs` only get small hooks.
- Never notify or update another entity while drawing; the sidebar group is updated from `follow_terminal`, clicks and
  menu actions only. Clicks inside the group that need the workspace go through `window.defer` (as Resume does).
- Copy, verbatim: icon tooltip `Agents`; switch `Project` / `All`; empty `No sessions fuxx started for {Agent} in this
  project yet.` (Project) and `No sessions fuxx started for {Agent} yet.` (All); markers `open` and `from your setup`;
  menu `Resume`, `Delete…`; the foot and questions as Settings (`tidy::foot_text`, `tidy::ask_text`).
- Fold motion: `agent_unfold::Unfold` (200 ms open eased, 160 ms fold, turn back mid-way), instant under Reduce motion.
- Saved: `sessions.json` key `right_sidebar_agents_scope` = `"project"` | `"all"`; missing or unknown → Project.
- Gate after every task: `scripts/gate.sh` (no screenshot run per task). Stage files by name; commits on master
  (chore mode), author email repo-local.
- "ACP" never in user-facing words.

## Review Focus

1. **The followed agent tab closes or turns into another agent while Agents shows** → the strip falls back to Files
   at once, no stale list of the old agent. Test in Task 3 (`agents_panel_falls_back_when_followed_tab_goes`).
2. **Resume or Delete on a session another tab opened a moment ago** → it's "open": no tick, no Resume, menu items
   disabled; the existing rules refuse the delete anyway. Test in Task 2 (`open_rows_have_no_tick_or_resume_in_sidebar`).
3. **Two projects with the same folder name, or a folder that no longer exists** → separate groups keyed by full path,
   each named by its last part. Test in Task 1 (`project_groups_key_by_path_not_name`).
4. **Clicking a fold header mid-motion repeatedly** → turns back from where it is, never jumps. Covered by
   `Unfold`'s own tests; Task 2 asserts the fold state toggles per path (`fold_toggles_per_project`).
5. **The Settings list and the sidebar open at once, deleting the same session** → each group's `deleting` set guards
   its own Resume; the record change redraws both. Test in Task 2 (`record_change_redraws_sidebar_rows`).

---

### Task 1: Pure pieces — Scope, project groups, which agents record, `Panel::Agents`, the icon

**Files:**
- Modify: `crates/fuxx/src/agent_sessions/tidy.rs` (add `ProjectGroup`, `project_groups`)
- Modify: `crates/fuxx/src/agent_sessions/mod.rs` (add `records_sessions`, re-export `Scope`)
- Create: `crates/fuxx/src/agent_sessions/scope.rs`
- Modify: `crates/fuxx/src/right_sidebar.rs:209-275` (`Panel::Agents`, `shown`, `shown_as`), `:1232` (`tabs_at` → 4),
  `:1281` (`refresh_now` arm), `:1484`, `:1683`, `:1733`, `:1777` (pass `agents`)
- Modify: `crates/fuxx/src/changes_panel.rs:1816` (pass `agents`)
- Modify: `crates/fuxx/src/restore.rs:149,185` (`right_sidebar_agents_scope: Option<String>`)
- Modify: `crates/fuxx/src/icons.rs` (`Users => "lucide/users.svg"`); Create: `assets/icons/lucide/users.svg`
- Test: `crates/fuxx/src/agent_sessions/tests/list.rs`, `crates/fuxx/src/right_sidebar_tests.rs`

**Interfaces:**
- Produces:
  - `pub(crate) enum Scope { #[default] Project, All }` with `key(self) -> &'static str`,
    `from_key(Option<&str>) -> Scope`, `label(self) -> &'static str`, `const ALL: [Scope; 2]`.
  - `pub(crate) struct ProjectGroup { pub path: PathBuf, pub name: String, pub rows: Vec<ListRow> }` and
    `pub(crate) fn project_groups(entries: &[Entry], agent: &str, open: &HashSet<String>, sizes: &HashMap<String,
    Option<u64>>, now: u64, utc_offset: i64) -> Vec<ProjectGroup>` — keyed by full path, newest first, groups by
    their newest; `name` the folder's last part as written (not capitals). `list_rows` keeps its output (Settings
    unchanged) and is rewritten on top of `project_groups` (heading = `name.to_uppercase()`, groups with the same
    heading merged as today), so there is one grouping.
  - `pub(crate) fn records_sessions(agent: &str) -> bool` — `providers::by_name(agent)` has a `session_home`
    (called with an empty env and the real home; `false` without a home).
  - `Panel::Agents` (icon `Icon::Users`, label `"Agents"`, key `"agents"`), `Panel::ALL` of 4 in strip order;
    `Panel::shown(repo: Option<bool>, agents: bool) -> Vec<Panel>`; `Panel::shown_as(self, repo, agents) -> Panel`
    (Agents → Files when `!agents`).

- [ ] **Step 1: Write the failing tests**

```rust
// agent_sessions/tests/list.rs
#[test]
fn project_groups_key_by_path_not_name() {
    // fixture: claude entries in /a/app, /b/app and /a/web
    let groups = project_groups(&two_apps(), "claude", &HashSet::new(), &HashMap::new(), NOW, 0);
    assert_eq!(groups.len(), 3);
    assert_eq!(groups.iter().filter(|g| g.name == "app").count(), 2);
}

#[test]
fn scope_saves_by_key() {
    assert_eq!(Scope::from_key(Some("all")), Scope::All);
    assert_eq!(Scope::from_key(Some("x")), Scope::Project);
    assert_eq!(Scope::from_key(None), Scope::Project);
    assert_eq!(Scope::All.key(), "all");
}

#[test]
fn agy_and_unknown_agents_record_nothing() {
    assert!(records_sessions("claude"));
    assert!(!records_sessions("agy"));
    assert!(!records_sessions("my-own-agent"));
}

// right_sidebar_tests.rs
#[test]
fn agents_panel_only_while_an_agent_is_followed() {
    assert_eq!(Panel::shown(Some(true), false), [Panel::Files, Panel::Changes, Panel::Activity]);
    assert_eq!(Panel::shown(Some(false), true), [Panel::Files, Panel::Activity, Panel::Agents]);
    assert_eq!(Panel::Agents.shown_as(Some(true), false), Panel::Files);
    assert_eq!(Panel::Agents.shown_as(None, true), Panel::Agents);
    assert_eq!(Panel::from_key(Some("agents")), Panel::Agents);
}
```

The existing `list_rows` tests stay unchanged and green; update `panels_are_files_changes_activity_and_load_by_key`
for four panels.

- [ ] **Step 2: Run them, expect compile failures**

Run: `cargo test -p fuxx project_groups agents_panel scope_saves agy_and_unknown`
Expected: FAIL (unresolved `project_groups`, `Scope`, `Panel::Agents`).

- [ ] **Step 3: Implement** the interfaces above. Every `match panel` gets an `Agents` arm (`refresh_now`: nothing,
  `refresh_right_sidebar`: nothing; the body arm draws nothing until Task 3). Until Task 3, every caller passes
  `agents: false`. `users.svg` copied byte for byte from lucide-static 0.460.0
  (`https://unpkg.com/lucide-static@0.460.0/icons/users.svg`), as the set's other files are.

- [ ] **Step 4: Run the tests, expect PASS**; then `scripts/gate.sh`, all PASS.

- [ ] **Step 5: Commit** — `feat(sessions): project groups, Scope and an Agents panel kind for the right sidebar`

### Task 2: The sidebar draw of `SessionsGroup` (Project list, All accordion, rows, foot)

**Files:**
- Modify: `crates/fuxx/src/agent_sessions/views/group.rs` (field `side`, `set_side`, `Render` branch, `resume_row`)
- Modify: `crates/fuxx/src/agent_sessions/views/list.rs` (use the shared pieces and `resume_row`)
- Create: `crates/fuxx/src/agent_sessions/views/shared.rs` (the tick box, the marker words, the foot bar)
- Create: `crates/fuxx/src/agent_sessions/views/sidebar.rs`
- Modify: `crates/fuxx/src/agent_sessions/views/mod.rs`, `crates/fuxx/src/agent_sessions/mod.rs` (exports)
- Test: `crates/fuxx/src/agent_sessions/tests/views.rs`

**Interfaces:**
- Consumes: `Scope`, `project_groups`, `ProjectGroup` (Task 1).
- Produces:
  - `pub(crate) struct Side { pub agent: String, pub project: PathBuf, pub scope: Scope }`; fold state lives in the
    group: `opened: HashSet<PathBuf>`, `folds: HashMap<PathBuf, Unfold>`.
  - `SessionsGroup::set_side(&mut self, side: Side, cx: &mut Context<Self>)` — a new agent clears ticks, the question
    and the problem; a new project opens that project's fold (the rest keep their state for the run); notifies only on
    a change.
  - `SessionsGroup::ask_one(&mut self, agent: String, id: String, cx)` = `ask(Why::Ticked, agent, Some(vec![id]))`
    (the menu's Delete…).
  - `SessionsGroup::resume_row(&self, agent: String, project: PathBuf, id: String, window, cx)` — the one Resume path
    both draws use (guarded by `deleting`, deferred into `Workspace::resume_session`).
  - `pub(crate) fn sidebar_empty(label: &str, scope: Scope) -> String` (the two empty texts).
  - `pub(crate) enum SessionsEvent { Menu { agent: String, project: PathBuf, id: String, open: bool, at:
    Point<Pixels> } }`; `impl EventEmitter<SessionsEvent> for SessionsGroup`.

Draw (`sidebar.rs`, ≤ 400 lines): Project → the rows whose `project == side.project`, no headers; All → each
`ProjectGroup` as a header (chevron right/down, name, `({n})`, `cursor_pointer`, id `sessions-fold-{i}`) and, when
opened or folding, its rows; while an `Unfold` runs the rows' box is `h(rows × ROW × shown).overflow_hidden()
.opacity(shown)` (the Done card's pattern), `window.request_animation_frame()` while any fold moves, forgotten when
`step` says so. A row (id `sessions-row-{id}`): tick (its click stops propagation and toggles), title (one line,
ellipsis), `when · size` quiet, then `open` or `from your setup`; the row `cursor_pointer` and click → `resume_row`
unless open; right mouse down → `SessionsEvent::Menu`. The foot: the shared foot bar with `foot_text`, Delete
(Why::Ticked) and Clean (Why::Clean, this agent), or the open question in its place; `problem_line` above the rows.
Row height and type sizes: the Changes panel's rows (`right_sidebar` constants), not the Files tree's bigger ones.

- [ ] **Step 1: Write the failing tests** (GPUI test context; the record seeded as the M11az view tests do)

```rust
#[gpui::test]
fn sidebar_project_scope_lists_only_that_folder(cx) { /* 3 sessions in /p, 2 in /q; Side(/p, Project)
   → 3 `sessions-row-` rows drawn, no `sessions-fold-` headers */ }
#[gpui::test]
fn sidebar_all_scope_opens_the_followed_project_first(cx) { /* Side(/q, All) → headers for /p and /q; /q opened */ }
#[gpui::test]
fn fold_toggles_per_project(cx) { /* toggle /p → opened = {/p, /q}; toggle /q → {/p} */ }
#[gpui::test]
fn open_rows_have_no_tick_or_resume_in_sidebar(cx) { /* open id → not tickable; its click opens no tab */ }
#[gpui::test]
fn set_side_new_agent_clears_ticks_and_question(cx) { /* tick, ask, set_side(codex) → ticked empty, asking None */ }
#[gpui::test]
fn record_change_redraws_sidebar_rows(cx) { /* forget one id → next draw has one row fewer */ }
#[test]
fn sidebar_empty_words() {
    assert_eq!(sidebar_empty("Claude", Scope::Project),
        "No sessions fuxx started for Claude in this project yet.");
    assert_eq!(sidebar_empty("Claude", Scope::All), "No sessions fuxx started for Claude yet.");
}
```

The Settings view tests stay green unchanged (the shared pieces keep the ids `sessions-tick-{id}`,
`sessions-resume-{id}`, `sessions-delete`, `sessions-yes-{agent}`).

- [ ] **Step 2: Run, expect FAIL** — `cargo test -p fuxx sidebar_ fold_toggles open_rows set_side_ record_change`
- [ ] **Step 3: Implement** — first move the tick box, marker words and foot bar out of `list.rs` into `shared.rs`
  and switch `list.rs` to them (no behaviour change; Settings tests green), then `Side`/`set_side`/`resume_row`/
  `ask_one`/`SessionsEvent`, then `sidebar.rs`.
- [ ] **Step 4: Run, expect PASS**; `scripts/gate.sh` all PASS.
- [ ] **Step 5: Commit** — `feat(sessions): the sessions list drawn for the right sidebar, Project and All`

### Task 3: The workspace — the group, following, the Project/All switch, saving

**Files:**
- Create: `crates/fuxx/src/right_sidebar_agents.rs` (`impl Workspace`, ≤ 300 lines); declared beside `right_sidebar`
- Modify: `crates/fuxx/src/right_sidebar.rs` (`RightSidebar` fields `agents: Option<Entity<SessionsGroup>>`,
  `agents_scope: Scope`; `load` reads the scope; `follow_terminal` calls `sync_agent_sessions` where
  `followed_agent`/`agent_folder` change and where the Terminal branch clears them; the body arm
  `Panel::Agents => self.render_agents_panel(ui, width, cx)`; every `shown`/`shown_as` call passes
  `self.agents_followed(cx).is_some()`)
- Modify: `crates/fuxx/src/workspace.rs:1689` (save `right_sidebar_agents_scope`)
- Modify: `crates/fuxx/src/changes_panel.rs:1816` (same `agents` argument)
- Test: `crates/fuxx/src/right_sidebar_tests.rs`

**Interfaces:**
- Consumes: `Side`, `set_side`, `SessionsEvent` (Task 2), `records_sessions`, `Scope`, `Panel::shown(_, agents)`.
- Produces:
  - `Workspace::agents_followed(&self, cx: &App) -> Option<(String, PathBuf)>` — the followed agent tab's provider
    name and folder when that tab still exists, is `TabKind::Agent`, and `records_sessions(provider)`.
  - `Workspace::sync_agent_sessions(&mut self, cx: &mut Context<Self>)` — creates the group on first need
    (subscribing to its `SessionsEvent`, used in Task 4), then `set_side(Side { agent, project, scope })`; nothing
    when no agent tab is followed.
  - `Workspace::set_agents_scope(&mut self, scope: Scope, cx)` — stores, saves, `sync_agent_sessions`.
  - `Workspace::render_agents_panel(&self, ui: UiColors, width: f32, cx) -> AnyElement` — the `Project | All`
    segmented switch (the strip's segment look with text labels, ids `agents-scope-project` / `agents-scope-all`),
    then the group's view.

- [ ] **Step 1: Write the failing tests**

```rust
#[gpui::test]
fn agents_tab_shows_for_a_followed_claude_tab(cx) { /* focus a claude agent tab → right_panels_shown has Agents */ }
#[gpui::test]
fn agents_tab_hidden_for_agy_and_terminals(cx) { /* agy tab focused → none; terminal focused → none */ }
#[gpui::test]
fn agents_panel_falls_back_when_followed_tab_goes(cx) { /* Agents shown, close the agent tab → shown Files, saved
   panel still "agents"; focus another claude tab → Agents again */ }
#[gpui::test]
fn agents_scope_round_trips_through_sessions_json(cx) { /* set All → saved_state().right_sidebar_agents_scope ==
   Some("all"); load into a fresh RightSidebar → Scope::All */ }
#[gpui::test]
fn following_another_agent_tab_points_the_group_at_it(cx) { /* claude tab in /p, then codex tab in /q →
   the group's side == (codex, /q) */ }
```

- [ ] **Step 2: Run, expect FAIL.**
- [ ] **Step 3: Implement** the interfaces; `right_sidebar.rs` grows < 50 lines (fields, the calls, the arm).
- [ ] **Step 4: Run, expect PASS**; `scripts/gate.sh` all PASS.
- [ ] **Step 5: Commit** — `feat(right-sidebar): an Agents panel for the followed agent tab's sessions`

### Task 4: The row's right-click menu

**Files:**
- Modify: `crates/fuxx/src/context_menu.rs` (`MenuAction::ResumeSession`, `MenuAction::DeleteSession` with icons
  from the set — `Trash` for Delete…, an existing play/rotate icon or none for Resume; `pub fn session_menu(open: bool)
  -> Vec<Entry>`)
- Modify: `crates/fuxx/src/workspace_menu.rs` (`MenuFrom::AgentSession { agent: String, project: PathBuf, id: String }`;
  `run_menu_action` arms; its `source_tab` is the focused tab)
- Modify: `crates/fuxx/src/right_sidebar_agents.rs` (the `SessionsEvent::Menu` subscriber opens the menu)
- Test: the context menu's sibling tests file, `crates/fuxx/src/right_sidebar_tests.rs`

**Interfaces:**
- Consumes: `SessionsEvent::Menu` (Task 2), `ask_one`, `Workspace::resume_session`.
- Produces: `session_menu(open)` = `Resume` (disabled when open), separator, `Delete…` (danger, disabled when open).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn session_menu_items() { /* session_menu(false): "Resume", Separator, "Delete…" (danger); both enabled */ }
#[test]
fn session_menu_open_session_disables_both() { /* session_menu(true): both disabled */ }
#[gpui::test]
fn delete_from_menu_asks_in_the_sidebar_foot(cx) { /* run DeleteSession → the group's question names [id] */ }
#[gpui::test]
fn resume_from_menu_opens_an_agent_tab_on_that_session(cx) { /* run ResumeSession → a new Agent tab in the focused
   pane with conversation == Some(id) */ }
```

- [ ] **Step 2: Run, expect FAIL.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: PASS**, then `scripts/gate.sh` all PASS.
- [ ] **Step 5: Commit** — `feat(right-sidebar): Resume and Delete… on a session's right-click`

### Task 5: Screenshot scenes, the vault, the end-of-change checks

**Files:**
- Modify: `crates/fuxx/src/ui_shots/agent_sessions.rs` (+ registry): scenes `agent-sessions-sidebar-project`,
  `agent-sessions-sidebar-all` (one fold open, one shut), `agent-sessions-sidebar-ask` (two ticked, the foot's
  question), `agent-sessions-sidebar-empty`; each checked once to fail without the code it covers
- Modify: `docs/04-Development/107 - Milestone 11bh - Flying fuxx.md` (`## Chores (2026-12-19): agent sessions in the
  right sidebar`: your words, design and plan links, what was built, test counts, the on-screen check list)
- Modify: `docs/01-Overview/12 - Scope.md` (the M11az bullet: and the right sidebar's Agents panel),
  `docs/01-Overview/11 - Features.md` (the Sessions bullet), `docs/06-Progress-Log/60 - Progress Log.md` (an entry)

- [ ] **Step 1:** Write the scenes; run only them (`scripts/ui-shots.sh agent-sessions-sidebar`); look at each PNG.
- [ ] **Step 2:** `scripts/gate.sh` all PASS; the full `scripts/ui-shots.sh` once; one whole-change review on the most
  capable model; one fix wave; the affected scenes again.
- [ ] **Step 3:** The docs above; delete the screenshots and diagnostics this made; prune the build folder.
- [ ] **Step 4: Commit** — `docs: agent sessions in the right sidebar (note 107, Scope, Features, Progress Log)`
