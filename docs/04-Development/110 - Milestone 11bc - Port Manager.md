---
tags: [milestone]
---

# 110 - Milestone 11bc - Port Manager

**Status:** 🟡 **merged to master and pushed 2026-12-25** (your "merge ke master", "push tapi jangan rilis dulu";
`d51f645e`; released in v0.17.0 on 2026-12-26, your "push dan rilis");
waiting for your check on the Mac (below). Built with executing-plans, the gate after each task, one whole-branch review at the end. Your words: "lanjut M11bc" → "A aja,
pilih best recommendations" (its own popover from the status bar's right side) → "oke gas, lanjut plan dan
inplementasi saja, lu yang ambil keputusan… fix jika ada leftover small sampai big, kelarin semua".

> **Redrawn in M11bo (2026-12-29):** the item's place and its popover are as [[125 - Milestone 11bo - Status Popovers]] says now.

- Design: `docs/superpowers/specs/2026-12-24-port-manager-design.md` (builder-checked)
- Plan: [[M11bc Plan - Port Manager]] (5 tasks)
- Before it: [[109 - Milestone 11bb - Resource Manager]]. Scope: [[12 - Scope]] "Port manager".

## What it is

The status bar's right side: one chip for every TCP port listening under fuxx (`:3000`, `3 ports`), in every
workspace. A click opens a popover: each port with its process and `Workspace › Tab`, **Open**, a click on the tab's
name goes there, **Stop** (Ctrl-C for a terminal's foreground program, `SIGTERM` otherwise) and, 5 s later if it still
listens, **Force Stop**.

## My calls (your "lu yang ambil keputusan")

- Read beside M11bb's 5 s read: one `lsof` over fuxx's processes (≈60 ms), no timer of its own.
- One row per port; several holders → the topmost (stopping a worker only gets it restarted).
- No Stop on fuxx, its service, a tab's shell or agent, or an agent's own helpers (same process group as the agent):
  a dev server a turn started still gets Stop.
- Every signal only to the very process the row showed (its start time checked); `SIGKILL` only as Force Stop, a
  second click.
- Not listed: ports outside fuxx, UDP, an SSH host's ports, servers that left fuxx's tree.
- The followed terminal's port chips and their lookup go.

## Checklist

- [x] Task 1 — read the listeners; one way to send a signal
- [x] Task 2 — rows, Stop rules and the popover's state
- [x] Task 3 — read with the resources; the one chip; the old lookup goes
- [x] Task 4 — the popover: Open, go to the tab, Stop, Force Stop
- [x] Task 5 — scenes, review, fixes, docs
- [ ] Your check on the real Mac (below)

## Built (2026-12-25)

Commits `8c24767d` (Task 1), `eae5cdc8` (2), `6115e219` (3), `d396fb5b` (4), `fa5fbf96` (5), then the fix pass
`33e79eed`.

- **`fuxx_base::proc`**: one way to send a signal (`signal`, `signal_group`), never to pid 0 or 1; the agent's own
  group kill goes through it too.
- **`fuxx_term::procs`**: which of fuxx's processes listen on which TCP port (`lsof -nP -iTCP -sTCP:LISTEN -a -p …
  -Fpn`, 2 s cap); IPv4 and IPv6 of one server are one listener.
- **The read** rides M11bb's: each 5 s sample also runs one `lsof` over its processes, off the UI thread; a read that
  changes the chip's words, or the open popover's rows, redraws the status bar alone.
- **The rows**: one per port, its topmost holder (none above it holds the port, through a `sh -c` too), under the tab
  it was under in that same read; Stop on everything but fuxx, its service, a tab's shell or agent, a known agent and
  an agent's own helpers (its process group).
- **The chip** on the bar's right side: `:3000`, `N ports`, the count alone when short of room; `0 ports` while the
  popover is open over none (it stays, the popover hangs from it). The followed terminal's chips and their lookup
  are gone.
- **The popover** (480 pt, above the chip's right end): port, process, `Workspace › Tab` (a click goes there), Open (a
  browser tab at `http://localhost:<port>` next to that tab), Stop → `Stopping…` → Force Stop after 5 s. Stop is
  Ctrl-C to the terminal's foreground group (no agent in it) or `SIGTERM`; Force Stop is `SIGKILL` to the process and
  to those below it still holding the port (a reloader's worker). A click lands only on the row it was on, once;
  every signal after a start-time check just before it; nothing sent, the button comes back and the list is read at
  once. Esc, a second click or a click outside closes it; it and the resources popover are one at a time.
- Scenes: `ports` (both themes, five rows: Stop, `Stopping…`, an agent's helper, Force Stop, fuxx's own),
  `ports-empty`, `ports-count`, `ports-open`; `status-bar-ports` reworked; the narrow scenes at 370 pt (one chip left
  room for the update's version at 400).

### Review and fixes

One whole-branch review (Opus): no Critical, 1 Important, 12 Minor. Your "fix jika ada leftover small sampai big"
put all of them in the one fix pass (`33e79eed`), each test seen to fail first:

- **Important:** after Stop on the last port, the popover vanished but stayed "open" (Esc swallowed, it popped back
  with the next server): its chip now stays (`0 ports`) and is never fitted away while it's open; "No ports are
  listening." shows (scene `ports-empty`).
- A click landing after a read put a new process on the port, and a double click sending two Ctrl-Cs: a click goes
  only to the row it was on, and shows `Stopping…` at once.
- Force Stop left a reloader's worker listening outside fuxx: it reaches the holders below too.
- The topmost holder looked at the parent only; the owners came from the previous read after a hidden window; a Stop
  that sent nothing waited 5 s; one more read after the bar went off; the start-time check now comes last.
- A helper's tooltip shows its full name too; stale comments; scenes for fuxx's own row, the empty popover and the
  count-only chip.

Found by the scenes on the way (Task 5): the popover hung from the chip's left edge (now its right), the owner column
moved row to row (the action column is fixed now).

### Your check

On the real Mac: `python3 -m http.server 8000` in a terminal and have an agent start a server in the background; the
chip shows `2 ports`; both rows with their tabs; Open each; Stop the terminal's (its prompt comes back) and the
agent's; a server that ignores `SIGTERM` (`(trap '' TERM; exec python3 -m http.server 8001) &` in a terminal) shows Force
Stop 5 s after Stop and goes with it; with the popover open on the last port, Stop it: "No ports are
listening." stays, Esc closes it.
