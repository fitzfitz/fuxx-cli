---
tags: [product, scope]
---

# 12 - Scope

The line between what fuxx **is** and **is not**, so a huge project stays finishable.

> [!warning] This reverses the v1 wrapper's scope
> v1 said "if it requires emulating/rendering a terminal, it's out of scope." That was the *wrapper*
> project. fuxx-the-terminal **is** a terminal emulator — terminal emulation is now the core. The old
> boundary lives in [[90-Archive-v1-CLI-Wrapper]] and no longer governs.

## In scope (the product)

- A real terminal: render a full VT screen (via `alacritty_terminal`), run any program, handle input,
  colors, resize.
- **Multiple concurrent sessions** in one window, each a shell/agent on its own PTY.
- A **session sidebar/list** with per-session **status rings** (working / done / waiting).
- **Agent-state detection** (reuse v1's OSC-9 idea, extended to OSC 99 / OSC 777 / BEL, + heuristics)
  to drive the rings. The shell's environment is inherited as-is; stripping it, or documenting an
  agent setting as a workaround, was considered and kept out (2026-10-26).
- **fuxx's own settings file** (added 2026-10-27 on request): `~/.config/fuxx/config`, plain `key = value`
  lines using Ghostty's key names, plus theme files in `~/.config/fuxx/themes` and six built-in themes.
  fuxx does **not** read Ghostty's config.
- **JetBrains Mono bundled as the default font** (M6b, added 2026-10-27 on request), so ligatures work without
  installing anything.
- A **settings window** (M6b, added 2026-10-27 on request): File → Preferences… / cmd-, to pick the theme,
  font, size and ligatures and override colors, saved to fuxx's own settings file and applied live.
- **Session ergonomics** (M7): project groups, rename/reorder, agent presets, session restore.
- **Split panes** (M8, moved into scope 2026-10-27 on request): nested splits, each pane its own session.
- **A scripting API** (M9, added 2026-10-27 on request): a private socket, the `fuxx` command (sessions, status,
  question, answer, wait, events, note and progress) and `fuxx mcp` for agents. See
  [[49 - Milestone 9 - Scripting API]].
- **cmux's extras, built as M10a–M10c** (moved in 2026-10-27 by your go, split three ways after
  [[Input - M10 Feasibility Study]]; they were on the "Out" list until then):
  - **Persistent sessions** (M10a): an opt-in background `fuxx daemon` owns the sessions, so they keep running after
    quit and the window reattaches. See [[50 - Milestone 10a - Persistent Sessions]].
  - **SSH workspaces** (M10b): a session runs your local `ssh` (host picker from `~/.ssh/config`, connection reuse,
    reconnect, optional tmux on the host). A remote fuxx daemon stays out. See [[51 - Milestone 10b - SSH Workspaces]].
  - **The agent browser** (M10c, then inside a pane in M11b): a WebKit page agents drive through `fuxx browser …` and
    MCP tools, in every agent tab since Browser 2. See [[52 - Milestone 10c - Agent Browser]] and
    [[126 - Milestone Browser 2 - The Agent Drives]].
- **The UI/UX uplift, workspaces and pane tabs** (M11 and M11b, added 2026-10-27 and 2026-11-06 on request): the
  integrated titlebar, shaped status marks, light themes with a contrast floor; workspaces in the sidebar, split
  panes each with their own tab bar of terminal and browser tabs, the 🔔 list. See
  [[53 - Milestone 11 - UI-UX Uplift]] and [[54 - Milestone 11b - Workspaces, Pane Tabs and In-Pane Browser]].
- **Native notifications** (M11c, moved here from M12 on 2026-11-06): banners from fuxx itself, a click shows the
  terminal that raised it, `osascript` as the fallback. See [[55 - Milestone 11c - Native Notifications]].
- **A Help menu** (M11d, added 2026-11-07 by you): searchable keyboard shortcuts (⌘/), the command reference,
  notifications status, Report an Issue / Show Logs. See [[56 - Milestone 11d - Help Menu]].
- macOS first (Linux capable via the Rust stack).
- A **tester build** after the MVP (M4b, added 2026-10-26): an unsigned `.app` in a DMG. Signing,
  notarization and Homebrew stay later (M12, M13).
- **Updating itself** (M11e, added 2026-11-08 by you): GitHub Releases built by GitHub Actions on a version tag,
  and an "Update Available" button in the sidebar (in the status bar since M11i) that downloads, swaps and reopens fuxx. No Developer ID needed.
  See [[57 - Milestone 11e - Update Available]].
