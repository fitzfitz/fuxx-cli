---
tags: [milestone, browser]
---

# 122 - Milestone Browser 1 - Point, Box and Ask

**Status:** 🟨 **built, reviewed, merged to master and pushed 2026-12-28** (`f7b3eb0b`, your "yes"; built on your "yes go,
Comment tetap masuk"). Released in v0.18.0 (2026-12-29, your "langsung tag aja"). Waiting for your check (below). Your words: "ga cuma tunjuk tapi sqare
blok, kita bisa tanya ke agent"; "block -> ask to chat -> langsung ke current active chat agent"; "setuju, update scope dan
roadmap".

- Design: `docs/superpowers/specs/2026-12-10-agentic-browser-design.md` (§1, §2 with its "Changed 2026-12-28", §7)
- Plan: [[Browser1 Plan - Point, Box and Ask]] (6 tasks)
- Before it: [[121 - Milestone 11bl - Background Work]]. Next: [[123 - Milestone 11bm - Worktrees Tab]].

## What it is

In a browser tab you click an element, or drag a box over any part of the page, and press **Ask**: it sits in the box of the
agent tab you used last, with its screenshot, selector, component, file and line. You write the question and send it.
**Comment** keeps notes on the page instead, to send together.

## Built

- **Point or box:** the new button in the browser's bar, or **⇧⌘C**. A click picks an element (⌥ click: what holds it), a
  drag a box. Esc lets go, Esc again ends it. The page hears none of it.
- **Ask** (the button, or ⌘↵) puts a chip in the box of the agent tab you used last, or in a new one. Nothing is sent by
  itself. The agent gets the selector, role and name, styles, HTML, a cropped screenshot, and the component with its file
  and line when the page is a development build of a project in the workspace (React, Vue, Svelte).
- **Comment** opens a card: your words; Fix, Change, Question or Approve; which agent tab. **Send** sends it now, **Add** keeps
  it as a numbered marker on the page, **Send all** sends every kept one as one message.
- **Kept comments** stay through a reload, at most 20 per page, and go with the browser tab. A marker opens its comment.
- **Agents read the unsent ones** with `fuxx browser comments`, and tick one off with `--resolve N` (also an MCP tool).
- **Secrets are hidden** before an agent reads anything: tokens in addresses, password and hidden fields, keys in any
  attribute, what a script holds. It goes by names and shapes, so it is not a promise; a picture shows what you see.
- **Your words in the card stay yours:** the page can't open the card, hear the keys, or pull the letters into its own field.
- An agent's own screenshots of a page don't show the markers.

### Seen in the real app

The dev build with its own home folder, a Vite 8 + React 19 page, real agents. You were using the Mac, so the window stayed
hidden: **no real click was made by hand and the real window was not looked at.** The pictures come from the scenes.

| What | Claude | agy |
|---|---|---|
| The chip | `App · localhost:5199` | the same |
| Component, file and line | `App`, `src/App.tsx:11`, right | the same |
| Styles, HTML, picture | all there | all there; it opened the picture and answered right |

Two comments sent together arrived as `1. Question: …`, `2. Question: …`, each with its own chip and the right line
(`App.tsx:8`, `:10`). The list, `--resolve 3`, and a number that isn't there (`no comment 9 on this page`, exit 1) work. A
tight heading's picture was cut at its edges; a picked element's picture now has 8 px around it.

The scratch page, its server and Claude's transcripts are deleted. Two short test conversations stay in agy's own store.

Gate green, suite 4607/4607, screenshots 521/521. Both browser self-tests pass.

### Review and fixes

One whole-branch review (Opus): **1 Critical**, 5 Important, 7 Minor. Fixed: the Critical, all Important and four Minor. For each
fault a test fails when it is put back; the speed changes have no such test.

- **Critical: a hostile page could open the comment card** and write in your name. The layer was an element with a name of
  its own, which a page may define. Now it is a plain one.
- Letters could land in a field of the page that kept taking the focus.
- Nothing could be pressed over a dialog inside a web component.
- Ask after a cancelled comment lost the file and line.
- A popped-out page kept markers nobody listened to.
- Secrets in more places than addresses: any attribute, JSON, a path, a script, a selector.
- An answer to one card could close another and lose its words; a comment could be changed from another address of the same
  site; pictures were encoded on the UI thread; the page's elements were kept in memory.

**Left as they are** (minor, your call):

- After a page calls `document.open()`, it hears keys before fuxx does.
- A comment to an agent tab whose conversation is open elsewhere counts as sent while it waits in the queue.
- Closing the browser tab within about 2 seconds of Send or Ask drops it without a word.
- Svelte in a subfolder of a monorepo: the component is named, the file isn't.

### What I decided on the way, and what it costs

| Decided | If it is wrong |
|---|---|
| A web component is picked whole; no selector reaches inside | coarser picks on such sites |
| While picking, the wheel over a frame scrolls the page | one frame can't be scrolled then |
| Up to 8 script frames and 6 owners are looked at for the file | the file is missing, the component is still named |
| Source maps are read without the sources' text; Svelte's first lines count from 0 | a line off by one on Svelte 4 |
| Comments go as short words plus one chip each | the agent reads two places |
| In a kept comment's card, Add becomes Delete; edits are kept when it closes | no undo |
| Send all takes the one being written along; Approve needs no words | a half-written one goes too |
| No screenshot shows fuxx's marks, an agent's neither | none seen |
| A press outside a new card with words does nothing | one more click |
| Send ends the picking, Add keeps it going | one more click |
| The message counts 1, 2, 3, not the markers' numbers | marker 3 may be "Comment 1" |
| An agent waiting for an answer in words (agy) gets a comment as a message | it may take it as the answer |
| A phone message to a sleeping tab no longer takes the box's chips along | none seen |
| `--resolve N` closes an open card on N | an edit being typed there goes |
| 8 px around a picked element's picture | a neighbour's edge may show |
| A key's known start (`sk-`…) counts only with a digit in it | a key without digits is told |
| A card on its way can't be closed until it is answered | a moment's wait |
| The self-test may take 30 s (was 15) | a hang is seen later |

The rest is only where code sits: the native frame stays in `webkit/pane.rs`; the move and its trait are one commit;
secrets are hidden in Rust, not in the page; the file lookup reads the disk itself; the look goes in as JSON; `set_ask` and
`PagePart` have one home; ⇧⌘C is in the browser's keys; `names.js` and `shot.rs` are files of their own; the workspace tests
are scenes; `fuxx-browser-ui` turns on GPUI's test support for its tests.

### Your check

On the real Mac, with a build of master and a dev server of yours open in a browser tab:

1. ⇧⌘C, click a button of the page, press Ask: a chip in the box of the agent tab you used last. Write a question, send it.
   The agent names the right file.
2. Drag a box over a chart or a picture and ask about it.
3. Comment on an element and **type a whole sentence with spaces**; every letter is there. Then Tab, Enter and Esc in the card.
4. Add three comments, reload the page: the markers are still there. Click one, change it, Send all.
5. Look at the list of agent tabs in the card, the markers and the card in a light and a dark theme.
6. Pop the page out with a marker on it: the marker is gone there.
7. Ask an agent to read your comments (`fuxx browser comments`) and tick one off.

## Tasks

- [x] 1. The engine boundary
- [x] 2. From a page's answers to the agent's text
- [x] 3. Pick mode in the page
- [x] 4. Ask
- [x] 5. Comments
- [x] 6. An agent reads them, and the whole thing in the real app
- [x] Your word to merge and push
- [ ] Your check on the real Mac

## Checked before planning (2026-12-28)

In real WebKit, on a React 19.3 + Vite page: a component's file and line can be found, a page can't reach the picker or read
what is typed in it, and a cropped screenshot is right at any zoom (the plan's table). The test was deleted. (The review
later found the way in above, which this check had not tried.)
