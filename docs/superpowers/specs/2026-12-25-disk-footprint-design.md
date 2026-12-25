# Disk footprint (M11be) — design

Status: **written 2026-12-25**, builder-checked (its four questions settled below as my calls). Your words: "lanjut M11be" → "lu yang pilih aja, ambil keputusan terbaik": every
open point below is my call, marked "Call:". In [[12 - Scope]] "Disk footprint" and [[40 - Roadmap]] as **M11be**,
right after M11bd.

## Why

Your words (2026-12-08, the list after M11bb): "love all these ideas!", on "what fuxx and its agents keep on disk
(agent sessions, logs, caches, worktrees), per agent and project, with Clean; M11az's session cleanup seen from the
storage side". Today fuxx shows pieces of it in two places (Settings → General "Temp files", Settings → Agents
"Sessions fuxx started"), and the large part isn't shown anywhere. On this Mac (2026-12-25):

| Where | Size | Mostly |
|---|---|---|
| `~/.gemini` (Gemini and Antigravity) | 13 GB | `antigravity/scratch` 4.6 GB, `antigravity/brain` 3.5 GB, `antigravity/conversations` 2.9 GB |
| `~/.claude` | 5 GB | `projects/` 4.3 GB (sessions), `plugins/` 321 MB, two logs ~130 MB each |
| `~/.codex` | 0.9 GB | `packages/` 867 MB |
| fuxx's own (`~/Library/Caches/fuxx`, `Logs/fuxx`, `Application Support/fuxx`) | 3.3 GB | `Caches/fuxx/tmp` 3.2 GB (the tabs' temp folders) |

So "where did my disk go" is answered mostly by the agents' own folders, which fuxx didn't make.

## What success looks like

Settings gets a **Storage** section. Its page answers "what do fuxx and my agents keep, and how big is it", largest
first, each place one click from Finder, with Clean on what fuxx made:

```
Storage
What fuxx and your agents keep on this Mac.           Measured 1 min ago · Measure again

fuxx                                                         3.3 GB
  Temp files            3.2 GB   [Clean]   (the row from General, moved here)
  Downloaded updates     37 MB   [Clean]
  Plugins                 1 MB   [Show]
  Browser data           0.9 MB  [Show]
  Logs                   3 MB    [Show]
  Fonts and settings     4 MB    [Show]

Agents                                                        19 GB
  › Gemini · ~/.gemini                                        13 GB
  ⌄ Claude · ~/.claude                                       5.0 GB
      projects           4.3 GB   [Show]
      plugins            321 MB   [Show]
      cost-tracker.log   134 MB   [Show]
      …                  (the 6 largest, then "Everything else")
      Sessions fuxx started: 12 · 340 MB   Manage →   (Settings → Agents, M11az's list and Clean)
  › Codex · ~/.codex                                         0.9 GB

Projects
  ⌄ fuxx-cli · ~/…/fuxx-cli
      Claude sessions        210 MB   [Show]
      Worktree feature-x     1.2 GB   changes   [Show]
```

## Goals

- One page with every place fuxx and its agents keep things, each with its size, largest first.
- **fuxx:** its temp folders, downloaded updates, plugins, the browser tabs' data, logs, the rest (fonts, settings,
  history).
- **Each agent account's folder** (each agent's own folder, and each extra account's folder from M11aw), opening to
  its largest parts.
- **Each project** an open workspace has (local folders): Claude's session folder for it, and the git worktrees of its
  repository (an agent's worktrees) with whether they have changes.
- **Clean** on what fuxx made and can remake: the temp folders (the existing Clean, unchanged), the downloaded updates;
  the sessions fuxx started go through M11az's list ("Manage →").
- Every row: **Show** in Finder.

## Non-goals

- Deleting an agent's own data (its scratch, brain, caches, logs, plugins) or a worktree: shown, with Show in Finder,
  never deleted by fuxx. **Call:** Antigravity's `scratch` holds work in progress, a worktree can hold uncommitted
  work, and M11az's rule stands: what isn't fuxx's is deleted only by you. Finder is one click away.
- Per-project session sizes for agents that don't keep sessions by project folder (Codex by date, Antigravity and
  opencode in one store): those show in their agent's parts only.
- A live or background measure, history, graphs, alerts.
- SSH workspaces' remote disks.
- Disk space outside fuxx and its agents (other apps, the whole disk).

## Anti-goals (failure even if it works)

- Deleting anything that isn't fuxx's, or anything without a click on its own Clean.
- Blocking the window: measuring runs off the UI thread; the page shows what's measured as it comes.
- A cost when the page isn't open: nothing is measured until the Storage page is shown.
- Following a link out of a folder (a symlink to `/` would count the whole disk).

## Constraints and facts (checked on this Mac, 2026-12-25)

