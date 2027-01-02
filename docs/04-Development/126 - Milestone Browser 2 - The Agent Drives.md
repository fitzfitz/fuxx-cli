---
tags: [milestone, browser]
---

# 126 - Milestone Browser 2 - The Agent Drives

**Status:** 🟨 **built, reviewed, merged to master and pushed 2026-12-29** (`ae310ee9`, your "yes, merge dan push"), released in v0.19.0. Waiting for your check
(below). Planned the same day (your "oke, lanjut Browser 2"); the plan, the mockup and the two changes to the design approved (your "setuju, commit dan push, lanjut bangun
Browser 2"). Design approved 2026-12-10 ("all good! Approved").

- Design: `docs/superpowers/specs/2026-12-10-agentic-browser-design.md` (§3, §4, §5, §7, with its "Changed 2026-12-29")
- Plan: [[Browser2 Plan - The Agent Drives]] (6 tasks); mockup `mockups/browser2-agent-drives.html`
- Before it: [[125 - Milestone 11bo - Status Popovers]]. After it: Browser 3.

## What it is

Any agent, in a tab or a terminal, works a page as a person would and hears what each step caused. You see its cursor and who it is, and
**Take over** gives you the page at any moment. A page's own questions (`confirm`, `alert`), which fuxx drops today, are shown.

## Built

- **Two tools in every agent tab**, `browser_look` (changes nothing) and `browser_do`: Claude, Codex, opencode, agy and Gemini, through the tool
  server a tab already had. **Preferences → Browser → Browser tools in agent tabs** turns them off for tabs opened after that. `fuxx mcp` has the
  same two in place of its 14.
- **In a terminal**, `fuxx browser` keeps every command and gains `hover`, `scroll`, `select`, `check`, `uncheck`, `upload`, `drag`, `dialog`,
  `find`, `console`, `network`, `tabs`, `tab`, `new-tab` and `highlight` ([[52 - Milestone 10c - Agent Browser]]).
- **Each act says what it caused:** the lines of the page that changed, where it is now, new errors in the console, or what the page asks.
- **A ref (`e12`) lasts as long as its element**, and the page can neither make nor copy one.
- **A page's questions are shown** in a strip over the page, for you too; in a popped-out window as a sheet. Before, fuxx dropped them, so
  `confirm()` was always No.
- **You see it:** the agent's cursor, why it does a step, and "Claude is using this page" with **Take over**. The page is then yours until
  **Give back**; the agent waits up to 5 minutes. It also waits while you type in the page (since 2027-01-02 the page is locked while it works: note 127).
- **In the chat** a step reads "Browser click e2 · sign in with the test account": what it does, then why.

### Seen with real agents

A hidden test copy with its own home, and a small local site: sign in, answer the page's question, find the error in the console. **The window
stayed hidden: the cursor, the strip and the sheet were not looked at there;** the pictures come from the scenes.

| Agent | Seen |
|---|---|
| Claude (Haiku), agent tab | right, 19 s |
| Codex, agent tab | right, 30 s |
| opencode, agent tab | right, 27 s |
| agy, its own chat | right, but **it asks before every call**, after "always" too; not looked into |
| agy in Terminal Agentic mode | has no browser tools: it takes no tool server for one session. It said so |
| Gemini | **not tested:** `gemini -p 'say hi'` hangs on this Mac outside fuxx too |
| Claude in a terminal, `fuxx browser` | right |
| Take over and Give back in the middle (Claude) | the strip said each step, the agent waited, then finished right |

**Cost.** The two tools are about 940 tokens in a Claude chat, about 70 with its tool search on (the default). A click answers in 0.17 s, a look
at the page in 2 ms. With a page open and no agent, fuxx uses what master does: 0.37 against 0.36 s of CPU in 30 s, and 0.39 against 0.39.

**Checks.** The gate is green (8 of 8), the suite 4963/4963, the screenshots 567/567 with none that looks different, and both self-tests
(`__browser-probe`, `__pane-browser-probe`) pass, all on the final code. In the test copy, after the review's fixes: a second agent hears its own
console lines; a yes to another question is refused; an `open` held by Take over loads in the tab it waited for; a click `fuxx mcp`'s agent gave
up is never done.

### Review and fixes

One whole-branch review (Opus): 0 Critical, 5 Important, 9 Minor. Fixed: all Important and six Minor, and half of a seventh.

- **Take over didn't stop a step already on its way:** you saw the cursor go to a button, took the page, and it was clicked. Now fuxx looks once
  more right before the act; Stop and typing count too.
- **`fuxx mcp`: a step its agent had given up was still done** once you gave the page back. Now a cancelled one is dropped.
- **Tokens in a page's address** were hidden after a click, but not when the page was opened or read.
- **Gemini's permission card could show something else** than what is run, since all it sends is a title. A script, or an argument named twice,
  shows the whole title.
- **"New in the console" was one count for all agents:** the second one heard "nothing new".
- An agent's yes could land on another question than the one it was told; `open` could load over a tab you had moved to; a taken page could stay
  locked without a strip; a menu opened by the agent's mouse stayed open after Take over; `fill` wrote into disabled fields; a page that ticks all
  the time could push what a click did out of the answer.

**Left as they are** (minor, your call):

- Typing inside a frame of the page (an embedded editor, a payment field) doesn't make an agent wait.
- A 10 MB upload is prepared on the UI thread; the stall wasn't measured.
- An `eval`'s error and the option names of a list come without the line that says they are the page's words.

### What I decided on the way, and what it costs

| Decided | If it is wrong |
|---|---|
| A step stopped on its way is refused, not held: by Give back the page may be another | the agent tries again |
| Going on typing for 20 s refuses the step; the 20 s start again at Give back | the agent tries again |
| A taken page stays yours however long a terminal's agent thinks | it is held until Give back |
| While the page asks something, an agent's `open` and `back` are refused; yours answer No first | none seen |
| Popping a page out answers its open question No | you answer again |
| An agent answers a question only once it was told that very one | a script that answers unasked has to look first |
| An agent's `new-tab` opens beside, and what you see stays | you click it to see it |
| An agent's hover stays open while it clicks inside, and ends at a key, a scroll or Take over | a menu open longer than expected |
| An act waits for the requests it started, 1 s at most | an answer up to 1 s later |
| What an agent types is never in the chat's row | you don't see it there; the page shows it |
| A row and a permission card say the act first, then why; an `eval` its script, an upload its file | longer rows |
| `fuxx browser open` and `read` start with the line that says the words are the page's; `--json` and `eval` don't | a script that reads the text gets one line more |
| A browser call ends within the agent's own time limit; 50 s for `fuxx mcp` and agents fuxx doesn't know | "no answer yet, try again" before Give back |
| A screenshot over 3.6 MB is only named | the agent reads the file |
| A terminal without an agent shows as "Terminal s1" | your own scripts show the strip too |

The rest is only where code sits: every agent's act takes the one path in `fuxx_browser_ui::steps`; the words of an answer are in
`fuxx_browser::answer`, the tools in `fuxx_browser::tools`; `base64` moved to `fuxx-base`; the live checks are in the self-test
`__pane-browser-probe`.

### Your check

On the real Mac, with a build of the branch or of master, and a dev server of yours:

1. Ask Claude in an agent tab to try something on your page. Does the cursor glide well, are its words beside it readable, light and dark?
2. **Take over** in the middle: does it stop at once? Click around, then **Give back**: it goes on.
3. Type in a field of the page while it works: it waits, and your letters are all there.
4. A page with a `confirm()`: click the button yourself. The question is in the strip; try OK, Cancel, ↩ and Esc.
5. The same in a popped-out window: a sheet comes down. **I have only tested this one in code.**
6. Two agents on one page: the strip names the one that acts.
7. Codex, opencode, agy and Gemini, those you use: one small task each.

## Checklist

- [x] Design (2026-12-10)
- [x] Plan
- [x] Your OK on the plan
- [x] Build, review, one fix wave
- [x] Your word to merge and push
- [ ] Your check on the real Mac

## Chores (2026-12-29): the New Tab page

Your words: "kalo cmd + t itu buka page kosong dengan title "New Tab" trus di tengah tengah tampilannya [the + menu] … auto selected aja tuh
current tabnya jadi nanti tinggal di enter". Design: `docs/superpowers/specs/2026-12-29-new-tab-page-design.md`; plan:
[[Chore Plan - New Tab Page]]; mockup: `mockups/new-tab-page.html`.

- **⌘T opens a page** with the + menu's choices, and what ⌘T made before is already chosen. Enter, or ⌘T again, makes it in the page's place.
  Escape clears what you typed, then goes back to the tab you came from.
- **Continue:** up to three things you did last in this project: agent chats that aren't open, and the last web page while "Keep history and
  data" is on.
- **It fits its pane** at every size and never scrolls. The keys reach what there is no room for.
- **The landscape** behind it is drawn in your theme's colours, any theme's; the sun and the moon follow your Mac's clock.
- **What it costs:** a release build, two windows showing the page beside two showing a terminal, none of them in front, 48 s: 1.17 % CPU for the
  page, 1.19 % for the terminal. 100 resizes, each with a new picture: 62 MB after the first 50, 65 MB after the next 50, so old pictures are freed.

### The review, and what was fixed

1. Another app or the Settings window in front no longer closes the page or wipes what you typed. The browser's question box and the New Worktree
   form had the same fault and are fixed with it.
2. Presets changed in Settings are the open page's agents at once, so an icon can't open another agent.
3. An open tab picked after it was closed leaves the page as it is, with the list made again.
4. ⌘D and ⌘N from the page start in the folder, and on the host, you came from.
5. A click opens what you pressed, even if the list changes before you let go.
6. The results stop 24 points above the pane's foot, as designed (it was 14).

### What I decided on the way, and what it costs

| Decided | If it is wrong |
|---|---|
| One page per pane: ⌘T from another tab goes to the open one and chooses that tab's kind | you can't have two |
| A page isn't saved: after a restart it is gone | you press ⌘T |
| A pick that can't open (a chat being deleted, a host that doesn't answer) leaves the page | none seen |
| "This project" is exactly the folder: a chat started in a subfolder isn't in Continue | it is in Settings → Agents → Show sessions |
| A page open in another fuxx window is still offered | a second tab of it |
| The moon is a little dimmer than in the mockup | looks only: brighter, TokyoNight's words fell under the readable contrast |

