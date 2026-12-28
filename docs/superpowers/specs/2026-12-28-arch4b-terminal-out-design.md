# Arch 4b — the terminal out — design

Status: **written 2026-12-28, builder-checked** ("Builder check"), **approved 2026-12-28** ("approved, write the plan and build it"). Your words: "gas, split it, write the terminal design". The
standing rule from Arch 3a holds (scalability, performance and the best architecture first). Points that are my call are
marked "Call:". Parent: `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 4, "Features out").
Before it: `docs/superpowers/specs/2026-12-27-arch4a-browser-out-design.md`, whose recipe (note 119) this follows.

## Why

The terminal is the second feature to leave the app crate. It is what fuxx is for and its busiest drawing code, and today
other features reach into it: the text box paints its cursor, the file tab measures its letters, agent tabs use its Copy.
Those shared parts are also what stands in the way of files (4c) and agent tabs (4d).

**Nothing a user sees changes.** Same tests (moved ones keep their names), same screenshots (0 parts different), same
settings file, `sessions.json` byte for byte, same keys, same scripting replies.

## Phase 4 is now five milestones

| | What leaves the app crate |
|---|---|
| **4a** | the shared parts, then Browser (merged 2026-12-28) |
| **4b** | **the terminal, and the parts it shares with files and agent tabs (this one)** |
| **4c** | files, with `FileTab` (about 100 fields, 217 methods) divided; its own design |
| **4d** | agent tabs, with `agent_tab` and the agent box split |
| **4e** | `Workspace` and the shell's drawing, Git, the app's own screens; the scenes to their features; `xtask tidy` strict; ARCHITECTURE.md |

What was called 4d in 4a's design, note, code comments and gate rules is **4e** from now on; the first task renames it.

## What it looks like today (measured 2026-12-28, `5dd2fb3a`)

- The terminal is about 6,500 lines: `terminal_view` 4,330, `card_view` 974, `block_view` 433, `terminal_layout` 408,
  `fonts` 257, `terminal_tab_item` 121, `terminal_settings` 56. The host picker (379) uses nothing of the app.
- Only 30 of those lines are `impl Workspace`. `TerminalView` (43 fields, 117 methods) never names the `Workspace`: it
  emits a `TerminalEvent`, and its owner acts.
- **What it reaches up for:** the font (`Appearance`), dropped paths as typed text (kept in an agent tab file), a clock label
  (`activity`), a status's urgency (`session_words`), and two actions (`ShowMenu`, `SwitchBranch`).
- **What others reach into it for:** the cell size (file tab, text box, agent box), the cursor's look, motion and painting
  (text box), `Copy` (file tab, agent tab, the browser's self-test), a dragged command block (tab bar, agent tab), and the
  login shell's environment (three agent files, from `workspace_ssh`).
- `TerminalLayout`, the layout rules only terminals have, is used by about 17 of the app's files: the sidebar, status
  bar, menus and the workspace's own.
- The largest cycle holds 81 of 136 modules, 107,667 of 121,978 lines.

## How the three priorities shape it

- **Architecture:** what two features share goes down a layer. The view arrives as focused files. What joins it to the
  workspace sits in one folder, as the browser's does.
- **Scalability:** after this, a file or agent file needs nothing from the terminal, so 4c and 4d start unblocked.
- **Performance:** this is the hot path. Same code, same order, no trait object, event or copy added. The painting loops
  stay whole inside one crate, since a release build doesn't inline ordinary functions across crates. Measured before and
  after, drawing speed included.

## Approaches

**The milestone's cut** (chosen by you, 2026-12-28): 1. terminal now, files next, **chosen**; 2. both at once, moved as
they are: too big to review well; 3. both at once with the file tab rebuilt: moving and changing together hides mistakes.

**How the view is divided**

1. **By file, one type.** The 117 methods go to files by what they do (keys, mouse, blocks, cards, events); drawing goes
   to its own folder. The type and its fields stay as they are. **Chosen. Call.** The methods share the fields closely,
   and none of them needs the workspace.
2. As several types that own their state. Rejected here: it changes behaviour-bearing code in the busiest path for a
   type a tenth of `agent_tab`'s size. `FileTab` is where that question is real, and 4c asks it.

## The design

### Shared parts go down first

| What | From | To |
|---|---|---|
| the font: `FontSettings`, reading it, the bundled fonts, and the font in use | `fonts`, `Appearance` | `fuxx-ui/typeface` |
| `CellMetrics` | `terminal_view` | `fuxx-ui/components/cell_metrics` |
| `CursorSettings`, `CursorLook`, `CursorMotion`, the breath's timing, `paint_cursor_under` / `_over` | `terminal_view` | `fuxx-ui/components/text_cursor/` |
| `Copy`, `ShowMenu`, `SwitchBranch` | `terminal_view`, `workspace_menu`, `workspace` | `fuxx-workspace/actions` |
| `BlockDrag`, `attachment_text`, `with_command` | `block_view` | `fuxx-term/blocks` |
| `urgency`, `rolled_up` | `session_words` | `fuxx-term/status` |
| `clock_hm` | `activity` | `fuxx-base/clock` |
| when a dropped SSH session is held, retried and what it says; its command line; the login shell's environment | `workspace_ssh` | `fuxx-term/ssh_session`, `fuxx-term/login_env` |

- **Call: the font becomes a setting of its own, `Typeface`** (the font, its size, the settings it came from), a global in
  the kit. `Appearance` keeps the themes and plugin folders and stays in the app. `Typeface` is set in the same step,
  just before `Appearance`, and the windows redraw if either changed: one redraw, as today.
- **Actions keep their names** (`terminal::Copy`, `context_menu::ShowMenu`, `workspace::SwitchBranch`): the palette and
  the shortcuts page find them by name. An action in a library crate is registered only if the linker keeps it, and 4a's
  test covers the browser's nine. **Call:** before the first one moves, a test that every action the app binds or lists
  is registered, run on the release build too.
- `typed_paths` and `shell_escaped` sit in an agent file, but only the terminal uses them: they go to its crate with the
  view, not down.
- `fuxx-ui` already uses `fuxx-term`, so the cursor can read a `GridSnapshot` there. No new dependency.
- The right-click menu's own list of actions stays in the app: the terminal only reports where the click was.

### `fuxx-terminal-ui`

Uses `fuxx-base`, `fuxx-term`, `fuxx-text`, `fuxx-wire`, `fuxx-ui` and `fuxx-workspace`. No other feature, not the app.

```
crates/fuxx-terminal-ui/src/
├── lib.rs          the door
├── settings.rs     command-blocks, shell-cards, and their rows
├── actions.rs      the terminal's own (Paste, Prev/Next Command, Copy Command…)
├── layout.rs       TerminalData, the terminal's saved form, TerminalLayout
├── host_picker.rs
├── blocks.rs       the gutter's bars and the chip's words (today's block_view)
├── cards/          today's card_view: the column and its cache, the placing, the state and hits
├── view/           TerminalView: mod (fields, start, place), backend (local, daemon), events (status, ticks),
│                   keys (typing, paste), mouse (selection, links, menu), scroll, blocks, cards, render,
│                   shots (what only the scenes read)
└── paint/          the grid, the lines, the cards, the chip, the fixed screen of the Preferences preview
```

- **Its door:** `TerminalView`, `TerminalEvent`, the actions, `TerminalSettings` and its rows, `TerminalData`,
  `TerminalLayout` and the few functions beside it, `HostPicker`, `paint_fixed_screen`. The rest is `pub(crate)`.
- **Its `TabItem`** is in the crate; `register` needs the `Workspace` and stays in the host. The kind stays `"terminal"`.
- **Key bindings stay in the app's list,** in place, naming the crate's actions: order decides between equal ones.
- **No `init(cx)`,** for 4a's reason: nothing would be in it.
- **Call: long functions move whole, then the two longest are divided.** The shared lints ask for functions under 100
  lines. Moved ones carry an `expect` with its reason. `paint_cards` (487) and `render` (342) are then divided into
  steps, a commit each, so a changed picture points at one commit.
- A `ui-shots` feature for the 41 or so methods the scenes read, as the browser has. `saved_terminal` is a plain public
  function: reading old session files uses it.

### `terminal_host/` in the app, until 4e

What needs the `Workspace`, moved without edits beyond paths:

- `tab_item.rs`: `register`, the tab's facts, close, rename, busy.
- `seats.rs` and `command.rs`: today's `workspace_seats` and `workspace_command`.
- `ssh.rs`: opening, holding and reconnecting SSH sessions, the picker's `Overlay`, a restored session's check.
- `restore.rs`: the parts of `terminal_layout` that read the saved file (`SavedState`) or the table of tab kinds.

**Call: `workspace_daemon` stays where it is.** The background service runs the whole window's sessions, brings the
layout back and guards quitting: it is the shell's, and goes with it in 4e. The same for the Activity panel, which the
parent listed with the terminal: it also shows agents, and reads the `Workspace`.

**Known for 4e:** the sidebar, status bar and menus use `TerminalLayout`, but the shell's crate may name no feature. While
they are app files this is allowed. How the shell asks for it without naming the terminal is 4e's to design.

## Tasks (sized for the plan)

1. Baselines (below); 4d → 4e in comments, rules and docs; the test of every action; the small shared parts: actions,
   clock, urgency, the dragged block.
2. `Typeface`, `CellMetrics` and the cursor to the kit.
3. The SSH rules and the login environment to `fuxx-term`.
4. `fuxx-terminal-ui`: settings, actions, blocks, cards, layout, host picker.
5. `fuxx-terminal-ui`: the view and its painting, split; then the two long functions, a commit each.
6. `terminal_host/`; the gate rules; the recipe's corrections; STRUCTURE.md.
7. Measure, the full screenshots, one whole-branch review, one fix pass, docs.

## Goals

1. `fuxx-terminal-ui` exists. The app has no terminal code outside `terminal_host/`, the scenes, and the places that name
   the crate: start and key bindings, settings and their page, the palette, the workspace's own files, and what uses
   `TerminalLayout`.
2. No file tab, agent tab, agent box or text box file names `fuxx_terminal_ui`, nor does `fuxx-browser-ui` (their tests
   may). The app's workspace files (`workspace_agent`, and three in `browser_host/` that use `TerminalLayout`) may, until
   4e: they are on the list of goal 7.
3. None of the shared parts in the table is defined in the app any more.
4. `terminal_host/` is at most 900 lines without tests, and all of it needs an app type.
5. Every new file is under 800 lines with a `//!` header; no file in the app grew.
6. The cycle's size is written down before and after, and is smaller.
7. Gate rules, each seen failing first: `fuxx-terminal-ui` joins `cargo deny`'s crates that may use GPUI; a list of the
   app files that may name it, which may only get shorter; no terminal code outside its host; "no feature crate uses
   another" covers it by its name already.
8. Same count of tests plus the new ones; 0 screenshots different.
9. **Speed:** from `scripts/bench/run.py`, fuxx only, never Ghostty: `tput` (output end to end), `cpu_working` (a line
   every half second, so mostly drawing) and `cpu_base` (idle, the cursor's breath). `cpu_working` also runs with
   `shell-cards` off, since cards and the plain grid are drawn by different code. Five runs each, before and after. The
   baseline's lowest to highest is its spread: a median outside it on the bad side is explained and fixed before the
   review, not noted. Start time, rebuild time and binary size are written down too.

The benchmark opens its own copy of fuxx in front for its runs, so it needs the Mac left alone meanwhile. **Call:** I ask
you before each of the two rounds.

## Non-goals and anti-goals

- No file tab, agent tab, sidebar, tab bar, panel or `Workspace` code leaves; no scene moves (4e).
- No new terminal feature, setting, key or word. No fix found on the way: it goes in the milestone note and is asked about.
- `TerminalView`'s state isn't regrouped.
- Anti-goal: a trait or callback added only to get code over the boundary. If it needs the `Workspace`, it waits.
- Anti-goal: `pub` on everything, or a shared part moved down that has one user.

## Risks

| Risk | How it shows |
|---|---|
| Drawing gets slower across the crate line | the benchmark, before and after; the painting loops stay in one crate |
| A changed font no longer reaches a view | a new test: a changed size sets `Typeface` and redraws once; the font scenes |
| A restored layout loses its terminals | the golden `sessions.json` files, unchanged |
| An action isn't registered, or a key goes elsewhere | the new test of every action, in debug and release; the keymap tests |
| SSH holding or retrying changes | its rules' tests move with them, names and assertions as they were |
| Dividing the long functions moves a pixel | the affected scenes after each commit, 0 different |

## Builder check (2026-12-28)

A fresh reader checked this against the code. The cut holds: every crate named can take what it is given. Settled from
its findings, as my calls:

1. 4a's test doesn't cover the terminal's actions, as I had written: a new test comes first.
2. Three `browser_host/` files use `TerminalLayout`: allowed until 4e and on the list, rather than new code to avoid it.
3. Throughput and idle CPU alone wouldn't show slower drawing: `cpu_working` added, with cards on and off, and five runs.
4. `saved_terminal` is used by the app itself, so it can't sit behind a test feature.
5. `typed_paths` has one user, so it goes with the terminal and not down a layer.
