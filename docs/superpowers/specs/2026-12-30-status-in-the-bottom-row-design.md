# The status moves into the bottom row

**Status:** approved 2026-12-30 ("setuju, commit lalu langsung kerjain sebagai chore"). Built as a chore, released in v0.20.1. The mockup:
`mockups/status-bar-place.html`, choice C.

## Why

Your words: "kalo status bar aktif, kaya jelek banget jadinya … kaya ga ngeblend layoutnya jadinya karena ada tambahan status bar" (with the status
bar on it looks ugly, it doesn't blend with the layout, because a bar was added).

Today the bar is a strip of its own under everything. The sidebar's buttons sit in a second strip above it, with a line over them. The usage in it
also gets wider with every agent, and you want more of them there later.

## What you get

**One row along the window's bottom, 36 pt, outside the card, in the sidebar's colour, with no lines.** Everything in it belongs to the app, not to
a chat.

| | Left | Right |
|---|---|---|
| Sidebar shown | New Fuxxpace, 🔔, ⚙ | memory · CPU, ports, usage rings, Update |
| Sidebar hidden | memory · CPU, ports | usage rings, Update |

- With the sidebar hidden, 🔔 and ⚙ are up by the tabs, as today. The memory and the ports slide to the left as the sidebar goes.
- **Usage is a logo in a ring**, one per agent, with no numbers. The ring fills with how much of the agent's tightest limit is used. It is grey,
  yellow from 70% and red from 90%, the limits fuxx uses elsewhere. While the first reading comes in, the ring is empty.
- The figures and the resets are in the usage popover. All the popovers keep their content, and open above the row.
- An agent whose usage fuxx learns to read later gets its ring by itself.

**What it costs you:** the space under the card goes from 34 to 36 pt, and you no longer see a percentage without opening the popover.

## Short of room

The status now has the window's width less the sidebar's. Things give way in today's order: the Update pill's version, the word "ports", the CPU, the
rings down to the agent nearest its limit, the memory, then that last ring. The gauge, the number of ports and Update always show.

## Status Bar off in Settings

As today, to the point: the sidebar's 48 pt footer with its line, and 8 pt under the card.

## Approaches

| | For | Against |
|---|---|---|
| A. A tray in the sidebar | Nothing under the card | Too tight, and gone with the sidebar |
| B. In the card's foot | The card keeps 8 pt all round | Reads as if it belonged to that chat |
| **C. One bottom row (your pick)** | Belongs to the app; blends with the window; room for 12 agents | 2 pt more under the card |
| D. A second small card | Clear, tidy | 42 pt, one more box, mostly empty |

## Not in this chore

- Reading the usage of Codex, Gemini, OpenCode or others. That is work of its own, per agent.
- What the popovers say. The mockup's popovers are only sketches.

## For the builder

- One height for the row (a token in place of `STATUS_BAR`), used by the card's bottom, the sidebar's footer and the status. The footer is 48 pt only
  with the bar off. `status_bar_room` is no longer under the footer: `popover_anchor`, `list_room`, `band_list_room` and the + menu's `.bottom`
  change with it.
- The status is drawn beside the footer, from the sidebar's edge to the window's, also while the sidebar slides. `fit` gets that room, not the
  window's width. The cached part's size changes too (`workspace.rs`), and it must redraw when the sidebar's width changes.
- `Side` stays per item. With the sidebar shown both sides are drawn together at the right.
- The ring: one shared piece in `fuxx-ui`, with `agent_top::band` for its colour. Look first at what `status_mark` and the context meter draw.
  `usage_item`'s forms lose the reset (30) and the percent.
- My call: with more workspaces than fit, the rows fade out over the last points above the row, since no line cuts them off any more.
- Tests first: the row's sizes with the bar on and off, the popovers' places, the room with the sidebar shown, hidden and at its widest, the usage
  forms, the ring's colour at 69, 70, 89 and 90.
- The scenes: the card's bottom moves 2 pt in every window with the bar on, so most reference pictures change. This chore runs the full
  `scripts/ui-shots.sh`, once, at the end.

## Your check

1. Sidebar shown, then hidden: does the row look like one piece, and do the memory and the ports slide smoothly?
2. The rings: can you tell who is near a limit at a glance? The popover opens and says the figures.
3. New Fuxxpace, 🔔 and each status item: does what it opens sit right above the row?
4. A narrow window, a terminal tab, split panes.
5. Settings → General → Status Bar off: all as before.

## Size

Small: about 3 tasks (the row and its places, the rings, the sidebar hidden and the narrow window), one review at the end.

## As built (2026-12-30)

As designed, with two additions. Update gives way too, last of all, down to its icon. And beside a sidebar that leaves under about 123 pt, the
gauge and the ports are cut and only Update stays. The rest is in note 126, "Chores (2026-12-30): the status in the bottom row".