### Your check

1. ⌘T from a claude tab, a terminal and a browser: is the right one chosen? ⌘T ⌘T is as fast as ⌘T was?
2. The look in your theme, by day and by night, and the plate gliding to what you choose. **I only saw still pictures.**
3. Drag a split narrow and short, and the window's edge: nothing jumps, and the landscape comes back at once.
4. Continue: ↓ Enter on a chat. Is it the one you meant, in the page's place?
5. Type `co` and Enter: codex. An address: it opens.
6. Type something, ⌘Tab to another app and back: it is still there.

- [x] Built and reviewed
- [x] Your word to merge and push: merged, pushed and released in v0.20.0, 2026-12-30
- [ ] Your check on the real Mac

## Chores (2026-12-30): a restored agent tab starts when you open it

You asked whether the agent tabs are active or asleep when fuxx starts. They all started at once, in every workspace. Design:
`docs/superpowers/specs/2026-12-30-restored-tabs-start-when-shown-design.md`.

- **Only the agent tabs on screen start.** Every other one rests: it reads Idle and has no process.
- **It starts when you open it** (0.3 s on screen, so stepping past starts nothing), or when another agent calls it or reads its chat. Its chat
  comes in then.
- **What you write at once waits for the chat**, then goes. The empty tab says "Opening the chat…" meanwhile.
- **Worktrees:** each tab keeps the folders its agent worked in, so a resting tab's worktree stays under **In use** and Clean up… leaves it alone.
- **Measured** with four real Claude tabs in a test copy, after a restart:

