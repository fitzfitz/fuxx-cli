# Arch 3b — the shell's tab registry (`fuxx-workspace`) — design

Status: **written 2026-12-25**, builder-checked (its three questions settled below as my calls, "Builder check"). Your words: "lanjut Arch 3b, lu yang pilih aja rekomendasi, tapi, ambil keputusan
terbaik. pastikan kita selalu mengutamakan scalability, performance dan the best code architecture". Every open point
below is my call, marked "Call:". The parent design is `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md`
(phase 3, "The shell"); Arch 3a (`fuxx-ui`, note 113) built its first half. In [[40 - Roadmap]] as **Arch 3b**.

## Why

The parent design's phase 3 ends with `fuxx-workspace`: the traits (`TabItem`, `Panel`, `Overlay`, `StatusItem`,
`Session`), their registries, the event bus and the `Setting` trait, with every tab kind, panel and overlay moved onto
them, so that adding a tab kind touches one place and the shell names no feature. M11bf (agent tabs calling each other)
waits on the tab registry and the events.

Measured today (below), that is too much for one milestone of 4–7 tasks. **Call: phase 3's second half becomes two
milestones**, as the parent design allows ("a phase may take more than one milestone"):

- **Arch 3b (this design): the tab registry.** The crate, the `TabItem` trait and its registry, one generic tab event,
  one mirror of what the chrome shows, the `Setting` trait; all four tab kinds onto them; `TabKind` and the four
  tab maps go; the layout model moves into the crate. The biggest and most-touched part, and the one M11bf needs.
- **Arch 3c (next): the rest of the shell.** `Panel`, `Overlay`, `StatusItem`, `Session`, the event bus (its first
  subscribers are those panels); the per-kind state still on
  `Workspace` (about 30 fields) into each feature's own state; `Appearance` split into per-feature `Setting`s. Its own
  design when it's next.

Order: Arch 3b → Arch 3c → M11bf → Arch 4a… (M11bf keeps its place "after the shell phase").

**Nothing a user sees changes.** Same tests (moved ones keep their names), same screenshots (0 parts different), same
settings file, same `sessions.json` byte for byte, same keys, same scripting replies.

## How the three priorities shape it

- **Architecture:** the shell asks a tab through one trait and never names its kind; a kind's data, its saved form and
  its events belong to the kind. The layout model moves into the crate with no feature type in it. Cargo, not
  convention, keeps `fuxx-workspace` from naming a feature: it depends on no app code.
- **Scalability:** a new tab kind is one `impl TabItem` plus one `register` call. Today it is ~22 files: 64 `TabKind`
  matches outside the model and ~48 inside it, four maps, four close paths, four focus paths, four render branches.
