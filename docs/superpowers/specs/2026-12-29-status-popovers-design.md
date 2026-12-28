# Resources, Ports and Network, redrawn: design

Status: **approved 2026-12-29** (your "setuju, commit lalu lanjut tulis plan M11bo"; the layouts before it: "oke, kunci layout
ini", "mantap gw suka banget, kunci layoutnya", "oke mantap kunci"). One milestone, M11bo, does all three. Plan:
[[M11bo Plan - Status Popovers]].

Mockups, and the last word on how things look (open them in a browser, they click):

- `mockups/resources-popover.html`
- `mockups/ports-popover.html`
- `mockups/network-popover.html`

Their names and processes are made up. What they fix is layout, sizes, colours, wording and behaviour.

## Why

Your words (2026-12-29):

- "is the CPU usage is the real number?", then "how can I know it from the popup? can you redesign it? make it more beautiful and
  informative"
- "go with meters over the list but redesign it, make it more beautiful and drop Energy"
- "bisa show/hide ga titlenya juga bikin accordion?" (can the titles fold too, like an accordion?)
- "ports ini di taruh di kiri aja", "gw juga mau si ports ini ga hilang muncul, kalau 0 ya 0, dan jika dibuka ada design empty
  ports nya" (ports on the left; it must not come and go, 0 is 0; opened, it has an empty design)
- "gw mau layout Network di percantik layoutnya" (make the Network layout nicer)

The need: the numbers are right, but the popover doesn't say what they are out of, who is behind them, or what matters. `723%`
reads as an error until you know it is 7.2 of 10 cores.

## What happens today

| | Today |
|---|---|
| CPU | 100 means one core, and nothing says so |
| Order | Always by memory, so the tab eating the CPU can be last |
| Names | `Google Google`, `npm exec` five times, `node context7-mcp` |
| Energy | `top` every 5 s while open. In your screenshot every row shows `—`: no reading came |
| Ports | On the right of the bar, gone when there are none. One line of dim text when empty |
| Network | Totals only. Quiet tabs and workspaces fill the list. Anthropic shows as `2607:6bc0::10` |

## What success looks like

- One look says how full the Mac is, how much of that is fuxx, and which tab to look at.
- Nothing needs explaining: no number without what it is out of.
- The three popovers read as one design.

**It fails if** fuxx itself uses noticeably more CPU at rest, or if rows jump about while you read them.

## What all three share

### Frame and rows

- 440 pt wide, at most 60% of the window's height. The list scrolls; the header, gauges and foot line stay.
- **A workspace title** has its colour's dot, its name, and a chevron. A click folds or opens it. Several can be open.
  They start open. Folded, the title speaks for its tabs: their numbers and cells (Resources), numbers and bars (Network), or
  port numbers (Ports).
- **A tab's row** has a tile with the agent's logo or a terminal, its name, a small second line, then its figures.
- **In Resources and Network a click on a tab's row opens it** (its programs, or its hosts). This is a change: today
  the name goes to the tab.
- **Go to tab** is a small arrow button that takes the place of the row's cells or bars while the pointer or the keyboard is on the
  row. The figures and Sleep stay where they are. In Ports the small line with the tab's name still goes to the tab.
- Resources and Network share what is folded and opened, as today. Ports keeps its own. Both last until fuxx quits.

### Workspace colours

- **Three workspaces have a colour, the rest are grey**, and fuxx itself is violet. A fourth hue failed the check for colour
  blindness against these.
- The three are those using the most CPU, then memory, when a popover opens. One that still belongs keeps the colour it had.
  Nothing changes colour while a popover is open. All three popovers use the same assignment.

| | 1 | 2 | 3 | fuxx |
|---|---|---|---|---|
| Dark themes | `#5b8def` | `#c9871f` | `#1fa08f` | `#a371f7` |
| Light themes | `#1a56c9` | `#b8720a` | `#008c78` | `#8839ef` |

Checked on the panel colour of all six themes: contrast at least 3:1, and neighbours told apart with each kind of colour
blindness. The greys: one for workspaces without a colour, a fainter one for other apps. A colour never stands alone: the name is
always beside it.

### Order and quiet ones

- Largest first, by what you sort by. A row passes the one above it only when it is 10% bigger, as today. fuxx is always last.
- Resources and Network each remember their own sorting until fuxx quits. They start with CPU, and with Sent.
- **Quiet tabs** fold into one line, "2 quiet tabs", which a click opens.
  - Resources: under 1% of the Mac's CPU and under 100 MB.
  - Network: no connection now and under 1 MB in all, both ways together.
- **Quiet workspaces** fold into "4 quiet workspaces" above fuxx's row, with their sums. In Resources: every tab in it is quiet. In
  Network: no connection now and under 5 MB in all, as in the mockup. One quiet workspace alone keeps its title.
- A finished agent that still holds memory is not quiet. It stays, with **Sleep**, under M11ba's rule as today.

### Motion

- On opening, the cells rise once. Folding slides. Bars glide to a new read. All of it stops with Reduce Motion or fuxx's own
  animations switch.
- Nothing animates between reads, and nothing at all with the popovers closed.

## Resources

### The gauges

Two, side by side. The chosen one has a soft background; a click sorts by it. There are no column heads.

- **CPU**: `72%`, "7.2 of 10 cores", and a cell for each core.
- **Memory**: `12.1 GB`, "of 24 GB", and a cell for each GB. Above 32 GB a cell is 2, 4 or 8 GB, so there are never more than 32.
- Cells fill from the left: the workspaces, then fuxx, then **other apps** in faint grey. What is left empty is free.
- A cell is an amount, not a particular core. The gauge doesn't say which core is busy.
- Pointing at a workspace or one of its tabs dims the others in the gauges.

### Numbers

- **100% is the whole Mac**, in the popover and in the status bar (`12.1 GB · 72%`). Hovering a CPU figure says "3.9 of 10 cores
  (388.7% in Activity Monitor)".
- Under 1% reads `<1%`; nothing at all reads `0%`.
- **Other apps** is what macOS says is in use, less fuxx's share, never below zero. It needs two more readings with each sample:
  the Mac's total CPU time, and its memory in use as Activity Monitor counts it.
- **Short-lived programs count as fuxx's**, or a build would show as other apps. Today a process reads 0% the first time it is seen,
  and one that starts and ends between two reads is missed.
  - A process new since the last read counts all its CPU time so far.
  - One that ended counts through its parent: macOS adds a finished child's time to the parent's child times
    (`proc_pid_rusage`), less what fuxx had already counted for it. Nothing is counted twice.
  - The plan tries this on a real `cargo build` first. Good enough is fuxx's CPU within 10 points of 100 of what `top` gives for the
    same processes, averaged over a minute. If macOS can't tell, the hover on Other apps says it includes programs too short to see.
- fuxx's figure can be above what macOS says is in use, since a process's footprint also counts memory that was compressed or
  swapped out. The number is shown as it is, and the cells stop at full.

### Rows

- A tab's second line: "Mostly rustc" or "Mostly next dev and tsc --watch" (the second only when it uses at least a quarter of the
  first), "Quiet", "Finished", or "Asleep".
