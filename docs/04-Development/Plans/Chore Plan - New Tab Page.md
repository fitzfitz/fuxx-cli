# New Tab Page Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Goal:** ⌘T opens a page titled "New Tab" with what ⌘T makes today already chosen, so Enter (or ⌘T again) makes it in the page's place.

**Architecture:** a tab kind of its own that shares the + menu's model and search. The page's data keeps where you came from, so a pick
never asks the pane. What is where on the page is worked out by one pure function, which the drawing, the plate and the arrow keys all
read. The landscape is a pure function to pixels, kept as one image.

**Tech Stack:** Rust 2024, GPUI (pinned rev, untouched). No new dependency.

**Spec:** `docs/superpowers/specs/2026-12-29-new-tab-page-design.md`. **Looks:** `mockups/new-tab-page.html`; a size not written here is
read from its CSS.

**Branch:** `new-tab-page`, off master (the file-size check compares with master, so not on master itself).

## Checked first (2026-12-29, in the code)

| Question | Answer |
|---|---|
| Can `pane_session` look through the page to the tab you came from? | **No.** `on_screen` uses it too, so that terminal would count as on screen while the page hides it. The page gets its own way (`origin_of`). |
| Is a pane, or a workspace, that holds only a page safe to save? | Yes: `Model::to_saved` drops empty panes and workspaces and corrects the shown tab and the focus. Pinned in Task 2. |
| Can the picture be made without the `image` crate? | Yes: a BMP in memory through `Image::from_bytes(ImageFormat::Bmp, ..).to_image_data(..)`, as `svg_image` does for SVG. |
| What comes first for `co` today? | A web search, above codex. On the page that would make Enter search the web. See Global Constraints, "Typed". |

## Global Constraints

- Copy, exactly: `New Tab` · `Search tabs, files, URLs, agents…` · `╭∩╮` · `Terminal` `Browser` `File` · `New terminal in fuxx-cli` ·
  `New terminal on devbox` (SSH) · `New browser tab` · `Open a file in a tab` · `New claude chat in fuxx-cli, Opus at high effort` ·
  `Continue Browser 2 review with claude` · `Open gpui - Rust again` · headings `Continue`, `Web`. No "ACP".
- Ages: `Just now`, `12m ago`, `2h ago` (the same day), then `date_label`'s `Yesterday`, `Dec 5`.
- **Typed**, the page's order is the mockup's: Open URL (only for an address), Agents, New, Continue, Tabs, History, Web (the web
  search), Files. The + menu's order does not change.
- One New Tab page per pane. The page is never written to the saved file.
- Agents and Continue only where `Origin::local`. An agent that isn't installed is greyed and never lit.
- The + menu, ⇧⌘T, ⌘N and ⌘T with no workspace behave exactly as today: their tests and scenes stay as they are.
- Nothing on the page moves by itself. The plate glides 220 ms, and not with Reduce motion, on the first frame or after a resize.
- **The page never scrolls**, at any size. Only a long list of results does, in its own box.
- The landscape: cells of 4 pt, always the lower 46% of the pane, behind the page. Its strength: 16% down to
  the words' foot, then up to 85% over 64 pt. Words over it keep a contrast of at least 4.5.
- Provider quirks stay in the provider's file: model names come from `Provider::model_label`.
- New files ≤ 800 lines (aim ≤ 400) with a `//!` header and "Must not"; existing files grow ≤ 50 lines; tests in sibling
  `*_tests.rs`; scene data is made up. Never run `fuxx` by name.
- Each task: tests first and seen failing, then `scripts/gate.sh` all PASS, then a commit as `fitzgeralmedia@gmail.com`, files staged
  by name, no AI trailer.

## Review Focus

1. Enter twice, or ⌘T three times fast, while the background service is still opening the terminal: one terminal, not two. Task 2,
   `a_second_pick_waits_for_the_first`.
2. Esc on a page that is its pane's only tab (the one you came from closed meanwhile): nothing happens; it must never close the
   workspace or quit fuxx. Task 2, `escape_keeps_a_panes_last_tab`.