- **Performance:** the chrome (tab bar, sidebar, switcher, status bar) keeps reading a small mirror, never the views,
  exactly as today (`Session`, `AgentSlot` and `browser_titles` are mirrors for this reason). Dispatch is one
  virtual call per tab per frame over tens of tabs; the kind lookup by name runs only at restore. Each kind keeps its
  own render caching (`.cached` for file and agent tabs, uncached for the browser, the terminal's resplit rule).

## What it looks like today (measured 2026-12-25)

- `TabKind` (layout_model.rs) has 4 variants carrying feature data (agent provider, model, effort; file mode). It
  appears in 44 files: 64 match sites outside the model, ~48 in it. `SavedTab` mirrors it, plus four side tables in the
  model (`md_previews`, `side_by_sides`, `agent_classics`, `agent_accounts`).
- Four stores on `Workspace`: `sessions: SessionList<Session>`, `browser_tabs`, `file_tabs`, `agents: HashMap<TabId,
  AgentSlot>` (+ `closed_browser_tabs`, kept alive for the browser's pages).
- What the shell asks a tab (the inventory): create/open (4 paths), restore (3 lazy `ensure_*` + the daemon for
  terminals), save (`Model::to_saved` + 7 `set_kind` syncs), title, tooltip, icon, status + since + question, busy
  (close confirm), render (4 branches), focus (4), close (4 + a sweep in `sync`), context-menu enablement, palette
  focus kind, right-sidebar follow, scripting list. Drag and move are already kind-blind (by `TabId`).
- Events: `TerminalEvent` 10 variants, `BrowserTabEvent` 2, `FileTabEvent` 8, `AgentTabEvent` 31. Seven meanings
  repeat across kinds: open link, open file, context menu, close, title changed, status changed, folder changed.
- Kind-specific `Workspace` methods: terminal ~92, agent ~85, browser ~26, file 12. Per-kind `Workspace` fields:
  agent ~18, browser 9, terminal 2, file 1. `Workspace`: 128 fields; `impl Workspace` in 43 files.
- `Appearance`: 31 fields, read 96 times in 27 files (after Arch 3a). Key bindings: 248 in `main.rs`.
- GPUI at the pinned rev has what the pattern needs: `AnyView` (`From<Entity<V>>`, `downcast`), `cx.subscribe`.
- `serde_json` is built with `preserve_order` (feature unification from the core crates), so a map keeps insertion order.

## Approaches

1. **A trait per tab view plus a type-erased handle (Zed's `Item` / `ItemHandle`).** `impl TabItem for FileTab`; the
   workspace holds `Box<dyn TabHandle>` per tab; a registry maps a kind name to its restore function. Feature code that
   needs its own view back downcasts. **Chosen.** It is the parent design's choice, proven at Zed's scale, and the only
   one that lets the shell name no kind.
2. **One enum in one module** (`enum TabView { Terminal(..), Browser(Entity<BrowserTab>), … }` with all dispatch in
   one file). No virtual calls, and the 64 scattered matches collapse into one file. Rejected: the shell still names
   every kind, a new kind still edits the shell, and `fuxx-workspace` could not leave the app crate.
3. **Function tables by hand** (a registry of `fn` pointers and an `AnyView`, no trait). The same shape as 1 with the
   compiler's help removed. Rejected.

## The target

```
crates/fuxx-workspace/        layer 2: depends on fuxx-base, fuxx-ui, gpui, serde; names no feature
└── src/
    ├── lib.rs                the one door
    ├── model/                Model (workspaces → panes → tabs), split tree, drag gaps, groups, saved layout
    ├── tab/                  TabItem, TabHandle, TabFacts (the mirror), TabEvent, TabRegistry, SavedTab, SaveSink
    └── settings.rs           the settings registry (load, reload) over fuxx-base's Setting
crates/fuxx-base/src/config   + the Setting trait (GPUI-free: parse from entries, name its keys)
```

### The tab trait

```rust
pub trait TabItem: Render + Focusable + EventEmitter<TabEvent> + Sized + 'static {
    const KIND: &'static str;                                   // "terminal", "browser", "file", "agent"
    fn save(&self, cx: &App, sink: &mut SaveSink) -> serde_json::Map<String, Value>;
    fn render_policy(&self) -> RenderPolicy { RenderPolicy::Cached }
    fn on_close(&mut self, _cx: &mut Context<Self>) -> Close { Close::Drop }   // the browser: KeepAlive
}
```

- **`TabHandle`** is implemented for every `Entity<T: TabItem>`: `id`, `kind`, `save`, `view() -> AnyView`,
  `focus_handle`, `downcast::<T>()`. The workspace holds one `HashMap<TabId, Box<dyn TabHandle>>`, as the four maps
  are keyed today.
- **`TabFacts`** (the mirror) is plain data the chrome reads: title, tooltip, icon (a `fuxx-ui` icon or a logo
  image), status + since + question, busy (close confirm), palette scope (a name the palette's command places match),
  follow target (a folder, a terminal id, or keep), and the pane-menu flags (rename, pop out, open classic). The
  shell keeps one `TabFacts` per tab in a store and the chrome reads only the store, so it never reads a view during
  render (today's mirrors' reason); `browser_titles` and the chrome halves of `AgentSlot` and `Session` go.
  Call (builder check 1): **each kind publishes its tab's facts whole**, through one function per kind that builds the
  entire record from wherever that kind's state lives today (the view for file and browser tabs; `Session` and the
  workspace's program state for terminals; `AgentSlot` and `fork_origins` for agents), called where that state changes
  today (`set_status`, `set_agent_status`, a title or label change, the file and browser tabs' `Changed`). A whole
  record, never a field, so a kind can't forget one. Drift guard: in test and screenshot builds the tab bar's render
  rebuilds every tab's facts with the same function and fails on a difference, so a missed publish shows up in the
  scenes, not on your screen. Moving terminal and agent state into their own feature state is Arch 3c.
- **`TabEvent`** is the shell's one event, for the shared meanings: `Changed` (the kind publishes its facts again),
  `Close`, `OpenLink`, `OpenFile`, `ContextMenu`, `Activate`. Each kind keeps its own event enum
  for its own meanings (`AgentTabEvent` keeps `Fork`, `LogIn`, …), handled by its feature code, which stays in the
  app crate until Arch 4.
- **`TabRegistry`** (a global): kind name → `restore(saved map, cx) -> Box<dyn TabHandle>`. Each kind registers itself
  from its own module's `init(cx)`; `main` calls the four inits. Restore needs the window, so it runs where the lazy
  `ensure_*` steps run today (the first render). Call (builder check 3): a saved tab of a kind this build doesn't know
  (a file from a newer fuxx) behaves as today: the file reads as absent. No hidden tabs, no placeholder, no change.
- **A tab before its view exists.** Views are made at the first render (today's `ensure_*`, for every tab of every
  workspace), because a restore or a script adds tabs without a window. Call: the workspace's map holds a slot,
  `Pending(SavedTab)` until the first render turns it into `Live(Box<dyn TabHandle>)` through the registry. A restore
  and every windowless creation (a script) add a pending slot with the kind's saved data, so they share one path; a
  kind's own code that has the window (a menu, a key) may make the view at once and add it live. A save of a pending slot writes its saved data as it is, so a tab saved before it was ever
  drawn keeps everything.
- **`SavedTab`** becomes `{ kind: String, data: Map }` with `data` flattened after `kind`. With `preserve_order`, a
  kind's own `#[derive(Serialize)]` struct writes the same keys in the same order, so `sessions.json` stays
  byte-identical. The four model side tables move into the file and agent kinds' own saved data. **`SaveSink`** carries
  what a kind adds outside its tab: the terminal kind writes the file's whole `sessions` list once per save, in the
  session list's order (today's order, not tab order), and each terminal tab writes its index into it, as the format
  does today. Call: the sink is a small type map the shell hands every kind and writes out where the format says, so
  `sessions` stays where it is without the shell naming terminals.

### The model

`TabKind` goes. The model's `Tab` is `{ id, kind: &'static str }` and the model offers kind-blind questions (tabs of a
kind in a workspace, in order). The model, split tree, drag gaps, groups and the saved layout move to
`fuxx-workspace/model`, with `fuxx-term`'s `Status` and the agent's `AccountId` gone from it. Call: the model stays
free of GPUI types inside the crate (its tests run without an `App`).

Call (builder check 2): **the model's rules that read a kind's data move to that kind's feature code**, with their
tests (same names): the terminal rules (`terminals`, `terminal_tab`, `reconcile`, `rollup`, `regroup`, `own_group`,
an untabbed session becoming a workspace in `from_saved`, the version-1 `from_old`) to the terminal feature, which
keeps its own tab ↔ session id index; the file rules (the dedupe in `open_file`, the in-place `preview_file`,
`set_file_mode`) to the file feature; `agent_tabs` becomes the model's kind-blind question. Until Arch 3c moves the
panels, the sidebar, switcher, status bar, right sidebar and the other callers ask terminals and agent tabs through
typed helpers in those feature modules (`T::KIND` constants and the features' own indexes), never a kind string.

### The bus (Arch 3c)

Call: **the bus moves to Arch 3c.** Its first subscribers are the panels and status items (sidebar marks, the
switcher, the status bar), which Arch 3c moves; in Arch 3b they still render from the workspace's state and would
subscribe to nothing. A bus with no event and no subscriber is an empty door, the kind Arch 3a's review removed
(`fuxx_ui::init`). The tab handle's own `TabEvent` (below) is all the tab move needs.

### Settings

`fuxx_base::config::Setting` (GPUI-free): `const KEYS: &[&str]` and `fn from_entries(&[Entry]) -> (Self, Vec<String>)`,
for a setting read from the config's entries alone. The one install rule (set a global only when it changed, and
redraw every window then: Arch 3a's `KitPrefs::install` rule, now shared) lives in `fuxx-ui::settings`, since the kit
uses it and the shell depends on the kit; `fuxx-workspace::settings` holds the registry of `Setting`s that a load or
reload walks. Arch 3b puts the kit's four entry-only settings (festive, cursor,
motion, sounds) on the trait and the registry. The theme already installs through the rule (Arch 3a). `Appearance`
(it reads files: fonts, plugin folders) keeps today's install, which tells its observers on every reload, so no
observer runs less often than today; it goes onto the rule as Arch 3c splits it by feature. Call: warnings keep today's order.

## Tasks (sized for the plan)

1. Baseline and the crate: `fuxx-workspace` skeleton, `Setting` + the settings registry and the shared install rule
   (the kit's settings on it), the baseline screenshot run, measures taken.
2. `TabItem`, `TabHandle`, `TabFacts`, `TabEvent`, `TabRegistry`, `SavedTab` with the sink and the byte-identical
   golden tests; the shell's generic questions (tab bar, tooltip, icon, render, focus, close, follow, palette, pane
   menu) go through the handle; the **file** tab moves first (fewest special cases).
3. The **browser** tab (keep-alive close; page updates and pop out stay browser code).
4. The **agent** tab (`AgentSlot`'s chrome half becomes facts; its 31-variant event keeps its own meanings).
5. The **terminal** tab (`Session` keeps the sidebar rollup and scripting state; its chrome half becomes facts; the
   saved `sessions` through the sink); `TabKind` and the four maps go; the model moves into the crate; scan rules.
6. Measure, the full screenshots, one whole-branch review, one fix pass, docs.

## Goals

1. `crates/fuxx-workspace` exists, depends on no app code, and names no tab kind.
2. `TabKind` is gone, and so are the four tab maps; the workspace holds one map of handles.
3. Every shell question in the inventory goes through `TabHandle` / `TabFacts`; drag and move stay kind-blind.
4. `sessions.json` is byte-identical on save, for files with every kind and every optional field (golden tests).
5. A new kind needs one `impl TabItem` and one `register`: written down in the milestone note against the code.
6. Gate rules (`source_scan`): (a) a tab kind's name as a string literal (`"terminal"`, `"browser"`, `"file"`,
   `"agent"`) compared with a tab's kind anywhere fails (code compares `T::KIND`); (b) the chrome files the move
   converts (the tab bar, the pane render, the pane tab menu, the palette's scope check, the right sidebar's follow)
   name no tab view type and no `KIND` constant; (c) `fuxx-workspace` lists no app crate (Cargo enforces it). The
   plan writes the chrome-file list into the rule.

## Non-goals and anti-goals

- Not panels, overlays, status items or the `Session` trait (Arch 3c). Not moving the `Workspace` view, its 43
  `impl` files or its per-kind fields out of the app (Arch 3c / Arch 4). Not splitting `Appearance` by feature (3c).
- No behaviour change, no new feature, no setting renamed, no file format changed.
- Anti-goal: a trait that grows a method per feature question. Kind-specific asks stay in the kind's feature code
  (downcast there); the trait carries only what every kind answers.
- Anti-goal: chrome that reads views during render (it reads facts).

## Constraints

- The per-task gate (`scripts/gate.sh`) after each task; the full `scripts/ui-shots.sh` before the review and after the
  fix pass; a scene that looks different is a failure to explain and fix.
- Every commit builds and passes; a move commit carries only what the move needs to compile.
- New files ≤ 800 lines; existing files grow ≤ 50 lines in the milestone (new logic in new files).
- GPUI stays at the pinned rev. No new dependency outside the workspace's existing ones.
- Provider quirks stay in provider files; never "ACP" in user-facing words.
- Measure, don't assume: tests, a touch rebuild of `workspace.rs` and of a tab kind, files over 800, before and after.

## Testing

- The registry, the handle and the saved form have unit tests in the crate (a fake kind: restore, save round-trip,
  unknown kind kept, facts refreshed on `Changed` only).
- Golden `sessions.json` files (every kind, every optional field, a version-1 file) load and save byte-identical; a
  file with an unknown kind reads as absent, as today.
- The facts drift guard (test and screenshot builds) runs in every scene.
- Each moved kind keeps its existing tests; the screenshot scenes prove the chrome (tab bar, tooltips, marks, menus,
  sidebar, switcher, palette scopes) is unchanged.
- Can't be unit-tested: focus moves and render caching across kinds; held by the scenes and your check on the Mac.

## Builder check (2026-12-25)

A fresh reader (Opus) asked three questions; all settled as my calls above:

1. Terminal and agent facts live on `Workspace`, not in their views: each kind publishes its whole record from where
   its state lives today, with a drift guard in test builds ("The tab trait").
2. Model rules that read kind data, and the panels that ask "terminal or agent": the rules move to the kinds' feature
   code with their tests; the panels use typed helpers until Arch 3c; the scan rule is written exactly (goal 6).
3. An unknown saved kind: unchanged from today (the file reads as absent).

It also noted, as builder's calls: restore needs the window (it runs at the first render, as `ensure_*` does), and
`sessions` keeps the session list's order (written into "The tab trait").

## Left to the builder

- Exact module and file names inside the crate (within the rules), and which generic questions sit on `TabFacts`
  versus a trait method, as long as the chrome reads no view during render.
- How a tab's icon travels (a kit icon, a file logo, an agent's badge or logo image), as long as the crate names no
  feature type.
- The order of kinds after the file tab, if a dependency forces it.
