# Network monitor (M11bd) — design

Status: **written 2026-12-25**, builder-checked (its four questions settled below as my calls, marked "Call:"). Your
words: "lanjut M11bd" → "lu yang pilih aja, ambil keputusan terbaik": every open point below is my call. In [[12 - Scope]] "Network monitor" and [[40 - Roadmap]] as **M11bd**, right after M11bc.

## Why

Your words (2026-12-08, the list after M11bb): "love all these ideas!", on "which agent is talking to which host now,
its connections and how much it sent, per agent". M11ba's Task 0 showed why it matters: agents open connections
even while quiet (Claude reaches Google Cloud and Anthropic hosts every 2–3 minutes with no prompt sent). Today
nothing in fuxx shows that; Activity Monitor's Network tab shows bytes per process, but not which tab a process is,
nor which hosts.

M11bb already reads every process fuxx started every 5 s and knows which tab each belongs to. One `nettop` more
answers "who talks to whom, and how much" for all of them.

## What success looks like

The resources popover (the status bar's gauge, M11bb) gets a second view. Its header reads `Resources   Network`;
a click on `Network` shows the same tree (fuxx, each workspace, its tabs) with network columns:

```
 Resources   Network                       Now      Sent   Received
 ─────────────────────────────────────────────────────────────────
 › fuxx                                      1     12 KB      40 KB
 ⌄ fuxx-cli                                  5    2.1 MB     310 KB
     ⌄ claude                                3    2.0 MB     300 KB
         160.79.104.10                       3    2.0 MB     300 KB
     › zsh                                   0     80 KB      10 KB
     ⌄ agy                                   2     20 KB       9 KB
         sm-in-f95.1e100.net                 2     20 KB       9 KB
 ─────────────────────────────────────────────────────────────────
 Counted every 5 s while fuxx's window is shown: a connection shorter than that can be missed.
```

- **Now**: connections open at the last read. **Sent / Received**: what fuxx has seen go out and in since it opened
  (it adds each connection's growth read to read, so it keeps counting after a connection closes). **Call:** this is a
  lower bound, said so in the foot line: a connection that opens and closes between two reads, the last bytes of one
  between its last read and its close, and anything while the window is hidden aren't seen. Counting everything would
  need a `nettop` running all the time (breaking "no timer of its own, nothing while hidden") or root; the agents'
  quiet HTTPS connections live long enough to be seen (M11ba's Task 0 saw them sampling every 30 s).
- A tab opens to its **hosts**: each remote address, shown by its name when the address has one, with its
  connections now and what went each way. A host that sent or received anything in the last read is drawn in the
  text colour; a quiet one is dim. Largest sent first (totals only grow, so the order moves only when one host
  really passes another; no 10% hold needed). **Call:** a
  host is listed while it has a connection open or for 5 minutes (`RECENT`) after it last moved; then it leaves the
  list, its bytes staying in the tab's own totals (so a day-long Claude tab doesn't pile up Google Cloud addresses).
- **Call:** workspaces and tabs keep the Resources view's order (by memory, held steady), so switching views doesn't
  move a tab; there are few tabs, and the hosts inside are what's ordered by bytes.
- A tab's name goes to the tab (M11bb's `go_to_bar_tab`). The view you chose stays chosen for the session.

## Goals

- Per tab (agent tabs, and terminal tabs, so a `claude` run in a terminal counts too) and for fuxx's own processes:
  connections now, hosts, bytes sent and received.
- Read with M11bb's 5 s read: no timer of its own, off the UI thread, only while the window is seen and the status
  bar is on.
- The address's name when one exists, looked up once per address, off the UI thread.

## Non-goals

- Blocking, stopping or limiting a connection (shows only: [[12 - Scope]]).
- UDP and QUIC (agents talk HTTPS over TCP; `nettop -m tcp`).
- What a connection carries (URLs, request bodies): HTTPS hides it, and fuxx doesn't look.
- History, graphs, alerts, notifications.
- An SSH workspace's remote host's own connections (only this Mac's processes are seen; the `ssh` process itself
  is, with its host).
- Web pages (macOS's own WebKit processes, as M11bb's foot line says).
- Traffic through a proxy on this Mac (`HTTPS_PROXY=127.0.0.1:…`): the agent's connections are loopback and the proxy
  isn't fuxx's, so the tab shows nothing. **Call:** left so, named in the foot line's hover (below).

## Anti-goals (failure even if it works)

- Sending anything anywhere: the only outside ask is the reverse name lookup, through macOS's own resolver, which
  already saw the forward lookup.
- Needing root, a helper tool or a network extension.
- Blocking the UI thread, or a cost you can see: `nettop` is ~60 ms every 5 s (as `lsof` for M11bc), and nothing runs
  while the window is hidden.
- A host list that jumps on every read.

## Constraints and facts (checked on this Mac, 2026-12-25)

- `/usr/bin/nettop -n -L 1 -x -m tcp -J bytes_in,bytes_out` prints, without root, a `name.pid,in,out,` line per
  process and below it a line per TCP connection: `tcp4 L:port<->R:port,in,out,`, `tcp6 L.port<->R.port,in,out,`
  (IPv6 puts a `.` before the port). Listening sockets read `<->*:*` / `<->*.*` with empty counts. ~60 ms for the whole
  Mac (~200 lines).
- A connection's counts are its own since it opened. **A process's counts cover only its open connections**: a
  500 KB connection that closed reads 0 on its process at once (probed with a local server). So totals must be added
  up by fuxx, read to read.
- Reverse names: `dscacheutil -q host -a ip_address <ip>` gives `sm-in-f95.1e100.net` for a Google address,
  `…bc.googleusercontent.com` for Google Cloud, nothing for Anthropic's `160.79.104.10`. The name a program asked
  for (`api.anthropic.com`) can't be seen from outside without root. So: the reverse name when there is one, the
  address always (on hover too).

## Approaches

1. **A second view in the resources popover** (chosen). Its tree (fuxx → workspaces → tabs), its order, its opened
   rows, its go-to-tab and its read are already there; network is "what fuxx uses" too. No new chip on a status bar
   already short of room (M11bc's fitting). Cost: a header switch to find.
2. A popover of its own from a new status bar chip (`↑ 2 MB`). Easier to find, but one more chip to fit, a second tree
   that copies the first, and a number in the bar that changes every 5 s for little use.
3. A right-sidebar tab. Room for more, but it's per workspace while the question is "which agent, across all", and
   it's far from the resources it sits beside.

## The design

### Reading (`fuxx_term::network`, GPUI-free)

- `parse_nettop(text) -> Vec<Flow>`: `Flow { pid, local: SocketAddr, remote: SocketAddr, sent, received }` (`out` is
  sent, `in` received). A connection line belongs to the last process line above it; a process line's pid is after
  its last `.` (names come cut short: `EABackgroundSer.24702`). Skipped: listening sockets
  (`*`), a remote on this Mac (loopback `127.0.0.0/8`, `::1`), lines that don't parse. IPv4-mapped IPv6 reads as IPv4.
- `flows() -> Option<Vec<Flow>>`: runs `nettop` (capped at 2 s, as `lsof`), every process's flows (the ledger keeps
  each connection's counts, owned or not, so one whose pid has no owner for a read isn't counted again from zero
  later). None when it fails (the totals stay; a closed tab still goes). *(Review fix: was `flows(pids)`.)*
- `Ledger` (pure): the last counts per connection (local, remote: one socket, counted once even when two processes
  share it), the totals per owner, and per
  `(owner, remote IP)` the host's totals, its connections now and when it last moved. `note(flows, owner_of, now)`:
  each connection adds its growth since the last read to its owner and its host (a new one adds all it has; one whose
  counts went down is a new one); connections not seen again are forgotten (their totals stay). **The first read is a baseline** *(review fix)*: it
  only sets where each connection stands, so what a connection carried before fuxx read it isn't counted. A host with no
  connection now that hasn't moved for `RECENT` (5 min) is dropped from the host list (the owner's totals keep its
  bytes). An owner that's gone (a closed tab) is dropped by `retain(owners)`.
