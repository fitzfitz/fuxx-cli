---
tags: [milestone]
---

# 111 - Milestone 11bd - Network Monitor

**Status:** 🟡 **merged to master and pushed 2026-12-25** (your "merge ke master", "push tapi jangan rilis dulu";
`db6b78f7`; released in v0.17.0 on 2026-12-26, your "push dan rilis");
waiting for your check on the Mac (below). Built with executing-plans, the gate after each task, one whole-branch review at the end.
Your words: "lanjut M11bd" → "lu yang pilih aja, ambil keputusan terbaik".

> **Redrawn in M11bo (2026-12-29):** the Network view is as [[125 - Milestone 11bo - Status Popovers]] says now.

- Design: `docs/superpowers/specs/2026-12-25-network-monitor-design.md` (builder-checked)
- Plan: [[M11bd Plan - Network Monitor]] (5 tasks)
- Before it: [[110 - Milestone 11bc - Port Manager]]. Scope: [[12 - Scope]] "Network monitor".

## What it is

The resources popover (the status bar's gauge) gets a second view, `Network`: fuxx and each workspace and tab with
its connections now and what fuxx has seen it send and receive; a tab opens to its hosts (the address, its name when
it has one), the ones moving now in the text colour.

## My calls (your "lu yang pilih aja")

- A view inside the resources popover, not a new chip or a sidebar tab: the same tree, order and go-to-tab.
- `nettop` with M11bb's 5 s read (~60 ms, no root); totals added up by fuxx read to read, since `nettop` forgets a
  closed connection. A lower bound, and the foot line says so.
- Hosts by their reverse name when there is one (Anthropic's address has none: it shows as its address), asked once
  through macOS's own resolver.
- A host stays listed while connected or 5 minutes after it last moved; its bytes stay in its tab's totals.
- Counting starts at fuxx's first read: what a connection carried before it isn't counted (the review's question).
- Not shown: UDP/QUIC, loopback (a local proxy too), what a connection carries; nothing is blocked.

## Checklist

- [x] Task 1 — read the flows; bytes and names
- [x] Task 2 — the ledger
- [x] Task 3 — read with the resources; names
- [x] Task 4 — the network rows, on a shared walk
- [x] Task 5 — the Network view; scenes, review, fixes, docs
- [ ] Your check on the real Mac (below)

## Built (2026-12-25)

Commits `a027c434` (Task 1), `e4f9c2ac` (2), `afa90296` (3), `e81b9326` (4), `e5876463` (5), then the fix pass
`a5507617`.

- **`fuxx_term::network`** (GPUI-free): one `nettop -n -L 1 -x -m tcp -J bytes_in,bytes_out` (2 s cap) read into
  flows (each TCP connection's process, both ends, bytes each way); listening sockets and loopback skipped; IPv4-mapped
  IPv6 read as IPv4, a link-local scope dropped, a comma in a process name kept. `bytes_text` (B, KB, one-decimal MB
  and GB). Reverse names through `dscacheutil` (a failed lookup is asked again).
- **The ledger**: each connection (by its two ends, so a shared socket counts once) adds its growth read to read to
  its owner and its host; the first read is a baseline; a connection not seen again is forgotten, its bytes kept; a
  host is listed while connected or for 5 minutes after it last moved; a closed tab goes.
- **The read** rides M11bb's: with each 5 s sample, one `nettop` in the same background job; each flow under the
  owner its pid has in that sample; up to 4 new names asked per read, off the UI thread.
- **The rows**: the resources view's tree walk pulled out of `pop_rows` and shared (`walk`), so both views open the
  same rows in the same order; workspace and fuxx rows sum their tabs; an opened tab lists its hosts, largest sent
  first.
- **The popover**: the header's `Resources   Network` switch (the chosen word in the text colour); columns Now, Sent,
  Received; a host's name (or address) with the address on hover, moving ones in the text colour (numbers too),
  quiet ones dim; the foot line "Counted every 5 s while fuxx's window is shown: a connection shorter than that can
  be missed.", its hover "Connections to this Mac itself (localhost, a local proxy) aren't counted." The resources
  view's row pieces are shared between both views.
- Scenes: `resources-network` (both themes: the switch clicked there and back, claude's tab opened to a moving and a
  quiet host, checked by their pixels), `resources-network-tab` (a tab's name goes to the tab).

### Review and fixes

One whole-branch review (Opus): no Critical, 1 Important, 11 Minor, 1 left to me. All in the one fix pass
(`a5507617`), each test seen to fail first:

- **Important:** a connection whose process had no owner for one read (between two samples) was counted again from
  zero: every connection's counts are now kept, owned or not.
- **Left to me:** the first read counted what connections carried before fuxx read them: it's now a baseline. Also a
  socket two processes share counts once.
- A timed-out name lookup was kept as "no name" (now asked again); names now follow the listed hosts; a closed tab
  stayed while `nettop` failed; three kinds of `nettop` line were dropped (a comma in a name, a scoped IPv6 address,
  a connection with no counts yet); `1024.0 MB`; an active host's numbers were dim; the foot line now says "while
  fuxx's window is shown" (reads stop while it's hidden); the scenes use the popover's own sizes; a stale comment;
  these docs.

Found by the scenes on the way (Task 5): the switch's clicks landed a row low (its bounds were laid out under the
word), and the popover changes height between views (the scene reads the words' place before each click).

### Your check

On the real Mac: open the status bar's gauge, click `Network`; send a prompt in a Claude tab and watch its Sent grow,
open the tab to its hosts (Anthropic's address, Google's names), the moving one bright; switch back to `Resources`;
close a tab with traffic and its row goes; hide the window a while and show it again (the numbers carry on).