- Beside the figures, the gauge's own cells: one per core, or per GB when sorted by memory, at the same step as the gauge. None
  under a tenth of a cell. At most 12.
- An opened tab lists its programs. **One program is one row**, with a count: `rustc ×3`. An agent's MCP servers are one row, "MCP
  servers ×5". Hovering a row lists its processes with their ids.
- A macOS app's helpers go under the app's own name, `Google Chrome ×9`. `npm exec` and `npx` give way to what they run.
- fuxx's own row opens to "App" and "Background service".
- While a browser tab is open the foot says "Web pages in browser tabs run in macOS's own processes, so they count as other apps."

### Energy goes

The column, `top` and its reading are removed, with their tests and scene. That also ends about 0.9 s of CPU time every 5 s while
the popover was open.

## Ports

### In the status bar

- **On the left**, right after Resources. **Always there**: `0 ports`, `1 port`, `3 ports`. One port no longer reads `:3000`.
- In a narrow window the icon and the number stay. It never disappears.
- Until fuxx's first read it shows only its icon, since 0 isn't known yet.
- The popover hangs from its left edge.

### The popover

- The header says how many are listening. Then the workspaces, their ports by number. fuxx's own come last, under "fuxx".
- **A port is a small socket**: its number, with four pins in its workspace's colour. Beside it the program, and below that the tab
  that started it, with its logo.
- **Open** and **Stop** on every row. The rules are M11bc's, none of them changes: Stop, `Stopping…` with blinking pins, Force
  Stop in red 5 s later.
- An agent's own server says "Part of Claude" in place of Stop. Hovering says why.
- **Empty**: an unplugged cable before its socket, "No ports are listening", "Start a dev server in any tab and it shows up here,
  ready to open."

## Network

### The gauges

