# Arch 3d — behind the shell: settings by feature, one status fact, each feature's own state — design

Status: **written 2026-12-26, builder-checked** (its findings settled as my calls, "Builder check"); **approved 2026-12-26**
("oke gas, tulis plan terus langsung bangun Arch 3d"). Your words: "gas mulai desain Arch 3d, lu yang pilih aja"; the
standing rule from Arch 3a holds ("pastikan kita selalu mengutamakan scalability, performance dan the best code
architecture"). Every open point is my call, marked "Call:". Parent:
`docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 3, "The shell"). Before it:
`docs/superpowers/specs/2026-12-26-arch3c-shell-parts-design.md`, which split this off.

## Why

Arch 3b and 3c made what the shell *shows* open lists. What sits behind it is still closed: one struct holds every
feature's settings, one page file knows every switch, two functions each do the whole of "a status changed", and
`Workspace` holds every feature's state in 116 fields side by side. Phase 4 moves features into their own crates; it can't while
their settings and state live in someone else's struct.

**Nothing a user sees changes.** Same tests (moved ones keep their names), same screenshots (0 parts different), same
settings file, `sessions.json` byte for byte, same keys, same scripting replies and events in the same order. One line
in the log differs: with several wrong settings, their warnings come feature by feature.

**Call: one milestone.** Measured below it is seven tasks, and its three parts barely touch each other, so each lands on
its own.

## What it looks like today (measured 2026-12-26, `3e91139a`)

- **Settings.** `Appearance` has 32 fields, read in 40 non-test files. A new on / off setting is about 13 edits: in
  `appearance.rs` the field, a parse function, the `let`, the warning chain and the struct line; in `prefs.rs` its values;
  in `preferences.rs` the `OnOff` variant, its key, values, current value, label, explanation and its row in a page. The
  kit already does it better: each of its modules reads its own keys into its own global (`KitPrefs`).
- **Every reload sets `Appearance` again**, changed or not, so five kinds of view hear of every change: any switch makes
  each open file tab measure its preview again.
- **Status.** `set_status_told` (terminals) and `set_agent_status` (agents) both do: when it changed, how long it lasted,
  the Done pop, the unseen finish, the edit ledger's working span, the Activity entry, the scripts' event, the notification,
  the pending waits. Then `notify_terminal` and `tell_agent` both build the same event, 🔔 entry and banner.
- **`Workspace`** has 116 fields. About 60 belong to one feature: 18 to agent tabs, 12 to browser tabs and opened links,
  9 to scripting, 4 to the background service, 4 to the usage item, 5 to the programs seen in terminals, 5 to the
  status marks, 3 to the + menu. (One of the 18 is the remote watches, which stay.)

## How the three priorities shape it

- **Architecture:** a feature's settings, state and answers live with it; the shell holds lists and one field per feature.
- **Scalability:** a new switch is two places (the feature's settings file, one line in the page's list), not about 13
  edits. A new thing that cares about a status is one function and one line, not two edits in two long functions.
- **Performance:** a settings change sets only the groups that changed, and only views with work to do hear of them. A
  status change calls a short list of functions, at once, as today: no new task, subscription or copy per frame.

## Approaches

**Settings**

1. **One typed global per feature, read from the file by the feature itself, in a list.** The kit's shape, made the
   app's too. **Chosen.** A read is a field access on a struct the feature owns.
2. One global per key. The finest redraws, but a global for every key and no place for what a feature reads together.
3. A map of key → value, read by name. Least code. Rejected: a typo or wrong type is found when it runs, not when it
   compiles.

**The status fact**

1. **A small typed bus of plain functions, called at once, in the list's order.** **Chosen.** The order scripts see today
   is kept by construction.
2. GPUI's `cx.emit` with subscriptions. Rejected: they run after the update ends, when the tab may be closed or its
   status moved on, and the order depends on who subscribed first.
3. One shared function and no bus. Enough for today's two callers, but features would still be named in the shell's
   function, and M11bf and Arch 4 need the bus.

**State**

1. **One struct per feature, in the feature's module, one field each on `Workspace`.** **Chosen.** Plain field access,
   the borrow checker still sees them apart, and in Arch 4 each struct leaves whole.
2. An open map by type. The shell names nothing, but every read becomes a lookup and two features' state can't be
   borrowed at once. Whether Arch 4 needs it is Arch 4's question; 1 doesn't prevent it.
3. A GPUI entity per feature. Rejected for now: what redraws when would change, which the screenshots can't fully prove.

## The target

```
crates/fuxx-ui/src/settings/      Setting, SettingsList, SettingRow   (settings.rs becomes a folder)
crates/fuxx-workspace/src/events/ EventBus
crates/fuxx/src/
├── settings_file.rs   the one settings file: where it is, load, reload, write one key
├── appearance.rs      the look only: font, theme name and folder, plugin themes
├── preferences/       pages, rows, drawing (preferences.rs becomes a folder)
├── status_change/     Standing, the StatusChanged fact, its listeners, the one notification path
└── (each feature)     its settings, its rows, its state struct
```

### A feature's settings

```rust
pub trait Setting: Global + Clone + PartialEq {
    /// The settings-file keys it reads; no two settings read the same key (a test). One ending in `.` is a prefix
    /// (`agent-protocol.`, the old line per agent).
    const KEYS: &'static [&'static str];
    /// Itself from the file's lines, and a warning per value that can't be read. The last valid line wins.
    fn from_entries(entries: &[Entry]) -> (Self, Vec<String>);
    /// It was just set, for the first time or because it changed: tell what isn't drawn by GPUI.
    fn applied(&self, cx: &mut App) {}
    fn get(cx: &App) -> &Self;
}
```

`SettingsList` is a list of function records: `with::<BrowserSettings>()` adds one. `load(entries, cx)` has each read the
lines, logs the warnings, and sets those that changed. If any did, every window redraws once, and one counter global,
`SettingsRevision`, goes up.

**Call: the trait and the list live in `fuxx-ui`, not `fuxx-base` (parsing) and `fuxx-workspace` (registry) as the parent
design has it.** The kit has settings of its own and can't depend on the workspace crate; one door for both means the
lower of the two. `fuxx-base` keeps the pure readers (`switch_from_entries`, `choice_from_entries`).

The groups, all 24 per-feature fields of `Appearance`:

| Group | Keys | Lives with |
|---|---|---|
| `AgentSettings` | agent-sweep, agent-suggestions, agent-protocol (and the old `agent-protocol.<agent>`), agent-updates, agent-sessions-keep | agent tabs |
| `PresetSettings` | agent-preset, custom-agent | the presets |
| `BrowserSettings` | browser-address-bar, browser-keep-data, open-links-in | browser tabs |
| `TerminalSettings` | command-blocks, shell-cards | the terminal |
| `FileSettings` | file-wrap | file tabs |
| `SessionSettings` | session-restore, persistent-sessions | saving and the background service |
| `ScriptingSettings` | scripting | scripting |
| `WindowSettings` | status-bar, confirm-close | the window |
| `UpdateSettings`, `UsagePingSettings`, `TempFilesSettings` | check-updates; usage-ping; temp-files-keep | their modules |
| `PluginSettings` | the plugins' own values (keys known only to the plugins, so `KEYS` is empty) | plugins |
| `CursorPrefs` (the kit's, grows) | + cursor-glide, cursor-color, cursor-fun | the kit |

- **Call: the three cursor keys join the kit's `CursorPrefs`.** The terminal and the text box both read them, and in
  Arch 4 those are two crates that may not see each other.
- `Festive`, `Motion`, `SoundPrefs` and `CursorPrefs` become `Setting`s in the same list, and `KitPrefs` goes. The theme
  isn't one: it needs the plugin themes and the system's light or dark, so the app resolves it as now.
- **`Appearance` keeps the look:** font, font size, font settings, theme name, theme folder, plugin folders, plugin
  themes. It too is set only when it changed. The file's path moves to `settings_file`.
- `scripting` and `persistent-sessions` have readers of their own that do exactly what `switch_from_entries` does, in
  the same words. They use it, and their tests stay as they are.
- Order inside one load, as today: the theme, the kit's, the app's; all are set before anyone hears of any.
- Custom agents are told to the agent crate (`set_added`) in `PresetSettings::applied`, not in the middle of parsing. It
  runs inside `load`, before any view exists.

Who hears of what (today: all five hear of everything):

| View | Today, on any reload | After |
|---|---|---|
| Terminal, text box, Preferences | redraw | nothing: the windows redraw once |
| File tab | measure the preview again | the same, when `Appearance` or `FileSettings` changed |
| Workspace | browser bars' look, wipe if due; redraw | the first two when `BrowserSettings` changed; its redraw on `SettingsRevision` (its rows are rebuilt on its own notify) |

### The settings page

```rust
pub struct SettingRow {
    pub key: &'static str,
    pub label: &'static str,
    pub explanation: &'static str,
    pub palette_name: Option<&'static str>,   // when the label doesn't read alone
    pub words: &'static [&'static str],       // the palette finds it by these too
    pub control: RowControl,
}
pub enum RowControl {
    Switch { on: fn(&App) -> bool, values: fn(bool) -> Vec<String>, enabled: fn(&App) -> bool, turned: fn(bool, &mut App) },
    Choice { labels: &'static [&'static str], current: fn(&App) -> usize, values: fn(usize) -> Vec<String> },
}
```

Each feature has its rows as constants beside its settings, holding everything about the switch: `enabled` answers
"Commands as cards only with Command blocks", `turned` forgets the usage ping's days when you switch it off by hand.
The page lists rows: `rows: &[Set(&agents::SWEEP), Own(OwnRow::Font), …]`.

**Call: the page's order stays one list in the Preferences module.** It is a page someone composed; rows sorting
themselves by registration would leave its order to chance.

`OwnRow` is a record with the same texts, its palette words as a function ("Agent versions" is also found by the names of
the agents it lists, known only when it runs) and a draw function, for the rows that aren't a switch or a choice (theme
tiles, font, size, ligatures, sounds, plugins, accounts, storage, …). `Control`, `OnOff` and their matches go.
`preferences.rs` (2,445 lines) splits into its folder, each file under 800 lines. `prefs.rs`'s value functions go to
their features.

### One "status changed"

**The state both keep** becomes one type, `Standing { status, since, pop }`, in `Session` and in `AgentSlot`. Its one
changing function takes the new status and the time and says what happened: from, to, how long it lasted, how long it
worked. Pure, unit-tested.

**The fact:**

```rust
pub struct StatusChanged {
    pub who: Subject,                  // sN or aN
    pub tab: Option<TabId>,
    pub from: Status,
    pub to: Status,
    pub lasted: Duration,
    pub worked: Option<Duration>,
    pub question: Option<String>,
    pub ended: Option<Finished>,       // the command whose end settled it
    pub looking: bool,                 // it is in front of you, in the active window
    pub news: News,                    // Told, Quiet (no notification), Replayed (history: not news)
}
```

It is told only when the status really changed. `News` replaces today's two different flags: a terminal's `notify: false`
still logs and marks; an agent's `live: false` doesn't.

**The bus:** `EventBus<H>` in `fuxx-workspace`: `on::<E>(fn(&mut H, &E, &mut Context<H>))` and `tell(host, &event, cx)`.
Listeners run at once, in the order of the app's one list. A listener may tell another kind of fact, never its own kind.

The listeners, in today's order:

| | Terminal and agent tab | Skips |
|---|---|---|
| finish | the tab's unseen-finish mark | Replayed |
| ledger | the working span opens or closes | Replayed, when it opens |
| activity | the Activity entry | Replayed |
| scripts | the `status.changed` event | nothing |
| notice | the notification, by the same rules | Replayed, Quiet, looking |

What isn't news to others stays with the reporter, before the fact is told: a terminal tints its cursor, reads its
question from the screen and clears what it had told; an agent tab does nothing more. After it, on every report whether
or not the status changed, the pending waits are checked and the view redraws, as today.

**One notification path:** `notify_terminal`, `notify_agent` and `tell_agent` become one function over
`notifier::Words`, which already words both the same way; an ended background shell goes through it too. A script's own
`notify` request doesn't: it is about no status, with a title of its own, and stays where it is. What differs is answered by one small `Noticed` value the
reporter's kind fills: the name to fall back on, who runs there, the click's target, the 🔔 entry's terminal.

**Call: the fact stays in the app, the bus goes in the crate.** The fact names `Status` (`fuxx-term`) and `Subject`
(`fuxx-wire`), and the workspace crate may use neither; both can move when a feature crate first needs to hear it
(Arch 4). M11bf can listen from day one.

**Call: no other event is added.** `FileEdited`, `OpenRequested` and the rest come with the first second listener.
What the remote-chat feature hears from its own tab's events stays there: it follows turns, not statuses.

### Each feature's state

| Struct | Takes from `Workspace` |
|---|---|
| `AgentTabs` | the slots, last used, pending chips and forks, fork origins, ids, closed / ended, the classic views' and resume checks' tables, sign-in waits |
| `BrowserTabs` | popped-out windows, titles, the visited clock, the focused page, the data-wipe flags |
| `LinkOpens` | the panes links open in, the flash |
| `Scripting` | the socket, subscribers, waits, held replies, the last focus told, their tickers |
| `ServiceState` | whether it is used, its connection, the notice, the quit count |
| `Programs` (exists, grows) | the folders and agents last seen per terminal, its ticker |
| `Marks` | the mark clock and views, its ticker, the pops' numbers, the unseen finishes |
| `UsageItem` | the usage popover's four fields |
| the + menu's struct | the agents found, frozen, history loading |

- The methods stay `impl Workspace` in the feature's files. The structs' fields are visible to the feature's module and
  opened to others only through a named method, where today any file may write any field. `agents` is read in 22 files:
  most ask for one tab's slot or all slots in order, so those are the two doors.
- **A pure move:** no rename of what a field means, no merge of tables, no lifetime changed.
- **Call: `AgentTabs` gets two ways to let go, the two there are today, and no "remove one tab".** `keep(is_agent)` is
  `sync`'s block as it stands: it asks whether the tab is still an agent tab in the model, not whether it has a slot (chips
  and forks wait for a tab whose view isn't made yet). `clear()` is ending everything at quit: the same four tables as
  today, and no closed id told to scripts.
- **The remote watches stay a field of their own** (`flying`). A watch must outlive its tab's slot: it is what tells
  Telegram or Discord that the tab closed.
- Not moved: what is the shell's own (model, overlay slot, drags, sidebar, the right sidebar, saving) and what is
  already its feature's struct (`Panels`, `Ports`, `Resources`, `Places`, `SessionList`).

## Tasks (sized for the plan)

1. Baseline (screenshots, tests, touch rebuilds). `Setting`, `SettingsList`; the kit's four onto it; the cursor keys.
2. The app's groups; `settings_file`; `Appearance` keeps the look; observers narrowed.
3. Rows as records; `preferences.rs` into its folder.
4. The recording scene first (below), then `Standing`, the bus, the fact and its listeners, one notification path.
5. `AgentTabs` and the + menu's struct.
6. The other state structs.
7. Measure, the full screenshots, one whole-branch review, one fix pass, docs.

## Goals

1. `Appearance` has only the look; no file but a feature's own reads its keys.
2. A new switch is two places, written in the milestone note and checked by adding one for real, then removing it.
3. `Control`, `OnOff`, `KitPrefs`, `prefs.rs`, `set_status_told` and `tell_agent` are gone.
4. `Event::StatusChanged` is built in one place; so is a status's notification (a script's `notify` is the only other).
5. `Workspace` has at most 70 fields (116 today).
6. Turning an unrelated switch no longer measures open file tabs again (a scene that counts it).
7. Gate rules (`source_scan`): `settings_file.rs` names no key and no feature; no file outside the settings' own names a
   key as a string to read it; the status fact and its notification are built in one place each (`notify` is the one
   written exception); `Workspace`'s field count has a ceiling.

## Non-goals and anti-goals

- No new setting, renamed key, changed default or changed warning; no watching of the settings file.
- No feature leaves the app crate, and `Workspace`, the sidebar and the tab bar stay where they are (Arch 4).
- `impl Workspace` isn't broken up: the state moves, the methods stay (Arch 4).
- No fix found on the way: it goes in the milestone note and is asked about.
- Anti-goal: a hook on `Setting` or a row that only one feature could answer. `applied` has two users today (sounds,
  presets).
- Anti-goal: a bus used to call one known feature. If there is one listener and the teller knows it, it is a call.
- Anti-goal: a `pub` field on a state struct to save a method.

## Constraints

- The gate (`scripts/gate.sh`) after each task; the full `scripts/ui-shots.sh` before the review and after the fix pass;
  a scene that looks different is a failure to explain and fix.
- Every commit builds and passes; a move commit carries only what the move needs to compile.
- New files ≤ 800 lines; `workspace.rs`, `workspace_agent.rs`, `appearance.rs` and `preferences` end smaller than they
  started.
- GPUI stays at the pinned rev; no new dependency. Provider quirks stay in provider files; never "ACP" in user-facing
  words.
- The scene files that build or change an `Appearance` by hand move to the groups they mean.

## Risks, and what holds each

| Risk | Held by |
|---|---|
| A view that relied on every reload misses a change | the windows redraw on any change; a test per row of "Who hears of what" |
| A cached part keeps an old setting | the redraw skips caches (the kit's settings rely on it since Arch 3a); the Preferences and cursor scenes |
| A key read by nobody, or by two | a test over every group's `KEYS`: today's keys, each once |
| A settings file reads differently | before any change, a test records values and warnings for a file with every key valid, empty, wrong and twice, the warnings compared per key; it must pass unchanged after |
| Scripts see events in another order, or one more or less | the recording scene, and unit tests of `Standing` and of what each listener skips |
| A notification says something else, or a second one goes out | the same scene holds the 🔔 entries and banners |
| Letting go of an agent tab forgets a table, or one too many | `keep` and `clear` are today's blocks; a unit test per table, one with chips waiting for a tab without a slot, one that the remote's "closed" still goes out |

**Where the recording runs.** The app has no headless `Workspace` under `cargo test`, and AppKit wants the main thread, so
it is a screenshot scene that asserts (`status-facts`): a terminal and an agent tab over all status pairs, looking and not,
told, quiet and replayed, their event lines, 🔔 entries and banners against a file recorded before any change. Agent tabs'
event lines aren't kept for scenes today, so that small hook (scenes only) comes first. **Call:** the gate runs no scenes, so
Task 4 runs this one by name after each step. A headless `Workspace` for the gate would be a task of its own, and the
pure rules are in unit tests, which the gate does run.

Can't be unit-tested: what redraws when in the real window, and banners on the Mac. Held by the scenes and your check.

## Builder check (2026-12-26)

A fresh reader checked the first draft against the code. I verified each finding and settled all of them above, as my calls:

1. One removal method would have cut the remote's "tab closed", dropped chips too late and told scripts of tabs closed at
   quit: `keep` and `clear`, and the watches stay out ("Each feature's state").
2. The recording had nowhere to run: a scene, with the pure rules in unit tests ("Risks").
3. Three places where "the same" wasn't exact: the warnings' order in the log, keys read by prefix, a script's own
   notification.
4. The "Agent versions" row's palette words are computed: a function.

## Left to the builder

- File names inside the folders, and how `preferences.rs` splits.
- How `Setting::get` answers before the list has run (the kit gives defaults today, the app panics): no panic for the
  kit's settings, no copy of a group per read.
- Whether `Standing`'s fields are read through `Session` and `AgentSlot` methods or directly.
- The order in which the state structs move in Tasks 5 and 6.
