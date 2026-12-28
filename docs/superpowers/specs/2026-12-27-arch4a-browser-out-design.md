# Arch 4a — the shared parts, then Browser as the first feature crate — design

Status: **written 2026-12-27, builder-checked** (its findings settled as my calls, "Builder check"); **approved
2026-12-27** ("approved"). Your words: "mantap? start design",
then "oke gas" to writing it with option 1 (features first, the shell last). The standing rule from Arch 3a holds
(scalability, performance and the best architecture first). Points that are my call are marked "Call:". Parent:
`docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 4, "Features out"). Before it:
`docs/superpowers/specs/2026-12-26-arch3d-behind-the-shell-design.md`.

## Why

After phase 3 the shell's lists are open, but every feature still sits in one crate. There nothing stops a browser file
from using an agent file, and many do. A crate boundary is the rule the compiler keeps for us.

**Nothing a user sees changes.** Same tests (moved ones keep their names), same screenshots (0 parts different), same
settings file, `sessions.json` byte for byte, same keys, same scripting replies.

## What it looks like today (measured 2026-12-27, `a1ab6fed`)

- The app crate has about 130,350 lines of production code. Its largest dependency cycle holds 90 of 154 modules and
  111,664 lines.
- By future crate: agent 50,965; shell and the rest 29,065; files 18,607; the app's own screens 12,343; browser 8,975;
  terminal 7,948; git 6,105.
- `impl Workspace` has about 8,200 lines that belong to features, in about 45 files. A crate can't add methods to another
  crate's type, so none of these can leave before `Workspace` does.
- The screenshot scenes are 76,474 lines, 69,829 of them in files that use the `Workspace`: they can't leave first either.
- **Features share small parts sideways.** The tooltip lives in the sidebar's button and is used by 35 files; the tabular
  figures live in the sidebar (22 files); the panels' sizes in a file that reads the Git panel's (14).
- **Browser is the cleanest feature:** 7% of its lines are `impl Workspace` (Git: 40%). It reaches up for a tooltip, an
  icon helper, its "New tab" title, a flash length and two request readers. Others reach into it for PNG and web-view helpers (files,
  agent tabs), the open shims (agent tabs, terminals), and its page outline and address reader (the CLI).
- A touched file rebuilds in about 2.5 s, so build speed isn't the reason for this.

## Phase 4 becomes four milestones

| | What leaves the app crate |
|---|---|
| **4a** | the shared parts, then Browser |
| **4b** | files and terminal, with `file_tab` (9,522 lines) and `terminal_view` (4,395) split |
| **4c** | agent tabs, with `agent_tab` (7,369) and the agent box split |
| **4d** | `Workspace` and the shell's drawing, Git, the app's own screens; the scenes to their features; `xtask tidy` strict; ARCHITECTURE.md |

Each of 4b–4d gets its own design. This one binds only 4a.

## How the three priorities shape it

- **Architecture:** what two features share goes down a layer; what one feature owns goes into its crate; what joins it to
  the workspace sits in one folder, so 4d moves a folder and doesn't search for pieces.
- **Scalability:** 4a leaves a recipe, tried once, that 4b and 4c repeat. A new browser feature (the agentic browser)
  has a home that can't tangle with agent tabs.
- **Performance:** the same code runs in the same order. No trait object, event or copy is added where a call was. Startup
  time, binary size and rebuild times are measured before and after.

## Approaches

**The order**

1. **Features first, the shell last.** Shared parts go down; each feature's views and rules leave one at a time while its
   `Workspace` code waits in the app; `Workspace` leaves last and that code joins its feature. Cost: until 4d a feature
   lives in two places. **Chosen (yours, 2026-12-27).**
2. The shell first. Rejected: about 45 files change at once, with nothing proven on the way.
3. Each feature whole, now, behind an interface to the workspace. Rejected: six interfaces written to be deleted in 4d.

**Browser: one crate or two**

1. **Two: `fuxx-browser` (layer 1, no GPUI) and `fuxx-browser-ui` (layer 3).** **Chosen. Call.** The CLI, agent tabs and
   terminals need the window-free part, and a feature crate may not use another feature crate. The approved
   agentic-browser design already asks for `fuxx-browser` with these contents.
2. One crate. Fewer manifests, but agent tabs would depend on the browser's UI for a shell script, which the layers forbid.

## The target

```
crates/fuxx-base, fuxx-wire, fuxx-ui     + the shared parts (below)
crates/fuxx-browser/                     layer 1, no GPUI
  scripts      the page scripts, their answers, the outline        (browser_js)
  address      what is a web address, a local page                 (browser_url)
  open_shims   a program's own browser opening comes to fuxx       (auto_open)
  command      a `browser.*` request read into a command           (from workspace_browser)