3. The SSH terminal you came from closed while the page is open: Terminal still opens on that host, never on this Mac. Task 2,
   `the_origin_outlives_its_tab`.
4. The page dragged to another pane, then used: the new tab takes its place there. Task 2, `it_takes_the_place_where_the_page_is_now`.
5. The PATH answers or the history arrive after you moved the choice: it stays where you put it, unless that agent isn't installed.
   Task 3, `late_answers_leave_the_light`.

## Files

```
crates/fuxx/src/new_tab/
  mod.rs            the door
  model.rs          NewTabPlan, plan_like, NewKind, AgentRow, Lit, Choice, MenuModel     (from new_tab_menu.rs)
  results.rs        Item, Row, RowIcon, Line, TabEntry, Sources, results                 (from new_tab_menu.rs)
  agents.rs         the PATH answers, agent_rows, tab_entries, the history, agent_logo    (from new_tab_menu.rs)
  menu.rs           the + menu's view, its overlay and its Workspace side                 (from new_tab_menu.rs)
  open.rs           run_new_tab_choice, new_preset_tab (moved); origin_of, take_page_place
  last.rs           Continue: what you did last, its ages
  page/mod.rs       the page's view
  page/tab_item.rs  Origin, NewTabData, the kind
  page/shell.rs     the page in the workspace: ⌘T, its events, Esc
  page/layout.rs    what shows and where, for a pane's size; the arrow keys
  page/words.rs     the line under the icons
  page/scenery/     mod.rs (the image, its clock), draw.rs (the pixels), colors.rs
crates/fuxx/src/ui_shots/new_tab_page.rs
```

---

### Task 1: Split the + menu's file

Moves only: no behaviour, no words, no sizes.

**Files:**
- Move: `new_tab_menu.rs` → `new_tab/menu.rs` with `git mv`, then cut `model.rs`, `results.rs`, `agents.rs` and `open.rs` out of it. Its
  tests split the same way.
- Modify, paths only: `main.rs` (73, 479–488), `main_tests.rs:649`, `tab_bar.rs:23`, `workspace.rs` (16, 1839–1844), `worktrees_panel/new.rs:13`,
  `feature_crates_tests.rs:133`, `ui_shots/{overlays,welcome,panes}.rs` (code and `sources` lists). The action namespace stays
  `new_tab_menu`, so `help_shortcuts.rs` doesn't change.

**Interfaces — Produces:** everything other modules use today, re-exported by `new_tab/mod.rs` under the same names (`crate::new_tab::X`).
`MenuModel`'s and `results`' signatures are unchanged.

- [ ] **Step 1:** Run `cargo test -p fuxx new_tab_menu` and write down the number of tests.
- [ ] **Step 2:** Move, then `cargo test -p fuxx new_tab::`: the same number, all passing. `git diff master -M --stat` shows the menu as a rename.
- [ ] **Step 3:** `scripts/ui-shots.sh new-tab`: `new-tab-menu`, `new-tab-menu-search`, `new-tab-like-last` pass, none "looks different".
- [ ] **Step 4:** `scripts/gate.sh`, commit `New Tab page: the + menu's file split under new_tab/`.

---

### Task 2: The tab kind, ⌘T, and taking its place

The page shows its search box and today's icon row for now, undesigned; Task 3 draws it.

**Files:**
- Create: `new_tab/page/{mod,tab_item,shell}.rs` and their tests
- Modify: `new_tab/open.rs`, `workspace.rs` (`new_tab`, `new_tab_like`), `workspace_tabs.rs:29` (register), `tab_bar.rs` (`new_terminal_tab`,
  `TabIcon::New` drawn as `Icon::Plus`), `terminal_host/ssh.rs` (`Place`), `workspace_agent.rs` (`new_agent_tab`, `resume_session`),
  `browser_host/pages.rs`, `palette.rs:1162`, `main.rs` (keys), `ui_shots/panes.rs` (`new-tab-like-last`)

**Interfaces:**
- Produces:

```rust
/// Where a new tab starts from, as it was when ⌘T was pressed.
pub struct Origin {
    pub tab: Option<TabId>,          // only for Esc
    pub plan: NewTabPlan,
    pub project: Option<PathBuf>,
    pub folder: Option<PathBuf>,
    pub ssh: Option<SshTarget>,
    pub local: bool,
}
pub struct NewTabData { pub origin: Origin }          // TabData: kind "new-tab", save() -> None
pub enum NewTabPageEvent { Pick(Choice), Back }

impl Workspace {
    fn origin_of(&self, pane: PaneId) -> Origin;       // the page's own, if the pane shows one; else from its shown tab
    fn page_in(&self, pane: PaneId) -> Option<TabId>;  // the shown one first
    fn open_new_tab_page(&mut self, pane: PaneId, window: &mut Window, cx: &mut Context<Self>);
    fn run_new_tab_choice(&mut self, pane: PaneId, choice: Choice, page: Option<TabId>, window: &mut Window, cx: &mut Context<Self>);
    fn take_page_place(&mut self, page: TabId, opened: Option<TabId>, window: &mut Window, cx: &mut Context<Self>);
}
```

- Changed: `new_terminal_tab_then(pane, follow, then: Option<Opened>, ..)`, which `new_terminal_tab` calls with none; `new_preset_tab`
  also takes `then`; `new_browser_tab_at` and `resume_session` return `Option<TabId>`; `Place::InPane(PaneId)` beside `Place::Tab { of }`.

