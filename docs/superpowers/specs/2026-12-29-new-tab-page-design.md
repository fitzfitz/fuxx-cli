# The New Tab page

**Status:** built 2026-12-29 (note 126 "Chores"), released in v0.20.0; approved the same day ("oke, commit lalu lanjut tulis plan nya"). The look and the behaviour are the mockup's, `mockups/new-tab-page.html` ("oke lanjut
tulis design doc nya", 2026-12-29). Changes what ⌘T does (chore of 2026-11-23, "⌘T like the last tab").

## Why

Your words: "kalo cmd + t itu buka page kosong dengan title "New Tab" trus di tengah tengah tampilannya [the + menu] … auto selected
aja tuh current tabnya jadi nanti tinggal di enter" (⌘T opens an empty page titled "New Tab" with the + menu in the middle, the current
tab's kind already chosen, so you only press Enter), and "gw mau tampilannya cantik" (it should look beautiful).

Today ⌘T copies the tab you are on. For anything else you need the mouse and the + menu.

## What you get

```
                       ╭∩╮
      ( Search tabs, files, URLs, agents…       )

  Terminal  Browser  File  |  [claude]  agy  opencode  codex  gemini

     Browser 2 review     Ports popover colours     gpui - Rust
     12m ago              2h ago                    Yesterday

        ↩  New claude chat in fuxx-cli, Opus at high effort
  ~~~~~~~~~~~~~~~~~~~ the landscape ~~~~~~~~~~~~~~~~~~~~~~~~~~~
```

- **⌘T** opens a tab titled "New Tab" at the end of the pane's bar, its search box ready. What ⌘T makes today is already chosen: same
  agent, folder, model and effort; a terminal; a browser tab.
- **Enter** does what the line at the bottom says. The new tab **takes the page's place**.
- **⌘T again** on the page is Enter, so ⌘T ⌘T is today's ⌘T.
- **Continue:** up to three things you did last in this project. ↓ then Enter goes on with one.
- **Typing** searches what the + menu searches, plus Continue. The web search comes near the end here, unless you typed an address, so
  `co` and Enter is codex and not a web search. The results lie over the icons; the box never moves.
- **The landscape** is drawn from terminal cells in your theme's colours. The sun follows your Mac's clock; at night there is a moon.

**The cost:** typing straight after ⌘T goes into the search box, not the shell. ⇧⌘T still opens a terminal at once.

## How it behaves

| You do | It does |
|---|---|
| ←→ | The icon or item beside it, wrapping. Once you typed, they move the caret |
| ↑↓ | The nearest one in the row above or below |
| Pointer | Moving onto something chooses it; a click opens it |
| Esc | Clears what you typed; with nothing typed, closes the page and goes back to the tab you came from |
| Pick a tab that is already open | Goes there; the page closes |
| File | ⌘K's file search; the file takes the page's place. Esc there comes back to the page |
| Go to another tab | The page stays open |
| ⌘T with a page already in this pane | Goes to that page, with this tab's kind chosen: one page per pane |
| Restart fuxx | A page you never used isn't opened again |

Unchanged: the + button's menu, ⇧⌘T, ⌘N, and ⌘T with no workspace open (a new workspace); since 2026-12-30 all three open this page
(`2026-12-30-new-workspace-page-design.md`). File → New Tab and the palette's New Tab do
what ⌘T does. An agent that isn't installed is greyed and can't be chosen.

**On another host (SSH):** Terminal, Browser and File as the + menu has them there; no agents and no Continue.

## Continue

- Agent chats fuxx recorded for this project, last used first, not open in a tab and not being deleted; and the last page you visited
  that isn't open, only while "Keep history and data" is on. Two chats and one page; three chats if there is no page.
- A chat opens as Show sessions → Resume opens it. The page opens in a browser tab.
- A chat with no title yet is left out. Nothing to continue: the row isn't there.
- **agy's chats never show.** fuxx doesn't record its sessions, so there is nothing to resume. The same goes for agents you added.

## Sizes

It follows its pane, not the window. What goes, in order:

| Pane | Change |
|---|---|
| Up to 660 wide | Smaller icons, then more rows |
| Up to 500 wide | Continue stacks, two items; none when also under 620 high |
| Up to 360 wide | No names under icons; the bottom line names the chosen one |
| Up to 540 high | No ╭∩╮ |
| Up to 430 high | No Continue |
| Up to 310 high | No names under icons |
| Up to 260 high | No bottom line; all icons in one group |

