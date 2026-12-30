# Every new tab and workspace starts on the New Tab page, and a tidier project popup

**Status:** built 2026-12-30 (note 126); approved 2026-12-30 ("setuju... new folder workspace juga, apapun itu yang new tab/workspace, harus lewat sini page baru ini
dulu"; "trus ini juga gw mau percantik popupnya dong"; "kerjain di 1 sesi aja"). You approved ⌘N as shown to you; the wider list below and
the popup's look are my calls on those words. Follows `2026-12-29-new-tab-page-design.md`.

## Why

⌘T asks what to open; ⌘N, a folder and a host still open a terminal at once. One way in for all of them. And the agent box's project popup looks
crowded: "Recent" is cut off, the labels don't line up, every row carries a boxed key.

## Part 1: the page is the way in

| You do | It does now |
|---|---|
| ⌘N, New Fuxxpace, File → New Workspace, ⌘K | A workspace with the page in it, where you are (folder or host), your tab's kind chosen |
| New Workspace in Folder… | The folder panel, then a workspace with the page, in that folder |
| The + on a sidebar group | A workspace with the page, in that folder or on that host |
| New SSH Workspace… | The host picker, then a workspace with the page: Terminal, Browser and File on that host |
| ⇧⌘T | The page in this pane, in the workspace's folder, Terminal chosen |
| ⌘T with no workspace open | As ⌘N |

- **The same key again is Enter.** ⌘N ⌘N from a claude tab makes a claude workspace (it was always a terminal).
- **Esc** on a new workspace's page closes that workspace and goes back to the tab you came from. The only workspace stays.
- **Its row** is in its group from the start, named "New Tab" until something is opened.
- **After a restart** a workspace with only the page isn't opened again.

**Unchanged, because they already say what to open:** agent presets (⌃⌘1–9, New Agent Workspace), the + menu's and ⋯ menu's choices, ⌘D and
⇧⌘D, the Welcome card, scripting, a worktree's agent.

### For the builder

- `NewTabData` says whether the page was made with its workspace; Esc and "the same key again" go by it, and by the page being alone there.
- The workspace gets its `home` at once (`insert_session` does it for terminals): one shared helper places a new workspace in its group.
- An agent chosen for a folder starts in that folder, not in the tab's you came from.
- A workspace on a host with no terminal yet is still on that host (its `home`): no agents there, and Terminal opens on the host.

## Part 2: the project popup

```
  ⌕ Search projects
 ─────────────────────────────
  Recent
  [▣] my-app                 ✓     tinted, no bar
      ~/code
  [▢] web-app               ⌘2     the key is plain dim text
      ~/code
  …                                only this part scrolls
 ─────────────────────────────
  [▭] This Computer           ›     always in sight; same tile, same text edge
  [+] New Project
  [○] No Project
 ─────────────────────────────
  ↑↓ move   ↩ open   esc close
```

- The three actions leave the scrolling list, so Recent's eight fit and its heading isn't cut off. With little room over the chip only the folders scroll.
- One left edge for every icon and every label. Folder rows get a little air between them; the name is medium, not bold.
- The search has no box of its own: an icon, the words, and a line under it.
- ↑↓ scrolls the row it lights into view.
- Same rows, order, keys and words as today, but "Search" reads "Search projects".

## Approaches

| | For | Against |
|---|---|---|
| **The page in a workspace of its own (your pick)** | One page for everything | A workspace can exist with nothing in it |
| A chooser over the window, then the workspace | No empty workspace | A second look for the same choice |
| ⌘N stays a terminal | Fastest | Not the same as ⌘T |

Popup: one-line rows (name, then the place in grey) were left out: long paths would be cut, and you chose two lines on 2026-11-25.

## Your check

The feel of ⌘N ⌘N, and the popup in your theme. I only see still pictures.
