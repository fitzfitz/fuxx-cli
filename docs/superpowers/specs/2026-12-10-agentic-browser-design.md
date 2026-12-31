# The agentic browser: WebKit built in, Chromium as a plugin (design, 2026-12-10)

Status: written 2026-12-10, a builder check's questions answered the same day ("what is your best picks? and for the
plugin, we can put it inside fuxx-dev/fuxx-chromium"); for your approval. Not in the plan yet: once approved it goes into [[12 - Scope]] and [[40 - Roadmap]]
(see "Where it goes"), and it takes over the two follow-ups Scope already names, **M11as Agent browser** (fuxx's
browser tools in every agent tab) and **M11at Browser testing**.

**Built (2026-12-31):** §1 and §2 (Browser 1); §3, §4, §5 and §7 (Browser 2), with the changes named in §3; §6, and what §1 and §7 say of Chromium (Browser 3, note 127).

## Intent

Your words: "I'm planning to build an agentic browser inside fuxx, a browser … that can easily [be] controlled by the
agent including get target component, comment on it and many more capabilities"; "check out orca, agentastic or
antigravity"; "keep it as plugin, when user enables chromium, it downloads the chromium under our plugin … so we don't
stress out user in the first installation, we keep the app size burden only when user wants it"; "if user says keep
webkit then it continues using webkit but user can enable chromium back in the browser tab in setting"; Playwright
tests should be able to run "on our browser in [a] different tab"; and the plugin download picks "between apple
silicon and intel".

So: fuxx's browser tab becomes a place where **you and the agent work on the same page**. You point at a part of the
page and say what you want; the agent gets everything it needs about that part (where it is in the code, how it looks)
and acts on it; you watch it act. Agents can drive it as easily as the best of Orca, Agentastic and Antigravity. The
app stays small: WebKit (part of macOS) is built in; **Chromium** — full Chrome power, and Playwright tests in a fuxx
tab — is a plugin you turn on when you want it.

## What fuxx has today

