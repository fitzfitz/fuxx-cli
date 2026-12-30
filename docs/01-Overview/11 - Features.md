---
tags: [moc, product, features]
---

# 11 - Features

The full feature catalog — the north star. **Phased**, not a build-now list; the current work is
whatever the [[40 - Roadmap]] points at. Priorities: `P0` core / `P1` daily-driver / `P2` power /
`P3` later. Grounded in cmux's real feature set + our multi-agent vision ([[10 - What Is fuxx]]).

## A. Terminal core (it must be a real terminal)

- `P0` Render a full VT screen via `alacritty_terminal` — text, truecolor, styles, cursor.
- `P0` Run any program; keyboard input; window + PTY resize (SIGWINCH).
- `P0` Scrollback + scroll.
- `P1` Selection, copy/paste; mouse support.
- `P1` Clickable URL / path detection (open on click).
- `P1` Font config (family/size/ligatures) via `cosmic-text`, including prompt icons (Nerd Font symbols such as powerlevel10k's, `?` boxes today). *(M6; noted 2026-10-26.)*
- `P2` Search in scrollback; theming via **fuxx's own settings file** and built-in themes. *(M6. Changed 2026-10-27:
  originally "read Ghostty's config" like cmux; you chose fuxx's own file so it doesn't depend on Ghostty.)*
- `P1` **Settings window** (File → Preferences… / cmd-,): theme, font, size, ligatures, color overrides; saved to the
  settings file, applied live. *(M6b, added 2026-10-27.)*

## B. Multi-agent orchestration (the differentiator)

- `P0` Multiple concurrent sessions, each a shell/agent on its own PTY.
- `P0` **Session sidebar / vertical tab list**; quick-switch; bring one to front.
- `P1` Per-session name/label; rename; reorder.
- `P1` **Project groups** — sessions grouped under their project (a named folder) in the sidebar.
  You assign the project when creating a session (fuxx doesn't follow a shell's `cd`). Each group
  header shows its most urgent ring (waiting > done > working > idle); collapse/expand; "new session
  in this project". Not included: per-project settings, nested groups, auto-detecting projects.
  Added 2026-10-12 (user request).
- `P1` Agent presets — launch `claude` / `opencode` / `codex` with one action, per working dir.
- `P1` Session restore across app restarts (layout + working dirs; agent presets re-run), with a
  setting to turn it down or off. *(M7; your choices 2026-10-27.)*

## C. Notification rings & agent state (the payoff)

- `P0` Per-session **state detection**: working / done / **waiting-for-input** (reuse v1's OSC-9
  detection, extended to OSC 99 / OSC 777 / BEL on 2026-10-26, + heuristics on the output stream).
