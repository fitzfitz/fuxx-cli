# Resource manager (M11bb) — design

Status: **written 2026-12-24**, builder-checked, your "ayo mulai M11bb… kalo ga [ada pertanyaan], lanjut aja, pilih
best recommendations": every open point below is my call, marked so. In [[12 - Scope]] "Resource manager" and
[[40 - Roadmap]] as **M11bb**, right after M11bi.

## Why

Your words (2026-12-08): "the left side of it is rather useless as we already have those information directly on
chatbox"; "maybe a resource manager we see what fuxx running how many memory it used and we can breakdown of it? it
will show a popover when clicked the icon?"; "love all these ideas!" (energy impact). The status bar's left side (the
followed terminal's mark, status word, branch and folder) repeats what the agent box, the sidebar and the tab already
say. In its place: what fuxx and everything it started costs this Mac, and which tab is the heavy one.

## What success looks like

At the bottom left of every window: a small gauge icon and `1.8 GB · 12%` (fuxx's total memory and CPU). You click
it; a popover opens above it:

```
 Resources                                   Memory    CPU   Energy
 ───────────────────────────────────────────────────────────────────
 fuxx                                        412 MB    3.1%    2.4
 ▾ fuxx-cli                                  1.2 GB    8.0%    9.1
     ▸ claude · M11bb design                 880 MB    6.2%    7.0
     ▸ zsh · cargo test                      301 MB    1.7%    2.0   ← click: go to the tab
 ▸ fuxx-landing                              190 MB    0.4%    0.3
 ───────────────────────────────────────────────────────────────────
 Web pages run in macOS's own processes and aren't counted.
```

Opening a tab's row (`▸`) lists its processes, largest first (`claude`, `node context7-mcp`, `cargo`, …). Clicking a
tab's name goes to that tab. An agent tab that finished and is waiting out its 5 quiet minutes (M11ba) shows
**Sleep**: it falls asleep now (its process ends, the tab reads Idle, your next message wakes it). Sleep shows only
when M11ba itself would let the tab sleep now (its `may_sleep`: nothing the turn left behind still runs), so a dev
server an agent started is never ended by it.

## Goals

1. **The left side is the resource icon** (your words). The followed terminal's mark, word, branch and folder leave
   the bar; the right side (the usage strip, the port chips, the update pill) stays as it is.
2. **The total is fuxx and everything under it**: the app, its background service (the terminals' daemon), and every
   process either started, at any depth: agents, their MCP servers, the commands and background jobs they started,
   each terminal's shell and its programs (an SSH terminal's local `ssh`, not the far machine).
3. **The breakdown is by workspace, then tab, then process**, largest first at every level (by memory). fuxx's own
   row (the app and the background service themselves) is first, apart.
4. **The numbers are macOS's own**: memory is what Activity Monitor calls Memory (the process's physical footprint),
   CPU is Activity Monitor's % (100% = one core), energy is its Energy Impact (`top`'s `POWER`).
5. **Read only while seen** (Scope): nothing is read while the window can't be seen; the energy (the costly read) only
   while the popover is open.
6. **A resource manager that costs nothing noticeable**: the bar's read is one `ps` plus one kernel call per process
   (no `top`), every 5 s.

## Non-goals

- **Stopping or killing processes** (my call; Scope left "whether the popover can act" open). A kill from a list is
  easy to get wrong and loses work; the Port manager (M11bc) plans "stop" for the one case that needs it (a server
  holding a port). The only action is **Sleep** for a finished agent tab, which M11ba already does on its own after 5
  minutes, offered only when M11ba's own rule would let it sleep (so it loses nothing).
- **Web pages' memory** (my call): the browser tabs' `WKWebView` pages run in macOS's WebKit processes, which belong
  to launchd, not to fuxx; finding them needs a private macOS call. Said in one line at the popover's foot whenever a
  browser tab is open, so the total isn't mistaken for Activity Monitor's whole fuxx group.