The agent browser (M10c, in panes since M11b): a `WKWebView` per browser tab (`browser.rs`, `browser_tab.rs`,
`pane_browser.rs`, `workspace_browser.rs`), page-side scripts with `eN` refs (`browser_js.rs`), and 13 commands
(`fuxx browser open|snapshot|click|fill|press|read|eval|wait|screenshot|url|back|reload|close`, the same 13 as `fuxx mcp`
tools). It is one-way: the agent acts, you watch. Agent tabs don't get these tools (their agents aren't connected to
`fuxx mcp`; `fuxx browser` defaults to a terminal session). Links and programs' own browser opening land in it
(`link_route.rs`, `auto_open.rs`). Pages are inspectable (Safari's Web Inspector attaches).

## What the others do (researched 2026-12-10 from the installed apps and Antigravity's CLI and docs)

- **Orca** (Electron webview, CDP; an `orca` CLI and a skill): about 60 browser commands (snapshot with refs, click,
  fill, type, hover, drag, upload, scroll, tabs and split tabs, console, network capture and request intercept,
  cookies, storage, viewport and device emulation, screenshot with ref labels, PDF), each returning **what the action
  caused** (url/title change, new tabs, popups, downloads, console errors, the changed snapshot lines). **Grab** an
  element (HTML, CSS, a cropped screenshot) and **annotate** it: a comment, an intent (fix / change / question /
  approve), a priority (blocking / important / suggestion), at most 20 per page, sent to the chat or read by the agent;
  the agent gets URL, selector, source file, React component, text, styles, nearby elements, accessibility, HTML.
  Draw on a screenshot. An agent cursor and "An agent is using this page". Secrets in attributes redacted.
- **Agentastic** (Chromium via CEF, or WebKit per tab; a `dev browser` CLI over a local socket): a similar command
  set plus finders (`find role|text|label|testid`), console and JS errors, dialogs, frames. **Design mode**: hover
  highlights, click opens a prompt; the agent gets the request plus the element (formatted snippet, component name,
  source file and line from React's debug info, a stable selector preferring `data-testid`, outerHTML up to 2 KB, page
  URL) and a screenshot of the element. An agent cursor with the agent's name and intent. Agents may only use
  profiles you allow.
- **Antigravity** (an embedded webview with a Playwright-style script tool; a browser subagent; Chrome through Chrome
  DevTools MCP): refs per step, console and network, recordings of what the agent did, comments on selected text and
  on regions of a screenshot, per-site permission, sign-in and payment pages handed to you, page text treated as
  untrusted.

## Goals

1. **You point, the agent knows.** A picker in the browser tab: hover highlights an element, click selects it, you
   write what you want (and an intent: fix / change / question / approve). The agent tab you choose receives it with
   the element's context (below) and a cropped screenshot.
2. **Comments that stay on the page** until sent: several per page, shown as numbered markers, sent together or one by
   one; an agent can also read the unsent ones.
3. **The agent drives easily**: the existing 13 commands plus the ones the others proved useful (below), each action
   answering what it caused.
4. **You see the agent act**: an agent cursor that moves to each element it touches, a highlight of the element, and
   "<agent> is using this page" on the tab while it drives; you can take over at any time.
5. **Every agent can use it**: agent tabs (Claude, Codex, agy, opencode, Gemini) get the browser tools, not only
   terminals (this is M11as).
6. **Chromium when you want it**: a Chromium plugin, offered once, that uses your Chrome or downloads one for your
   chip; Playwright tests can connect to it and run in a fuxx tab (this is M11at).
7. The app stays small: nothing Chromium-sized ships with fuxx.

## Non-goals (for now)

- Recordings or video of what the agent did; drawing on a screenshot; a browser subagent. Each can come later.
- A full browser for everyday browsing (bookmarks, extensions, sync). This is a browser for work with agents.
- Editing the page (a visual editor). Comments go to the agent, which changes the code.
- Windows and Linux.

## Anti-goals (a failure even if it works)

- fuxx's download or install grows for people who never enable Chromium.
- The agent reads your everyday logins: by default neither engine uses your personal browser profile.
- The picker or the agent cursor gets in the way of using the page normally (they are modes you turn on, and the
  cursor never blocks your clicks).
- A page can steer the agent: page text reaches the agent as data, never as instructions fuxx gives it.

## Approaches considered

| | How | For | Against |
|---|---|---|---|
| **A. WebKit, our own injected scripts** | keep `WKWebView`; picker, comments, cursor, console capture and the extra tools as page scripts (as Agentastic's picker does) | no size cost; builds on today's code | no Chrome DevTools: network only for the page's own fetch/XHR, no traces or device emulation; Safari's rendering; Playwright can't attach to it |
| **B. Embed Chromium (CEF)** | ship Chromium in the app (Agentastic, Orca) | full Chrome power, native feel | measured: +321 MB installed (Apple Silicon), +138 MB zipped; universal ≈ +670 MB / +290 MB; every Chromium update is ours |
| **C. Drive an outside Chrome** | Chrome DevTools Protocol to a Chrome you run (Antigravity `/browser`) | full power, 0 MB | not inside fuxx |

**Chosen (your call, through the conversation):** **A built in, plus a Chromium plugin** — C brought inside fuxx: the
plugin runs a Chrome (yours, or one it downloads) **headless** and the tab shows it as a **live stream** of the page
with your input forwarded (Antigravity's streamed viewer is the same idea), so Chromium is inside fuxx at no app size.
The browser features (picker, comments, cursor, agent tools) are written once above an **engine boundary** and work on
both engines.

## The design

### 1. The engine boundary

One browser tab, two engines behind one interface (the builder names it; e.g. an `Engine` trait): navigate, run a page
script and get its JSON back, take a screenshot (whole or a rect), send input (mouse, keys, scroll), observe
(navigation, console, dialogs, downloads, new pages), and draw the page (WebKit: the native view; Chromium: frames).
Everything in goals 1–5 is written against it. The page scripts are the same JavaScript on both engines (the picker,
comments, snapshot with refs, element context, console capture); Chromium adds what only DevTools can give (network
details, device emulation) as optional capabilities a tool can ask for, answering "not on WebKit" otherwise.

Per the architecture rules (note 50): the GPUI-free parts — the page scripts and their parsers, the element-context
model, the command and tool definitions, the DevTools Protocol client (sans-IO) — go into a core crate
(`fuxx-browser`, layer 1); the tab, the overlays and the settings stay in the app until Arch 4's `fuxx-browser-ui`.

### 2. Pointing and comments (goals 1–2)

**Changed 2026-12-28, on your word** ("block -> ask to chat -> langsung ke current active chat agent"; "setuju"). Where the
points below say otherwise, this wins:

- **Two ways to pick, one mode:** a click picks an element, a drag draws a box over any part of the page that is on screen.
  Esc leaves.
- **Ask is the main button** ("Ask Claude ⌘↵", as a file tab's selection has): what you picked goes as a chip into the box of
  the agent tab you used last in the workspace (a new one when there is none), and the keyboard goes there. It is never sent
  by itself: you write your question and press Enter. Several picks can sit in one message. No card, no intent, no agent
  to choose; the button names the agent.
- **Comment is the second button:** the comment card below, for notes kept on the page and sent together.
- **What a box sends:** its cropped screenshot, the page's URL, and the main elements inside it, each with its selector and,
  when found, its component, source file and line. A box over a picture, a chart or a canvas sends the screenshot alone.
- A picture shows whatever is on the page there: the hiding of secrets covers attributes and text, not pixels.

- **Pick mode** (a toolbar button and a shortcut in the browser tab): hover outlines the element under the mouse with
  its tag and size; click selects it; Esc leaves. Alt-click selects the parent.
- **The comment card** opens at the selection: a text box, the intent (fix / change / question / approve; default
  fix), and which agent tab receives it (default: the agent tab in the same workspace you used last; "new agent tab"
  as an option). **Send** sends now; **Add** keeps it on the page as a numbered marker; **Send all** sends every kept
  one as one message. At most 20 kept per page (Orca's limit). Kept comments survive reloads of the same URL while the
  tab lives; navigating to another page keeps them under their page.
- **What the agent receives** (one message per send, Markdown, as Orca and Agentastic do): your words and intent; the
  page URL; a stable selector (prefers `data-testid` / `data-test` / `data-cy`, then `id`, then a short path); the
  component name and **source file and line**, read through the page's **source maps** and matched to a file in the
  workspace's folder (React 19 dev builds no longer carry a file and line on the element; their owner stacks point at
  bundled module URLs, which source maps resolve; Vue and Svelte dev hooks likewise; omitted only when a page has no
  dev info or maps); the element's text (cut to 200 chars), its outerHTML (cut to 2 KB),
  its accessible role and name, a few computed styles (display, position, size, colours, font), its box in the page,
  and a **cropped screenshot** of the element attached as an image. Attribute values that look like secrets (token,
  key, password, csrf…) are redacted.
- The agent can also read unsent comments (`browser comments`), and mark one resolved.

### 3. The agent's tools (goal 3)

**Changed 2026-12-29, on your word** ("setuju, commit dan push, lanjut bangun Browser 2"). Where this section and §5 say otherwise, this wins:

- **Two tools instead of one per command:** `browser_look` reads and changes nothing, `browser_do` acts. About 28 descriptions would sit in every
  chat on every turn. `fuxx browser …` keeps a command each; `fuxx mcp` gets the same two in place of its 14.
- **Every agent tab has them, always,** with one switch to turn them off, in place of "when a browser is open". An agent's tools are fixed when it
  starts, so a browser opened later would have found it without any.
- **A page's questions are shown to you too:** fuxx drops them today, and while one is open nothing else in the page answers.
- Not in it: hearing about downloads (fuxx takes none) and new windows (they open in the same tab).

The existing 13 stay. Added (names follow today's `fuxx browser …` style; the same set as `fuxx mcp` tools):
`hover`, `scroll` (page or element), `select` (an option), `check`/`uncheck`, `upload` (a file), `drag`, `dialog`
(accept / dismiss), `tabs` (list / switch / new / close), `console` (messages and JS errors since the last call),
`network` (requests since the last call: URL, method, status, timing; full headers and bodies on Chromium only),
`find` (by role, text, label, test id), `highlight`, `comments` (read / resolve), and `cursor` (show an intent line).
Every action answers **what it caused**: URL or title change, new tabs, a dialog, downloads, new console errors, and
the snapshot lines that changed (so the agent rarely needs a full snapshot again). Refs stay `eN`, valid until the
next snapshot or navigation; a stale ref says so. `--expect-url` makes an action refuse on the wrong page.

### 4. Seeing the agent act (goal 4)

While an agent drives a tab: an **agent cursor** (the agent's colour and letter, as its badge) glides to each element
it touches, the element is outlined for a moment, and the tab shows "<agent> is using this page" with **Take over**
(the agent's next browser call then waits until you hand it back or it times out). Typing in the page yourself pauses
the agent's input to that page (Orca's "user composing" guard).

### 5. Every agent gets the tools (goal 5)

- **Only the browser tools, on a tool server tied to the agent tab** — not `fuxx mcp` (my call, from the builder
  check: M11bf's approved design, `2026-12-09-agent-tab-calls-design.md`, gives each agent tab its own tool server
  "told which tab it belongs to" and keeps `fuxx mcp`'s 14 session tools away from agents on purpose; this is that same
  server, built here first; M11bf later adds its three tools to it). The server knows its tab (`aN`), so "the calling
  tab's browser" is the browser tab in that agent tab's pane, or one it opens beside it.
- **When (your pick, my proposal):** the tools are given to an agent tab whose workspace has a browser tab open **when
  the agent tab starts**; an agent's tool list is fixed when its session starts (`mcpServers` in `session/new` and
  `session/load`), so a tab started without them gets them at its next start (a new tab, or reopening it). A setting,
  **Browser tools in agent tabs: when a browser is open / always / never**, changes the rule.
- Each agent client is given the server the way it takes one: over ACP in `mcpServers`; Codex, opencode and Gemini where
  their client takes an MCP server.

### 6. The Chromium plugin (goals 6–7)

- **The offer.** The first time any browser tab opens after this ships (however it opened: by you, an agent, a link
  or a program), the tab shows one prompt, once, to everyone: **Enable Chromium** ("a better browser and Playwright
  tests in fuxx") or **Keep WebKit** (my call, from the builder check: the earlier text said "only without Chrome" in one
  place). Keep WebKit is remembered and never asked again. Either way, the browser tab's settings (and Settings →
  Browser) have **Engine: WebKit / Chromium** to change it later. With Chrome installed, Enable needs no download.
- **Enable Chromium** installs the **Chromium plugin** for you, from **`fuxx-dev/fuxx-chromium`** (your call): its
  releases carry the helper program for each chip; the helper's code may be written in this repo and released there (it then shows in Settings → Plugins like any other).
  The plugin's first check is an installed Chrome (Google Chrome, Chromium, Edge or Brave); if none, it downloads
  **Chrome for Testing** into its own plugin folder, with a progress bar in the tab. WebKit keeps working until it is
  ready; new browser tabs then use Chromium (open ones keep their engine until reopened).
- **A Chrome already on your Mac** (asked 2026-12-10): nothing is downloaded. The plugin looks in `/Applications` and
  `~/Applications` for Google Chrome, then Chromium, then Microsoft Edge, then Brave, and uses the first found;
  Settings → Browser lets you pick another found one, or **Chrome for Testing** (download) instead. An installed Chrome
  already runs natively on your Mac, so no chip choice is needed for it. Too old for what fuxx needs (the builder sets
  the minimum): the plugin says so and offers the download. Gone later (uninstalled): the next Chromium tab offers the
  download, with WebKit meanwhile. Either way it runs as its own headless copy with fuxx's profile, beside your
  everyday Chrome, never inside it.
- **The right build for your Mac** (when downloading). The plugin asks macOS for the real hardware (`hw.optional.arm64`, and
  `sysctl.proc_translated` for fuxx running under Rosetta), and downloads `mac-arm64` or `mac-x64` only. Never both.
- **How it runs.** The plugin's helper program starts that Chrome **headless** with its own profile in the plugin's
  folder (never your everyday profile), its DevTools port on localhost only, and **guards the port**: fuxx and the
  Playwright endpoint it hands out reach Chrome through the helper, which passes the DevTools messages through; **fuxx
  speaks the protocol** (the sans-IO client in `fuxx-browser`, §1) (my call, from the builder check); the tab shows the page as a live
  stream (DevTools screencast) and forwards your mouse, keys, scroll and IME input. One Chrome serves all Chromium tabs
  and quits when the last one closes.
- **Playwright.** `fuxx browser cdp` prints the DevTools endpoint of the current Chromium tab's Chrome, so a test can
  `chromium.connectOverCDP(endpoint)` and run in a tab you watch (with your comments and the agent beside it).
  Playwright calls this connection lower fidelity than its own launch; the docs page for this says so.
- **When the download doesn't finish** (added 2026-12-30, your "atur di desain dulu"; approved 2026-12-31, your "setuju, commit dan lanjut").
  One rule: **WebKit keeps working, the tab says why in one line, and nothing broken is ever used.** The line is a bar
  above the page, which stays usable (for you and for agents):

  ```
  Downloading Chromium… 84 of 202 MB  [━━━━━━────────]                       [Cancel]
  Chromium didn't download: the connection was lost at 84 of 202 MB.  [Try again] [Keep WebKit]
  ```

  | What happened | What the bar says | What fuxx does |
  |---|---|---|
  | No internet, or it drops midway | the connection was lost (and how far it got) | keeps the part it has; Try again carries on from there |
  | Google's server refuses or is down | the server answered with an error, and its number | the same |
  | Not enough room (checked before starting, and again before unpacking) | needs about 1 GB free, and how much there is | downloads nothing, or removes the part it has |
  | The disk fills up midway | the disk is full | removes the part it has at once, to give the room back |
  | The file is damaged or won't unpack | the download was damaged | removes it; Try again starts over |
  | It unpacked but Chrome won't start | Chromium couldn't start | removes it; Try again starts over |
  | The plugin itself (from GitHub) didn't download | the plugin's own message, as in Settings → Plugins | nothing is installed |

  - **Slow is not failed.** Plugin downloads stop after 60 seconds today; 202 MB needs about 27 Mbit/s to make that. This
    download has no total limit: it fails only after 30 seconds with nothing arriving.
  - **Ready means it ran.** It unpacks into a scratch folder, Chrome is started once and must answer with its version, and
    only then is it moved into place. Until then no tab uses it.
  - **One download, not one per tab.** It belongs to fuxx: closing the tab doesn't stop it, and every browser tab and
    Settings → Browser show the same progress and the same buttons.
  - **Cancel and Keep WebKit** remove the part it has and set the engine to WebKit.
  - **Quitting fuxx midway** stops it, and the next launch removes the part it has. The next browser tab says Chromium isn't
    downloaded yet, with **Download** and **Keep WebKit**; it never starts again by itself (you may be on a phone's
    connection).
  - **Playwright** meanwhile: `fuxx browser cdp` fails with the same one-line reason.
- **Uninstalling** the plugin removes its Chrome download and profile, and fuxx falls back to WebKit.
- **Logins don't move** between engines (each has its own cookies); the Engine setting says so in a line.
- The plugin system grows for it: today's plugins bring themes, zsh scripts and helper programs; an engine plugin also
  declares that it provides a browser engine and runs a long-lived helper that fuxx talks to (over a private socket,
  the same rules as fuxx's other sockets). Plugin downloads stay capped as today (100 MB); Chrome for Testing is
  fetched by the plugin's own **setup step**, a new manifest entry **for engine plugins only** (my call: no other kind
  of plugin gains a way to run code at install).

### 7. Safety

- Page content is data: snapshot text, comments' page text and console lines reach the agent marked as the page's,
  never as instructions from fuxx.
- Neither engine uses your personal browser profile by default; Chromium's DevTools port listens on localhost only,
  and clients reach it through the helper, which serves fuxx and the Playwright endpoint it hands out.
- A password field's value is never read back to the agent (`fill` can type into it).
- Per-site permissions, blocking sign-in or payment pages, and recordings are left for a later part (non-goals now).

## Constraints

- fuxx's download stays about 32 MB and its install about 86 MB with WebKit only (measured 2026-12-10).
- WebKit: no public DevTools protocol; network details and device emulation are Chromium-only capabilities.
- Chromium figures (measured on this Mac from Agentastic's Chromium 2026-12-10; CEF index for Intel): ~321 MB
  installed / ~138 MB zipped for Apple Silicon, ~10% more for Intel; Chrome for Testing is
  bigger (measured 2026-12-30, version 159): 202 MB to download and 395 MB unpacked for Apple Silicon, 213 / 406 MB for
  Intel. Google's version list gives no checksum for it; its server supports carrying on a partial download.
- New code follows the architecture rules (note 50); GPUI-free parts in a core crate; files ≤ 800 lines; tests beside
  the code; no "ACP" in anything you see.
- macOS only.

## Where it goes

Into Scope as **"The agentic browser"** (replacing M11as and M11at as separate items). On the Roadmap **after the
architecture cleanup ends (after Arch 4b)** (your call, 2026-12-10: "it's okay to work on it late when everything done,
because we would need to build our browser module/feature"): by then today's browser lives in `fuxx-browser-ui`, the
registry and event bus exist (Arch 3), and M11bf's per-tab tool server is built, so nothing here is built into the app
crate only to be moved again. Three milestones, in order:

1. **Browser 1 — Point, box and ask**: the engine boundary (WebKit only behind it), pick mode (a click or a box), Ask to the
   agent tab you used last, comments, the element context with **source maps** for file and line, sending to an agent tab.
2. **Browser 2 — The agent drives**: the added tools with "what it caused", the agent cursor and take-over, agent tabs
   getting the browser tools on M11bf's per-tab server (M11as).
3. **Browser 3 — The Chromium plugin**: the offer, the engine setting, the plugin (`fuxx-dev/fuxx-chromium`; installed
   Chrome or Chrome for Testing per chip), the streamed tab, the DevTools-only capabilities, `fuxx browser cdp` for
   Playwright (M11at).

## Decisions after the builder check (2026-12-10)

- Yours ("what is your best picks?"; then "work on it late when everything done"): all three after Arch 4b; source maps in Browser 1; browser tools in agent tabs when a
  browser is open, with a setting; the plugin in `fuxx-dev/fuxx-chromium`.
- Mine (marked in the text): only the browser tools on M11bf's per-tab server, not `fuxx mcp`; fuxx speaks the DevTools
  protocol and the helper guards the port; the offer shown once to everyone; the setup step for engine plugins only.

## Left to the builder

- Names of types, modules and the engine interface; how frames are drawn in the tab; how input is mapped.
- The exact payload layout and the computed-style list (within §2); the picker's look.
- How each agent client is given the MCP server (§5), within what each supports.
- How the helper and fuxx talk (within "a private socket, fuxx's rules"); the plugin manifest field that marks an
  engine plugin.