- `P0` Visual **ring / status badge** per session in the sidebar; at-a-glance across all sessions.
- `P1` Desktop notifications for **background** sessions (focus-aware — don't nag about the active one).
- `P1` Jump-to-session from a notification. *(Moved to M12 by D5, 2026-10-26; moved again to **M11c** on 2026-11-06: a test showed the ad-hoc signed `.app` can do it. Built in M11c.)*
- `P2` Notification history / activity feed. *(Built: the 🔔 list in M11b, the right sidebar's Activity in M11h.)*

## D. Layout

- `P1` Tabs (or the sidebar list is the primary switcher).
- `P1` **Split panes** — multiple sessions visible at once, nested like Ghostty/iTerm. *(M8, moved into
  scope 2026-10-27 on request.)*

## E. Programmability & integration (cmux-like)

- `P2` A **socket API** per session (cmux exposes `CMUX_SOCKET_PATH` per pane) for scripting. *(Built in M9: one
  private socket, the `fuxx` command and `fuxx mcp`.)*
- `P3` Scriptable automation of sessions/layout. *(Built in M9: `fuxx new --split/--tab`, `send`, `key`, `wait`, `events`.)*

## F. cmux-parity extras (built after the core, M10a–M10c)

- `P3` In-app scriptable browser. *(Built: M10c, inside a pane since M11b.)*
- `P3` SSH workspaces. *(Built: M10b, local `ssh` with optional tmux on the host.)*
- `P3` Remote / tmux-compatible daemon. *(A local background daemon is built (M10a, opt-in "Keep running after
  quit"); a remote fuxx daemon stays deferred.)*

## G. Agent tabs (M11aa onward)

Added 2026-11-13 by you; see [[79 - Milestone 11aa - Agent Tabs]] and [[93 - Milestone 11ar - Subagents]].

- Claude Code and Antigravity run by fuxx in their stream-json modes, drawn as a chat: replies, tool calls, diffs,
  permission prompts, the agent's questions as a card. *(M11aa; the question card in the chores after M11ar.)*
- The agent box: folder and branch chips, model and effort, mode (Auto by default, ⇧Tab), attachments, `/` and `@`
  menus, prompt history, Claude's prompt suggestions, files as pills. *(M11ak and the chores after M11ar.)*
- The same `/` commands in every agent tab, run by fuxx: `/model`, `/effort`, `/usage`, `/plan`, `/mode`, `/new`,
  `/clear`, `/compact` (each where the agent can do it) above the agent's own; Codex skills, `/review`, `/goal`; `@`
  files sent as file references. *(M11ay.)*
- Settings → Agents → **Sessions fuxx started**: the sessions fuxx's agent tabs started, per agent and project with
  their size — Resume, tick and Delete, Clean an agent's at once, or delete them after 30 or 90 days unused (Off by
  default). Open sessions, ones used in the last hour and your own setup's are left alone. *(M11az.)* The same list
  in the right sidebar's **Agents** tab while an agent tab is focused: This project or All projects (each project a
  fold), quiet rows (a green dot and "Open now" for one open in a tab), Resume and Delete… under the pointer, a click
  resumes — or goes to its tab when open, in any window — ⌘-click picks several for Delete…, Clean up… of the shown
  folder or all, and right-click Resume / Go to Tab / Open in Classic View / Select / Delete…. *(Chore after M11bh,
  2026-12-19; redesigned 2026-12-21.)*
- Idle agent tabs: a model, effort, mode or folder picked between turns waits for your next message, which applies it
  and then goes. After 10 quiet minutes the agent's process is ended and the tab reads **Idle**; your next message
  starts it again on the same conversation. A turn, a question for you, a subagent, a tool, a background shell or a
  process the agent started keeps it awake; Claude's own git monitor and Codex's code runner don't.
  `/new` and `/clear` in a Native Claude tab end the old conversation's processes, once no command it started runs.
  *(M11ba; 10 minutes, the git monitor, the code runner and `/new` since M11bl.)*
- Background work you can see: a finished agent tab with something still running reads `2 running` in the sidebar, the
  status bar and the tips. The shells list follows Claude's own list of what runs; under it, "Also running" names the
  processes a turn left behind and Claude's git file monitor. A click on a shell shows its whole command and its last 10
  lines in the popover, moving while it runs; **Open full log** opens the file. *(M11bl.)*
- **Flying fuxx**: agent tabs from your phone. Settings → Remote pairs your own bot — in a private Telegram group with
  Topics, or (since M11bi) a private Discord server of your own — and `/flying-fuxx` turns a tab remote: it gets its
  own topic or thread, where final answers, questions, permission asks and plans come with buttons and you type to
  the agent; `/status`, `/tasks`, `/subagents`, `/model`, `/mode`, `/clear`, `/compact`, `/land`, `/list` answer
  there. The token stays in the Keychain; the Mac is kept from idle-sleeping while a tab is remote. *(M11bh; Discord
  M11bi, done 2026-12-24.)*
- **Resources**: the status bar's gauge says what fuxx and everything it started uses (`12.4 GB · 72%`), 100% being the
  whole Mac. A click opens a popover: CPU in cells, one per core, and memory in cells of a few GB, each workspace in its
  colour and other apps in grey; then each workspace, its tabs and (opened) their programs, grouped and by name. A click on a
  gauge sorts by it, on a title folds it; quiet tabs and workspaces take one line. **Go to tab**, and **Sleep** for a finished
  agent tab that could sleep now. Read every 5 s while the window can be seen. Web pages (macOS's own processes) aren't
  counted. *(M11bb, redrawn in M11bo.)*
- **Ports**: beside the gauge, always there (`0 ports`, `3 ports`): every TCP port listening under fuxx, in every workspace. A
  click opens a popover: each port with its program and its tab, under its workspace, **Open** in a browser tab, **Stop**
  (Ctrl-C for a terminal's foreground program, a polite end otherwise) and, 5 s later if it still listens, **Force Stop**. No
  Stop on fuxx, a tab's shell or agent, or an agent's own MCP servers. *(M11bc, redrawn in M11bo.)*
- **Network**: the resources popover's other view: what was sent and received in the last two minutes, as bars in the
  workspaces' colours, and each tab with its totals and what it moves now; a tab opens to its hosts (by name when the address
  has one; Anthropic's by its published addresses). TCP only, loopback not counted. *(M11bd, redrawn in M11bo.)*
- **The three popovers by keyboard**: ↑ ↓ walk the gauges and rows, ↩ does what a click does, → and ← open and fold, ⌘↩ goes
  to the tab, Esc closes. *(M11bo.)*
- **Disk footprint**: Settings → Storage shows what fuxx and the agents keep on this Mac: fuxx's own places, each
  agent's folders (opening to their largest parts and the sessions fuxx started, Manage →) and each open project's
  Claude sessions and worktrees (one with uncommitted work marked "changes"), largest first, Show in Finder on every
  row; Clean on the downloaded updates; the Temp files group moved here. *(M11be.)*
- Subagents in lanes, Rewind and Fork (Claude, in Native tabs too since 2026-12-30: the chat only, not files), live usage, the agent activity view (file tracks, the turn ledger). *(M11ar,
  M11ap and the chores after M11ar.)*
- **Claude and Antigravity over ACP** (M11av, built 2026-12-03): Settings → Agents → **Agents: Terminal Agentic |
  Native** (one choice since 2026-12-04, shown as Native since M11ax; v0.13.17 had a switch per agent) makes new
  Claude and agy tabs speak the Agent Client Protocol, side by side with Terminal Agentic (stream-json). Background
  agents (M11ad) are planned, not built.
- **More agents** (M11ax, built 2026-12-04): **Codex** (through `codex app-server`), **opencode** and **Gemini CLI**
  open as agent tabs (the Agents choice is shown as **Native**), each with its models, modes, approvals and usage;
  "<agent> in a terminal" in the + menu runs its own CLI instead. Add any agent that speaks the protocol with
  `custom-agent = name: command`. *(Note 96.)*
- **Accounts** (M11aw, built 2026-12-04): **Settings → Agents** lists each agent's logins (your own, "System", first)
  with their status; **Add account** runs the agent's own sign-in in a terminal tab, and **Use**, **Log in**,
  **Rename** and **Remove** (asks first) manage them. New tabs start on the active account and keep theirs. The usage
  popover switches accounts; the Welcome card says whether each found agent is logged in; an agent tab that meets a
  login error offers **Log in** and sends your message again after. fuxx keeps no keys. *(Note 97.)*
- **Icons** (chore after M11aw, 2026-12-04): full-colour file and folder logos (Material icon set) in the Files
  tree, file tabs, Changes, ⌘K and file chips; Codex, opencode and Gemini marks in place of letter tiles, and the
  agent's mark on sidebar rows; an icon on each Settings section and every menu row. *(Note 97.)*
- **Compaction and usage** (chore after M11aw, 2026-12-05): Claude and Codex Native tabs show one line while the agent
  compacts its conversation, then how it went; Codex's View Usage shows its windows before the first message;
  opencode's shows its last 7 days (cost, tokens, sessions); agents with nothing to show have no usage icon. *(Note 97.)*
- **Agent settings in one place** (chore after M11aw, 2026-12-05): Settings → Agents holds the Agents choice, Prompt
  suggestions and Agent box sweep (an Agent tabs group) above the accounts. *(Note 97.)*
- **Temp files in one place** (chore after M11aw, 2026-12-05): each local terminal and agent tab gets its own temp
  folder under `~/Library/Caches/fuxx/tmp` (`TMPDIR`); Settings → General shows the size, opens the folder, cleans
  closed tabs' folders and deletes them on its own after 7 days (or 1, 30, or never). Claude and Codex are asked to
  use it for scratch files. *(Note 97.)*

## H. The repo, read-only

- The right sidebar's Files, Changes (stage, revert, commit, branch bar, Graph) and Activity; read-only file tabs
  with live changes, the agent's notes, a richer code view and a Markdown reader. *(M11g–M11h, M11t–M11w, M11ac,
  M11ae–M11ai, M11aq.)*
- The right sidebar's **Worktrees** tab, in a git project: every working folder, in use or not, which agent works there and what
  it holds that the default branch doesn't; go to its tab, start an agent or a terminal in it, delete a finished one, Clean up.
  Work is never deleted. A worktree's tabs stay in their project's sidebar group. *(M11bm.)* **+** makes a new one on a
  branch of its own, with the files `.worktreeinclude` lists (such as `.env`), and starts an agent or a terminal in it; if a
  step fails, nothing is left of it. *(M11bn.)*
- The **branch popup**: search, switch, or type a new name to create a branch; open one in a worktree with an agent or a terminal;
  who works in which, and ↵ goes there; the files in the way of a switch and a way out; copy, rename or delete from a row's menu.
  A branch goes only when the default branch has all of it. *(M11o, redrawn in M11bp.)*

## I. Distribution & platform

- `P1` Cross-platform-capable (macOS first; Linux via the Rust stack).
- `P2` Updating itself from GitHub Releases. *(Built in M11e.)*
- `P2` **Ship as a real `.app`** (bundle + signing/notarization). The notification identity (v1's `osascript` banner
  shows as "Script Editor") is fixed earlier, in **M11c**, from the ad-hoc signed app (test, 2026-11-06).
- `P2` Homebrew cask for install.
- `P3` Windows support.

## Related

- [[40 - Roadmap]] (how these get built, in order) · [[12 - Scope]] (what's deliberately out) ·
  [[20 - Architecture Overview]]