| | Before | Now |
|---|---|---|
| Processes | 41 | 11 |
| Memory | 4.26 GB | 1.07 GB |
| An opened tab's chat is there after | (it started with fuxx) | 0.66 to 0.98 s |

### The review, and what was fixed

One review of the whole branch: nothing critical, three findings that mattered and a small one. All four are fixed; the scenes `agent-rest-failed`
and `agent-rest-later` failed first.

1. An agent that couldn't start kept your message waiting for ever, and every later call behind it. Your message is back in the box now, and the
   call is told why.
2. A tab could fall asleep while its chat was still coming, and then never sent what waited.
3. When a start failed, the next call in line was ended with the first one.
4. After its classic view or a Log in, a tab whose chat had never come in lost its history when you wrote. The message waits for the chat then too.

### What I decided on the way, and what it costs

| Decided | If it is wrong |
|---|---|
| Tabs saved by an older fuxx all start once, at the first start after the update | that one start is as heavy as today's |
| A message waits for the chat, not only for the agent | about a second before it goes |
| A resting tab opens before its classic view does | the same second |
| `read_tab` waits 60 s at most, then says the tab is still starting | the agent asks again |

### Your check

1. Quit and open fuxx twice (the first start after the update still starts them all): only what you see starts. Resources shows it.
2. Open a resting tab: is the wait for its chat fine?
3. Write at once in a tab you just opened: the message goes, and the chat above it is there.
4. Worktrees right after a start: the worktree of a resting tab's agent is under **In use**.