Where Resources has its own, at the same size, so switching between the two moves nothing. The header says how many connections
are open.

- **Sent** and **Received**: the total since fuxx opened, closed tabs included, the rate now, and 24 bars for the last two
  minutes, stacked by workspace.
- A bar is one read: what moved, divided by the time since the read before. Each gauge has its own scale, set by its tallest bar.
- With nothing moving the bars lie flat and the rate reads "nothing now".
- After a gap over 10 s (the window was hidden) the bars start over: one read holding minutes of traffic would show as a spike
  that never was. The totals go on, as today. A failed read adds no bar.

### Rows

- A tab's second line names the hosts it is connected to now, largest first, or says "No connection now".
- Its own small bars show the last minute for what you sort by. All rows share one scale. A row where nothing moved has none.
- Two small column heads, Sent and Received, since both are in bytes.
- An opened tab lists its hosts, with "2 open" or "closed". Closed ones are dim. The address is on hover. A host stays listed 5
  minutes after it last moved, as today.
- **Closed tabs** have one dim line above fuxx's row, with their sums, once there are any. So the rows add up to the gauges, and a
  total never goes down. Their part of the bars turns grey. Today a closed tab's bytes are dropped.
- 100 MB and up have no decimals.

### Hosts with a name

- fuxx knows Anthropic's published ranges and says **Anthropic**: `160.79.104.0/23`, `153.61.224.0/22`, `2607:6bc0::/48`
  (platform.claude.com/docs/en/api/ip-addresses, "Inbound IP addresses", read 2026-12-29).
- The list belongs to the Claude provider's files, and generic code asks for it. Several addresses of one name are one row.
- Any other host is named as today: its reverse name, else its address.

### Empty and foot

- **Empty** (no totals and no connection): a Mac, a globe and nothing between them, "Nothing sent or received yet".
- The foot: "Counted since fuxx opened, without web pages in browser tabs." Hovering adds what else is missed: connections shorter
  than 5 s, and those to this Mac itself.

## Approaches

| | For | Against |
|---|---|---|
| **A. Meters over the list (your pick)** | Answers "how full, and who" at once; keeps the tree you know | The tallest |
| B. Busiest first | One sentence says what eats the CPU | Loses the workspace and tab tree |
| C. The last five minutes | Tells a spike from a habit | Says less about who; the list becomes secondary |

Network took C's idea, since its question is what moves now. For the cells we tried a tinted fill behind each row first; it cut
through the names, so the rows got the gauge's cells instead.

## Not in it

- Stopping or killing a process from Resources. Its one action stays Sleep.
- CPU or memory over time, a longer network history, or keeping any of it after fuxx quits.
- Naming the other apps, or listing them.
- Ports outside fuxx, UDP and QUIC, blocking a connection.
- The usage and update items on the right of the bar.

## Constraints

- **Cost.** The 5 s read stays the only clock: no timer of its own, nothing read while the window is hidden. The two new readings
  are single kernel calls. A read redraws the status bar alone (scene `resources-redraw`). fuxx's CPU at rest is measured before
  and after, and must not be higher.
- **History** is 24 reads per owner, in memory. A closed tab's goes into the one for closed tabs, and its hosts are forgotten.
- **Pure and tested apart from GPUI:** how cells fill, how memory picks its step, what counts as quiet, CPU time of new and ended
  processes, how programs group and are named, which workspaces get a colour, the bars and their gaps, the address ranges.
- **One set of parts.** The gauge, the title that folds, the tab's row and the empty state are drawn once and used by all three.
  Look first at what M11bm added for its folding sections.
- Files stay under 800 lines; `resources_popover.rs` is at 388 and is split rather than grown.

## What changes in the plan

- **Scope:** a new entry. The Resource manager's energy figure and "the ports stay on the right" no longer hold.
- **Roadmap:** M11bo, after M11bn and before Browser 2.

## Left to the builder

Names of modules and types, the exact motion timings, how a program's processes are told to be one program, how an MCP server is
recognised (say so in the plan), and keyboard movement as in fuxx's other popovers. The greys for each theme come from its own
text and panel colours.

## Testing

- Unit tests first, for the pure parts above. A test over every theme for the colours' contrast.
- Scenes, dark and light: each popover full, a tab opened, titles folded, the other sorting, nothing busy or moving, each empty
  state, the bar at 0 ports and in a narrow window. `resources-energy` goes.
- On the real Mac, by you: the gauges against Activity Monitor, with another app busy; a dev server started and stopped, watching
  the number; Network while an agent works; how the motion feels.