crates/fuxx-browser-ui/                  layer 3, one door: lib.rs
  settings, history
  page/        a page: load, scripts, screenshots, saved data, when it has settled
  window/      the popped-out window, its bar, its self-test       (from browser, browser/)
  pane/        the page placed over a pane                         (pane_browser)
  tab/         the browser tab's view, its bar and page keys       (browser_tab)
  address_box  the ⇧⌘B box
  links        where a link opens; what was opened                 (from link_route, link_opens)
  state        BrowserTabs, Browsers; when saved data is wiped, when closing quits
crates/fuxx/src/browser_host/            what joins Browser to the workspace, until 4d
  mod, pages, commands (and running one), links, tab_item, probe
```

Names inside are the builder's; the folders' jobs are not.

### The shared parts

**The rule (Call):** a part goes down in 4a when two future crates use it, it needs nothing above the kit, and it can
move as it stands. A part that must be redesigned first waits for the milestone that needs it.

| Part | From | To |
|---|---|---|
| tooltip (`Tip`, `tip_box`, `tip_wraps`) | `sidebar_toggle` | `fuxx-ui/components` |
| an icon in its box (`glyph`, `footer_glyph`) | `tab_bar` | `fuxx-ui/icons`; the alias `Glyph` goes, callers say `Icon` |
| ease-out, the flash's length and strength | `agent_top`, `agent_chat` | `fuxx-ui/components` |
| tabular figures, a tab colour's dot | `sidebar` | `fuxx-ui/components` |
| a mark's slot and size; the moving mark's view and clock | `sidebar`, `mark_view` | `fuxx-ui/marks` |
| the closed hand while dragging | `tab_bar` | `fuxx-ui/components` |
| strokes drawn without paths | `stroke_stamps` | `fuxx-ui/components` |
| the folder tab's step and the composer's sizes; `fit_words` | `terminal_view`, `card_view` | `fuxx-ui/components` |
| a picker's rows (`item_row`, `item_frame`, `name_cell`, `highlighted`, their sizes) | `palette` | `fuxx-ui/components` |
| the panels' sizes, note, header, chevron, mark colours, file icon | `panel_kit` | `fuxx-ui/components` |
| text you can select, and the link under a point | `chat_select`, `md_preview` | `fuxx-ui/components`, as `TextSelect` |
| an image as PNG, a PNG's size | `browser` | `fuxx-ui/platform` |
| waiting for a web view's answer (`within` with its "browser closed", `didnt_answer`, `exception_message`) | `browser` | `fuxx-ui/platform` |
| a toolbar's height (`BAR`) | `browser_tab` | `fuxx-ui/theme/tokens` |
| reading a request's text fields (`opt_str`, `required_str`; the ones only `workspace_api` uses stay) | `workspace_api` | `fuxx-wire` |
| a word in single quotes for the shell (one rule, written six times) | `auto_open`, `update_release`, `help_commands`, `block_view`, `agent_tab/pills`, `fuxx-plugins` | `fuxx-base`, once; the six call it |

- **Call: `fuxx-ui` gains `fuxx-git` for `Mark`** (modified, added, deleted), as it has `fuxx-term` for `Status`. The kit
  may use cores; a second copy of the three words is worse.
- **Call: `ChatSelect` becomes `TextSelect`** when it moves, since the kit names no feature. The only type renamed for a
  reason other than a dropped `browser_` prefix.
- `mark_view` counts its draws for the scenes in `chrome_cache`. The kit gets a counter of its own (scenes only), and
  `chrome_cache` reads it.
- `fuxx-ui` gets no WebKit: the three web-view helpers need only Foundation. The file preview's Mermaid drawing keeps its
  own web view in the app.

**What waits for 4b, on purpose:** the right-click menu (its actions are a closed list of every feature's), the font and
its cells with the cursor's painting (they read `Appearance`, which also holds the plugin themes, and leave when
`terminal_view` is split), and the right sidebar's refresh rules. The tab's facts (`TabFacts`) wait for 4d.

### The two browser crates

- **`fuxx-browser`** uses `fuxx-base` and `fuxx-wire`. The CLI's outline and address reading, the shims' setup in `main`,
  and the agent and terminal environments use it directly.
- **`fuxx-browser-ui`** uses `fuxx-base`, `fuxx-wire`, `fuxx-text`, `fuxx-term` (which links are allowed), `fuxx-browser`,
  `fuxx-ui`, `fuxx-workspace`, WebKit, and `gpui_platform` for the window's self-test. The last is pinned in the app's
  manifest today and becomes a workspace dependency, at the same rev and features. The app keeps WebKit too: for Mermaid,
  and for the pane self-test until 4d.
- **Its door:** the types the app and the pane self-test name, `BrowserSettings` and its rows, and `page_bindings()`.
- **Call: no `init(cx)` yet**, though the parent asks for one per crate. Settings must load in one pass over all features,
  bindings must be last, and the page's window can only be found once a window is open: nothing is left to do in `init`.
  A function that does nothing is a promise nobody keeps. The first feature with something to set adds it.
- **Key bindings keep their place:** `page_bindings()` comes after all of the app's, because on equal depth the later one
  wins. ⌘L, ↑ and ↓ for the address field sit in the middle of the app's list and stay there, naming the crate's actions.
- **`BrowserData` and its `TabItem` live in the crate;** `register`, which needs `Workspace` and `TabFacts`, stays in
  `browser_host`. `KIND` stays `"browser"`.
- **State keeps its door:** `BrowserTabs` and `LinkOpens` had fields open to their module. Across the crate they are
  methods; no field becomes `pub` to save one.
- **The settings page and the settings list** name the crate's rows and `BrowserSettings` as they name the app's own today.
- **`browser_host`** holds what needs an app type: every `impl Workspace` the browser has, moved without edits beyond
  paths; `register` and the address box's `Overlay`; three rules over types that leave later (`agent_place` and
  `caller_tab` read the terminals' layout, `browser_facts` makes a `TabFacts`); the pane self-test, which presses the
  app's own keys.
- **Call: running a command on a page (`TabPage`) stays there too.** It looks its tab up through the `Workspace` at every
  step. Holding the tab instead would let it leave now, but a command would then still find the page of a tab just
  closed. That is a change of behaviour, so it waits for 4d.
- **Moved tests keep their names and what they assert.** Those that build a layout with a terminal tab use a stand-in tab
  kind instead, since the crate can't see the terminal's. The tests of what stays, stay. The shorthand for a saved browser
  tab goes behind the crate's `test-support`.
- **Scenes and their `#[cfg(feature = "ui-shots")]` hooks:** the crate has a `ui-shots` feature the app's turns on. The
  scenes stay in the app (4d) and their `sources` lists get the new paths, or `--changed` would skip them.