**Rules the signatures don't say:**
- `new_terminal_tab`, `new_agent_tab` and `new_preset_tab` read project, folder and host from `origin_of(pane)`. With no page shown it
  gives exactly what they read today (the shown terminal's own; with none, `active_project` and `active_folder_now`).
- `take_page_place`: `opened` none leaves the page as it is; the page already gone leaves `opened` where it opened. An `opened` that was
  there before the pick (an open tab, a file already open in the pane) is shown where it is and only the page goes. Otherwise
  `move_tab(opened, the page's pane now, the page's index now)`, then the page closes. The focus stays with what opened: a blank browser
  tab's address field, a terminal, an agent's box.
- A terminal opens asynchronously with the background service, so its place is taken in `then`. Until then the page ignores picks.
- `Choice::New(File)` and `Files(query)` open ⌘K over the page; `Key::File` in `palette.rs` takes the page's place when the focused pane
  shows one. Nothing picked: the page is still there and has the keyboard again.
- `new_tab`: the shown tab is a page → the page confirms, as Enter does. The pane has a page elsewhere → show it, query cleared, with this
  tab's origin. Else a new page at the bar's end. The + menu opened over a page uses the page's plan and leaves the page alone.
- `NameInputEvent::Cancel` counts only while the box has the focus. Typed: clears. Blank: `Back`, which shows `origin.tab` if it is
  still open and closes the page.

- [ ] **Step 1: Write the failing tests** (`tab_item_tests.rs`, `shell_tests.rs`, over the model and `layout_test_kit`, no window; for
  `a_second_pick_waits_for_the_first` the test holds `then` itself. Real keys and focus are Step 4's scene)
  - `the_page_is_new_tab_with_a_plus`: facts' title `New Tab`, `TabIcon::New`, `Focused::Nothing`.
  - `the_page_is_not_saved`: a pane of [terminal, page shown] saves one tab, `active` 0. A split whose right pane holds only a page saves the
    left pane alone. A workspace with only a page isn't saved, and `active` still points at the focused one of the others.
  - `the_origin_is_the_shown_tab`: an agent tab gives its provider, folder, model and effort; a terminal its folder; a browser tab `Browser`;
    a file `Terminal`; an SSH workspace `local: false`.
  - `the_origin_outlives_its_tab`: SSH terminal, ⌘T, the terminal closed: `origin_of` still has the host, and the pick's place is `InPane`.
  - `one_page_per_pane`: ⌘T on tab 1, tab 2 shown, ⌘T: the same page id, its origin tab 2's. Another pane gets its own page.
  - `it_takes_the_pages_place`: [a, page, b] and a new tab c give [a, c, b], c shown.
  - `it_takes_the_place_where_the_page_is_now`: the page moved to another pane before `take_page_place`: c is there, at the page's index.
  - `a_failed_open_keeps_the_page`: `opened` none: the tabs are unchanged and the page is shown.
  - `an_open_tab_picked_only_closes_the_page`: that tab keeps its place, also when it is in another workspace.
  - `a_second_pick_waits_for_the_first`: two `Pick(Like)` before `then` runs open once; after `then(None)` a pick works again.
  - `escape_keeps_a_panes_last_tab`: a page alone in its pane, `Back`: nothing changes. With another tab but its origin gone: the page closes.
- [ ] **Step 2:** `cargo test -p fuxx new_tab::page`: they fail (first to compile, then on the assertions).
- [ ] **Step 3:** Implement. Keys: the contexts `NewTabPage` and `(NewTabPage && icons) > NameInput` with the menu's four actions.
- [ ] **Step 4:** Change `new-tab-like-last`: for its ⌘T cases press ⌘T (one more tab, titled `New Tab`), then Enter; the made tab is what the
  scene wants today, at the page's index, and the count hasn't grown again. Add the cases `claude-twice` (⌘T ⌘T gives the same),
  `browser-types` (after Enter, typed letters reach the address field) and `escape` (back on the first tab). ⇧⌘T and the + menu's
  cases stay word for word.
- [ ] **Step 5:** Run the new tests, `scripts/ui-shots.sh new-tab`, then the scenes that press ⌘T for another reason
  (`grep -rn 'cmd-t' crates/fuxx/src/ui_shots`). `scripts/gate.sh`, commit `New Tab page: ⌘T opens it, and a pick takes its place`.

---

### Task 3: The page and its sizes

**Files:**
- Create: `new_tab/page/{layout,words}.rs` and tests, `ui_shots/new_tab_page.rs`
- Modify: `new_tab/page/mod.rs`, `new_tab/{model,results}.rs`, `new_tab/agents.rs` (late answers reach open pages), `ui_shots/registry.rs`

**Interfaces:**
- Consumes: Task 2's `NewTabData`, `NewTabPageEvent`, `Origin`.
- Produces:

```rust
pub struct Input<'a> { pub width: f32, pub height: f32, pub agents: &'a [usize], pub last: &'a [f32],
                       pub lit: Option<&'a Lit> }   // presets; Continue items' own widths; the chosen one, its row always shown
pub struct Spot { pub lit: Lit, pub bounds: Bounds<f32>, pub plate: Bounds<f32>, pub shown: bool }   // from the page's top left
pub struct PageLayout { pub sign: bool, pub names: bool, pub icon: f32, pub field: Bounds<f32>, pub spots: Vec<Spot>,
                        pub divider: Option<Bounds<f32>>, pub words: Bounds<f32>, pub bottom: f32, pub scenery: Bounds<f32> }
pub fn layout(input: &Input) -> PageLayout;
pub enum Step { Left, Right, Up, Down }
pub fn step(spots: &[Spot], lit: Option<&Lit>, can: impl Fn(&Lit) -> bool, step: Step) -> Option<Lit>;
pub fn words(lit: Option<&Lit>, model: &MenuModel, origin: &Origin) -> Vec<(String, bool)>;   // bold or not
```

- `Lit` gains `Last(usize)` (used in Task 4). `Sources` gains `order: Order { Menu, Page }`.

**The sizes** (width and height are the pane's, under its tab bar; the rows apply top to bottom, a later one wins):

| When | Column, plate, glyph, plate's corner | Other |
|---|---|---|
| Always | 64, 52, 22, 16 | Text column ≤ 680, page padding 20. Field ≤ 540 × 52, corner 17. Sign 28 with 26 under it. 24 field to icons, 20 to Continue (50 high, ≤ 220 wide, 8 between), 16 to the words (24 high). Groups 29 apart with a 30 high divider; items 4 apart, rows 12 |
| ≤ 660 wide | 56, 46, 20, 14 | Groups 25 apart; items 0, rows 10 |
| ≤ 500 wide | | Continue stacked, 2 items, 44 high, ≤ 300 wide; none when also ≤ 620 high |
| ≤ 360 wide | 42, 40, 19, 12 | No names. Page padding 14. Field 44 high, corner 14. Items 2, rows 4 |
| ≤ 540 high | | No sign |
| ≤ 430 high | | No Continue; 16 field to icons, 12 to the words |
| ≤ 310 high | 40, 38, 18, 12 | No names; field 42 high; 10 field to icons, 6 to the words |
| ≤ 260 high | | No words line; kinds and agents in one wrapping group; at least 6 over and under |

The text block sits a third of the way down (space above : below = 1 : 2, at least 20 each; ≤ 310 high, equal, at least 12). Rows of
icons that don't fit are not shown (`Spot::shown`), counted from the one with the chosen icon; `step` still goes to them, and their row then
shows. Icons that don't fit in one line: agents go under the kinds, each group centred and wrapping, no divider.

- [ ] **Step 1: Write the failing tests**
  - `layout_tests.rs`: `what_goes_at_each_size` (the table's edges, each at the limit and 1 pt over it) · `nothing_leaves_the_pane` (widths
    220..=1600 by 20 × heights 200..=1000 by 20, 0, 5 and 12 agents: no spot past the sides, no two spots overlap, the field over the
    icons, the words last) · `the_scenery_is_the_panes_foot` (same grid: as wide as the pane, 46% of its height, on its foot) · `it_always_fits` (heights from 180, up to 40 agents:
    every shown part inside the pane, the chosen one shown) · `the_keys_reach_a_row_not_shown` ·
    `the_divider_only_in_one_line`.
  - `layout_tests.rs`, keys: `left_and_right_go_along_everything_and_wrap` · `up_and_down_take_the_nearest_in_the_next_row` (and wrap; with one
    row, as ←→) · `the_keys_skip_what_cant_be_chosen`.
  - `words_tests.rs`: each line in Global Constraints' copy. The model and effort only where the lit one is the origin's own agent; without
    an effort `…, Opus`; without a folder no `in …`.
  - `results_tests.rs`: `co_gives_codex_before_opencode` · `on_the_page_enter_never_searches_the_web_first` (`co` lights codex;
    `localhost:3000` lights Open URL; words that match nothing light Web) · `the_menus_order_is_as_it_was`.
  - `model_tests.rs`: `late_answers_leave_the_light` · `a_missing_agent_lights_terminal` (⌘T's agent isn't installed) ·
    `an_agent_without_a_preset_still_opens` (nothing lit, Enter is `Like`) · `blanks_are_not_a_query`.
- [ ] **Step 2:** Run them, see them fail, then implement `layout`, `step`, `words` and the order.
- [ ] **Step 3: Draw it.** Every part placed absolutely from `PageLayout`; the page measures its own bounds, never the window's. Colours:
  page `card`, field and plate `panel` with `panel_border`, the plate's edge 55% `accent`, names `text_dim`, lit `text`. One plate, moved
  with `with_animation` 220 ms ease-out from where it was. A pointer **move** lights, a click picks, a press elsewhere gives the box the
  keyboard. The results lie over the icons from 10 under the field: as wide as it, rows 38 high, at most 350 high and 24 off the pane's
  foot; the icons under them are hidden, not removed, so the field never moves.
- [ ] **Step 4: Scenes** in `ui_shots/new_tab_page.rs`: `new-tab-page` (visual, both themes, 1100 × 760, from a claude tab) and
  `new-tab-page-fits` (state: a split 420 wide, one 330 wide, 300 high, 200 high, `co` typed, twelve agents, one not installed, an SSH workspace;
  ←→↑↓ and Esc by real keys; the field's bounds are the same blank and typed). Look at each PNG beside the mockup at the same size.
- [ ] **Step 5:** `scripts/ui-shots.sh new-tab --update-refs`, read the changed refs (only the new scenes), `scripts/gate.sh`, commit
  `New Tab page: its look, at every size`.

---

### Task 4: Continue

**Files:**
- Create: `new_tab/last.rs`, `last_tests.rs`
- Modify: `new_tab/{model,results,agents}.rs`, `new_tab/page/{mod,words}.rs`, `new_tab/open.rs`, `agent_sessions/mod.rs` (its door:
  `Entry` and `tidy::date_label`), `ui_shots/new_tab_page.rs`

**Interfaces — Produces:**

```rust
pub enum LastThing {
    Chat { agent: String, cwd: PathBuf, id: String, title: String, seen: u64 },
    Page { url: String, title: String, seen: u64 },
}
pub struct Known<'a> { pub sessions: &'a [Entry], pub open: &'a HashSet<String>, pub deleting: &'a HashSet<String>,
                       pub visits: &'a [Visit], pub open_urls: &'a [String] }   // visits empty while history is off
pub fn last_things(project: Option<&Path>, known: &Known) -> Vec<LastThing>;    // at most 3, last used first
pub fn when(seen: u64, now: u64, utc_offset: i64) -> String;
```

- `Choice::Resume { agent, cwd, id }` and `Item::Last(usize)`; a page is `Choice::Url`. `MenuModel` and `Sources` gain `last` (empty in the
  + menu).

- [ ] **Step 1: Write the failing tests**
  - `two_chats_and_a_page` · `three_chats_without_a_page` · `newest_first_whatever_its_kind`.
  - `only_this_project`: a chat of another folder is out; no project, no chats.
  - `left_out`: open in a tab, being deleted, no title or a blank one, a page that is open in a browser tab.
  - `no_page_while_history_is_off`, and an untitled page shows its address.
  - `ages`: 30 s, 12 min, 2 h, 23:50 seen at 00:10 (`20m ago`), yesterday noon, Dec 5, last year.
  - `results_tests.rs`: `typing_finds_what_you_did_last` (its heading between New and Tabs, the age as its meta).
  - `page/shell_tests.rs`: `a_chat_deleted_meanwhile_keeps_the_page` (`resume_session` refuses: none, the page stays).
- [ ] **Step 2:** See them fail, implement. The list is made when the page opens or is shown again, and when the history file has been read;
  never while drawing. A list that grows under the pointer or the light moves neither.
- [ ] **Step 3:** The row: logo or globe 17, title 13 cut with `…`, age 11.5 in `text_dim`. `new-tab-page` shows three. `new-tab-page-fits`
  gains: ↓ Enter resumes in the page's place; none on SSH; the row gone when there is nothing.
- [ ] **Step 4:** `scripts/ui-shots.sh new-tab --update-refs`, `scripts/gate.sh`, commit `New Tab page: go on with what you did last`.

---

### Task 5: The landscape

**Files:**
- Create: `new_tab/page/scenery/{mod,draw,colors}.rs` and tests
- Modify: `new_tab/page/mod.rs`, `ui_shots/new_tab_page.rs`

**Interfaces — Produces:**

```rust
pub struct SceneColors { pub page: Rgb, pub glow: Rgb, pub sun: Rgb, pub rim: Rgb, pub moon: Rgb, pub stars: Rgb, pub lake: Rgb,
                         pub hills: [(Rgb, Rgb); 3], pub dark: bool }     // far to near, lit and shaded
impl SceneColors { pub fn of(theme: &Theme) -> Self }
pub struct Quarter(pub u8);                                              // 0..96, your clock
pub fn cells(width: usize, height: usize, colors: &SceneColors, at: Quarter) -> Vec<Rgb>;
pub fn thin(cells: &mut [Rgb], width: usize, page: Rgb, clear: Option<usize>);   // mixed towards page; clear: the row under the words, none: thin all over
fn bmp(cells: &[Rgb], width: usize, cell_px: usize) -> Vec<u8>;          // 24 bit, each cell cell_px square
```

`cells` is the mockup's `scene()` line for line (its `B8`, `hash`, ridges, pines, birds, ripples); a cell it leaves empty is `page`. `thin` is the
mockup's `--clear` mask, by rows.

**Colours to start from** (`mix(a, b, t)`, t towards b; the scenes decide the last values, the tests hold the rules):

| | Dark theme | Light theme |
|---|---|---|
| page, sun | `card`, `accent` | the same |
| glow, lake | page → sun .16, .10 | page → sun .22, .14 |
| rim, moon | sun → page .30, sun → white .60 | sun → page .35, sun → text .15 |
| stars | page → `text_dim` .60 | page → sun .60 |
| hills, far · mid · near | page → sun .28 · .13 · page → black .12 | page → sun .32 · .55 · (page → sun .80) → text .30 |
| their shaded tone | → black .12 | → text .10 |

- [ ] **Step 1: Write the failing tests**
  - `draw_tests.rs`: `the_same_input_gives_the_same_pixels` · `every_size_is_whole` (1..=400 × 1..=140, sampled: `width * height` cells, no
    panic) · `the_sun_goes_left_to_right_and_the_moon_by_night` (06:00, 12:00, 18:00, 22:00) · `day_starts_at_half_past_five_and_ends_at_half_past_six`
    · `the_top_row_is_sky` · `thin_behind_the_words_clear_below` (16% above `clear`, 85% from 16 rows under it, never less further down; none: 16%).
  - `colors_tests.rs`, over `BUILTIN_THEMES` and one made-up theme whose accent is its background: `the_ranges_can_be_told_apart` (page, far, mid,
    near: each neighbour differs, and near is the darkest) · `the_sun_shows_on_the_sky` · `words_stay_readable_over_it`
    (each colour at 16% over `page`: `text_dim` on it ≥ 4.5, or what `text_dim` has on `page` itself if that is less).
  - `mod_tests.rs`: `a_bmp_reads_back` (through `to_image_data`, 2 × 2 cells: size and the four colours) · `the_next_quarter` (seconds to wait at
    17:14:59 and 17:15:00) · `made_again_only_when_it_must` (the key: cells, scale, colours, quarter, `clear`).
- [ ] **Step 2:** See them fail, implement the three.
- [ ] **Step 3: The image.** Made in `background_spawn`, at the window's scale (one image pixel per screen pixel, so cells stay sharp),
  placed at the pane's foot under everything else. A new size waits 150 ms after the last change and the old picture stays meanwhile; a theme or quarter hour is
  at once. The quarter's timer runs only while the page is drawn. The replaced image, and the last one when the page goes, are freed with
  `cx.drop_image`. An answer for an older key is dropped.
- [ ] **Step 4: Scenes.** The clock is fixed in screenshots: 17:00, or a scene's own hour. `new-tab-page` at 17:00 and 22:00;
  `new-tab-page-fits` sends a wheel over the 200 high pane: nothing moves. Look at all six built-in themes (`--all-themes --png`) beside the mockup and settle the
  colours.
- [ ] **Step 5: Measure.** A release build, a page shown for a minute: CPU no higher than an idle terminal's, and no memory growth over 50
  resizes. Write both numbers in the chore's entry.
- [ ] **Step 6: Docs.** `12 - Scope.md:204`: "⌘T like the last tab" becomes "⌘T's New Tab page"; add the chore to
  `126 - Milestone Browser 2 - The Agent Drives.md` (what it is, what I decided and what it costs, your check); a Progress Log entry; the
  shortcut list's row stays "New Tab"; the spec's status. "Your check" lists the look, the glide and ⌘T ⌘T in the real window.
- [ ] **Step 7:** `scripts/ui-shots.sh new-tab --update-refs`, `scripts/gate.sh`, commit `New Tab page: the landscape`.

---

## At the end

1. `scripts/ui-shots.sh --changed master`: every scene the chore touches (a chore doesn't run the full suite).
2. One review of the whole branch on the most capable model, with the spec and Review Focus; one fix wave; 1 again.
3. Delete the PNGs and any script this made. Then you look at it in the real window.
4. Merge to master, push and release only on your word.