- Names: `reverse_name(ip) -> Option<String>` (`dscacheutil`, capped at 2 s), asked once per new address, at most 4
  per read, off the UI thread; the answer (or "none") is kept while the address is listed; a lookup that failed or
  timed out is asked again *(review fix)*.

### In the app

- The read (`resources_watch`) runs `flows` over the sample's pids with the `lsof`, in the same background job, and
  notes them in the ledger with each pid's owner from that same sample (`breakdown(sample, None, roots)`, as M11bc's
  rows). New addresses are looked up after.
- `Resources` keeps the view (`View::{Resources, Network}`, `Resources` at start) and the ledger. The popover's header
  switch sets the view and redraws.
- The network rows reuse the resources view's tree walk (fuxx, workspaces in their order, tabs, opened rows): the walk
  is pulled out of `pop_rows` and shared, so both views open and close the same rows. Workspace and fuxx rows sum
  their tabs.
- The popover: same width (440), the columns `Now` (40), `Sent` (64), `Received` (64); bytes as `bytes_text` writes them
  (B, KB, one-decimal MB and GB; `memory_text` rounds to MB, too coarse for a ping). Host rows: the name (or the address), ellipsized; on hover the address and the
  name. The foot line: "Counted every 5 s while fuxx's window is shown: a connection shorter than that can be missed." (and
  the web pages' line when a browser tab is open); on its hover: "Connections to this Mac itself (localhost, a local
  proxy) aren't counted."

### Testing

- Pure: a `nettop` fixture made up from this Mac's shape (made-up public addresses, no real ones): process lines,
  `tcp4`/`tcp6` lines, listening and loopback lines skipped, a line that doesn't parse, a cut-short process name; the
  ledger (growth adds, a closed connection keeps its totals, counts going down start over, a quiet host leaves the
  list after `RECENT` while its tab's totals keep its bytes, a gone owner dropped); `bytes_text`; the
  network rows (sums, opened tab shows hosts, quiet host dim, hosts by sent).
- A real-process test: `flows` returns `Some` (the tool runs) and a connection the test makes on loopback is not
  listed (loopback is skipped).
- ui-shots: `resources-network` (both themes: the switch, a tab opened to its hosts, a quiet host dim, the foot line),
  the switch's click back and forth.
- Your check on the real Mac: open the popover, switch to Network; a Claude tab shows Anthropic's address with bytes
  going up after a prompt; close a connection-heavy tab and its row goes.

## Left to the builder

Column widths within the 440, the switch's look (two words, the chosen one in the text colour), names of types and
files within the architecture rules (feature folders, one public door, tests in sibling files, ≤ 800 lines).