### Files that split as they move

`browser.rs` (1,166), `browser/probe.rs` (1,229), `workspace_browser.rs` (1,212) and `browser_tab.rs` (1,022) are over the
800-line cap. Each arrives split, along the folders above. `pane_browser/probe.rs` (1,151) stays in the app and is split
there. Moved code is otherwise unchanged: a commit that moves doesn't also improve.

### The recipe 4b and 4c repeat

Written in the milestone note as it was really done, in this order: list what others take from the feature and what it
takes; send shared parts down; the GPUI-free part to its core; views and rules to the `-ui` crate; `impl Workspace` into
`<feature>_host/`; then manifest, `deny.toml`, the `ui-shots` and `test-support` features, the gate rules, the scenes'
sources.

## Tasks (sized for the plan)

1. Baseline (tests, screenshots, rebuild times, binary size, startup, the cycle). The small shared parts down.
2. The bigger ones: text selection, the panel kit, the picker's rows, the moving mark; then the PNG and web-view helpers.
3. `fuxx-browser`, with the CLI, agent tabs and terminals on it.
4. `fuxx-browser-ui`: settings, history, page, window, pane.
5. `fuxx-browser-ui`: tab, address box, links, state; what is left into `browser_host/`.
6. The gate rules; the recipe; STRUCTURE.md.
7. Measure, the full screenshots, one whole-branch review, one fix pass, docs.

## Goals