- [x] Built and reviewed, on branch `restored-tabs-start-when-shown`
- [x] Your word to merge and push (2026-12-30); released in v0.20.1
- [ ] Your check on the real Mac

## Chores (2026-12-30): the status in the bottom row

You said the window looks ugly with the status bar on, because it doesn't blend. Design:
`docs/superpowers/specs/2026-12-30-status-in-the-bottom-row-design.md`; the mockup you chose from: `mockups/status-bar-place.html`, choice C.

- **One row along the window's bottom**, 36 pt, in the sidebar's colour, with no lines. New Fuxxpace, 🔔 and ⚙ are at its left, the status at its
  right.
- **Sidebar hidden:** the memory and the ports slide to the left end; the rings and Update stay at the right.
- **Usage is a logo in a ring**, with no numbers: grey, yellow from 70%, red from 90%, empty while the first reading comes in. The figures are in
  the popover.
- **A long workspace list fades out** over the row, since no line cuts it off any more.
- **Status Bar off in Settings:** as before.
- Fixed on the way, older than this chore: fuxx had the usage strip 6 pt too far right when it placed the popover and judged a press outside it.

### The review, and what was fixed

One review of the whole branch: nothing critical. Three findings are fixed; a check for each failed first.

1. In a narrow window beside a wide sidebar, Update was cut off first. It is the last to go now.
2. Going to a workspace below the visible ones left its lower edge under the fade.
3. An empty ring couldn't be seen while the usage popover was open.

Left for later: no scene checks where the status stands half way through the sidebar's slide.

### What I decided on the way, and what it costs

| Decided | If it is wrong |
|---|---|
| Update shrinks to its icon when nothing else can give way | in a very narrow window only the box icon says there is an update; its tooltip says the rest |
| With less than about 123 pt beside the sidebar, the gauge and the ports are cut and only Update stays | at the default sidebar that is a window under about 413 pt |
| The row ends 12 pt from the window's edge with rings or Update there, 18 pt with only the ports | 6 pt |

### Your check

1. Sidebar shown, then hidden: does the row look like one piece, and do the memory and the ports slide smoothly? **I only saw still pictures.**
2. The rings: can you tell who is near a limit at a glance? The popover says the figures.
3. New Fuxxpace, 🔔 and each status item: does what it opens sit right above the row?
4. A narrow window, a terminal tab, split panes, a long workspace list.
5. Settings → General → Status Bar off: all as before.

- [x] Built and reviewed
- [x] Your word to merge and push: merged, pushed and released in v0.20.1, 2026-12-30
- [ ] Your check on the real Mac

## Chores (2026-12-30): one tab per local page

You noticed that each time an agent changes a mockup and opens it, it is a new tab. Design:
`docs/superpowers/specs/2026-12-30-one-tab-per-local-page-design.md`.

- **The same file is the same tab**, anywhere in the workspace, whatever follows `?` or `#`. fuxx loads it again there, its stylesheets too, and
  its pill flashes.
- **Your focus stays.** With the page in the agent's own pane, it loads behind the chat and only the pill says so.
- **Unchanged:** web pages, localhost, and the links you click.

