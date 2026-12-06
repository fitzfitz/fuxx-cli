---
tags: [milestone, agents, accounts]
---

# 97 - Milestone 11aw - Accounts

**Status:** 🟨 **built 2026-12-04** on branch `m11aw-accounts` (Tasks 0–4 and the milestone end: scenes, the full UI
screenshots, one whole-branch review with a security focus and its fix wave). Waiting for your on-screen check below.

Your words: "how do I make a connection to my subscription or api key?" → "yes, add it to the plan and design it" →
"follow how orca does it" → "what about first time setting?" → "yes, go in that order. Plan it good and detailed" →
"start M11aw" → "yes, approve all four, build tasks 1–4" → "yes, go ahead with the milestone end".

- Plan: [[M11aw Plan - Accounts]]
- Builds on: [[95 - Milestone 11av - ACP Client]], [[96 - Milestone 11ax - More Agents]], the usage popover of
  [[91 - Milestone 11ap - Live Usage]]

## Task 0: what the real runs showed (2026-12-04)

Versions: Claude Code 2.1.335, claude-agent-acp 0.114.0, Codex 0.174.0, opencode 1.19.6, Gemini CLI 0.72.0,
agy 1.5.22. Each check ran against your System login (read only) and an empty scratch folder (deleted after).

| Agent | Account folder | Where its login lands | Sign-in | Status |
|---|---|---|---|---|
| Claude | `CLAUDE_CONFIG_DIR=<folder>` | Keychain item `Claude Code-credentials-<first 8 hex of sha256(folder)>`; System keeps `Claude Code-credentials` (read in its code) | ACP terminal login: `claude-agent-acp --cli auth login --claudeai`, or `--console` for Console / API billing | `claude auth status`: JSON, exit 0 logged in / 1 logged out |
| Codex | `CODEX_HOME=<folder>` | `<folder>/auth.json` (System: `~/.codex/auth.json`, file storage) | `codex login`; API key: `codex login --with-api-key` (reads the key from stdin) | `codex login status`: text on stderr, "Logged in using ChatGPT" exit 0 / "Not logged in" exit 1 |
| opencode | `XDG_DATA_HOME=<folder>/data`, `XDG_STATE_HOME=<folder>/state` | `<folder>/data/opencode/auth.json` and its database | **`opencode auth login`** (what `opencode acp` offers at `initialize`) | `opencode auth list`: text, "N credentials" and a "● Provider type" line each; **no JSON** |
| Gemini | `GEMINI_CLI_HOME=<folder>` **and `GEMINI_FORCE_FILE_STORAGE=true`** | Google login: `<folder>/.gemini/oauth_creds.json` (a file, as long as `GEMINI_FORCE_ENCRYPTED_FILE_STORAGE` is unset). An API key typed into Gemini goes to the Keychain item `gemini-cli-api-key`, **one for all folders** (yours holds your System key), unless `GEMINI_FORCE_FILE_STORAGE=true` puts it in `<folder>/.gemini/gemini-credentials.json` | `gemini` (choose a sign-in, then quit); no terminal login over ACP | No status command: `security.auth.selectedType` in `<folder>/.gemini/settings.json` (yours: `gemini-api-key`), plus `oauth_creds.json` / `gemini-credentials.json` in the folder |
| agy | — | Keychain item `gemini` / `antigravity` **for every folder**: with a scratch `--gemini-dir` it logged in as you ("authenticated via keyring") | `agy acp --login` (offered at `initialize`) | No status command: unknown |

So **agy offers System only** (its row says so), as the plan allowed. `--app-data-dir` must be a relative name under
`--gemini-dir`; an absolute one fails to start.

Every ACP agent's `initialize` reply was kept: Claude offers 2 terminal logins, opencode 1 (in the older
`_meta.terminal-auth` form, with no `type`), agy 5 (one `terminal`: `--login`, added to `agy acp`), Gemini 4 (none in a
terminal).

**Fixtures** (`src/accounts/fixtures/`, scrubbed: email, org, paths, expiry): `claude-status-logged-{in,out}.json`,
`codex-status-logged-{in,out}.txt`, `opencode-auth-list-logged-{in,out}.txt`, `gemini-settings-api-key.json`,
`{claude,opencode,agy,gemini}-acp-initialize.json`.