**The page never scrolls**, at any size ("masih ada scroll", 2026-12-29). With more agents than fit, it shows the rows of icons that do, always
with the chosen one's among them; the arrow keys and typing reach the rest. Only a long list of results scrolls, in its own box.

The landscape is the page's background: always the lower 46 % of the pane, behind everything on it (your call,
2026-12-29: "floating aja di background biar ga scroll trus di kasi opacity biar tetep contentnya yang terhighlight"). Behind the words it
is thin (16 %), below them it grows clear (85 %) over 64 points.
One strength for all of it didn't work: at 30 % the picture was already gone, and a dark theme's sun and moon still ran into the text.
At 16 % every word measured keeps a contrast of 4.5 or more in the mockup's four themes, by day and by night.

## Approaches

| | For | Against |
|---|---|---|
| **A. A tab kind of its own, sharing the + menu's model (your pick)** | A real page that stays; one search and one list of choices for both | A new view, and the + menu's file has to be split |
| B. The + menu centred over the pane, no tab | Cheapest | Not a page; gone at the first click outside |
| C. ⌘T as today, the page on another key | Costs no muscle memory | A page few would open |

Looks: you saw the + menu centred, a list, and icons with a landscape. The icons went on; the other two are dropped.

## Limits

- The landscape's colours are worked out from the theme, so all themes get one, your own and a plugin's too. The mockup's were picked by
  hand for four themes: expect close, not equal.
- It is a still picture. Nothing on the page moves by itself; only the plate glides, for a fifth of a second.
- Not in it: choosing another folder on the page, pinning or hiding icons, a setting to turn the page or the landscape off.

## For the builder

- **Where you came from.** `new_terminal_tab` and `new_agent_tab` take the folder from the tab the pane shows (`pane_session`). With the
  page shown that is the page, so the folder, and an SSH terminal's host, would be lost. The page keeps the tab it came from and its
  `NewTabPlan`, and a pick resolves against those. That tab closed meanwhile: the kept plan still works.
- **Taking its place.** Open through the doors that exist (`new_terminal_tab`, `new_browser_tab_at`, `new_agent_like`, `new_preset_tab`,
  `resume_session`), then `move_tab` to the page's index and close the page. An open that fails leaves the page.
- **The kind** registers as the others do (`TabItem`, `Kind::new`). `TabData::save` answers none, which already leaves a tab out of
  the saved file; check a pane that holds only a page.
- **Split `new_tab_menu.rs` first** (1,571 lines): the model and results in one file, the menu in another, the page in its own, under
  `new_tab/`. Moves only, tests green, before anything new.
- **The box:** `NameInput` sends `Cancel` for Escape and for losing the keyboard. The menu closes on both; the page must only on Escape.
- **Ranking:** `fuzzy` already favours the start of a word, so `co` should give codex before opencode. Pin it with a test.
- **Continue** is a pure function over the session record (`agent_sessions::entries`: project, title, last seen), the open ids, the ones
  being deleted and `BrowserHistory`. The history file is read off the UI thread, as the menu does.
- **The landscape** is a pure function (size in cells, theme colours, quarter hour) to pixels, made off the UI thread and kept as one
  image. Made again on a new size (once a drag settles), theme or quarter hour, and only while a page shows. Free the old image.
- **Keys** get a context of their own, as `NewTabMenu` has.
- Reuse the menu's `PATH` answers, `history_for`, `tab_entries` and `agent_logo`.

**Tests first:** the plan with a source tab (its folder, SSH, closed), the replace (its index, a failed open, an open tab picked), one
page per pane, not saved, Continue's list, the ranking, ←→↑↓ over rows, what shows at each size, the landscape (same input, same pixels;
words over it keep their contrast).
**Scenes:** the page in a light and a dark theme, by night, typed, in a split, short. `new-tab-like-last` changes with ⌘T.
**Your check:** the look, the glide and ⌘T ⌘T in the real window. I can't see it.

## Size

A chore, but a bigger one: about 5 tasks (split the menu's file; the tab kind, ⌘T and taking its place; the page and its sizes; Continue;
the landscape), one review at the end. Continue and the landscape stand alone: either can come later without changing the rest.

When it is built: the Scope note's "⌘T like the last tab" line, the shortcut list's words, the chore's entry and the Progress Log.