### The review, and what was fixed

One review: nothing critical, five findings that mattered and a small one. All are fixed; a check for each failed first.

1. A comment you were writing on the page was lost. The page now waits until your card is closed, kept or sent.
2. Comments you had kept disappeared when the agent added `?v=2`. They belong to the file now.
3. With the page in the terminal's own pane, it came in front and took your keys.
4. The page's pane became the one where your next web links open.
5. A question open on another page (`alert`) held the page up, and it could pull you back after you had gone somewhere else.
6. `/tmp/a.html` and `/private/tmp/a.html` were two tabs. It is one file.

Left for later: a page you took over from an agent (Take over) is still loaded again when an agent opens it.

### Your check

1. Ask an agent to change a mockup and open it, twice: one tab, the new page each time, your focus where it was.
2. Write a comment on it while the agent opens it again: your words stay, and the new page comes once the card is done with.

- [x] Built and reviewed, on branch `one-tab-per-local-page`
- [x] Your word to merge and push: merged and pushed, 2026-12-30; released in v0.21.0
- [ ] Your check on the real Mac

## Chores (2026-12-30): every new tab and workspace starts on the New Tab page, and the project popup

You asked for ⌘N to go the way of ⌘T, a new folder workspace too ("apapun itu yang new tab/workspace, harus lewat sini"), and for a prettier
project popup. Design: `docs/superpowers/specs/2026-12-30-new-workspace-page-design.md`.

- **A new workspace opens on the page:** ⌘N, New Workspace in Folder…, a group's **+** and New SSH Workspace…, each already in its folder or on
  its host. ⇧⌘T is the page too, Terminal chosen, in the workspace's folder.
- **The same key again is Enter:** ⌘N ⌘N from a claude tab is a claude workspace. It was always a terminal.
- **Esc** closes the new workspace and shows the tab you came from.
- **The project popup:** Recent's eight folders fit, the three actions stay in sight under them, one left edge, plain keys, a line of what the keys
  do. With little room only the folders scroll.
- **Unchanged:** agent presets, the + and ⋯ menus' choices, ⌘D and ⇧⌘D, the Welcome card, scripting, a worktree's agent. They already say what to
  open.

### The review, and what was fixed

One review, ten findings, all fixed. For the first eight a check failed without the fix; 9 and 10 have no such proof.

1. An old bug: the folder you went to with ↑/↓ in the popup went dark at the caret's next blink, and ↵ opened the first one.
2. File on a page for another folder looked in the folder you came from.
3. ⌘N from a browser tab beside an SSH terminal wasn't on the host.
4. Picking Browser first on a host forgot that you wanted tmux.
5. Esc while a terminal was opening closed its workspace, and the terminal came up in one of its own. Esc waits now; closed with × or ⌘W, the
   terminal ends.
6. ⌘N while fuxx reopened its sessions gave a page that vanished. It does nothing until they are back.
7. The popup stayed scrolled down after you typed.
8. Quitting with a new workspace in front opened fuxx on another one the next time. It is the one beside it now.
9. The popup went by the window's height, not by the room over its chip.
10. A worktree's folder stood in a group of its own for up to a second.

### What I decided on the way, and what it costs

| Decided | If it is wrong |
|---|---|
| ⇧⌘T is the page as well | a fresh terminal takes two presses, not one |
| A workspace with nothing in it says "New Tab" and "Nothing open yet" in the sidebar | words |
| ⌘D from a browser tab in a host's workspace opens on that host | a split on this Mac there needs the + menu of a local workspace |
| How a host was reached (tmux) is kept for this run only | after a restart a host with no terminal open is reached plainly |

### Your check

1. ⌘N, then ⌘N ⌘N: does it feel right? **I only saw still pictures.**
2. The popup in your theme and your window: ↑/↓ through the folders, wait a second, ↵.
3. A group's **+**, New Workspace in Folder…, and a host of yours (I never connected to one).

- [x] Built and reviewed, on branch `new-workspace-page`
- [x] Your word to merge and push ("kalau udah beres, merge dan push"), 2026-12-30; released in v0.21.0
- [ ] Your check on the real Mac