**Not done here:** a real sign-in into a scratch folder. Each needs your browser. The folder rules above come from
each agent's own code and from logged-out reads in an empty folder. Task 2's by-hand check (a Claude tab on an added
account) is the first real sign-in.

### Changes to the plan (approved 2026-12-04)
1. **Gemini:** added accounts also set `GEMINI_FORCE_FILE_STORAGE=true`. Without it, an API key entered in an added
   account would overwrite your System key in the Keychain. With it, the key is an encrypted file in the account's
   `0700` folder (Gemini's own fallback; its encryption key comes from the host and user names, so the folder's
   permissions are what really protect it). Google logins are unaffected (a file in the folder either way). The plan's
   rule stays: fuxx never sets `GEMINI_FORCE_ENCRYPTED_FILE_STORAGE`, which would send Google logins to the shared
   Keychain item `gemini-cli-oauth`.
2. **opencode's sign-in** is `opencode auth login`, not `opencode acp --login`. fuxx reads it from `initialize`.
3. **opencode's status** is read from the text list (`opencode auth list --format json` doesn't exist).
4. **agy: System only.**

## Tasks 1–4: what was built (2026-12-04)
- **Task 1, the model** (`src/accounts/model/`): the accounts file `~/.config/fuxx/accounts.json` (agent, id, label,
  active; no secrets; `0600`). An account's folder is never stored: it is always `accounts/<agent>/<id>`, from
  checked lowercase words. Ids (`a1`, `a2`, …) are never reused. One status parser per agent over Task 0's fixtures.
- **Task 2, starting on an account:** each agent's profile says what points it at a folder (`account_env`); a new tab
  takes the agent's active account and keeps it (saved with the tab; System is not written, so old files read as
  System). Only the tab's own agent runs on the account; model lists and the ✦ message still use System.
- **Task 3, sign-in and status:** each agent's own sign-in, status and logout (`account_ways` in its profile); a
  sign-in is a shell line typed into a fuxx terminal tab (`ENV='folder' 'cmd' … && exit`: success closes the tab).
  Statuses are read off the UI thread, one probe per account at a time. fuxx now tells ACP agents it can run a
  terminal login and reads the logins they offer.
- **Task 4, the screens:**
  - **Settings → Agents** (after General): each agent's accounts, System first, with their status in words ("Logged
    in as … · subscription", "Not logged in", "Checking…"), the active one marked; **Use**, **Log in**, **Rename**,
    **Remove** (asks first: "Signs it out and deletes its folder."); **Add account: <way>**, one per way the agent
    signs in. agy says it keeps one login. A sign-in closes the panel and opens a terminal tab in the focused pane.
  - **Remove:** the agent's own logout runs in the account's folder, then the folder is deleted — only a real folder
    strictly inside `~/.config/fuxx/accounts/`, never a link — then the account leaves the list.
  - **Usage popover:** under the hovered agent's name, an **Account** switcher (once it has an added account). A switch
    makes new tabs use that account and reads the usage again from it.
  - **Welcome card:** a found agent says **Not logged in** with **Log in**, or **Logged in as …** with **Accounts…**
    (Settings → Agents); not found keeps its install line.
  - **The agent tab's Log in:** an error with the agent's own login words gets **Log in**. It runs the first login the
    agent offered (else its usual sign-in) on the tab's account; when the terminal ends, the status is read again,
    and unless it reads logged out the agent starts again and your message is sent again.

