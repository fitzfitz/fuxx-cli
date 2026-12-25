# Arch 3c — the shell's other parts: the terminal tab, the layout model, overlays, panels, status items — design

Status: **written 2026-12-26, builder-checked** (its five findings settled as my calls, "Builder check"). Your words: "gas mulai desain Arch 3c, lu yang pilih aja"; the standing rule from Arch 3a
holds ("pastikan kita selalu mengutamakan scalability, performance dan the best code architecture"). Every open point
is my call, marked "Call:". Parent: `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 3, "The
shell"). Before it: `docs/superpowers/specs/2026-12-25-arch3b-tab-registry-design.md` (the tab registry).

## Why

Arch 3b put three of the four tab kinds on a registry. The terminal, the most used one, still has its own arm in every
place the shell asks a tab anything, so `TabKind` and the layout model can't leave the app. The rest of the shell has
the same shape Arch 3b removed for tabs: a closed enum or a field per feature, and a `match` in every place that asks.
After this milestone the shell's parts are open lists: a feature adds a tab kind, an overlay, a panel or a status item
from its own module, and no shell file changes.

**Nothing a user sees changes.** Same tests (moved ones keep their names), same screenshots (0 parts different), same
settings file, `sessions.json` byte for byte, same keys, same scripting replies.

## Two milestones, not one

Arch 3b left this list for 3c: the terminal tab, the end of `TabKind`, the model's move, panels, overlays, status items,
`Session`, the event bus, the `Setting` trait, the `Appearance` split, a shell drag type, and the per-kind state on
`Workspace`. Measured below, that is about twice a milestone of 4–7 tasks.

**Call: Arch 3c is what the shell shows; Arch 3d is what sits behind it.**

- **Arch 3c (this design):** the terminal tab on the registry, `TabKind` gone, the layout model in the crate, the shell
  drag type, overlays, panels, status items.
- **Arch 3d (next, its own design):** `Appearance` split into per-feature settings with the `Setting` trait; one
  "status changed" fact in place of the two copies (`set_status_told` for terminals, `set_agent_status` for agents),
  which is the event bus's first event; the per-kind state still on `Workspace` moved into each feature's own struct.

Order: Arch 3b → Arch 3c → Arch 3d → M11bf → Arch 4a… Your rule "M11bf after the shell phase" is kept. For your
information: read against its design, M11bf builds on the tab registry (there since 3b) and on nothing in 3d, so it
could also go between them if you want it sooner.

## What it looks like today (measured 2026-12-26, `cb784386`)

- **Terminal:** `TabKind` is `Terminal(u64) | Item(Box<dyn TabData>)`, named in 16 code files outside the model, its
  tests and the scenes. The terminal's facts are built beside `TabFacts` (`tab_bar::TerminalFacts`); the pane render,
  tab bar, pane tab menu, palette, follow rule, close question and ports/resources rows each keep a terminal arm.
- **Model:** `layout_model.rs`, 1,340 lines, 89 tests. It imports the accounts' `AccountId`, the agent tab's data,
  `SavedState`, `fuxx-term`'s `Status` and the groups. Terminal-only rules in it: `terminals`, `terminal_tab`,
  `reconcile`, `rollup`, `shown_group_of`, `regroup`, `shown_elsewhere`, the version-1 loader, the session matching
  in `from_saved` / `restored_pane`, the uniqueness rule in `check`.
- **Overlays:** 13 variants of `Overlay`, each its own `Option` field (12 on `Workspace`, one on the sidebar's state).
  A new one edits 5 places: the field, the enum, `close_overlays` (13 `if`s), `pane_browser::Overlays` (15 flags and
  its `any`), and the root render. All 13 open through `close_overlays(keep)`, so at most one is ever open.
- **Panels:** `Panel` has 4 variants matched in icon, label, key, shown, staleness, refresh and render.
  `right_sidebar.rs` is 2,610 lines, about half of it the Files panel.
- **Status bar:** four pieces (resources, usage, ports, update) in one 340-line render, and one hand-written fit rule
  over a 10-field `Measured`, a 4-field `Shown` and an 8-step list whose usage steps are found by index.
- `Workspace`: 46 files with an `impl Workspace`; about 130 fields.

## How the three priorities shape it

- **Architecture:** the shell holds one open overlay, one list of panels and one list of status items, each behind a
  small trait or record it owns; what they draw and keep belongs to the feature. The layout model carries no feature
  type, and Cargo enforces it once it is in the crate.
- **Scalability:** a new overlay is one type with one `impl`; a new panel or status item is one record and one line in
  a list. Today they are 5, 7 and 6 edits in shell files.
- **Performance:** nothing gets a view, a subscription or a copy it doesn't have today. Dispatch is one function
  pointer per part per redraw. Only the open overlay is asked to draw (today each menu's render runs every frame to answer
  "not open"). The status bar and tab bars keep their caching (`chrome_cache`).

## Approaches

1. **Registries of plain function records, generic over the host** (as Arch 3b's `Kind<H>`), and one typed slot for the
   one open overlay. **Chosen.** The state stays where it lives, the calls are pointers, and when a feature leaves the
   app in Arch 4 its record goes with it unchanged.
2. **Every panel, overlay and status item its own GPUI view** behind an `AnyView` (Zed's `Panel`, `ModalView`,
   `StatusItemView`). The end state Zed has, and cleaner in isolation. Rejected here: panels, menus and status items
   draw from `Workspace` state today; making each a view means splitting that state first (Arch 3d), and new cached
   views change what redraws when, the one thing the screenshots can't fully prove. Nothing in 1 prevents it later.
3. **Keep the enums, put each one's matches in one file.** Smallest change. Rejected: the shell still names every
   feature, so the crates in Arch 4 can't be cut.

## The target

```
crates/fuxx-workspace/src/        depends on fuxx-base, fuxx-ui, gpui, serde, serde_json (as the gate allows today)
├── tab/        (3b) + what the terminal needs: see "The terminal tab"
├── model/      Model, panes, split tree, groups, saved layout, drag gaps
├── drag.rs     PathDrag: paths being dragged, whoever drags them
├── overlay/    Overlay, OverlaySlot
├── panel/      PanelKind, PanelList
└── status/     StatusPiece, StatusItemKind, fit
```

### The terminal tab

`TerminalView` implements `TabItem`; its data is `TerminalData { id: u64 }`, the `sN`. `Session` stays what it is, the
terminal feature's state in the app, still in `SessionList`.

**Call: no `Session` trait.** The parent design lists one so the shell could show a session without knowing it. Since
3b the shell asks `TabFacts` instead, and local, background-service and SSH sessions already differ below
`TerminalView`. There would be one implementor and no caller.

What the terminal needs that the other kinds didn't, each a small addition any kind may use:

- **Saving may leave a tab out.** `TabData::save` returns `Option<Fields>`; none: the tab isn't saved (a terminal with
  no saved session, as today). The terminal writes its session's *index* in the file. The app fills a `SaveSink` slot
  with the id → index map before saving, and `Model::to_saved(&mut SaveSink)` replaces the closure parameter. The
  `sessions` list itself is written where it is now, in session-list order.
- **Only once.** `TabData::unique()` (default false): the model refuses a second tab with equal data. It replaces
  `shown_elsewhere`'s terminal case and the terminal case in `check`.
- **Restoring is given a loader.** `Model::from_saved(saved, active, load)` takes `load: FnMut(&SavedTab) ->
  Option<Box<dyn TabData>>` and drops tabs it returns none for. The terminal feature supplies it: it matches saved
  sessions to started ones (each once), passes every other kind to the registry, and afterwards gives each started
  session no tab shows a workspace at the end, without taking the focus.
- **A kind may be seated by its host.** A saved terminal holds an index, not an `sN`, so the registry can't load one, and
  its view exists before its tab, so the registry can't make one. `Kind` therefore comes in two shapes: *made* (`load`
  and `make_view`, the other three kinds) and *seated* (`reads: fn(&Fields) -> bool` only, the terminal).
  `TabRegistry::reads` answers for both, and `decode` uses it: an unknown kind, or fields that don't read, still make the
  file read as absent. `make_missing_views` passes a seated kind by.
- **Being placed on screen.** `TabItem::placed(split) -> bool` (default false), asked of each shown tab before the
  panes are drawn: the terminal fetches its screen (`attach`) and takes its padding (`set_split`); true means its size
  changed, so it is drawn live this frame.

**Call: one function seats the terminals' views, and every path goes through it.** The other kinds' views are made at
the first render, and one made for the focused tab takes the keyboard. That is wrong for a terminal: an SSH session
reconnected by its timer must not take the keyboard from the box you are typing in. So `seat_terminals` makes `TabViews`
match the sessions: each terminal tab holds exactly its session's view (compared by entity id, replaced when it
differs), and it never moves the focus. It runs in `sync`, which every open, replace, close and move already ends in,
and in the two places that change views without it:

- **`set_model` (a restore)** first empties `TabViews`. The restore opens its sessions into a temporary layout, then
  swaps in the saved one, whose tab ids start again at 0; a view kept under an old id would show a terminal in what is
  now a file's tab.
- **`reattach_lost`** (the background service came back) gives sessions new views in place. It seats them before it
  hands the keyboard on, or the pane would keep drawing the dead view.

**Call: whoever drops a `Session` drops its `TabViews` entry in the same step**, without waiting for `sync`. Dropping
the last handle is what ends a local shell, and closing the last session returns before `sync`: a handle left behind
would keep that shell alive while the window waits for replies to flush. One function removes a session and its view,
and a test holds it.

The terminal-only model rules move to the terminal feature as functions over `&Model`, with their tests and names.
They look tabs up by scanning, as today (tens of tabs); no index is kept, so nothing can go stale. The agent's
(`agent_classic`, `agent_account`, …) move to the agent tab, the version-1 loader to the terminal.

`TabKind` is then a wrapper with one variant, and goes: `Tab` is `{ id, data }`, and `TerminalFacts` becomes
`TabFacts` like every kind's. `TabFacts` stays in the app (it names logos, the palette's scopes and the follow rule),
as do the views; both go with Arch 4.

### The model in the crate

`layout_model.rs`, `split_tree.rs`, `drag_gap.rs` and the group rules move to `model/`, split into files under 800
lines (ids and types, operations, order and groups, saved form). What names a feature stays behind: `groups.rs`'s
status urgency, roll-up and naming rules go to the terminal feature; `SavedState` and `SavedSession` stay in
`restore.rs`. `Model` stays free of GPUI types, as today.

**The drag type:** `PathDrag` in the crate, a list of `DraggedPath { path, is_dir }`, replaces
`agent_tab::pills::DraggedPaths` as what the Files tree drags (`PillPath` becomes `DraggedPath`). The tab bar passes a
drop to the kind through a hook, `Kind::takes_paths: fn(&mut H, TabId, PathDrop, &mut Window, &mut Context<H>)`, where
`PathDrop` is `Tree(Vec<DraggedPath>)` or `External(Vec<PathBuf>)`: the two act differently today (Finder's are looked up
on disk and images go inline) and must keep doing so. The written exception in the gate rule (`CHROME_MAY`) goes.

### Overlays: one slot

```rust
pub trait Overlay<H>: 'static {
    /// Closes when the keyboard goes to a tab (the menus, the 🔔's popover); the boxes end on losing it themselves.
    const CLOSES_WITH_FOCUS: bool = false;
    /// Drawn over the window; none: it draws itself in place (the rename box, in its row or tab).
    fn render(host: &mut H, window: &mut Window, cx: &mut Context<H>) -> Option<AnyElement>;
    /// What it is about is still there (a menu's tab, a renamed terminal).
    fn stands(&self, host: &H) -> bool { true }
    /// The keyboard is about to go to the focused tab: this one keeps it instead (Welcome always; the palette when a
    /// script closed a terminal under it).
    fn keeps_keyboard(&self, why: Refocus, window: &Window, cx: &App) -> Option<FocusHandle> { None }
    /// ⌘W closes it, not the tab behind it (Preferences); false: it doesn't take ⌘W.
    fn take_close(host: &mut H, window: &mut Window, cx: &mut Context<H>) -> bool { false }
}
```

`OverlaySlot<H>` holds at most one: `open(value)`, `get::<T>()`, `get_mut::<T>()`, `take::<T>()`, `close()`,
`is_open()`, `render(..)`, `close_with_focus()`. "Only one is open" stops being a rule `close_overlays` enforces and
becomes the slot's shape. The 13 fields, the `Overlay` enum, `close_overlays`' list and 13 of `pane_browser::Overlays`'
15 flags go.

- **Opening keeps today's order:** the old overlay closes first, then the new one is built and takes the keyboard, then
  it goes in the slot. The old box's late "lost focus" finds itself gone and leaves the keyboard alone.
- **An overlay owns what belongs to it:** Preferences' focus subscription and the rename box's first name move into
  their overlay's value.
- **The shell's three questions about a particular overlay become questions to whichever is open.** Today `focus_active`
  names Welcome, closing a session names the palette and ⌘W names Preferences. Each is something any overlay could
  answer, so they are methods with a default, not exceptions in the gate rule.
- **Not overlays, unchanged:** the sidebar's + New menu and a browser tab's suggestions stay flags of their own that
  also hide pages (opening + New doesn't close an overlay today). The status bar's popovers belong to their items and
  hide no page today.
- The scene that opens every overlay to check pages hide keeps its own list of openers, since there is no enum to walk;
  hiding itself now holds by construction.

### Panels: a list

```rust
pub struct PanelKind<H> {
    pub key: &'static str,                       // as sessions.json names it
    pub label: &'static str,
    pub icon: Icon,
    pub shown: fn(&H) -> bool,                   // Changes: not outside a repo; Agents: only with an agent followed
    pub stale: fn(&mut H),                       // shown again: bring it up to date at once
    pub look: fn(&mut H, &mut Context<H>),       // every panel, shown or not: what `shown` needs (is it a repo)
    pub refresh: fn(&mut H, &mut Context<H>),    // only the one shown
    pub prepare: fn(&mut H, bool, &mut Window, &mut Context<H>), // every panel, before drawing; is the sidebar drawn
    pub has_keys: fn(&H, &Window, &App) -> bool, // the Files tree or its filter has the keyboard
    pub render: fn(&H, PanelRoom, &mut Window, &mut Context<H>) -> AnyElement,
}
```

`PanelList` keeps them in strip order. The first is the fallback: a panel that isn't shown now, or a saved key nobody
registered, gives Files, as today. The right sidebar's state holds the chosen key. The hooks a panel doesn't need do
nothing.

They run in today's places and order. At every root render and every 2 s tick, while the sidebar can be seen: `look` for
all, then `refresh` for the one shown (each keeps its own "is it due"). At every root render: `prepare` for all. It is
where a panel makes what needs a window and brings its rows in step: the Files filter box, its follow check and rows
(only when the sidebar is drawn), and the Changes commit field (always, as today).

**Call: `right_sidebar.rs` splits as its panels register.** The frame (strip, slide, resize, what it follows) stays;
the Files panel gets a folder of its own beside `changes_panel` and `activity_panel`. The sizes and colours all panels
share go to one small module. A pure move, in its own commit.

### Status items: a list and one fit rule

An item answers once per redraw with a piece, or nothing:

```rust
pub struct StatusPiece<H> {
    pub side: Side,                  // left or right
    pub forms: Vec<Form>,            // widest first: { width, gives_way }
    pub draw: Box<dyn FnOnce(&mut H, usize, &mut Window, &mut Context<H>) -> AnyElement>,
}
```

The item's record holds `piece: fn(&mut H, &mut Window, &mut Context<H>) -> Option<StatusPiece<H>>` and, for an item with
a popover, `popover: Option<(is_open, close)>`: the root render's Escape closes whichever are open, in place of naming
the usage, resources and ports ones.

`gives_way` is the form's place in the bar's one order of giving way: short of room, the bar moves the piece whose
current form has the lowest number to its next form, and stops when the rest fits. A last form without a number never
goes (the gauge, the update pill). An item with its popover open leaves its last step out (the ports chip). Today's
order is written as today's eight steps, numbered with gaps so a new item can sit between:

| | update's version | ports → count | usage → no resets | CPU | usage → one agent | memory | usage gone | ports gone |
|---|---|---|---|---|---|---|---|---|
| gives way | 10 | 20 | 30 | 40 | 50 | 60 | 70 | 80 |

`fit` is a pure function in the crate. **The old `fit_status_bar` stays as a test oracle for this milestone**: a
`proptest` compares both over random widths and rooms, then the old one is deleted in the last task. Measuring and
drawing share what the piece computed (today's single pass), so nothing is measured twice. `status_bar/mod.rs` (1,059
lines) becomes the bar and one file per item.

## Tasks (sized for the plan)

1. Baseline (screenshots, tests, touch rebuilds); the modules with no feature in them move: split tree, drag gaps,
   group keys.
2. The terminal on `TabItem`; `save` / `unique` / `placed` / the restore loader; terminal and agent rules out of the
   model; `TabKind` goes; the drag type.
3. The model and the saved layout into the crate.
4. Overlays: the slot, all 13 onto it.
5. Panels: the list, the Files panel into its own folder.
6. Status items: the list and the fit rule, one file per item.
7. Measure, the full screenshots, one whole-branch review, one fix pass, docs.

## Goals

1. `TabKind`, `tab_kinds.rs` and `TerminalFacts` are gone; no shell file has a terminal arm.
2. The layout model is in `fuxx-workspace`, which still lists only `fuxx-base` and `fuxx-ui` of fuxx's crates.
3. One overlay slot; no overlay field on `Workspace` or the sidebar.
4. `Panel` and the status bar's `Measured` / `Shown` are gone; both are lists.
5. `sessions.json` byte-identical (the golden files, extended with a terminal left out and one started without a tab).
6. What a new overlay, panel and status item each need is written in the milestone note, checked against the code.
7. Gate rules (`source_scan`): the chrome rule loses its written exception and covers the pane render, the root render
   and the right sidebar's frame; the root render names no overlay type; the bar names no item.

## Non-goals and anti-goals

- Not settings, not the bus, not the per-kind state on `Workspace` (Arch 3d). Not the `Workspace` view, the sidebar's or
  tab bar's drawing, or `TabFacts` into the crate: they name features until those leave (Arch 4).
- No behaviour change, no new feature, no setting renamed, no file format changed, no new dependency beyond the
  workspace's own (`proptest` as a dev-dependency of the crate).
- Not a visual or behavioural fix found on the way: it is written in the milestone note and asked about.
- Anti-goal: a trait or record that grows a hook only one feature could ever answer. A hook is a question the shell asks
  at one of its own moments (⌘W, Escape, before drawing), worded without a feature in it, with a default.
- Anti-goal: an overlay reaching for another overlay's value. It asks the slot whether something is open.

## Constraints

- The gate (`scripts/gate.sh`) after each task; the full `scripts/ui-shots.sh` before the review and after the fix pass;
  a scene that looks different is a failure to explain and fix.
- Every commit builds and passes; a move commit carries only what the move needs to compile.
- New files ≤ 800 lines; `workspace.rs`, `right_sidebar.rs` and `status_bar/mod.rs` end smaller than they started.
- GPUI stays at the pinned rev. Provider quirks stay in provider files; never "ACP" in user-facing words.
- About 20 scene files name today's enums or fields; they change with the task that removes them.

## Risks, and what holds each

| Risk | Held by |
|---|---|
| A closed terminal's shell outlives its tab, because a second handle keeps the view | one removal function; a test that the view is released at once |
| A restored tab shows another tab's view, since the restore reuses tab ids | `set_model` empties `TabViews`; a test restoring [terminal, file, file] with one session |
| A pane keeps a dead view after the background service comes back | `reattach_lost` seats before it focuses; a test |
| A reconnect takes the keyboard from where you type | `seat_terminals` never focuses; a test on `replace_session` with the focus elsewhere |
| A saved file that loses or reorders something | golden files, byte for byte, before any other change |
| An overlay replaced while its "lost focus" is still on its way | the order kept (close, build, focus, open); the overlay scenes |
| The status bar gives way in another order | the old rule as a `proptest` oracle |
| A panel refreshes while not shown, or not at once when shown | the existing right-sidebar tests; a list test that only the shown panel's `refresh` runs |

Can't be unit-tested: focus moves between overlays and panes, and what redraws when. Held by the scenes and your check
on the Mac.

## Builder check (2026-12-26)

A fresh reader checked the first draft against the code and found five gaps. I verified each in the code and settled
all of them above, as my calls:

1. Restore and reattach were missing from the paths that put terminal views in place, and the restore reuses tab ids:
   one `seat_terminals`, `set_model` empties first ("The terminal tab").
2. Panels had no place for work that needs a window or runs while not shown: `prepare` and `look` ("Panels").
3. ⌘W, the kept keyboard and Escape name features today: questions to the open overlay and to the items ("Overlays",
   "Status items").
4. The path drop's hook had no signature, and its two sources act differently: `PathDrop` ("The drag type").
5. The registry can neither load nor make a terminal: made and seated kinds ("The terminal tab").

## Left to the builder

- Module and file names inside the crate and the app, and how the model splits into files.
- Whether `PanelKind` and `StatusItemKind` are built with `new(..)` and setters, as `Kind` is.
- How the slot stores its function pointers, and small helpers over `get::<T>()` where a feature asks often.
- The order of overlays within Task 4.