## Chores (2026-12-30): what fuxx draws over a page

Your two reports: "tooltip, popover, dll, kok munculnya di belakang tab browser ya?" and a divider beside a browser that shows its line but can't be
dragged from the page's side.

**One cause.** A page is a native view above everything fuxx draws, and takes the clicks there. It was only hidden for a list of popups kept by hand;
the usage popover, the agent box's menus and every tooltip weren't on it. A divider's 6 pt strip reaches over the page, which took the press.

**The fix.** Whatever fuxx draws over the panes says where it is, and the page lets go of exactly that area: it isn't drawn there, and the clicks are
fuxx's. The page stays. Nobody lists popups any more: every one goes through `popup::placed`, which tells for it (`over_page` in the UI kit; the
cutting is `webkit/gaps.rs`).

- **Dividers** (between panes, and both sidebars' edges): the page is still seen under the strip and still scrolls; only the press is the divider's.
- **A click in a page** now also closes what closes on a click outside it: the agent box's menus, a dropdown, the outline. The page still gets the click.
- **Unchanged:** the palette, menus with a catcher behind them, and drags still hide the page.

### The review, and what was fixed

One review, seven findings; the last was these notes.

1. My first version gave fuxx every press and scroll in the window while an agent menu was open, so the page lost them. The page keeps both now.
2. With that, the page got no keyboard from the click that closed a menu. Fixed by the same change.
3. A dropdown didn't close on a click in a page. The same change covers it; the check is on an agent menu, not on a dropdown.
4. A name box's error line would have had its corners covered. No check of its own.
5. Older than this: the right sidebar slid behind a page. The page hides while it slides, as for the left one.
6. The self-test didn't look at the picture. I photographed a real page once, with two popups over it: right place, round corners.

### Your check

1. The usage popover and a few tooltips beside a browser tab.
2. Drag the divider beside a page, from the page's side.
3. The pointer over a popup that lies over a link or text: is it an arrow? **WebKit sets it, and it may differ by macOS version; I couldn't check it.**

- [x] Built and reviewed, on branch `popups-over-pages`
- [x] Your word to merge and push ("yes, merge dan push, jangan rilis dulu"), 2026-12-30; released in v0.21.0
- [ ] Your check on the real Mac

## Chores (2026-12-30): the branch popup, redrawn (M11bp)

Built as a chore on your word ("kerjakan sebagai chore aja biar cepet"), so it has no note of its own. Design:
`docs/superpowers/specs/2026-12-30-branch-popup-design.md`; plan: [[M11bp Plan - Branch Popup]] (7 tasks); mockup: `mockups/branch-popup.html`.

- **The look:** two lines a branch (its name; its last commit and how old it is), your own branch in a card on top, one light that glides from row
  to row, a soft edge with a shadow, and a foot that says what the keys do.
- **A new branch:** type a name that isn't there and ↵. ⇥ starts it from the branch you are on instead of the default one. Spaces become `-`.
- **In a worktree:** ⌘↵ on any branch, a new one or one only origin has. You choose the agent or a terminal, and it opens there with the files
  `.worktreeinclude` lists. You can close the popup meanwhile.
- **Who works where:** a row says "Claude working", "Terminal open", "Worktree". ↵ goes to that tab.
- **Your changes are in the way:** the popup lists the files, and offers the branch in a worktree of its own. Yours stay as they are.
- **→ or a right click:** Copy name, Rename, Delete. What can't be done is grey and says why.
- **A branch only goes when the default branch has all of it**, and fuxx looks again right before. Nothing is forced, and nothing is changed on
  origin.

### Seen, on real git

The scene `branch-popup-real` works a real repository: a new branch with an agent, a worktree made while its popup and pane were closed, going to a
branch's tab, a rename, a delete, files in the way, a branch only origin has, and a worktree whose folder was moved.

| | |
|---|---|
| Reading 2,000 branches | 46 ms (44 ms before this) |
| A key in the box with 2,000 branches (debug build) | 7 ms; it was 315 ms until only the rows in view were drawn |
| A worktree in a repository of 50,000 files | 5.8 s, in the background |

**I never worked the real window by hand:** a script can't type in this popup, and your Mac was in use.

### Fixed on the way, in the released app too

A read that brought fewer branches (one deleted in a terminal while the popup was open) could crash fuxx, or leave the light on another branch.

### The review, and what was fixed

One review of the whole branch: one critical finding, two that mattered, and two more I counted as such. All are fixed; a test for each failed first.

1. **Critical:** a repository can have two names for one branch (`git symbolic-ref`, an old name kept after a rename). Deleting the old name deleted
   the branch itself, `main` too. Both stay now. Clean up in the Worktrees tab had the same fault.
2. In a bare repository with worktrees, ↵ on the default branch did nothing. It switches again.
3. A worktree that failed while the popup and the Worktrees tab were closed could go untold. The tab says it when you are back in that project.
4. A branch started with `git switch -c new origin/main` couldn't be renamed; the popup said it was on origin.
5. Scrolling the list past a row you were renaming ended the rename.

Left for later:

- A fetch that ends just as you rename or delete can show the old name, or move the light, until the next read.
- A rename doesn't look again whether an agent started in that branch while you typed the name.

### What I decided on the way, and what it costs

| Decided | If it is wrong |
|---|---|
| A worktree nobody is in asks what to open in it | one more ↵ |
| Only the popup's own pictures were taken, not all of them | a change elsewhere is seen at the next full run |
| A branch that tracks another remote's one of its name can't be renamed either | one more grey item for forks |
| An idle agent tab isn't counted as "running here" before a switch | one line of warning less |
| Rename is allowed while a program outside fuxx has the branch | that program finds its branch under a new name |
| "Create" stands above "Check out from origin" while the first fetch runs | ↵ within that second makes a branch of your own beside a teammate's |
| The new tab takes the keyboard when its worktree is ready | what you type elsewhere just then goes there |

### Your check

1. Open the popup in your theme, dark and light: is it as in the mockup? The light's glide too. **I only saw still pictures.**
2. Type a new name, ⌘↵, choose Claude: a tab in a new worktree, `.env` and all.
3. ↵ on a branch an agent works in: its tab.
4. Change a file, then choose a branch that changes it too: the files, and the way out.
5. → on a branch: Rename, and Delete on one that is all in `main`.

- [x] Built and reviewed, on branch `m11bp-branch-popup`
- [x] Your word to merge and push ("yes, merge dan push, jangan rilis dulu"): merged (`8a9b816e`) and pushed, 2026-12-30; released in v0.21.0

## Chores (2026-12-30): Claude's usage read as data

Your report, with a picture: Claude's session and week showed as raw sentences ("8% used · 30m of 5h · resets …") in the chat box's usage panel and
the status bar's popover, with only the Fable week as a bar.

**The cause.** fuxx read the sentences of `claude -p /usage`. Claude Code 2.1.358 puts how far the window is (`37m of 5h`, `day 3 of 7`) between the
percent and the reset; a sentence fuxx can't read is shown as it is. The Fable line has no such part, so it still read. The status bar's percent was
wrong too: it takes the tightest limit it could read, so it could say 34% with the week at 54%.

**The fix.** Claude Code's `get_usage` request answers with rows (`limits`: kind, percent, reset time, model), documented as `SDKUsageReport` in the
Agent SDK. fuxx asks that, with no turn and no cost, and reads no sentences any more.

**Why not ACP.** It has a draft for this, `quota/status` (in v1's unstable schema). Tried on 2026-12-30: `claude-agent-acp` 0.120.1 answers it with
every limit, but with none before a session is open, and `agy acp` 1.6.6 doesn't know it. The bottom row shows usage with no agent tab open.

- **Resets count down** ("Resets in 4h 23m"), as Antigravity's do; they were Claude's words ("Resets Jan 3, 2027 at 10pm").
- **The other agents** don't have this fault: Antigravity answers with data, Codex tells its windows as data, opencode shows its own stats (cost,
  tokens, sessions), Gemini has none.
- **An older Claude Code** that doesn't know `get_usage` says "Couldn't read usage". There is no way back to the sentences.

### Your check

1. Hover the usage button in a Claude tab, and the usage in the bottom row: three bars, each with "Resets in …".
2. The percent in the bottom row is the highest of the three.

- [x] Built, on branch `fix-claude-usage`
- [x] Your word to merge and push ("yes, commit, merge dan push, jangan rilis dulu"), 2026-12-30; released in v0.21.0
- [ ] Your check on the real Mac

## Chores (2026-12-30): Rewind, Fork and live limits in Native tabs

Your words: "setelah itu kerjain 2 point ini dari master langsung di worktree". Plan, with what was tried first and what was decided:
[[Native Rewind Plan - Rewind, Fork and Live Limits]].

- **Rewind and Fork in a Native Claude tab**, from any of your messages, as in Terminal Agentic: the hover buttons, "Rewind to edit your message" after a
  stop, Esc Esc, Undo. It is ACP's `session/fork` at a place the agent names (a *cursor*), sent as the branch's process opens.
- **Files stay as they are.** The adapter can't undo them for a client, so nothing is asked about them, and the tooltip says it.
- **A message that starts with `/`** (a command, or a path) can't be rewound to: the agent names no place for it.
- **A branch that doesn't open never becomes a new conversation**, however it fails: refused, not logged in, a crash, Force stop. A rewind puts the old
  chat back; a fork's tab says why and tries again on your next send. What you sent goes back in the box, before what you typed since.
- **Limits move while Claude works**, the Fable week too: the agent pushes them (`quota/status_update`) in a turn, when they change. With no turn
  running, the reading every few minutes is still what you see.
- **agy keeps Edit.** `agy acp` 1.6.6 can fork, but only the whole chat: it ignores where. Tried, not guessed. It pushes no limits either.
- **Found by running it against the real Claude**: the first message after a rewind got no place from the agent, so it couldn't be rewound again. Its
  place is where the branch was, so fuxx uses that.
- **Found by the review, fixed, a check each** (most were in Terminal Agentic's Rewind too): the first message rewound in a restored tab, then asleep,
  woke on the whole old conversation; Force stop before a branch opened did the same; Undo after two quick rewinds brought back only half; a refused
  fork kept its agent's update waiting; a refusal wrote over what you were typing; a limit said without its number lost the one known.
- **Left as it is**: a message waiting behind the turn you rewind can reach the old conversation for the milliseconds before its process ends. And, as
  before, a fork closed before it opens isn't kept: there is no conversation to save yet.

### Your check

1. A Native Claude tab, three messages. Hover the second: Rewind. Its text is back in the box, and Claude no longer knows what came after.
2. Send it changed, then rewind that one again. Then Undo.
3. Fork from a message: a new tab, the old one untouched.
4. Watch the bottom row's percent during a long turn.

- [x] Built and reviewed
- [x] Merged to master (`7aeb5e31`) and pushed (your "yes, merge dan push, jangan rilis dulu"); released in v0.21.0
- [ ] Your check on the real Mac

## Chores (2026-12-30): an empty chat isn't resumed

Your report: "Couldn't resume that conversation; this is a new one" in a Claude tab after `cargo run`. The tab had never been written in. fuxx saved the
conversation as soon as the agent opened it, but Claude keeps none until something is said, so each later start failed to resume it and said so.

- **A chat is saved with its tab from your first message on.** Before it, the tab opens as a new chat, with no notice.
- **After `/new` or `/clear`** neither the old chat nor the empty new one is saved, until you write.
- **A conversation that really is gone** is said once, then forgotten, not at every start.
- The rule was there already, for a tab waking up; now everything that starts an agent again, and what is saved, follows it (`AgentTab::resumable`).
- **Tabs saved before this** can show the notice one last time.
- **Not a fault, asked in the same report**: every tab was running after that `cargo run` (2.7 GB). A tab saved by an older fuxx starts once, so that its
  worktree is known (see "a restored agent tab starts when you open it"); the dev build keeps its own list, and met it for the first time.

### Your check

1. Open a Claude tab, write nothing, quit and open fuxx again. Show that tab: no notice.
2. Write in it, quit and open again: the chat is back.

- [x] Built
- [x] Merged to master (`d4040079`) and pushed (your "yes, merge dan push, jangan rilis dulu"); released in v0.21.0
- [ ] Your check on the real Mac