- History, graphs, alerts, limits; a Settings switch for the icon; the far machine of an SSH terminal.
- Anything of M11bc–M11be (ports across workspaces, network, disk).

## Anti-goals (a failure even if it works)

- The resource manager itself shows up as a cost: a `top` running every few seconds while you only see the bar (one
  `top` run is about 0.9 s of system CPU — measured 2026-12-24 — whatever its filter).
- Numbers that disagree with Activity Monitor's for the same process (RSS instead of footprint; `ps`'s decaying
  `%cpu`).
- The popover jumping around while you read it: rows re-sort only when the order really changes, not on every
  sample's noise (the builder's rule: a row moves only when it's 10% past the one above it).

## Approaches

1. **`ps` + `proc_pid_rusage` for the bar; `top` only while the popover is open** (picked). Every 5 s while seen: one
   `ps -A -o pid=,ppid=,args=` (12 ms) gives the tree; `proc_pid_rusage` per process of fuxx's gives the footprint and
   the CPU time (CPU % = its change over the wall time between reads). While the popover is open, one
   `top -l 2 -s 1 -stats pid,power` per refresh fills the Energy column. Cheap where it's always on; macOS's own
   figure where you look.
2. **`top` for everything.** One tool, all three numbers, but ~1 s of system CPU per read even while only the bar is
   seen (Anti-goal 1). Out.