- **Trying fuxx** (added 2026-11-27 by you, as chores 39–41 under note 93): a one-line install command
  (`curl … | sh`, which skips "Open Anyway"), a short payoff clip at the top of the landing page, and first-run nudges
  on the Welcome card (pick a project folder; how to install an agent that isn't found). Signing (M12) and Homebrew
  (M13) are still the long-term fix. See [[93 - Milestone 11ar - Subagents]].
- **A cursor with style** (M11f, added 2026-11-08 by you): a bar cursor that glides, breathes, follows the agent's
  status colour, with optional trail and sparks; set in Preferences. See [[58 - Milestone 11f - Cursor Style]].
- **A right sidebar and read-only file tabs** (M11g–M11h, added 2026-11-08 by you): Files (tree with git markers),
  Changes (since the last commit, with diffs) and Activity for the focused terminal; files open read-only in pane
  tabs with syntax colours (syntect + two-face), line numbers and change bars. See
  [[59 - Milestones 11g-11h - Right Sidebar and File Tabs]].
- **A modern layout, a command palette, a first-run screen and command blocks** (M11i–M11l, added 2026-11-08 by you,
  "I love all 1-11"): smart names, compact rows, a subtle selection, a richer Files tree, floating panels, terminal
  padding, a status bar and a cleaner tab bar (M11i); a ⌘K palette for actions, workspaces, files and settings (M11j);
  a first-run screen (M11k); Warp-style command blocks (M11l). Each is designed and planned on its own.
  *(M11l as designed 2026-11-09, AI's calls: blocks come from OSC 133 marks sent by fuxx's own zsh integration,
  injected through `ZDOTDIR` without touching your dotfiles; copy and rerun are in; **collapse is out** (alacritty
  can't fold rows), and bash and fish aren't injected. See [[63 - Milestone 11l - Command Blocks]].)*
- **Title bar** (M11m, added 2026-11-09 by you, after M11l; designed and planned 2026-11-09 in [[64 - Milestone 11m - Title Bar]]): with the sidebar open, the sidebar icon sits at the right edge of the sidebar's top band beside the centred title "the Fuxx?" (🔔 and ⚙ stay in the footer); collapsed, the title hides, the workspace name is centred in the top band and 🔔, ⚙ and the sidebar button sit at the far right.
- **Performance** (M11n, added 2026-11-09 by you, after M11m; built 2026-11-10, see [[65 - Milestone 11n - Performance]]): fuxx idles at about 6 % CPU (the cursor's breathing
  glow redraws 20×/s; about 0.9 % with it off) against Ghostty's 0.2 %, and drains plain output about 2.7× slower
  (local benchmark, 2026-11-09). Built 2026-11-10 and measured: idle with the glow breathing about 0.77× before, about 0.9 % after five minutes untouched, `cat` of 100 MiB 1.42× Ghostty's time. The one combined release (M11i–M11n, v0.5.0) was released 2026-11-10; a chores round is planned with you next. Caching the window chrome for a cheaper breath was not in M11n; it is M11p (below, added 2026-11-10).

- **Small changes after v0.5.0** (2026-11-10, by you): no grey line above prompts (note 63, "After release"); in
  a git repo the sidebar row shows its branch and its folder on two lines, no branch line outside one (note 60,
  "After release"); the release build sped up (2026-11-10, by you: "yes we can do both of these"): the Release
  workflow caches cargo's work and builds the Apple Silicon and Intel halves in parallel; it also runs (test and
  build, no publish) on master pushes that touch code, which keeps the cache warm and checks every push (since 2027-01-02, by you: only
  the tests there, "lebih aman").
- **A branch switcher** (M11o, asked for and approved 2026-11-10 by you: "oke setuju, lanjut tulis plan-nya"): a
  modal to switch the git branch of a terminal's folder: local branches with ahead/behind or "local only", origin's
  branches not yet local, a box to type one from origin, a disabled "conflict x file(s)" row where a switch would
  collide, a confirmation every time, a background fetch on open and a Fetch button. fuxx's first action that
  changes a repo; it never stashes, resets, forces or creates a branch from scratch. *(Changed 2026-12-30 by you: it may
  create, rename and delete a branch, and open one in a worktree: "The branch popup, redrawn" below. Never stash, reset or
  force stays.)* See [[66 - Milestone 11o - Branch Switcher]].
- **Chrome caching** (M11p, added 2026-11-10 by you, after M11o: "oke, masukkan ke rencana setelah M11o. selama
  sidebar masih mendapatkan update terkini, saya lanjut"): the window chrome (sidebar, tab bars, status bar, title
  area) is split into cached GPUI views that redraw only when their own data changes, so the breathing cursor stops
  re-rendering them on every frame. Same look and behaviour; **the sidebar and every chrome part must always show
  current information**. Starts with a prototype that measures the saving, then a design with you. Not in it: a new
  renderer, repainting only the cursor on its own layer, or changing the cursor's look. See [[40 - Roadmap]].
- **A premium sidebar** (M11r, asked for 2026-11-10 by you: "make it looks premium" → "love the D and E combined" →
  "cool do it directly here on master"; built **before M11p** on your word): an avatar per workspace with its status as a
  badge, the program's title under the name, an Open button on a waiting row, lettered group headers with the branch,
  borderless cards, a "Jump to a workspace…" button (⌘P) and a "New Fuxxpace" button. Not in it: a filter strip, a
  progress shimmer, reading the screen's last line. See [[69 - Milestone 11r - Premium Sidebar]].
- **Key sounds** (M11s, asked for 2026-11-10 by you: "disetting tambah 1 tab namanya sound…"; "New milestone, next";
  "ok setuju, lanjut kerjakan sound tab"): Settings → Sound lists Enter and Ctrl + C, each with a link (a file or a
  web link, downloaded once and kept) that plays when that key is pressed in a terminal. Not in it: other keys,
  volume, per-agent sounds. See [[70 - Milestone 11s - Key Sounds]].
- **Preview tabs** (M11t, asked for 2026-11-11 by you: "ketika single klik file apakah bisa buka sementara?…";
  "commit, push dan deploy release dulu, lalu kerjakan"): a single click in Files or Changes opens a file in the
  pane's one italic preview tab, replaced by the next single click; a double click opens it for good. Not in it:
  previews of terminals or pages, a setting. See [[71 - Milestone 11t - Preview Tabs]].
- **Restore where you were** (M11u, asked for 2026-11-11 by you: "can you check did our save session working?…";
  "ya, kerjakan dua-duanya"): each terminal's current folder and its running agent (one of your presets) are saved
  and come back on reopen; a test build keeps its own sessions file. Not in it: re-running other commands,
  scrollback. See [[72 - Milestone 11u - Restore Where You Were]].
- **A branch bar in Changes** (M11v, asked for 2026-11-11 by you: "remove it from sidebar, add it to changes tab,
  we update everything on a new milestone"; mockups B → B3; "ok B3 is good, write the milestone and plan and
  directly implement it"): the branch leaves the sidebar's group header; the Changes tab's header is one line and a
  bar at its bottom shows the branch (a click opens the branch switcher), where it stands against origin, and icon
  buttons (Fetch, and Pull, Push or Publish when there's something to do) with tooltips above them. Pull is
  fast-forward only; nothing is ever forced, merged, rebased or stashed. Not in it: merge, rebase, stash, force,
  commit, other remotes, a fetch timer. See [[73 - Milestone 11v - Branch Bar]].
  *Part 2 (2026-11-11, by you: "group this by staged and changes … revert and add … include it in M11v" → "C with
  R1, go ahead"):* the list in STAGED and CHANGES groups with check circles to stage and unstage, `N of M staged`
  with a bar, and ↺ to revert (a new file: delete) behind a confirmation every time. Not in it: committing,
  hunks, stash, a staged-only diff. *(Committing moved into scope 2026-11-22 by you — M11aq below.)* *Part 3 (by you, "Part of M11v"):* Settings → General → **Status Bar** On/Off.
- **A Graph in Changes** (M11w, asked for 2026-11-12 by you: "add more accordion below changes called "Graph"" →
  "I want something like this like in cursor/IDE" → "commit and push, then start M11w"): the commit history with
  coloured lanes, branch pills, a hover card (author, date, message, files changed, hash, Open on GitHub) and header
  actions (Auto / All / Current, go to HEAD, fetch, pull, push, refresh). No new library. Not in it: checkout, revert,
  cherry-pick or reset from the graph, search, a commit's diff in a tab. See [[74 - Milestone 11w - Graph]].
- **Preferences as a panel** (M11x, asked for 2026-11-12 by you: "redesign the "Preference" window … tabs (sidebar),
  category, fields, labels, window style" → "a panel over the terminal like the screenshot"; plus "a new sound field for
  notification … this is oot but its small" → "only with a banner"): Preferences opens as a rounded panel over the
  dimmed fuxx window (no window of its own), each section a page of grouped cards; the same settings plus **Banner
  sound**, played only when fuxx shows a banner. No new library. Not in it: a search field, projects or account parts,
  other new settings. Part 2 (your ask mid-build: "beside File | Diff … add 1 more toggle called Wrap"): a Wrap button
  in a file tab's bar that wraps long lines at the tab's width. See [[75 - Milestone 11x - Preferences Panel]].
- **Say which command finished** (M11q, asked for 2026-11-10 by you, after M11p: "ok, brainstorm it, after M11p";
  design waiting for your review): while a command started at the prompt runs, the pane is named after it; when it
  ends, the banner, the 🔔 list and Activity say which command and how it ended, from the shell's OSC 133 marks.
  Only a short form (program and one subcommand) is ever shown outside the terminal. Not in it: a new Failed status,
  changing the silence guess, bash or fish integration. See [[68 - Milestone 11q - Which Command Finished]].
- **Plugins** (M11y–M11z, moved into scope 2026-11-12 by you: "yes, plugins in scope, start the design"; design
  approved 2026-11-13: "before M11p, approved, update the docs"): paste a public GitHub repo link in Settings →
  Plugins to install, one button to uninstall, and uninstall removes it completely. Every plugin is a folder with a
  `fuxx-plugin.conf` (plain `key = value`). This round: **theme plugins** (M11y, data only) and **helper-program
  plugins** (M11z, a program plus a zsh hook loaded after your `.zshrc`; fuxx-completes is the first). Not in it:
  plugins that show screens (sidebar widgets, panels, plugin tabs), fuxx drawing fuxx-completes' menu, private
  repos, automatic updates, a store, sandboxing, bash and fish hooks. See [[76 - Milestones 11y-11z - Plugins]].
- **Agent tabs and chat-style shell tabs** (M11aa–M11ab, added 2026-11-13 by you, **after M11z and after M11p**: "M11aa
  maybe? you tell me best"; designed with you in a browser-mockup brainstorm, you chose direction C, then C1: shell and
  agent are separate conversations, one kind per tab): **M11aa — Agent tabs and providers** (Part 1): picking
  **claude** (or **agy**) from the preset menu opens a workspace with a shell tab and an **agent tab** side by side;
  fuxx starts the agent itself in its machine-readable mode and draws replies, tool calls, diffs and permission
  prompts as a chat with buttons, each agent's wiring in its own provider file (`src/providers/`; Claude Code and
  Antigravity first). Typing `claude` in a shell stays the classic TUI. **M11ab — Chat-style shell tabs** (Part 2):
  each command reads like a message with its output underneath; designed on its own (like M11l) and approved
  2026-11-20 ([[88 - Milestone 11ab - Chat-Style Shell Tabs]]), built before M11ad and M11am (your order). Not in them: one mixed shell-and-agent timeline, agents on remote hosts, other providers than the first
  two. See [[Proposal - Chat View and Agent Tabs]] and [[M11aa Plan - Agent Tabs]].
- **Background agents** (M11ad, added 2026-11-16 by you, **right after M11aa**; design first, not planned): agent
  tabs follow the **Keep running after quit** setting — the M10a background service hosts agent processes, the tab
  reattaches on relaunch, and permission prompts can wait while fuxx is closed. Until then (M11aa) an agent is a
  child of the app: quitting fuxx stops it and its conversation resumes with `--resume` on the next launch. See
  [[M11aa Plan - Agent Tabs]].
- **File tab polish** (M11ac, added 2026-11-13 by you: "active file doesn't reflect/active on the file tab. If it's
  .md file, add 1 toggle button like wrap called "Preview" so that the showing .md file is an md reader with rich
  format"; your choices: "New M11ac, in parallel", "Highlight + reveal"): the Files panel follows the focused pane's
  file tab (its row selected, its folders opened, scrolled into view), and a Markdown file tab gets a **Preview**
  toggle beside Wrap that shows it rendered, read-only (remembered per tab). **Part 2** (added 2026-11-13 by you:
  "put/add it in M11ac as an additional milestone"): ```` ```mermaid ```` blocks drawn as diagrams, offline, by a
  bundled mermaid.js in fuxx's own WebKit. Not in it: editing, math, HTML in Markdown, a side-by-side
  source-and-preview, syntax colours in the Preview's code blocks, clickable or interactive diagrams. See
  [[78 - Milestone 11ac - File Tab Polish]].
- **File tab chores** (M11ae, added 2026-11-16 by you: "let's fix file preview. right now no scrollbar…"; chosen: "B with overlay scrollbar"): a file tab's bar becomes a two-line title (name and git change count; folders, type, lines, when edited) with one File | Diff | Preview switch and icon buttons; an overlay scrollbar in File, Diff and Preview; drag-select past the text's edge scrolls. Not in it: editing, a minimap, scrollbars elsewhere, clickable path segments. See [[80 - Milestone 11ae - File Tab Chores]].
- **File view upgrades** (M11af–M11ai, added 2026-11-16 by you: "can we make the UI great on the file preview?" → "everything", near-future ideas "1 and 3"): live changes with who wrote them, asking the agent from selected code, a richer code view (current line, sticky scope, folding, review-style diffs) and a richer Markdown reader (centred column, outline, callouts, coloured code). Still a read-only viewer: no editing, no language servers. See [[Proposal - File View Upgrades]].
- **Commit from the Git tab** (M11aq, added 2026-11-22 by you: "let's do this", after the Lead UI/UX Designer's
  suggestions for the Git tab): a message field above the branch bar, ⌘↵ / ✓N to commit the staged files, a failed
  hook's output kept, the draft per repo for the run; ✦ has the workspace's agent write the message from the staged
  diff (never commits on its own). Never amend, force, `--no-verify`, or commit during a merge or rebase; no undo
  (that needs `reset`). Not in it: hunks, stash, PR status, conflicts, "who changed it". See
  [[92 - Milestone 11aq - Commit]].
- **Subagents** (M11ar, added 2026-11-22 by you: "I want the full power of both claude and agy", "go with A"): see
  each Claude and agy subagent, switch the chat view to one (pills) and follow it live, stop one where the agent
  allows; one shared model, a translator per agent. Not in it: typing to a subagent, agy swarms.
  *(Changed 2026-11-24 by the chores after it: a message to a running Claude subagent goes through Main, which
  passes it on; see "Agent tab chores" below.)* Next, each its own
  decision: **M11as Agent browser** (fuxx's browser tools in every agent tab) and **M11at Browser testing** (both
  folded into "The agentic browser" below, 2026-12-10). See
  [[93 - Milestone 11ar - Subagents]].
- **Declared plugin settings** (M11au, added 2026-11-22 by you, approving fuxx-completes' suggestion-list design
  §4.4 and §6, "built in a worktree by an agent"): a plugin's `fuxx-plugin.conf` may declare settings
  (`setting.<name> = <bool|number> <default> <label>`); Settings → Plugins shows a switch or a number field for each,
  keeps your values in fuxx's own settings file, and exports only the ones you changed as
  `FUXX_PLUGIN_SETTING_<NAME>` while the plugin's zsh scripts load. New tabs only (no live reload). Uninstalling
  removes the values. This changes note 76's "Not in it: plugin settings pages inside Preferences" for declared
  settings only. Not in it: text, choice or range settings, live reload, settings for theme-only plugins' themes, a
  page of its own per plugin. See [[94 - Milestone 11au - Plugin Settings]].

- **The agent box, UI Uplift 3 and live usage** (M11ak, M11al and M11ap, added 2026-11-17 and 2026-11-21 by you):
  the agent tab's box (folder and branch chips, folder picker, model with effort, mode chip, attach, `/` and `@`
  menus); the terminal and right panel as one floating card with roomier sidebar rows; Claude's and Antigravity's
  usage live in a status bar strip with a popover. See [[83 - Milestone 11ak - Agent Box]],
  [[84 - Milestone 11al - UI Uplift 3]] and [[91 - Milestone 11ap - Live Usage]].
- **Agent tab chores after M11ar** (2026-11-23 and 2026-11-24, each on your words; released in v0.13.0 and v0.13.1):
  new agent tabs in Auto, ⇧Tab through the modes, the pane bar's + menu and ⌘T's New Tab page (a tab like the last one until the chore of 2026-12-29; since 2026-12-30 ⌘N, a folder and a host open it too); prompt history
  (↑/↓) and Claude's prompt suggestions; the latest-prompt strip; split buttons in place of the ⋯ menu; one selection
  blue; one right-click menu (terminal, file tab, Files tree, chat and box); links and a program's own browser
  openings landing where "Open links in" says (a split on the right by default); files as pills in the box; Rewind
  and Fork (Claude, in Native too since 2026-12-30, your "kerjain 2 point ini"; Edit for agy); taking back a queued message; the agent's questions as a card (agy's answered by
  an ordinary message); subagent lanes that resume, a relay to a running subagent via Main, a closing bar, robot rows
  and "Orchestrating…"; and the agent activity view (file tracks per busy step, honest check outcomes, the turn
  ledger). Each is written up, with what it leaves out, in [[93 - Milestone 11ar - Subagents]] ("Chores after M11ar").

- **ACP client** (M11av, brought forward 2026-12-02 by you: "Let's do ACP integration … without touch the current
  claude/antigravity", "our current claude and agy will use ACP", "go with A", "full client", "ACP plus extras"): one
  generic ACP client (`crates/fuxx-acp`) so Claude (through `claude-agent-acp`) and agy (`agy acp`) can run over ACP
  **side by side** with today's stream-json paths, chosen by one setting since 2026-12-04 (`agent-protocol = terminal |
  acp`, default `terminal`; v0.13.17 chose per agent with `agent-protocol.<agent>`); a
  parity checklist per agent, and ACP becomes an agent's default only on your approval. Not in it: removing the
  stream-json paths, Codex / Gemini / opencode (next round), ACP agents in the background service or on remote hosts,
  fuxx serving as an ACP agent. See [[95 - Milestone 11av - ACP Client]].

- **More agents** (M11ax, your words 2026-12-04: "can you setup also for codex and opencode and any others", "yes,
  use codex app-server"): **Codex** (through its own `codex app-server`), **opencode** and **Gemini CLI** as agent
  tabs on the Native side only (shown as "Native", never by the protocol's name), and any agent that speaks the
  protocol, added with `custom-agent = name: command`. Not in it: subagent lanes for the three (none recorded), a
  Terminal Agentic side for them (their CLIs run in a terminal instead). See [[96 - Milestone 11ax - More Agents]].

- **Accounts and API keys** (M11aw, added 2026-12-03 by you: "yes, add it to the plan and design it"; built
  2026-12-04): several logins per agent (Claude, Codex, opencode, Gemini; agy keeps your own), each in its own folder
  under `~/.config/fuxx/accounts/`, one active per agent; each agent's own sign-in runs in a terminal tab. fuxx stores
  no keys or passwords (the one exception since M11bh: your Flying fuxx bot's token, in the Keychain) and never touches your own login. Not in it: copying your settings into an added account,
  fuxx keeping API keys. See [[97 - Milestone 11aw - Accounts]].

- **Temp files** (chore after M11aw, 2026-12-05, your words: "keep everything traceable in fuxx folder so all user
  doesnt have to go tmp or root claude or root agent folder"): each local terminal tab and agent tab gets its own
  temp folder under `~/Library/Caches/fuxx/tmp` through `TMPDIR`; Settings → General shows their size, opens the
  folder and cleans closed tabs' folders, and deletes them on its own after a set time (7 days unless you change it).
  Not in it: SSH tabs, agents' own folders (`~/.claude` and the like), files in your project, and paths a tool
  writes to `/tmp` by name or through `mktemp -t` (macOS's ignores `TMPDIR`). See [[97 - Milestone 11aw - Accounts]].

- **Shared commands** (M11ay, your words 2026-12-07: "same behavior across all agents, like orca's shared layer", "one
  milestone on all of them"): `/model`, `/effort`, `/usage`, `/plan`, `/mode`, `/new`, `/clear` and `/compact` run by
  fuxx the same way in every agent tab (each shown only where the agent can do it), above each agent's own commands;
  skills for every agent that has them; `@` files sent as real file references where the agent takes one. Not in it:
  an MCP panel (`/mcp`), switching to the agent's own terminal screen for its full-screen commands, a key to force
  the agent's own version of a clashing command. See [[98 - Milestone 11ay - Shared Commands]].

- **Agent sessions fuxx started** (M11az, your words 2026-12-07: "so user can trace and delete everything fuxx did in
  one place", "C is cool", "not fuxx's, go with your pick" → "approved"): fuxx records each session its agent
  tabs start (Claude, Codex, Gemini; opencode only through its own delete command); Settings → Agents lists them per
  agent and project, with their size, Resume, Delete for the ones you tick, Clean, and "Delete fuxx's sessions after:
  Off / 30 / 90 days" (Off by default). A session from your own setup resumed in fuxx stays yours (only a tick deletes
  it). Not in it: a separate fuxx home per agent, sessions from before it ships, Claude typed into a plain terminal,
  the agents' shared files (Claude's prompt history, Codex's databases), agy and custom agents. Design
  `docs/superpowers/specs/2026-12-07-agent-sessions-design.md`. **The right sidebar's Agents panel** (chore after
  M11bh, your words 2026-12-19: "icon agents … list session2 sebelumnya … project / all", "pilih A", "pastiin bisa
  manage session juga ya di sana"): while an agent tab fuxx records is followed, a fourth tab lists the same record
  for that agent — Project (its folder) or All (each project a fold) — with Resume, tick and Delete, Clean, and a
  right-click Resume / Delete…. Not in it: the agents' own session folders (sessions made outside fuxx), the
  keep-for setting (Settings only). Design `docs/superpowers/specs/2026-12-19-agent-sessions-sidebar-design.md`.

- **Idle agent tabs** (M11ba, your words 2026-12-07: "worried a quiet tab spends my AI usage", "when the agent done
  work on stuff, I want it to be idle", "go with 5 minutes" → "approved"): once a turn ends, a model, effort or mode
  pick is held until your next message, and after 5 quiet minutes (nothing running: no turn, nothing waiting for you,
  no subagent, tool, background shell or process the agent started) fuxx ends the agent's process; the tab reads Idle
  and your next message starts it again on the same conversation with the held picks. Every agent tab, Terminal
  Agentic and Native. **10 minutes since M11bl** (your "naikin jadi 10 menit", 2026-12-28). Not in it: terminals, a
  setting for the minutes, scripts sending to agent tabs, changes during
  a turn. Design `docs/superpowers/specs/2026-12-07-idle-agent-tabs-design.md`.

- **Resource manager** (M11bb, your words 2026-12-08: "the left side of it is rather useless as we already have
  those information directly on chatbox"; "maybe a resource manager we see what fuxx running how many memory it used
  and we can breakdown of it? it will show a popover when clicked the icon?"; "yes we put this into next milestone"):
  the status bar's left side (the followed terminal's status word, branch and folder, all shown elsewhere) gives way
  to an icon with fuxx's total memory and CPU (the app and everything running under it); a click opens a popover
  breaking it down by workspace, tab and process (an agent, its MCP servers, the commands and background jobs it
  started; a terminal's shell and its programs), largest first, a tab's row going to that tab, with each row's energy
  impact (macOS's own figure; your "love all these ideas!", 2026-12-08). Read only while seen, like the ports. The
  ports and the update pill stay on the right. Settled in its design (2026-12-24, your "pilih best
  recommendations"): the popover's one action is **Sleep** for a finished agent tab M11ba would let sleep; it never
  stops or kills a process (the Port manager's "stop" is M11bc's). Web pages' WebKit processes aren't counted.

- **Port manager** (M11bc, your words 2026-12-08: "love all these ideas!"): every port listening under fuxx, across
  all workspaces (the followed terminal's chips went with it), each with the process and tab that holds it, an
  open and a stop. Settled (M11bc): TCP only, only processes under fuxx (not an SSH host's, not one that left fuxx's
  tree); one row per port; no Stop on fuxx, its service, a tab's shell or agent, or an agent's own helpers; Stop is
  Ctrl-C or `SIGTERM`, `SIGKILL` only as Force Stop, a second click 5 s later; every signal only to the process the
  row showed. Details at its design.

- **Network monitor** (M11bd, same words): per agent, the hosts it is connected to now, how many connections and how
  much it has sent (agents open connections even while quiet: M11ba's Task 0). Shows only; details at its design.
  Settled (M11bd, your "lu yang pilih aja"): a second view in the resources popover; TCP only, this Mac's processes
  only, loopback (a local proxy) not counted; totals are what fuxx saw from its first read while its window was
  shown (a lower bound); hosts by their reverse name when they have one; nothing blocked or stopped.

- **Disk footprint** (M11be, same words): what fuxx and its agents keep on disk (agent sessions, logs, caches,
  worktrees), per agent and project, with Clean; M11az's session cleanup seen from the storage side. Details at its
  design.
  Settled (M11be, your "lu yang pilih aja"): a Settings → Storage page (the Temp files group moved there); space on
  disk, links not followed, nothing counted twice; measured off the UI thread when the page is first shown, kept for
  the run, "Measure again"; Clean only on what fuxx made and remakes (temp folders, downloaded updates) and the
  sessions fuxx started (through M11az's list); an agent's own data and worktrees are shown with Show in Finder, never
  deleted by fuxx (worktrees: except from the Worktrees tab, on your click, by its rules, since 2026-12-28).

- **Agent updates and new models** (M11bk, your words 2026-12-26: "trigger update acpnya claude/agy/codex/opencode di
  setting - agent kita", "auto update", "banner tampilan kalo ada model baru"; "boleh, sebelum Arch 3d, auto-update nyala
  dari awal"): Settings → Agents shows the version of Claude's adapter, Codex, OpenCode and agy, and updates each where it
  is installed, by itself unless turned off (agy updates itself), never while one of its tabs works; a banner in the agent's tab when it
  offers a new model. Not in it: installing an agent you don't have, the `claude` program itself, Gemini, choosing
  an older version. Design `docs/superpowers/specs/2026-12-26-agent-updates-design.md`.

- **Agent tabs calling each other** (M11bf, your words 2026-12-09: "on 1 agent tab, I can call another agent tab to
  communicate, dont care wether it's opencode, codex, claude, agy, gemini"; "both, agent calls it but I can also @
  it"; "it can do work too"; "after M11bb–be, approved"): every agent tab gets a short handle (named from your first
  message's first 3 words, renamable), `@tab:<handle>` pills in the agent box, and fuxx's own tool server with three
  tools (list, ask, read another open agent tab). The caller's mode gates its calls; the called tab keeps its own mode;
  no chains, no circles, at most 10 asks a turn; Stop works both ways. Not in it: terminal sessions, opening a tab to
  call, `fuxx tab …` commands for scripts (M11ba's "scripts sending to agent tabs" stays out), the agent naming its own
  tab. Design `docs/superpowers/specs/2026-12-09-agent-tab-calls-design.md`. Built 2026-12-27 (note 118); an agy Terminal
  Agentic tab can be asked and read but can't ask, since agy takes no tool server for one session there.
- **Background work you can see** (M11bl, after Arch 4b and before Browser 1; your words 2026-12-28: "some of the
  processes are idle but they still cost memory"; "kalau pun ada git monitor atau background process yang lagi running, di
  fuxx gw ga ketahuan"; "buka detailnya di popover aja"; "naikin jadi 10 menit"; "setuju"): Claude's own git monitor no
  longer keeps a quiet tab awake, and a tab sleeps after 10 quiet minutes; the shells list follows Claude's own list of
  what runs; what a turn left running is listed under "Also running"; the sidebar says `2 running` for a finished tab
  with work still going; a click on a shell opens its last 10 lines in the popover. Not in it: ending anything for being
  old, closing idle terminals, an output tab, input to a running shell, stopping a leftover process, new signals from
  other agents. Design `docs/superpowers/specs/2026-12-28-background-work-design.md`. Built 2026-12-28 (note 121); a command
  detached with `nohup … &` leaves the agent for good, so it is neither listed nor counted.

- **The Worktrees tab** (M11bm, then M11bn, both after Browser 1; your words 2026-12-28: "nambah tab baru lagi khusus untuk
  worktree yang dibuat di project yang lagi dibuka"; "khusus untuk project git aja"; "bisa dibuat accordion untuk 'in use'
  dan 'not in use'"; "setuju"): a tab in the right sidebar, there only in a git project on this Mac, lists the project's
  working folders in two sections that fold: which agent works in each, and what it holds that the default branch doesn't.
  **M11bm** see, go to, delete, Clean up; a worktree's tabs stay in their project's sidebar group. fuxx deletes a worktree only
  on your click and never by force: files not committed, a tab or live lock there, or commits nothing else holds block it, and
  a branch goes only when the default branch has all of it. **M11bn** makes one (in `.fuxx/worktrees/`) and starts an agent in
  it, copying what `.worktreeinclude` lists. Not in it: merging, rebasing or pull requests from the tab, setup commands,
  ports per worktree, worktrees over SSH, moving or renaming one, Files and Changes following an agent that moves by itself.
  Design `docs/superpowers/specs/2026-12-28-worktrees-tab-design.md`. M11bm built 2026-12-29 (note 123): a worktree
  with another one inside it, or with a rebase or merge half done, stays too. M11bn built 2026-12-29 (note 124). Since
  2026-12-29 an agent that works in a worktree by `cd` counts as there too (note 125 "Chores").

- **The branch popup, redrawn** (M11bp, after Browser 2, before Browser 3; your words 2026-12-30: "redesign popup branch dong, bikin jadi
  sangat cantik"; "bisa ga lu nambain more experiences? kaya gw bisa nambah branch, worktree atau apalah"; "setuju, masukin semua
  paket yang lu saranin ke mockup"; "lanjut, ubah Scope dan tulis desainnya"): the branch switcher with two-line rows and a calmer look,
  and five things more: create a branch by typing its name, open one in a worktree, see who works in which and go there, a way out when
  your changes are in the way, and a menu to copy, rename or delete. A branch is deleted only on your click and only when the default
  branch has all of it; only one that isn't on origin is renamed. Never forced, never on origin. Not in it: merge, rebase, stash, reset,
  pull and push from the popup, pull requests and CI, cleaning up many at once, pinning, SSH, other remotes; the other popups keep
  their look. Design `docs/superpowers/specs/2026-12-30-branch-popup-design.md`, approved 2026-12-30. Built 2026-12-30 (note 126 "Chores"): a
  branch with two names (`git symbolic-ref`) is neither renamed nor deleted.

- **Resources, Ports and Network, redrawn** (M11bo, after M11bn; your words 2026-12-29: "how can I know it from the popup? …
  make it more beautiful and informative"; "drop Energy"; "ports ini di taruh di kiri aja"; "ga hilang muncul, kalau 0 ya 0";
  "layout Network di percantik"; "oke mantap kunci"): the same three readings, drawn as one design. Resources counts in cells, a
  cell being one core or some GB, with 100% the whole Mac and other apps in grey; its programs are grouped and named. The Ports
  item moves to the left of the status bar and never goes away. Network shows the last two minutes, and names Anthropic's
  published addresses. Titles fold, and quiet tabs and workspaces take one line. It takes back two things said above: the energy
  figure, and "the ports stay on the right" (the update pill does). Not in it: stopping processes from Resources, CPU or memory
  over time, history kept after fuxx quits, naming other apps, ports outside fuxx, UDP, blocking a connection. Design
  `docs/superpowers/specs/2026-12-29-status-popovers-design.md`. Built 2026-12-29 (note 125): an open popover has the
  keyboard, and gives it back.

- **The agentic browser** (Browser 1–3, after M11bl (it was after Arch 4b until 2026-12-28); your words 2026-12-10: "an agentic browser inside fuxx … that
  can easily [be] controlled by the agent including get target component, comment on it and many more capabilities";
  "keep it as plugin, when user enables chromium, it downloads the chromium under our plugin"; "all good! Approved"):
  you click an element **or drag a box over any part of the page** (added 2026-12-28; your words: "ga cuma tunjuk tapi
  sqare blok, kita bisa tanya ke agent"; "block -> ask to chat -> langsung ke current active chat agent"; "setuju"), and
  **Ask** puts it in the box of the agent tab you used last, for you to write your question and send; the agent gets its
  context (selector, component, source file and line, styles, a cropped screenshot). **Comment** is the second button: notes
  kept on the page and sent together; more agent tools that say what each action caused; an agent cursor and take-over; agent tabs
  get the browser tools (was M11as); WebKit built in, **Chromium as a plugin** (`fuxx-dev/fuxx-chromium`, offered once;
  an installed Chrome, else Chrome for Testing for your chip; streamed into the tab), and Playwright tests running in a
  fuxx tab (was M11at): all three built (Browser 3 on 2026-12-31, [[127 - Milestone Browser 3 - The Chromium Plugin]]). Not in it: a box that scrolls past what is on screen, recordings, drawing on a screenshot, a browser subagent, per-site permissions, an
  everyday browser (bookmarks, extensions). Design `docs/superpowers/specs/2026-12-10-agentic-browser-design.md`.

- **Usage ping** (M11bg, after Arch 2b; your words 2026-12-10: "a lightweight
  telemetry to know if I have users installed or using the app"; "record installs and usage in 1 computer, nothing
  else for now"; "on by default and should we inform user as well of what data that we send?"; "cool approved"):
  a random ID per machine, and once a day on the update check's timer one HTTPS ping (`/usr/bin/curl`) with that ID,
  the fuxx version, the macOS version and the UTC dates fuxx was open ≥ 5 s (kept offline up to 30 days). On by
  default; a one-time notice, a Settings switch with "Show what's sent", a Telemetry entry on the landing site. A
  Cloudflare Worker (in `fuxx-landing`) stores it in D1, no IPs. Not in it: anything about what the user does in fuxx,
  dashboards, a third-party analytics service. Design `docs/superpowers/specs/2026-12-10-usage-ping-design.md`.

- **Flying fuxx — agent tabs from Telegram** (M11bh, right after M11bj; your words 2026-12-10: "I would be able to continue the
  sessions from my phone like I would be able to continue the chat just like usual"; "telegram first but record
  discord as next, strip off slack"; "only the agents last outputs is sent as final chat and the action decissions";
  "approved"): each user's own Telegram bot in a private group with Topics, paired by a one-time code, token in the
  Keychain, no fuxx server. `/flying-fuxx` (a shared fuxx command) turns remote on/off per agent tab, off by default;
  one topic per tab, made automatically. Sent by itself: final outputs, errors, permission questions (Allow / Deny
  only), the agent's questions, finished plans (Approve / Keep planning). On request: `/status`, `/tasks`,
  `/subagents`, `/land`, `/list`, `/model`, `/mode`, and since the 2026-12-14 chore `/clear` and `/compact` (your
  "also include `/clear` and `/compact`"), listed in Telegram's `/` menu in the paired group; every other `/` command
  refused. Stale messages (> 10 min, or
  sent while fuxx wasn't running) dropped; remote off after a restart; the Mac kept from idle sleep while a tab is
  remote. **This reopens M11ba's "scripts sending to agent tabs" for the phone only, and only for tabs you allowed;
  scripts still can't.** Not in it: starting tabs from the phone, terminal sessions, live progress, Slack, a fuxx
  server. Design `docs/superpowers/specs/2026-12-10-flying-fuxx-design.md`.
- **Flying fuxx — Discord** (M11bi, right after M11bh; your word "record discord as next"): the same core with a Discord
  adapter (one channel, a thread per tab). Designed 2026-12-24 (your "samain aja kayak telegram", a private server of
  your own, our own adapter on the Gateway; "oke sikat"): `docs/superpowers/specs/2026-12-24-flying-fuxx-discord-design.md`. Done 2026-12-24
  (note 108): your check passed, merged. Settings → Remote picks Telegram or Discord, one at a time.
- **One door: plans, subagents, shells** (M11bj, right after Arch 2b; your words 2026-12-10: "we want plans,
  subagents, shell commands in 1 door only", "B seems reasonable and trustworthy", "i'd go with 2", "yes approved"):
  every agent keeps the wire it has; its translator turns what it really sends into one shared shape per thing, and
  the Plan popover, the subagent lanes and the shell rows read only that. Plans: the agent's own list always wins
  (Claude's Task tools on both paths, Codex, Gemini's `write_todos`, opencode's `todowrite`, agy if 1.5.26 sends
  one); the plan-file and commits guess shows only when the agent has sent no list, labelled as such. Subagents and
  background shells stay two models, fed by every agent that sends them. Not in it: moving agents to ACP or removing
  a path, one combined background list (Orca's), cleaning up agy's folders, artifacts, any new look. Design
  `docs/superpowers/specs/2026-12-10-one-door-design.md`. **Background shells per agent** (added 2026-12-13; your
  words 2026-12-11: "why is it not goes to shell that we can see?", "its not just claude, we need to cover all others
  too", then "go" and "1 yes"): a call still running at its turn's end is a background shell for every agent; Claude
  native, agy's daemons, Codex (with ■) and Gemini (no ■) each fed from what they really send; agy's late wake-up turn
  ends; a reopened chat shows such shells as stopped. Not in it: live output of a background shell
  (in since M11bl, in the shells popover only), posing as
  another app to get more signals, agy's non-daemon commands on stream-json.

- **Support fuxx (buy me a coffee)** (chore after M11ba, your words 2026-12-08: "help me setup payhip", "can we skip
  github sponsor?", "you go!"; purpose changed 2026-12-09: "change the purpose of the funding to only just Buy me a
  coffee to keep upgrading fuxx"): a Payhip pay-what-you-want listing (https://payhip.com/b/k5GcZ, $3 minimum) for
  tips that keep fuxx improving, not earmarked for anything (until 2026-12-09 it was for the Apple Developer fee M12
  needs; M12 is now unfunded and starts when you decide). The repo's Sponsor button (`.github/FUNDING.yml`) and a
  README "Support fuxx" section point to it. Repo and docs only, nothing in the app. Not in it: GitHub Sponsors (skipped), a `fuxx sponsor` command, an in-app link (needs its own Scope
  change). The plan and its reasons: `docs/FUNDING_AND_SIGNING_PLAN.md` (PR #3).

- **Codex's prompt suggestions, once Codex has them** (your word 2026-12-09: "yes add it to scope"): Codex's guess at
  your next prompt, shown in the agent box like Claude's. Waits on Codex: its app server has no suggestions today
  (checked 2026-12-09), so nothing is built until it does; then a small chore in `fuxx-codex` reads its message
  into the same suggestion event, under the same "Prompt suggestions" switch. Gemini and opencode need no work:
  they speak ACP, and fuxx already shows an ACP agent's suggestions the moment one sends them. agy has none.

- **Architecture cleanup** (Arch 1 – Arch 4, your words 2026-12-09: "I want to make our codebase the best practice,
  easy to read, file not bloated, clear categorization and separation, clear intent and reusable"; "fold both in";
  "keep the prefix"; "yes, M11bf after the shell phase"): the existing code moves to the architecture rules of
  2026-12-03, as ~18 layered crates in `crates/` (all `fuxx-` prefixed, built into the one binary): foundation,
  GPUI-free cores, shared GPUI (`fuxx-ui`, `fuxx-workspace`), feature crates, the binary. Features register
  themselves with the workspace (tab kinds, panels, overlays, status items, sessions, settings, key bindings) and
  talk through events, never direct calls; `cargo xtask tidy` and cargo-deny enforce the layers, the 800-line cap and
  `//!` headers; ARCHITECTURE.md replaces STRUCTURE.md. Nothing a user sees changes. Not in it: a user plugin system
  (the registration is internal), published crates, new runtime dependencies, a GPUI upgrade, changes to any file
  format. Design `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md`.

## Out of scope (for now — resist scope creep)

- Being a general IDE / **editor**. *(Changed 2026-11-08 by you: a **read-only file viewer** is now in scope
  (the right sidebar's Files and file tabs, M11g–M11h, [[59 - Milestones 11g-11h - Right Sidebar and File Tabs]]).
  Editing, autocomplete, language servers and debugging stay out.)*
- A plugin store or marketplace, or a config *language* (scripting, conditionals) beyond the plain `key = value`
  settings file above. *(Changed 2026-11-12 by you: **plugins** installed from a GitHub link are now in scope,
  M11y–M11z above; a store, search or ratings stay out.)*
- Windows support (later).
- A **remote fuxx daemon** on SSH hosts (M10b runs your local `ssh`, with optional tmux on the host; a daemon of
  fuxx's own on the remote side stays deferred). *(This line used to read "cmux's extras until the core is solid:
  embedded browser, SSH workspaces, remote/tmux daemon — all deferred". Split panes left it on 2026-10-27 (M8), and
  the browser, SSH workspaces and the local background daemon on 2026-10-27 too, built as M10a–M10c, see "In scope"
  above.)*
- Agent tabs on remote hosts. *(Agent providers beyond Claude Code and Antigravity left this line on 2026-12-04:
  Codex, opencode, Gemini and added agents are in, M11ax above.)*

## The rule

If a feature doesn't serve **"run and watch AI agents in one window,"** it waits. Build the terminal +
the multi-agent ring layer first; everything cmux-extra is post-core.

*(Where that stands, 2026-11-24: the terminal and the ring layer are built, and the cmux extras came after them as
their own milestones (M10a–M10c). The rule still holds for everything new: a feature is in only once it is written
into this note and [[40 - Roadmap]].)*

## Related

- [[10 - What Is fuxx]] · [[40 - Roadmap]]