## The milestone end: as built (2026-12-04)
- **Scenes** (`src/ui_shots/accounts.rs`): `prefs-agents-accounts` (Settings → Agents, Remove's question open),
  `usage-popover-accounts` (the Account switcher), `welcome-logins` (Not logged in / Logged in as …), `agent-tab-log-in`
  (the error's Log in) and `agent-tab-log-in-retry` (after the sign-in, the message goes through). The `preferences`
  scene now expects Agents as the nav's second row.
- **The whole-branch review** (a fresh reviewer, security focus): no Critical. Confirmed: fuxx stores no secrets, the
  folders are `0700`, Remove deletes only inside the accounts folder and never System, the sign-in line is quoted.
  Three Important, fixed test-first:
  1. **A tab's account now reaches everything the tab runs or reads:** its Claude history on restore, Rewind and
     Fork, the one-off file rewind, and Open in Classic View (the account's folder typed in front).
  2. **No sign-in into a removed account:** a tab still on one says so instead of making a login fuxx can't show.
  3. **The retry after a sign-in only while the login error is still the last word** (not after you went on working),
     and a tab's second Log in replaces its first (one retry).
- **Left for later** (small; in the plan's ledger): failures show only in the log, not on the page; a failed logout
  still deletes the folder; statuses are read once per app run; an added Claude or Codex account starts with an
  empty config (no settings, MCP servers or skills); a few hand-edited-file and symlink edge cases.

### Your on-screen check
1. Settings → Agents lists Claude, Antigravity, Codex, opencode and Gemini, each System row with its real status.
2. Add account: Claude subscription → a terminal tab signs in; after it closes, the new row reads logged in.
3. Rename it; Remove it (the question, then the row goes and its folder is gone).
4. Status bar usage popover → hover Claude → Account switcher; switch, and a new Claude tab answers from that account.
5. Welcome to fuxx (Help menu): each found agent's login line and its button.
6. A Native tab of a logged-out account shows Log in; after signing in, your message goes through.
7. A Claude tab on an added account: quit and reopen fuxx — its chat comes back; Open in Classic View resumes it there.
8. Remove an account a tab still uses, then press that tab's Log in: it says the account was removed.

## Chores after M11aw (2026-12-04)
Your words: "fix the all findings and why on native agent tab, the usage is not working anymore?" Built on master.

- **Usage on Native tabs (the bug):** a Native tab's agent had no usage command of its own, so its View Usage said
  "Usage isn't available for Claude". It came with M11av, not M11aw, and you met it once the Agents toggle made new tabs
  Native. Now a Native Claude or Antigravity tab reads `/usage` the way its terminal twin does (the same CLI and login),
  and an agent with no usage command that reports its windows while it works (Codex) shows them in place of "isn't
  available".
- **The review's ten minor findings, fixed:**
  - Remove: a failed sign-out keeps the folder and says why; **Remove again** deletes it anyway. Nothing is signed out
    without the account's own folder set.
  - The Agents page shows what went wrong (an unreadable accounts file, a failed Remove, Rename or sign-in folder) at
    its top, not only in the log.
  - With the accounts file unreadable, a restored tab keeps its account and isn't saved again on System.
  - Folders: a delete follows no link anywhere on the way; an existing agent or account folder is made private too; a
    tab's start makes its account's folder (`0700`).
  - Usage after a switch: a reading begun for the old account is dropped; only tabs on the active account report
    their limits; removing the active account reads System's usage again.
  - A hand-edited id counter at its top no longer overflows.
  - Statuses are read again each time the Agents page opens.
  - A sign-in tab closed by hand isn't waited on any more (its status is read again; nothing is re-sent).
  - The page says what an added account doesn't share: Claude, Codex and Gemini start empty (no settings or MCP
    servers from your own login); opencode's data and state folders move, for the commands it runs too.
  - A misplaced doc comment.
- **Found on the way:** opening the Agents page re-read statuses in the screenshot scene too, which ran your real
  `claude auth status`. A scene's accounts never run a probe now.

### Your on-screen check (chores)
9. A Native Claude tab → View Usage shows your limits (not "isn't available"); a Codex tab shows its windows after a turn.
10. Settings → Agents: the note under Claude, Codex, Gemini and opencode; reopen the page after `claude auth logout` in a
    terminal and System reads Not logged in.

## Chore after M11aw: icons (2026-12-04)
Your words: "now let's enrich our icons" → "it looks plain, make it easier to scan"; "go with B"; "all good, use them
everywhere". Built on master from the spec and plan (`docs/superpowers/specs|plans/2026-12-04-icons*.md`).

- **File logos:** each file and folder shows its kind's full-colour logo from the Material icon set (72 icons, MIT;
  `assets/icons/material/NOTICE.md`), with open folders and the light-theme variant where the set has one. In the
  Files tree, file tabs, Changes, the ⌘K list and file chips (the composer's and the agent's). A name the table
  doesn't know gets the plain page or folder; a logo that can't be drawn falls back to the outline icon.
- **Agent marks:** Codex (the OpenAI mark, in the theme's ink), opencode (its dark and light marks) and Gemini get
  their own marks in place of letter tiles, everywhere Claude's and Antigravity's show. Sidebar rows: line two's agent
  glyph is the agent's small mark ("Claude · api"); the workspace's avatar is unchanged. Added agents keep their tile.
- **Icons in Settings and menus:** each Settings section has its icon; every row of the shared right-click menu, the
  tab and pane-tab menus, the workspace menu and the sidebar's New menu is one shared row with an icon slot (empty
  where a row has none, so words line up), its keys at the right, and the close and trash rows in the danger colour.
- **Rulings:** the working-folder icons (the sidebar group header, the composer's and the agent box's folder pills)
  stay outline: they say "where", not a file. The New menu's shortcut is 1 pt smaller (one look for every menu). The
  Changes panel and the browser pane have no menus of their own; the agent box's menus are unchanged.
- **The review:** two fixes (a sidebar test checked a copy of the function, not the real one; opencode's MIT licence
  now ships beside its marks). Four small tidy-ups left for later: a misplaced doc comment, one shared helper for the
  logo fallback, a few missing names (`.env.production`, `compose.yml`, `.d.mts`), a nested match.

### Your on-screen check (icons)
11. Files tree, file tabs, Changes, ⌘K: Rust, TOML, Markdown files and `src`/`docs` folders show their logos; an open
    folder shows the open logo; nothing vanishes or turns muddy on a light theme (try Cargo.toml). On a light
    theme the yellow logos (Cargo.lock, .js, .json) are pale: say if they're too faint to read.
12. Tabs, the + menu, the usage popover and sidebar line two: Claude, Antigravity, Codex, opencode and Gemini each
    show their mark, on dark and light themes.
13. Settings: an icon before each section; right-click a terminal, a Files row and a tab: each row has an icon, Close
    and Move to Trash read in red.

## Chore after M11aw: compaction and usage (2026-12-05)
Your words: "show a notice when a native tab compacts" (for "the tab going quiet and knowing it forgot") → "A, plus
codex fix, and opencode show limit. when there's nothing to show, hide the icon". Built on master from the spec and
plan (`docs/superpowers/specs|plans/2026-12-05-compaction-and-usage*.md`).

- **The compaction line (Claude and Codex Native tabs):** when the agent compacts its conversation, one notice row
  reads "Compacting conversation…" (it breathes), then settles in place to "Conversation compacted · earlier details
  are kept only as a summary", "Couldn't compact: ‹reason›" or "Compaction stopped". A second report for the same
  compaction changes nothing; a reopened conversation shows the done line where it happened. opencode, Gemini and
  Antigravity send no such report.
- **Codex usage:** a Codex tab asks for its limits when its conversation opens and each time View Usage opens, so the
  windows show before the first message.
- **opencode usage:** View Usage shows **Last 7 days** — cost, tokens in and out, sessions — from `opencode stats
  --days 7`; if it can't be read, the panel says "Couldn't read usage".
- **The usage icon hides when there's nothing to show:** Gemini and added agents have no gauge; Claude, Antigravity,
  Codex and opencode keep it.
- **Rulings:** the "Compacting…" line has its own slow breathing pulse (the working line only fades in once); a
  compaction still running when its turn ends, or when the agent exits, is stopped or paused, or a reopened history
  never ended it, reads "Compaction stopped"; Codex asks for its limits after sending a held first message, so no
  request numbers moved; a tab with no agent has no usage icon either.
- **The review:** two fixes (a compaction cut off by the agent exiting, a Force stop, a pause or an unfinished
  history kept breathing). Four small items left for later: `/clear` mid-compaction doesn't reset its state; View
  Usage asks Codex again on every open (no "asked a minute ago" check); opencode's reader accepts a single readable
  row; one test file grew by 13 lines.

### Your on-screen check (compaction and usage)
14. A long Claude Native conversation compacts: "Compacting conversation…" breathes, then reads
    "Conversation compacted · …". The same in a Codex Native tab.
15. A fresh Codex Native tab: View Usage shows its windows before you send anything.
16. An opencode Native tab: View Usage shows Last 7 days with cost, tokens and sessions.
17. A Gemini Native tab has no usage icon in its box.

## Chore after M11aw: agent settings (2026-12-05)
Your words: "on settings, I want you better categorize things we have agents tab now, move settings related to agents
to tab agents" → "approved". Built on master from the spec and plan
(`docs/superpowers/specs|plans/2026-12-05-settings-agents-section*.md`).

- **Settings → Agents** now opens with an **Agent tabs** group — Agents (Terminal Agentic or Native), Prompt
  suggestions, Agent box sweep — above Accounts; **General → Interface** keeps Animations, Ask before closing a tab,
  Status Bar and Tips card. The Agents page reads "How agent tabs work, and your logins for each agent. fuxx keeps no
  passwords or keys." Saved values carry over (the settings file is unchanged); ⌘K finds the three under Agents.
- **Rulings:** the accounts screenshot scrolls past the new group so it shows the accounts as before; the old line
  "New tabs use the active one" went with the new subtitle (the account list marks the active login).
- **The review:** nothing to fix.

### Your on-screen check (agent settings)
18. Settings → Agents shows Agent tabs above Accounts, and General no longer lists those three; ⌘K "Prompt
    suggestions" opens Settings on Agents; a switch you'd turned off before is still off.

## Chore after M11aw: temp files (2026-12-05)
Your words: "I want to keep everything traceable in fuxx folder so all user doesnt have to go tmp or root claude or
root agent folder to trace the agent outputs to delete" → "A, keep it safe", "go with B", "#2 strip out; #3 do middle
ground; #4 I want a setting like 'delete closed tabs' temp files after 7 days'; #5 stay out" → "approved, build it".
Built on master from the spec and plan (`docs/superpowers/specs|plans/2026-12-05-agent-temp-files*.md`).

- **A folder per tab:** each local terminal tab (also those the background service runs) and each agent tab starts
  with `TMPDIR` set to its own folder, `~/Library/Caches/fuxx/tmp/<kind>-<seconds>-<n>/` (`tmp-dev` for a debug
  build), private (`0700`). Whoever starts the process writes its pid into `.fuxx-owner`; a folder whose process no
  longer runs is closed. An agent tab keeps its folder when its agent restarts.
- **Settings → General → Temp files:** the size, **Open folder**, **Clean** (closed tabs' folders only), and
  **Delete closed tabs' files after: Off / 1 day / 7 days / 30 days** (`temp-files-keep`, 7 days by default). The
  sweep runs at launch and every hour. Nothing is deleted when the process list can't be read; a folder fuxx didn't
  name, or a link, is never touched.
- **Claude and Codex are told** "For scratch files, use $TMPDIR, not /tmp." — Claude through `--append-system-prompt`
  (joined to your own, if you pass one) or, Native, the session's appended system prompt; Codex through its developer
  instructions on starting and resuming a thread. The other agents get `TMPDIR` only.
- **Not covered:** SSH tabs; agents' own folders; files in your project; a tool that writes to `/tmp` by name; macOS's
  `mktemp -t`, which ignores `TMPDIR` (files stay in `/var/folders`).
- **Rulings:** per-tab folders owned by pid; 7 days by default (your ask); the dev and release builds have separate
  roots; the instruction line goes only to the two agents that take one. After the review: the root moved from
  Application Support to Caches (a space in the path broke an unquoted `$TMPDIR` in scripts, and the long path pushed
  sockets past macOS's 104 bytes), and names use seconds, not milliseconds.
- **The review (whole branch):** 3 Important and one raised Minor, all fixed with tests — the Caches root; an agent
  tab's folder kept across restarts (before, each restart made a new one, and the older ones could be cleaned while
  the tab was open); a background-service session's folder owned by the service until its shell claims it (an older
  service never claims); and folders read before the process list, with a stale closed mark cleared when a folder is
  in use again. Nine minors left for later (an inherited `TMPDIR` claimed by a nested fuxx, empty folders kept until
  their days pass, a dev server an agent started not counted once the agent exits, Clean showing no result, and
  others in the ledger summary).

### Your on-screen check (temp files)
19. A new terminal tab: `echo $TMPDIR` prints a folder under `~/Library/Caches/fuxx/tmp/`; `cat "$TMPDIR/.fuxx-owner"`
    prints the same number as `echo $$`.
20. Ask a Claude or Codex tab to write a scratch file: it lands in that tab's folder, not `/tmp`. (Codex: say if its
    developer message seems ignored.)
21. Settings → General → Temp files shows a size; Open folder opens it in Finder; close a tab, press Clean: its folder
    goes, an open tab's stays.
22. Restart an agent in a tab (stop and send again): its `TMPDIR` is the same folder as before.

## Related
- [[40 - Roadmap]] · [[12 - Scope]] · [[60 - Progress Log]]
