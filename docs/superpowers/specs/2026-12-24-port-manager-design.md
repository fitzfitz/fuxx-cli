# Port manager (M11bc) — design

Status: **written 2026-12-24**, builder-checked (its three questions settled below as my calls). Your words: "lanjut M11bc" → where it lives: "A aja, pilih best recommendations" (a
popover of its own from the status bar's right side). Every other open point below is my call, marked so. In
[[12 - Scope]] "Port manager" and [[40 - Roadmap]] as **M11bc**, right after M11bb.

## Why

Your words (2026-12-08, the list after M11bb): "love all these ideas!", on "every listening port across all
workspaces (not only the followed terminal's), each with the process and tab that holds it, open and stop". Today the
status bar's port chips show only the followed terminal's ports, and only while a program runs in its foreground. A
dev server an agent started in the background, or one in another workspace, is invisible: you find it when the next
`npm run dev` says "port 3000 in use". Then you hunt for the tab, or for a pid in Activity Monitor.

M11bb already reads every process fuxx started, and knows which tab each belongs to. One `lsof` more answers "who
listens where" for all of them.

## What success looks like

At the bottom right of every window, where the port chips were: one chip, `:3000` when one port listens under fuxx,
`3 ports` when several, nothing when none. You click it; a popover opens above it:

```
 Ports
 ──────────────────────────────────────────────────────────────────
 :3000   node next dev       fuxx-landing › Terminal 2   Open  Stop
 :5173   node vite           fuxx-cli › claude            Open  Stop
 :8080   python3 http.server fuxx-cli › zsh               Open  Stop
 ──────────────────────────────────────────────────────────────────
```

- **Open** opens `http://localhost:<port>` in a browser tab of that port's workspace (as the chips' click does today).
- Clicking the tab's name (`fuxx-landing › Terminal 2`) goes to that tab.
- **Stop** ends the server the way you would: for the program in a terminal's foreground, a Ctrl-C to it (the shell
  comes back to its prompt); for one in the background (an agent's, `&`), a polite end (`SIGTERM`). The row reads
  `Stopping…`; once the port is gone it leaves the list. A server that's still listening 5 s later offers **Force
  Stop** (`SIGKILL`) in its place, a second, deliberate click.

## Goals

1. **Every TCP port listening under fuxx**: every process under the app and its background service (M11bb's tree):
   terminal tabs' programs, agent tabs' background servers and MCP servers, in every workspace and window.
2. **Each with its process and its tab**: the process's label (M11bb's `process_label`), and `Workspace › Tab` (the
   tab M11bb's breakdown puts that process under; fuxx's own as `fuxx`).
3. **Open and Stop** per row, and go to the tab.
4. **The chip counts them all**, so a forgotten server is seen without opening anything.
5. **Cheap**: one `lsof` run (≈60 ms, measured 2026-12-24 over 200 processes) beside M11bb's read, every 5 s, only
   while the window is seen and the status bar is on.

## Non-goals

- Ports of processes outside fuxx (other apps, a server started from Terminal.app). (My call: fuxx manages what it
  started; the rest isn't its to stop.)
- UDP, and outgoing connections (M11bd, the network monitor, is "who talks to whom").
- Ports on an SSH workspace's remote host (M10b): its terminals' processes run there; fuxx sees only the local `ssh`.
- Port forwarding, choosing the browser, a ports list in the scripting API, notifications when a port opens.
- Stopping fuxx itself, its background service, a terminal's shell, an agent tab's own agent process or an agent's
  own helpers (its MCP servers, `claude` under `claude-agent-acp`, `agy`'s hub): Stop isn't shown on those rows;
  ending them is closing the tab, or M11ba's Sleep.
- Servers that left fuxx's tree (`nohup`/`disown`, a double fork, launchd's now): fuxx can't tell they were its, so
  they aren't listed (builder check, my call; tracking pids across reads is another design).

## Anti-goals (a failure even if it works)

- **Stopping the wrong process**: a pid reused since the last read, or a click landing on a row that moved. Stop must
  hit the very process the row showed, or nothing.
- **A kill without a way back**: `SIGKILL` as the first thing Stop does (a server loses what it hadn't written).
- **A list that jumps** while you aim at a button.
- **The bar costing more**: a second 5 s timer, or a redraw of the whole window each read.

## Approaches

Where it lives (yours: **A**):

- **A. Its own popover from the status bar's right side** (picked). One chip for all of fuxx, its popover as M11bb's
  gauge has on the left; easy to find, nothing else moves.
- B. A part of M11bb's resources popover: one place for everything, but the ports hide behind the memory gauge, and
  the right side's chips would still be the followed terminal's only.
- C. A Ports tab in the right sidebar: room to spare, but the right sidebar follows the open folder, and the ports
  are all of fuxx's.

How it reads (my call: **beside M11bb's read**):

- **One `lsof` over the pids M11bb's sample just read, in the same background job, every 5 s** (picked). The owner of
  each port is the breakdown's owner of its pid: no second tree walk, no second timer.
- The followed terminal's lookup as today, widened to every terminal: one `lsof` per terminal (more runs), and it
  misses agents' background servers.
- A kernel call per process (`proc_pidinfo` + `PROC_PIDFDSOCKETINFO`) instead of `lsof`: no process to start, but a
  hand-declared socket struct far larger and more fragile than M11bb's `rusage_info_v2`, for ≈60 ms saved per 5 s.

## How (as decided)

### Reading

- `fuxx_term::procs` gains `listeners(pids) -> Option<Vec<Listener>>`, `Listener { pid, port }`: the same `lsof -nP
  -iTCP -sTCP:LISTEN -a -p <pids> -Fpn` (capped at 2 s), its `-Fpn` output read keeping which `p` line each `n` line
  is under; a server on IPv4 and IPv6 is one listener; sorted by port, then pid.
- **One row per port** (builder check, my call). Several processes on one port (a reloader and its worker, cluster
  workers, an inherited socket): the row shows the topmost of them, the one whose parent doesn't hold that port too;
  Stop and the start-time check are on it (ending the parent ends its workers; ending a worker would only get it
  restarted). The chip counts ports. `parse_lsof`, `listening_ports` and
  everything only the old chips used go (no dead code).
- M11bb's background job (`resources_watch::refresh_resources`) runs it after `resources::sample`, over the sample's
  pids under fuxx (the app's and the service's trees). `lsof` failed or slow: the last list stays, the next read tries
  again (no wait of its own: it rides the 5 s).
- Each listener's row (pure, in the app): its owner (`Owner::Fuxx` or `Owner::Tab(tab)`) found by its pid in the
  breakdown's rows; its label (`process_label` of the pid's `args`); whether Stop is offered (below); the start time
  M11bb's `Usage.started` read for it.
- Rows sorted by port; the list keeps its order while you look (ports are stable keys: no jumping, nothing to steady).

### The chip

- The right side's port chips (at most 3 and `+N`, the followed terminal's, a click opening the port) give way to one
  chip: a lucide icon (`ethernet-port`, or `plug`; added as the others were) and `:3000` for one port, `3 ports` for
  several. No ports: no chip. Narrow windows: it drops to the icon and the count (`3`), then goes, at the place the
  ports chip has in today's fitting order.
- A click toggles the popover; Esc and a click outside close it (M11bb's gauge pattern).
- The old followed-terminal lookup (`Ports`, `tick_ports`, `refresh_ports`, `ports_subject`, `PORTS_REFRESH`,
  `PORTS_RETRY`, `port_chips`, `MAX_CHIPS`, the `+N` tooltip) goes; `BarFacts` loses `ports` if nothing else reads it.

### The popover

- Above the chip, its right edge at the chip's right; rows as sketched: port, label, `Workspace › Tab`, Open, Stop.
  Long labels and names end in `…`; the full text in a tooltip.
- A tab's name: go to the tab (M11bb's, shared as `go_to_bar_tab`). `fuxx` (the app's or service's own) isn't a
  link.
- Every port of the list shown; the popover scrolls past a window's height.
- The last port gone while it's open: "No ports are listening." (it stays open until you close it).
- Read while open: the rows update each 5 s; a row whose port went away leaves.

### Open

- `http://localhost:<port>` in a browser tab of the workspace the port's tab is in, next to that tab's pane (today's
  `open_port` with the place as a parameter). `fuxx`'s own port: the focused workspace's focused pane.

### Stop (my calls)

- **Offered** on every row except: fuxx itself, its background service, a tab's root (a terminal's shell, an agent
  tab's agent process), and **an agent's own helpers** (builder check, my call): a process under an agent (an agent
  tab's root, or a known agent such as `claude` run in a terminal, M11bb's `is_known_agent`) that is in that agent's
  process group. The agent's helpers (its CLI, its MCP servers) share its group; what a turn starts runs in a shell of
  its own session (Claude `setsid`s its tool shells), so a dev server an agent started still gets Stop. Those rows show
  why on hover: "Part of claude: stopping it would break the agent."
- **What it sends**, decided on a process table read afresh at the click (off the UI thread, as M11bb's Sleep):
  - The pid is in a terminal tab's foreground process group (its `pgid` is the shell's `tpgid`, not the shell's own
    group) and no known agent is in that group: `SIGINT` to that group, as Ctrl-C would. A dev server's `npm` wrapper and its `node` end together, the
    shell prints its prompt.
  - Else (a background job, a server an agent started): `SIGTERM` to that pid.
- **The same process, or nothing**: before sending, the pid's start time (`read_usage(pid).started`) must equal the
  one the row was read with; else nothing is sent and the list is read again.
- **After**: the row shows `Stopping…` (no button) until the next reads; the port gone, it leaves. Still listening 5
  s after Stop: **Force Stop** in its place, which sends `SIGKILL` to that pid (same start-time check) and to any
  process below it holding the same port (a reloader's worker, which would else stay listening outside fuxx's tree;
  built after review). A click lands only on the row it was on (same pid and start), and shows `Stopping…` at once,
  so a double click sends one signal; nothing sent, the button comes back and the list is read again. No dialog for
  either (my call: Stop is what Ctrl-C does; Force is a second click on purpose).
- The signal is sent from the app (`kill(2)`, declared by hand as `fuxx-base` already does): the service's terminals
  run as you too.

### Cost

- No timer of its own, no `top`; the `lsof` rides M11bb's read (window seen, status bar on). A read that changes the
  chip's words, or the open popover's rows, redraws the status bar's part only (M11bb's `redraw_resources`).

## Left to the builder

- Where the listener rows and the stop decision live: pure functions in a `status_bar/ports_*` module beside M11bb's
  (`ports_rows.rs`, `ports_popover.rs`), the reading in `fuxx_term::procs`.
- The icon file, the column widths, the tooltip words.
- Whether `Listener` carries the address (`*`, `127.0.0.1`); nothing shows it.
- The fitting order's exact step for the count-only chip.

## Testing

- Pure: `-Fpn` text (fixture from this Mac: IPv4+IPv6 pairs, two processes, a connection line) → listeners;
  listeners + sample → rows (owner, label, `fuxx` rows, sorted, one per port with the topmost holder); Stop
  offered or not (fuxx, service, shell, agent, an agent's helper in its group, a server a turn started in its own
  session, a server under `claude` run in a terminal); what Stop sends (foreground group → `SIGINT` to the group, background → `SIGTERM` to the pid, a changed
  start time → nothing); `Stopping…` → Force Stop after 5 s → gone; the chip's words (`:3000`, `3 ports`, none; `0 ports` while the
  popover is open over none, so it stays drawn under the popover: built after review) and its fitting (never
  dropped while the popover is open).
- A real-process test: a child that listens on port 0 (the system picks one) is found by `listeners` with its pid.
- ui-shots: `status-bar` scenes updated (the one chip); new `ports` scene (the popover: three rows, a `fuxx` row with
  no Stop, a `Stopping…` row, a Force Stop row) × 2 themes; the chip's click, Esc, a click outside.
- Your check on the real Mac: start `python3 -m http.server` in a terminal and have an agent start a server in the
  background; both in the list with their tabs; Open each; Stop each (the terminal's prompt comes back); a server that
  ignores `SIGTERM` (`trap '' TERM`) gets Force Stop.