- Measuring all three agent folders (~260,000 entries, 19 GB) takes ~2.6 s warm (`du -sk`). Size is the space on
  disk (allocated blocks, as `du` and Finder's "on disk"), not the file lengths.
- Claude keeps a project's sessions in `projects/<the path with / and . as ->` (`claude::history::transcript_at`).
- The temp folders' Clean, its keep setting and `size_of` exist (temp-files chore, `fuxx_base::temp_files`); M11az's
  sessions list and Clean live in Settings → Agents.
- Accounts (M11aw): each extra account is a folder under `~/.config/fuxx/accounts/`; the system account is the
  agent's own folder.
- fuxx itself makes no worktrees; agents do (`git worktree add`), inside or beside a project.
- `preferences.rs` is over the 800-line limit (from before the rule): the page goes in its own feature folder.

## Approaches

1. **A Settings section, Storage** (chosen). Settings is where Clean already lives (temp files, sessions), a page has
   room for three groups and folding, and a measure of a few seconds fits a page you open on purpose.
2. A third view in the resources popover (`Resources   Network   Disk`). Close to the other gauges, but the popover is
   live usage every 5 s in 440 pt, and a several-second measure doesn't fit it.
3. A status bar chip with fuxx's total. One more chip on a bar short of room, for a number that changes slowly.

## The design

### Measuring (`fuxx_base`, GPUI-free)

- `disk_usage(path) -> u64`: the space on disk of a file or folder, walking without following links (a link counts
  as itself), allocated blocks (`st_blocks × 512`), unreadable entries skipped. The temp files' `size_of` moves onto it
  (one walk in fuxx).
- `parts(path, n) -> Vec<Part>`: a folder's direct entries with their sizes, largest first, the `n` largest and the
  rest summed as one "Everything else".

### The page (`crates/fuxx/src/storage/`, its own feature folder)

- **Call:** a new Settings section **Storage**, after Sessions (lede: "What fuxx and your agents keep on this Mac."),
  and the "Temp files" group moves to it from General (its row and keep setting unchanged), so one page has it all.
- On the page shown: one background job measures every place (fuxx's places, then each agent folder's parts, then each
  project's), sending results as they come; rows show "Measuring…" until theirs arrives. The results stay for the
  session; "Measured <time> ago · Measure again" at the top re-measures.
- **fuxx group** (**Call**, from the builder check: each row's folders named, none counted twice):
  - Temp files: the existing row (`Caches/fuxx/tmp`, and `tmp-dev` in a dev build).
  - Downloaded updates: `Caches/fuxx/update` (the last update's zip, unpacked app and `swap.sh`, left behind). Clean
    empties it; off while an update downloads or installs (`UpdateState::Downloading`). `fuxx.app.previous` beside
    the app isn't counted (fuxx deletes it on the next launch).
  - Plugins: `Application Support/fuxx/plugins` and `plugin-data` (removed through Settings → Plugins; Show only).
  - Browser data: WebKit's own folders for fuxx: `~/Library/WebKit/<id>`, `~/Library/Caches/<id>`,
    `~/Library/HTTPStorages/<id>*`, for the bundle id `io.github.fitzfitz.fuxx` and `fuxx` (an unbundled build); Show
    opens the largest. Show only (clearing it would sign the browser tabs out of every site).
  - Logs: `Logs/fuxx`.
  - Fonts and settings: the rest of `Caches/fuxx` and `Application Support/fuxx` (fonts, sessions, history, settings
    files). Show opens `Application Support/fuxx`.
- **Agents group** (**Call**, from the builder check): one row per agent, largest first, folded. A row's places: the
  agent's own folders that exist, and each extra account's folder (M11aw); a folder two agents share is one row
  ("Gemini and Antigravity · ~/.gemini"), and no folder is counted twice (compared by real path). opencode's places
  are its data, config and cache folders (`~/.local/share/opencode`, `~/.config/opencode`, `~/.cache/opencode`).
  Opened: with one place, its 6 largest parts and "Everything else"; with several, each place (an account's with its
  label), each with Show. Last: "Sessions fuxx started: N · size  Manage →" for that agent (M11az's record is per
  agent, so the line is too), which opens Settings → Agents at that agent's sessions list; none for an agent the
  record doesn't keep (Antigravity).
- **Projects group** (**Call**, from the builder check): a project is the git top level of each local folder fuxx
  knows in an open workspace (every terminal's current folder and every agent tab's folder), or the folder itself
  when it isn't in a repository; once each, named by its last part with the path as `~/…`, folded. Opened: Claude's
  sessions for it, summed from the Claude folders (each account's) of exactly these paths: the project, each known
  folder under it, and each linked worktree (Claude names a folder by the exact path, so a prefix match would mix
  `app` with `app-old`); then each linked worktree of its repository (`git worktree list --porcelain`, the main one
  left out) with its size and "changes" when `git status --porcelain` there isn't empty. Show for each. A project with
  nothing to show says "Nothing kept here."
- Clean asks nothing more (it only takes what fuxx made and remakes); the row shows what it freed ("Freed 37 MB").

### Testing

- Pure: `disk_usage` on a test folder (a file, a nested folder, a link to a large folder not followed, an unreadable
  folder skipped); `parts` (order, `n`, the rest summed); Claude's project folder name; the worktree list parsed from
  `git worktree list --porcelain` text; the page's rows from measured results (order, folding, "Measuring…", the
  update Clean off while one waits).
- A real-folder test: `git worktree add` in a test repo under the build folder, listed, with "changes" after an edit.
- ui-shots: `settings-storage` (both themes: the three groups, an agent opened to its parts, a project opened to a
  worktree with changes), `settings-storage-measuring` (rows before results), and a click on Manage → landing on
  Settings → Agents.
- Your check on the real Mac: open Settings → Storage; the sizes match Finder's "on disk" roughly; Show opens the
  folder; Clean on downloaded updates frees it; an agent's worktree shows in its project.

## Left to the builder

The icon (a disk), column widths, how "Measuring…" looks, names of types and files within the architecture rules
(feature folders, one public door, tests in sibling files, ≤ 800 lines), whether the measure job sends per group or
per row.
