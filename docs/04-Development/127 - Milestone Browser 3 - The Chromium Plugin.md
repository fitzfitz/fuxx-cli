---
tags: [milestone, browser, plugin]
---

# 127 - Milestone Browser 3 - The Chromium Plugin

**Status:** 🟨 **built, reviewed, merged to master, pushed and released in v0.22.0, 2026-12-31** (your "setuju, merge dan push ke master, lalu buat repo publiknya"). The public repo
[`fuxx-dev/fuxx-chromium`](https://github.com/fuxx-dev/fuxx-chromium) is made, with the plugin's first release, v0.21.0. Your check on the Mac is still open. Design approved 2026-12-10, its "When the download doesn't finish" 2026-12-31; plan approved
2026-12-31 (your "setuju, commit dan mulai Task 1 sampai task akhir").

- Design: `docs/superpowers/specs/2026-12-10-agentic-browser-design.md` (§1, §6, §7)
- Plan: [[Browser3 Plan - The Chromium Plugin]] (7 tasks)
- Before it: [[126 - Milestone Browser 2 - The Agent Drives]]. After it: Arch 4c.

> **Order of release:** the plugin's repo and its first release come **before** a fuxx release with this in it. Otherwise **Enable Chromium**
> finds nothing to install (it says so, and WebKit goes on).

## What it is

A browser tab can be on **Chromium** instead of WebKit. fuxx offers it once: **Enable Chromium** or **Keep WebKit**. It uses the Chrome you have,
running a copy of its own without a window and with its own profile; without one it downloads Chrome for Testing for your chip. What Browser 1 and 2
do (pointing, comments, the agent's tools, Take over) works the same on it, and three things only Chromium can do are added.

## Built

- **The offer, once,** above the page in a browser tab. Later in **Settings → Browser → Engine**, with which Chrome to use and, for a downloaded one,
  **Update**. Settings `browser-engine` and `browser-chromium-app`.
- **The plugin** (`fuxx-chromium`, a kind of plugin new to fuxx: `engine`, [[76 - Milestones 11y-11z - Plugins]]): finds Google Chrome, Chromium, Edge
  or Brave; downloads Chrome for Testing (202 MB) with progress, carries on where it stopped, and says in one line what went wrong. WebKit works
  meanwhile.
- **The page in the tab**: Chrome's picture is drawn by fuxx itself, so popovers lie over it. Mouse, keys, input methods, copy and paste, lists.
- **One request in full**: `fuxx browser network N` (headers and bodies, secrets hidden, 20 KB of each body).
- **Sizes**: `fuxx browser device phone | tablet | 800x600 | off`.
- **Playwright**: `fuxx browser cdp` prints an address a test connects to; its pages open as tabs you can watch.
  How to, and its limits: [[52 - Milestone 10c - Agent Browser]].
- **No open port**: fuxx talks to Chrome through a pipe. The address for tests is on this Mac only, with a secret in it, and only once asked for.
- **Uninstalling** removes its Chrome, profile and logins; tabs move to WebKit when they next go somewhere.

### Seen in a real copy of fuxx

A hidden copy with a home of its own, the plugin installed from its zip through a stand-in for GitHub:

- **Claude (Haiku) and Codex** each did Browser 2's sign-in task on Chrome. Claude did it on Edge too, and both on Chrome for Testing: signed in, answered the page's
  question, found `ERR-4711` in the console.
- **Playwright**: a test signed in, its page and the popup it opened were tabs, and both went when it ended.
- A login over the internet, a page 46,000 px high, and a video with sound (sound was decoded; nobody listened).
- Enable took 3 s with Chrome installed. The whole self-test passes on Chrome; in Task 4 it passed on Edge and Chrome for Testing too.

Real use found four defects, all fixed: a test waiting for a popup waited forever; a request whose body wasn't read was listed as unanswered;
after a restart with an undrawn window agents heard `browser closed`; after an uninstall an open tab could only be saved by its own **Reload**
line, not by its address field, the toolbar or an agent.

### Measured

M5, release build, against master and WebKit:

| | WebKit | Chromium |
|---|---|---|
| One still page: CPU | 0 % | 0.5 % of a core |
| One page: memory beside fuxx's own | about 21 MB | about 250 MB |
| A video playing | not measured: WebKit doesn't play in a window that isn't shown | 5 % for Chrome; drawing 60 pictures a second, all of 1800 × 1400: about 21 % more |
| A video in a hidden tab | held back | 5 %: it plays on |

Click to the picture that shows it: 34 ms (median). Without a browser tab nothing changed: fuxx is up in 88 ms (master: 86), with the same memory. The download
grows by about 175 KB for both chips (the plan's limit: 300 KB). The plugin's zip is 1 MB.

### Review and fixes

One review of the whole branch by a fresh reviewer: nothing critical, four important, twelve minor. I took one minor as important too. All five are
fixed, each with a check that failed first:

- **A Chrome that never starts** left the tab loading for ever. The tab now says **Chromium stopped.** with **Reload**, and what waited is answered.
- **With fuxx minimized or covered** the page's pictures went on being made and read for nobody. They stop, and come back with the window.
- **A web page that knew a test's address** could have used it. Whatever comes from a web page is refused, even with the right secret.
- **Japanese and other input methods** didn't work in a field inside another site's frame (a payment or chat box).
- **An agent's script it had been told failed** could still run on the next page. It no longer does.

Left as they are, all small:

| Left | What you may notice |
|---|---|
| The page's sharpness is fixed when Chrome starts | started on an ordinary screen and moved to a Retina one, it is blurry until the Chromium tabs are closed |
| ⌃⌘Space and ⌃⌘F go to the page | no emoji picker or full screen by key while the page has the keyboard |
| Quitting fuxx while Chrome is being unpacked | up to 395 MB stay until fuxx next starts |
| **Cancel** at the very moment a missing Chrome is looked for | new browser tabs wait until fuxx restarts |
| A page's list isn't kept inside the page | it can be drawn over fuxx's own edge |
| Reading a source map sends that site's cookies | nothing seen |
| The download's address is only checked to be `https://` | nothing seen; Google's list and checksum are used |
| Calls Chrome never answers are remembered | the helper grows very slowly over days |
| After a crash some commands say `browser closed` | an agent reads the wrong reason |
| F-keys are sent under small names; a mouse button let go outside the window | a page's F5 shortcut, or a drag that doesn't end |
| A ninth test at once is dropped silently | that test waits, then fails |

### What I decided on the way, and what it costs

| Decided | If it is wrong |
|---|---|
| Pictures are decoded by the Mac's video hardware | thin coloured text is a little softer |
| Chrome doesn't ask for your keychain's password | fuxx's cookies can be read by whoever can read your files, as with WebKit |
| A hidden Chromium tab goes on running, since agents work in tabs you don't look at | a page that animates forever uses CPU until its tab closes |
| Tabs that keep nothing forget their logins when the last Chromium tab closes (WebKit: when fuxx quits) | you sign in again |
| Another Chrome, or an update, is used once the open Chromium tabs are closed | the change waits |
| A chosen Chrome that is gone isn't replaced by another | one click in Settings |
| Turning the plugin off sets WebKit | you choose Chromium again after turning it on |
| Choosing Chromium in Settings downloads at once when no Chrome is there | 202 MB from one click; the line has Cancel |
| A Chrome too old counts as none | a download for someone who would rather update theirs |
| After a downloaded Chrome is in use, fuxx asks Google once a launch for the newest version | one small request |
| Every ⌘ key fuxx doesn't use goes to the page | a page can take a Mac shortcut |
| A frame of another site has no lists, pointer shapes or clipboard (typing works) | a list in a payment frame opens only by keyboard |
| `phone` changes size and touch, not the browser's name | a site that goes by the name shows its desktop page |
| A secret that is a number, or a list of them, isn't hidden in a body | the agent that asked reads it |
| A test's tabs aren't saved or brought in front; 10 at most | the 11th page runs without a tab |
| With no Chromium tab left, Chrome ends, and a connected test is cut off | open a tab and ask `cdp` again |
| The tab's self-test isn't in a released fuxx (it was 750 KB) | it needs a debug build |

Smaller calls, with the cost where there is one:

- **Pages:** the back/forward cache is off (going back loads again). A link for a new window opens in the same tab, as on WebKit (a form sent to a new window loses what it posts; a test waiting for a popup of a fuxx tab's page waits in vain). A failed address shows Chrome's error page, where WebKit keeps the page before. A page goes nowhere until it has answered once (some ms; Chrome crashed or lost 6 of 15 without it). The browser's name without "Headless" is set per page. "Loading" means a document was asked for. A page is known by a mark of its own, on WebKit too.
- **Drawing and hands:** a change of size restarts the stream. A list is set by its row number, so a site's own wrapper hears no key events. A page larger than its tab is made smaller. Under a strict content policy only loaded scripts are searched for a source file (some pages name none).
- **Getting a Chrome:** the downloaded one is listed last. An older version goes when the newer one starts (about 400 MB twice until then). The download stops when fuxx closes. A version gone from the server starts over with the newest. While a newer one downloads, "Keep WebKit" reads "Cancel" and keeps the Chromium in use. A new tab waits for the look at launch (under a second; at most 20 s if the helper hangs). "Chromium stopped." is said only in the tabs it concerns.
- **For agents and tests:** the list of requests comes from DevTools, the last 200, without images, scripts and styles. A size such as `800x600` is shown at scale 2 without touch. `device` is refused on a test's page.
- **Safety:** the helper gets a socket pair, not a socket file. A test's address refuses anything with an `Origin`; a `Host` check was left out, as a browser always sends `Origin`. One profile serves Chrome, Edge, Brave and Chrome for Testing (an older browser may not start on it; the tab says so).
- **Tests:** the self-test has its own clipboard, so the two lines that use the Mac's are checked by hand only. How a test's page gets its tab was checked in the trial, not by an automatic test.

### Not explained, not tried

- The WebKit self-test failed 2 of 7 runs right after a build (`back_there_it_is_as_it_was_left`, `drag_on_a_canvas_lists_nothing`), then 0 of about 40 on this branch and 0 of about 40 on master. The cause isn't known.
- Not tried: an Intel Mac, Brave, `chrome://` addresses, a long backlog of wheel events.

### Your check

On the real Mac, with fuxx v0.22.0 or newer. Enable fetches the plugin from its public repo.

1. Open a browser tab: is the offer clear, light and dark? Press **Enable Chromium**.
2. A site you know: does it look sharp, scroll smoothly, type well? Try your input method, ⌘C and ⌘V, a list, a video **with sound**.
3. Open the branch popup and ⌘P over the page, and drag a split.
4. Sign in somewhere, quit fuxx, open it again: still signed in?
5. Ask an agent for a small task on the page; **Take over** and **Give back**.
6. `fuxx browser device phone`, then `off`.
7. A Playwright test of yours, with the address from `fuxx browser cdp`.
8. Settings → Plugins: uninstall Chromium. Is the tab back on WebKit at the next address?

## Checklist

- [x] Design, and what happens when the download fails
- [x] Plan
- [x] Your OK on the plan
- [x] Tasks 1–6
- [x] Task 7: review, one fix pass, docs
- [x] Your word: the public repo `fuxx-dev/fuxx-chromium` and its release (v0.21.0, built from `e2a77b9b`)
- [x] Your word to merge and push
- [x] A fuxx release with Browser 3 (v0.22.0, your "ini kita rilis dulu")
- [ ] Your check on the real Mac

## Chores (2027-01-01): smooth usage rings

Released in v0.22.1.

You asked whether the usage rings really look this rough ("memang sekasar ini kah UInya"). They didn't have to.

- **Why:** the filled part was a run of small round dots, and GPUI moves each to whole pixels. On a screen that isn't Retina the line jumped between
  1 and 2 pixels wide.
- **Now** the ring is drawn whole, as an SVG mask in the ring's colour. Still no painted path, so no extra pass over the window.
- **Measured** at the ring's outer edge, the most a pixel differs from a true circle:

| | Before | Now |
|---|---|---|
| 1x screen | 0.65 | 0.11 |
| Retina | 0.56 | 0.09 |

- The `status-bar-usage` scene fails from 0.3 on, at either scale.
- **Not changed:** the logo in the ring is 10 pt, so 10 pixels on a 1x screen; it stays coarse there. The branch graph's lines and a line in the agent
  box are still drawn with dots; how they look on a 1x screen hasn't been checked.
- **Checked:** the gate 8/8; at 2x all 619 affected scenes pass and 994 pictures match their references. At 1x, 612 pass and 7 fail, the same 7 with
  the old ring: `agent-lanes-row`, `agent-lanes-states`, `agent-plan-tab`, `agent-plan-tab-narrow`, `branch-popup-marks`, `branch-popup-new`,
  `over-page-divider`. Why they fail at 1x hasn't been looked into.

**Your check:** the rings at the window's bottom right, on your LG screen.

## Chores (2027-01-01): Antigravity's Auto doesn't ask for fuxx's own tools

Released in v0.22.1.

You saw a Native Antigravity tab in Auto ask before every browser step ("sudah auto tapi masih minta permission").

- **Why:** the tab was in Auto (agy's log: `mode set to auto`). agy's Auto still asks before a server's tool that isn't marked read-only: in that
  session all 8 `browser_do` calls asked, no `browser_look` did. agy offers only Allow and Deny, so each call asked again.
- **Your calls:** nothing written to Antigravity's own settings ("gw ga mau ganggu global antigravity"); Auto never asks ("namanya auto, jadi pasti
  auto ga perlu tanya lagi").
- **Now** fuxx answers Allow itself for its own tools (`browser_do`, `ask_tab`) in a Native Antigravity tab in Auto. The step still shows in the chat.
- **This changes a rule:** fuxx never answered an ask by itself before. It does so only here. An agent in Auto can now click, fill forms and run
  JavaScript in a page you are logged in to, without a card.
- **Still asks:** every other mode; leaving Auto, from the moment you pick another mode; commands and other servers' tools agy asks about itself.
- **AI's call:** `ask_tab` is in it too, as your words were about Auto, not the browser. Other agents' Auto is unchanged.
- **Checked:** 9 new tests (3 seen failing first), the gate 8/8, all 619 affected scenes pass and 994 pictures match. Not tried with a live agy.

**Your check:** a Native Antigravity tab in Auto, asked to open a page and click something: no card. The same in Default: the card.

## Chores (2027-01-02): long options stay in the question card

Released in v0.22.2.

Your report ("tolong fix ini"): an agent's question with options as long as sentences; their words ran on past the card's edge.

- **Why:** an option's words share a row with the "Recommended" tag, and were as wide as the whole sentence. The description under it did wrap.
- **Now** they wrap inside the card, in the docked card too; the tag stays at the right, whole. Every agent's questions use this card.
- **Checked:** a new scene, `agent-tab-question-long-options`: 845 pt of words in a 630 pt card before, inside it on two lines now.
- **Left as it was:** the review and an answered question's list cut a long answer to one line with "…", as designed.

**Your check:** the next question an agent asks you with long options.

## Chores (2027-01-02): the agent's cursor is its mark, and the page is locked while it works

Released in v0.22.2.

Your asks ("bisa redesign ga?", then a loading indicator for what an agent makes of its step, then the lock), approved with "mantap gw suka ini".
Design: `docs/superpowers/specs/2027-01-02-agent-cursor-mark-design.md`; plan: `docs/superpowers/plans/2027-01-02-agent-cursor-mark.md`; mockups:
`mockups/browser-agent-cursor.html`, `mockups/browser-agent-thinking.html`.

- **The cursor** is a dark drop with the agent's own logo, drawn as vectors only. Its words are at most 240 pt wide and three lines, stay inside the page,
  and fade once there was time to read them. A click presses the drop in and sends out a wave.
- **While an agent works in a page** your clicks and keys do nothing there; the wheel still scrolls. A press lights up **Take over**, which frees the page at
  once. This replaces the agent waiting while you type: you take over first.
- **While it thinks about what its step gave** the page dims and a loader is in the middle ("Claude is thinking…"), the cursor stepped back behind it. The
  strip says "is thinking about this page".
- **Only for the browser:** another tool (a command, a file) takes lock, loader and cursor off; its answer, a question to you, or the end of its turn frees
  the page. Every agent in an agent tab has it. An agent in a terminal says less of itself: there the loader ends 10 s after its last step. A script in a
  plain terminal has the cursor only.
- **Checked:** in WebKit and in Chrome, with real clicks, keys and the wheel (`__pane-browser-probe`): a locked page hears nothing, also in another site's
  frame, and the agent's own click, fill and drag still work; the words in all four corners; a page with Trusted Types and no pictures allowed; nothing of it
  in an agent's picture; a new page is kept as the one before was. A new scene, `browser-thinking`.
- **The review** (one fresh reader of the whole change) found five things, each seen failing first and then fixed: going Back in WebKit to a page that was
  left locked; the lock blinking on a line between two steps; a page kept after its subagent was done; keys reaching a frame that had the focus; and, on
  Chromium, 60 pictures of the whole page a second for the light that turns (14 steps a turn there now).
- **Left for later**, all small: with two browser tabs, an answer can reach the one you clicked meanwhile; two calls at once can dim or unlock the page
  early; a slow new page may take a click before it is locked; a frame inside a page's own dialog or component has no shield; a menu that opens on
  `pointerenter` still opens under your mouse; `document.open()`, a Pop Out that fails and ⌘⇧Z.
- **Not seen by anyone yet:** the movement, and the sharpness on your two screens.

**Your check:** ask an agent to open a page and click through it. While it works, click in the page yourself; then Take over. Look at the cursor on the Mac's
screen and on the other one. (What it does outside the browser counts since the last chore below.)

## Chores (2027-01-02): updates at GitHub's limit, and CI on master

Released in v0.22.3.

Your report ("kok pas gw klik check for updates, kena 403?"), then "ya setuju dan update juga CI kita untuk master hanya run test saja, lebih aman".

- **Why:** fuxx asks GitHub without a login, and GitHub takes 60 such questions an hour from one network address, whoever asks them. Yours were used up.
  fuxx itself asks at launch, once a day, and when you do; what used them isn't known.
- **Now** it reads the newest version from the releases page then, which that limit doesn't count. That page gives no checksum, so the offer says **Download from GitHub…**
  and doesn't install it itself; a release already on offer with its checksum stays as it was. With no answer from that page either, the
  sheet says "GitHub's limit for your network is reached. Try again after 12:34."
- **CI:** a push to master runs only the tests, and may write nothing to the repo. A tag still does everything. A release now takes about 10 minutes, as its
  two halves have no fresh cache ([[55 - Releasing]]).
- **Checked:** 6 new tests (the limit's two seen failing first), the gate 8/8, 621 affected scenes, both questions against GitHub itself. Not seen: the real
  app while the limit is reached.

**Your check:** nothing to do now; the next time the limit is reached, Check for Updates says so or offers the download.

## Chores (2027-01-02): the cursor and the loader are there for as long as the page is the agent's

Released in v0.22.3.

Your report ("sekarang cursor cepet banget nge kliknya trus hilang ga nyampe 1 detik ... loader ga pernah muncul") and your new rule: "kalo masih under
control agent, cursor selalu muncul dan juga loadernya jika under control agent dan ada proses (apapun), loadernya muncul". The design changed with it:
`docs/superpowers/specs/2027-01-02-agent-cursor-mark-design.md`, "While the page is the agent's".

- **Why it was gone so fast:** not as designed (30 s, and the loader after 0.4 s). fuxx took any tool outside the browser for the agent having left the page.
  Antigravity reports a command it left running, such as a dev server, as running for the whole turn, so each click ended with "it left". A test even asked for that.
- **Now** it goes by the agent's status (working, waiting for you, done), the one the sidebar shows, and not by single tools. The page is the agent's from its
  first step there until its turn ends (its subagents' work too), it goes to another browser tab, or you take over. All that time its cursor is there, also on
  a new page (where it was on the one before) and when what it pointed to is scrolled away.
- **The loader** is there whenever it works between two steps, on whatever that is, and says "Claude is working…". The strip says "Claude is working".
- **While it waits for you** (a permission, a question) the page is free; its cursor stays.
- **An agent in a terminal** has the same by its terminal's status; a script in a plain terminal has the cursor only, for 30 s.
- **Checked:** the two new scenes `agent-browser-kept` (a server that goes on running, a click, a file, a question, a subagent, the end) and
  `terminal-browser-kept`, each seen failing without what it checks; the probe in WebKit and in Chrome (a new page, scrolled away, hidden, several calls
  at once, taken over on its way).
- **The review** (one fresh reader) found eleven things; ten are fixed, one is left for later. The worst: a page locked for good once its terminal was closed, or when a command ended after
  the agent did; the old page kept after `new-tab`; the cursor scrolled out of sight, and over the loader with several calls at once; an answer that
  reached the other browser tab; a page freed while subagents still worked; a cursor left behind by a Take over at the wrong moment. Two of those were
  on the list of the chore before.
- **Left for later:** an agent in a terminal that prints nothing for 3 s counts as done, and its page is free until its next step.
- **What it costs:** the page is locked for the whole turn, also during ten minutes of other work. Take over is the way in.

**Your check:** ask Antigravity to start the dev server and click through the page. The cursor stays, and the loader is there between the clicks and while
it edits files. Answer a question of its: the page is free meanwhile.

## Chores (2027-01-02): the folder above a terminal's box follows `cd`

Your report: after a `cd` into a subfolder the folder above the prompt still said the one the tab started in.

- **Why:** the `cd` worked; fuxx didn't hear of it. The background service runs the shells, and the app took them to have no process id to ask the folder by;
  fuxx's zsh scripts never said the folder either. So the folder stayed the one the tab started in, above the box, on the sidebar's row, in the
  status bar and in the sessions file.
- **Now** zsh says its folder (OSC 7) at each prompt and each `cd`, also while a command runs (`cd web && npm run dev`), and the three places show it at once.
- **bash, and shells opened before the update:** the folder is asked by the process id the service gives (the one the resources popover already uses): up to
  about 5 s after the `cd`, and only with the status bar on.
- **With it:** a new terminal beside it starts in the folder you are in, and after a restart a terminal reopens there, as both were meant to.
- **Checked:** two tests in a real zsh (odd folder names, a subshell, a shell over ssh) and the new scene `terminal-service-folder` in the real service, each
  seen failing without the fix.

**Your check:** open a new terminal and `cd` into a folder: the label changes at once.