3. **`ps` alone (`rss`, `%cpu`).** Cheapest, but RSS counts shared pages (Activity Monitor doesn't) and `%cpu` is a
   decaying average; and no energy. Out (Anti-goal 2).

## How (as decided)

**The tree.** Roots, each mapped to an owner:

| Root process | Owner |
|---|---|
| fuxx's own pid | **fuxx** (the app itself only; its children are owned below) |
| the background service's pid (`HelloOk.pid`, known after connecting) | **fuxx** (the service itself only) |
| a local terminal's shell (`TerminalCore::pid`) | that terminal's tab |
| a background-service terminal's shell | that terminal's tab: the service now says each session's shell pid (below) |
| an agent tab's agent process (`AgentProcess::pid`) | that agent tab |

Every descendant (by `ppid` in the `ps` table) belongs to its nearest root's owner. A child of the app or the service
that is none of the roots (a helper, a `git` the app ran) counts under **fuxx**. A tab belongs to the workspace it's in. An agent's classic
view is its own terminal tab (`open_classic_view`) and keeps its own row (my call, after the builder check). A zombie
counts nothing.

**The service says its shells' pids.** `SessionInfo` gains `pid: Option<u32>` (`#[serde(default,
skip_serializing_if = "Option::is_none")]`, as `instance` did): no protocol bump, an older service sends none and its
terminals' processes count under **fuxx** (the service's tree) until it's restarted. The app keeps the latest session
list's pids by terminal id. The app asks for the list today only when it reopens, so (my call, after the builder
check) a read that finds a background-service terminal whose pid it doesn't know asks the service for its session
list once (the same `Sessions` request `reopen` sends) and uses the answer from the next read on; `Created` is left
as it is.

**The reads** (GPUI-free, in `fuxx-term`, a `resources` folder with one public door, next to `procs` and
`process_cwd`):
- `ps` table: reuse `procs::parse_ps` (it already reads `pid ppid … args`; the builder may run it with the columns it
  needs). Capped at 2 s, off the UI thread, as `procs` does.
- `proc_pid_rusage(pid, RUSAGE_INFO_V2)` → `ri_phys_footprint`, `ri_user_time + ri_system_time`. FFI declared by hand
  as `process_cwd` does (no `libc` crate), the struct's layout checked against the SDK in a test. **The times are in
  Mach absolute units on Apple silicon**: convert with `mach_timebase_info`.
- CPU % = Δ(user+system) / Δ(wall) × 100, per pid, from the previous read (a new pid reads 0 until its second read).
- Energy: `top -l 2 -s 1 -stats pid,power -pid …` (one `-pid` per process of fuxx's; the second sample's rows),
  capped at 4 s, while the popover is open, every 5 s (your call, 2026-12-24: "buat tiap 5 detik aja"; back to back
  cost ≈45% of a core). Until the first answer the
  column shows `…`. A failed `top` shows `—` and waits 30 s.
- Grouping and sorting are pure functions over the table, the numbers and the roots (`proptest`: the parts always
  add up to the total; every pid counted once).

**The cadence.** Every 5 s while the window can be seen (`ports_seen`'s rule), whether or not the popover is open;
the popover's Energy as above. A read that overruns waits for itself (one at a time).

**The bar.** Left: the gauge icon (a new 12 px glyph in `icons`), then `1.8 GB · 12%` in the bar's text, tabular
figures. Memory as `412 MB` below 1 GB, `1.8 GB` above (one decimal); CPU as a whole percent. Short of room it drops
the CPU, then the memory; the icon always shows. Before the first read: the icon alone. The old left side's
measuring (`status_word`, branch, folder in `fit_status_bar`) goes with it, and whatever is left unused by it is
removed (no dead code).

**The popover.** Opens on a click on the icon or its numbers, above the bar, its left edge on the icon's; closes on a
second click, Esc, or a press outside (the usage popover's rules, click-opened instead of hover). The usage popover's
look: the panel, its rows, its light hover. Header: "Resources" and the column names. Rows: **fuxx**; then each
workspace (collapsible, open by default, its name and totals); its tabs (the tab's glyph, its name as the tab bar
shows it, totals; collapsed by default, `▸` opens its processes); processes indented (the program's name by
`procs::program_name`, then its first argument that isn't a flag, cut to fit). Workspaces with nothing running still
show (`0 MB`) so every tab is findable. At most 60% of the window's height, then it scrolls. Clicking a tab's name
(not its `▸`) goes to that tab (its workspace first) and closes the popover. **Sleep** shows on a finished, awake
agent tab's row while the pointer is on it and only when M11ba's `may_sleep` passes on the latest `ps` table (its
baseline known; a tab still in its first 20 s, or holding a leftover process, shows none), and puts it asleep by
M11ba's own path (my call, after the builder check).

**The foot line** ("Web pages run in macOS's own processes and aren't counted.") shows only while some browser tab
is open.

## Left to the builder

- Where the popover's code lives (a new `status_bar/` folder for the popover and the left side, `status_bar.rs`
  shrinking as the old left side leaves; the 800-line rule).
- The gauge glyph's drawing (in the icons' own style); the exact column widths.
- How a tab's name and glyph are fetched (reuse the tab bar's); how "go to the tab" is done (reuse the switcher's or
  the palette's path).
- The no-jump rule's exact form (above: 10% hysteresis is the target).

## Testing

- Pure tests: `ps` + numbers + roots → the grouped tree (agents, MCP children, a terminal's programs, the service's
  shells with and without pids, zombies, a pid reused across reads); CPU % from two reads; footprint/size formatting;
  `top`'s output (fixture text from this Mac) → power by pid; the bar's fitting; `proptest` that parts sum to the
  total.
- `SessionInfo` with and without `pid` both decode (old service, new app; new service, old app).
- The FFI: a test reads this test process's own footprint and CPU time (non-zero, sane) and checks the struct size
  against `RUSAGE_INFO_V2`'s.
- ui-shots: scene `status-bar` updated (the new left side, its fitting widths); a new scene `resources` (the popover:
  two workspaces, an agent tab opened to its processes, energy pending and filled, the foot line, Sleep on hover) ×
  2 themes.
- Your check on the real Mac: the total against Activity Monitor's for the same processes (fuxx, `fuxx daemon`,
  `claude`), a tab click, Sleep, and that the bar stays cheap (fuxx's own CPU at rest no higher than before).