1. `fuxx-browser` and `fuxx-browser-ui` exist; the app has no browser code outside `browser_host/`, the scenes, and the
   places that name the crate (settings, pages, key bindings, start, the new-tab menu, the tab bar's callers).
2. No agent, file, terminal or git code names `fuxx-browser-ui` (their tests may).
3. `browser_host/` is at most 1,100 lines without the pane self-test, and all of it needs an app type (above).
4. None of the shared parts in the table is defined in the app crate any more.
5. No browser file but `browser_host/` is in the app's largest cycle, and the cycle's size is written down before and after.
   **Call:** a small `cargo xtask cycle` counts it, since 4b–4d ask the same; today's figures came from a throwaway
   script, so the baseline is taken again with it.
6. Every new file is under 800 lines with a `//!` header; no file in the app grew.
7. Gate rules, each seen failing first:
   - `cargo deny`: `fuxx-browser-ui` joins the crates that may use GPUI; `fuxx-browser` doesn't.
   - No feature crate (`fuxx-*-ui`) lists another feature crate, or the app, in its manifest.
   - Goal 2, as a list of the app files that may name `fuxx_browser_ui`, which may only get shorter.
   - The shell quoting is written in one place.
8. Same count of tests plus the new ones; 0 screenshots different.

## Non-goals and anti-goals

- No `Workspace`, sidebar, tab bar, panel or overlay leaves the app; no scene moves (4d).
- Nothing from the agentic browser: no engine boundary, no picker, no new command. `page/` isn't shaped for a second
  engine; Browser 1 does that with both in view.
- No fix found on the way: it goes in the milestone note and is asked about.
- Anti-goal: a trait or callback added only to get code over the boundary. If a function needs the `Workspace`, it waits in
  `browser_host`.
- Anti-goal: `pub` on everything. The door lists what others use today; the rest stays `pub(crate)`.
- Anti-goal: a shared part moved down that has one user.

## Constraints

- A cleanup milestone runs alone: no other branch in flight.
- The gate after each task; the full `scripts/ui-shots.sh` before the review and after the fix pass.
- Every commit builds and passes, with and without `ui-shots`.
- GPUI at the pinned rev; no new outside dependency (WebKit's crate moves, at its version).
- Provider quirks stay in provider files; never "ACP" in user-facing words.

## Risks, and what holds each

| Risk | Held by |
|---|---|
| A page key loses to one of fuxx's | the pane self-test presses the real keys; a test that the browser's bindings are the list's tail |
| Quoting comes out different in one of its six places | their own tests, unchanged |
| An action in a library crate isn't registered, so its key or the palette's row does nothing | the same self-test; the palette's action tests |
| A restored layout loses its browser tabs | the golden `sessions.json` files, unchanged |
| A native class gets a new name when its module moves | nothing in fuxx looks one up by name (checked); both self-tests make every class for real |
| A scene stops watching a moved file | the scenes' test that every source exists; the paths are changed in the commit that moves the file |
| A helper's wording changes in an error an agent reads | the moved tests on those words, unchanged |
| More in the kit makes touching the kit slower | measured before and after, and written down |
| Two homes for one feature confuse the next reader | `browser_host/mod.rs` says what it is and when it goes; STRUCTURE.md too |

Can't be unit-tested: a real page in the real window. Held by the two self-tests, the scenes, and your check.

## Builder check (2026-12-27)

A fresh reader checked the first draft against the code. I verified each finding and settled all of them above, as my calls:

1. Running a command on a page can't leave without a change of behaviour: it stays in `browser_host`, whose limit went from
   900 to 1,100 lines.
2. Three pure rules and some tests lean on the terminal's layout or the tab's facts: the rules wait, the tests get a
   stand-in tab.
3. The shell quoting has six copies, not two: all six go.
4. Goal 2 is about production code; tests may name the browser crate.
5. Only the two request readers that others use move.
6. The crate gives only the page's bindings; the address field's three stay in place.
7. Nothing in the repo counted the cycle: an xtask does.
8. Corrected: the UI crate also needs `fuxx-term` and `gpui_platform`, the "New tab" title moves, and the pane self-test
   builds no `Workspace`.

## Left to the builder

- File names and splits inside the folders; which shared parts share a file.
- Whether `history`'s pure part goes to `fuxx-browser` (only if it separates without edits).
- The order of moves inside a task.
