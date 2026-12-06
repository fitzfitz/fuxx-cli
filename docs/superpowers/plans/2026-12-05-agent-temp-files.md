# Agent temp files in fuxx's folder — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every local terminal tab and agent tab gets its own temp folder under fuxx's folder through `TMPDIR`;
Settings → General shows their size, opens the folder, cleans closed tabs' folders, and deletes them on its own after
a chosen number of days; Claude and Codex are asked to use `$TMPDIR` rather than `/tmp`.

**Architecture:** A new feature folder `src/temp_files/` (pure model, a disk store, one door). A folder belongs to the
process it was made for: whoever spawns that process (`Pty::spawn` for terminals local and in the daemon,
`agent_process` for agent tabs) writes its pid into the folder. A folder whose pid is no longer running is "closed";
Clean deletes closed folders, the sweep deletes those closed longer than the setting. No tab registry, so restarts,
the daemon and two builds need no extra rules.

**Tech Stack:** Rust, GPUI; `fuxx-acp` and `fuxx-codex` crates; ui-shots scenes.

**Spec:** `docs/superpowers/specs/2026-12-05-agent-temp-files-design.md`

## Global Constraints

- Root: `~/Library/Caches/fuxx/tmp` (release; Application Support until the review moved it), `…/fuxx/tmp-dev` (debug build, `cfg!(debug_assertions)`,
  as `prompt_history::history_path_for`). Unit tests: no root (`cfg!(test)` → `None`, nothing written). ui-shots
  scenes: a `test_temp::dir` root.
- One folder per tab: `<root>/<kind>-<unix seconds>-<n>` (millis until the review), mode `0700`; `TMPDIR` = that path **with a trailing `/`**
  (as macOS's own). `kind`: `terminal`, or the agent tab's program name (`claude`, `codex`, `gemini`, `opencode`,
  `agy`, a custom agent's name with anything but `[a-z0-9-]` dropped).
- Marker files inside a folder: `.fuxx-owner` (the pid, decimal), `.fuxx-closed` (empty; its mtime is when a sweep
  first saw the owner gone).
- Only direct children of the root whose names match `<kind>-<digits>-<digits>` are ever deleted; nothing outside it.
- Clean and sweep keep: a folder whose owner pid is running (zombies don't count); a folder without `.fuxx-owner`
  younger than **10 minutes** (a tab starting). If the process list can't be read, nothing is deleted.
- Settings key `temp-files-keep = off|1d|7d|30d`, default **`7d`**; labels "Off", "1 day", "7 days", "30 days".
- The instruction, exactly: `For scratch files, use $TMPDIR, not /tmp.` — Claude stream-json via
  `--append-system-prompt`, Claude over ACP via `_meta.systemPrompt.append` on `session/new` and `session/load`, Codex
  via `developerInstructions` on `thread/start` and `thread/resume`. Gemini, opencode, agy, custom agents: nothing.
- SSH tabs get no `TMPDIR` and nothing in the UI mentions SSH.
- A chore under M11aw, built on master. Existing `.rs` files grow ≤ +50 net lines; new files ≤ 800
  (`scripts/check-file-size.sh`); new module tests in sibling `tests/` files.
- Per-task gate: `cargo test --bin fuxx`, `cargo test -p fuxx-acp -p fuxx-codex`, both `cargo clippy` runs (no new
  warnings), `cargo fmt --check`, `scripts/check-file-size.sh`. Stage files by name; no Co-Authored-By.

## Review Focus

1. The process list can't be read (`ps` fails or passes 2 s): Clean and the sweep delete nothing (Task 1 test
   `nothing_goes_without_a_process_list`).
2. A tab still starting (folder made, pid not yet written): kept for 10 minutes (Task 1 test
   `an_unowned_folder_is_kept_while_young`).
3. A daemon session that outlives a fuxx quit: its shell's pid is alive, so its folder survives Clean after relaunch
   (Task 1 test `a_running_owner_keeps_its_folder`; the daemon spawns through the same `Pty::spawn` that claims).
4. Something else in the root (your file, a symlink, a folder not named by fuxx): never deleted, and a delete never
   follows a link out (Task 1 tests `only_fuxx_named_folders_go`, `a_link_in_the_root_is_left_alone`).
5. Your own `--append-system-prompt` in a Claude tab's extra arguments: kept, fuxx's line joined to it in one flag
   (Task 3 test `your_appended_prompt_keeps_and_ours_joins`).

---

### Task 1: The temp folders (model and store)

**Files:**
- Create: `src/temp_files/mod.rs` (the door), `src/temp_files/model.rs`, `src/temp_files/store.rs`,
  `src/temp_files/tests/{mod.rs,model.rs,store.rs}`
- Modify: `src/main.rs` (`mod temp_files;`)

**Interfaces:**
- Produces (`crate::temp_files`, all `pub(crate)`):
  - `enum Keep { Off, Day1, Day7, Day30 }` (`Default` = `Day7`), `Keep::ALL`, `fn value(self) -> &'static str`,
    `fn label(self) -> &'static str`, `fn age(self) -> Option<Duration>` (Off → `None`).
  - `const INSTRUCTION: &str = "For scratch files, use $TMPDIR, not /tmp.";`
  - `fn root() -> Option<PathBuf>` (see Global Constraints).
  - `fn dir_for(kind: &str) -> Option<PathBuf>` — makes a new folder under `root()`; `None` (logged) on failure.
  - `fn claim(tmpdir: Option<&OsStr>, pid: u32)` — writes `.fuxx-owner` when `tmpdir` is a folder directly under
    `root()`; otherwise nothing.
  - `struct Tidied { removed: usize, freed: u64 }`; `fn clean() -> Tidied`; `fn sweep(keep: Keep) -> Tidied`;
    `fn size() -> u64` — blocking: call off the UI thread.
  - `fn size_label(bytes: u64) -> String` — `"0 B"`, `"812 KB"`, `"1.4 MB"`, `"2.3 GB"` (1000-based, one decimal from
    MB up).
- Inside: `model.rs` — `struct Folder { path, owner: Option<u32>, made: SystemTime, closed: Option<SystemTime> }`,
  `enum Why { Clean, Sweep(Keep) }`, `fn to_delete(folders, alive: Option<&HashSet<u32>>, now, why) -> Vec<&Path>`,
  `fn newly_closed(folders, alive, now) -> Vec<&Path>`, `fn dir_name(kind, now, n) -> String`,
  `fn is_ours(name: &str) -> bool`. `store.rs` — `root_for(home, dev)`, `new_dir(root, kind, now)` (on an existing
  name, the next `n`), `claim_under(root, tmpdir, pid)`, `scan(root) -> Vec<Folder>`, `mark_closed(dir)`,
  `tidy(root, alive, now, why) -> Tidied` (stamps newly closed, then deletes), `size_of(root) -> u64` (no links
  followed). The door's blocking calls read `alive` from `crate::procs::ps_table()` (non-zombie pids).

- [ ] **Step 1: Write the failing tests** (`src/temp_files/tests/`):
  - `model.rs`: `nothing_goes_without_a_process_list` (`alive: None` → empty for Clean and Sweep);
    `a_running_owner_keeps_its_folder`; `an_unowned_folder_is_kept_while_young` (9 min kept, 11 min goes on Clean);
    `clean_takes_every_closed_folder`; `sweep_waits_the_chosen_days` (closed 6 d kept and 8 d gone at `Day7`; `Off`
    deletes nothing); `only_fuxx_named_folders_go` (`is_ours("claude-1796400000000-3")` true; `"notes"`,
    `"claude-x-1"`, `"claude-1-2-3"` false); `keep_round_trips` (`value`/`label` for `ALL`, default `Day7`);
    `size_label_reads_well` (0 → `"0 B"`, 812_000 → `"812 KB"`, 1_400_000 → `"1.4 MB"`, 2_300_000_000 → `"2.3 GB"`).
  - `store.rs` (in a `test_temp::dir`): `new_dirs_are_private_and_unique` (two at the same millisecond differ; mode
    `0700`); `claim_writes_only_under_the_root` (a path elsewhere gets no `.fuxx-owner`); `tidy_stamps_then_deletes`
    (first Sweep run stamps `.fuxx-closed`, deletes nothing at `Day1`; with the stamp's mtime set 2 days back, the
    next run deletes it and `freed` counts its bytes); `a_link_in_the_root_is_left_alone` (a symlink to an outside
    folder named like ours: the outside folder's files remain).
- [ ] **Step 2: Run** `cargo test --bin fuxx temp_files` — Expected: FAIL (module missing).
- [ ] **Step 3: Implement** the model, the store and the door with the signatures above.
- [ ] **Step 4: Run** `cargo test --bin fuxx temp_files` — Expected: PASS; then the per-task gate.
- [ ] **Step 5: Commit** `Temp files: per-tab folders, owners, Clean and sweep`.

### Task 2: Tabs start with their folder

**Files:**
- Modify: `src/workspace.rs` (`session_env` gains `temp: Option<&Path>`; callers at ~1780 and ~1874 pass
  `temp_files::dir_for("terminal")`, or `None` for an SSH session — the same test `ssh_login_env(&saved)` makes; test
  callers pass `None`), `src/pty.rs` (`Pty::spawn`: read `cmd.get_env("TMPDIR")` before spawning, then
  `temp_files::claim(…, pid)`), `src/agent_tab.rs` (~2955: `TMPDIR` from `temp_files::dir_for(<program name>)` added
  to `env`), `src/agent_process.rs` (~359: `temp_files::claim(<TMPDIR in env>, child.id())`)

**Interfaces:**
- Consumes: `temp_files::{dir_for, claim}` (Task 1).
- Produces: every non-SSH terminal (local and daemon) and every agent tab process has `TMPDIR` = its folder + `/`,
  and that folder's `.fuxx-owner` holds its pid.

- [ ] **Step 1: Write the failing tests:** in `workspace.rs` tests, `session_env_sets_tmpdir_when_given`
  (`Some("/r/terminal-1-1")` → `("TMPDIR", "/r/terminal-1-1/")` in `set`; `None` → no `TMPDIR` key, and not in
  `remove`); in `pty.rs` tests, `the_child_sees_its_tmpdir` (`/bin/sh -c 'printf %s "$TMPDIR"'` with it set prints
  it).
- [ ] **Step 2: Run** them — Expected: FAIL (`session_env` takes 7 arguments).
- [ ] **Step 3: Implement** as listed in Files.
- [ ] **Step 4: Run** the tests and the per-task gate — Expected: PASS. Manual (a debug build): a new terminal tab,
  `echo $TMPDIR` shows `…/fuxx/tmp-dev/terminal-…/` and that folder's `.fuxx-owner` is the shell's pid (`echo $$`);
  an SSH tab's `$TMPDIR` is your Mac's usual one.
- [ ] **Step 5: Commit** `Temp files: terminals and agent tabs start with their folder`.

### Task 3: The instruction line

**Files:**
- Modify: `src/providers/claude.rs` (`argv`: `--append-system-prompt` joins the fuxx-owned flags at ~140; its value
  is `temp_files::INSTRUCTION`, or `<yours>\n\n<INSTRUCTION>` when `extra_args` carried one),
  `crates/fuxx-acp/src/profiles/mod.rs` (`AcpProfile::instructions_meta(&self, text: &str) -> Option<Value>`,
  default `None`), `crates/fuxx-acp/src/profiles/claude.rs` (returns `{"systemPrompt": {"append": text}}`),
  `crates/fuxx-acp/src/wire/types.rs` (`new_session` and `load_session` take `meta: Option<Value>`, written as
  `_meta`), the crate's session options (an `instructions: Option<String>` the app sets to `INSTRUCTION`),
  `crates/fuxx-codex/src/session/mod.rs` (options gain `developer_instructions: Option<String>`; `open_new` and the
  resume request send `"developerInstructions"` when set), `src/providers/acp/*` (pass `INSTRUCTION` into both
  crates' options)

**Interfaces:**
- Consumes: `temp_files::INSTRUCTION` (Task 1). The crates never name it: they take the text.
- Produces: the line reaches Claude (both modes) and Codex at start and resume; other agents unchanged.

- [ ] **Step 1: Write the failing tests:** `claude.rs` `argv_appends_the_tmpdir_line` (one `--append-system-prompt`
  followed by `INSTRUCTION`) and `your_appended_prompt_keeps_and_ours_joins` (`extra_args` `["--append-system-prompt",
  "Be brief."]` → one flag, value `"Be brief.\n\nFor scratch files, use $TMPDIR, not /tmp."`); `fuxx-acp`
  `claude_new_session_appends_the_line` (`_meta.systemPrompt.append` equals the text; the generic profile's
  `session/new` has no `_meta`); `fuxx-codex` `thread_start_carries_developer_instructions` (and absent when `None`).
- [ ] **Step 2: Run** `cargo test -p fuxx-acp -p fuxx-codex && cargo test --bin fuxx providers::claude` — Expected:
  FAIL.
- [ ] **Step 3: Implement** as listed in Files.
- [ ] **Step 4: Run** the tests and the per-task gate — Expected: PASS. Manual: a Codex tab in plan mode and default
  mode, ask "What does your developer message say about scratch files?" — it quotes the line (if a turn's
  `collaborationMode` hides it, say so in the docs; don't change `turn/start`).
- [ ] **Step 5: Commit** `Temp files: Claude and Codex are asked to use $TMPDIR`.

### Task 4: Settings and the sweep

**Files:**
- Modify: `src/appearance.rs` (`pub temp_files_keep: Keep` from `temp-files-keep` via `choice_from_entries`, default
  `Keep::Day7`), `src/prefs.rs` (`temp_files_keep_values(Keep) -> Vec<String>`, empty for the default),
  `src/preferences.rs` (`Control::TempFiles`, `Control::TempKeep`; a General group **"Temp files"** after "Updates";
  labels "Temp files" / "Delete closed tabs' files after"; notes "Scratch files from your terminals and agents, a
  folder per tab. Clean removes the folders of tabs you've closed." / "Off keeps them until you press Clean."; search
  terms `temp`, `tmp`, `tmpdir`, `scratch`, `clean`; `TempKeep` via `choice_switch`), `src/main.rs` (~1403: a sweep
  at start, then every hour, reading `Appearance::temp_files_keep` each time, run off the UI thread)
- Create: `src/temp_files/row.rs` (the `TempFiles` row: `<size_label>` or "…" while measuring, an **Open folder**
  button — `/usr/bin/open <root>` after making it — and a **Clean** button; the size is measured when the General
  page shows and again after Clean)

**Interfaces:**
- Consumes: `temp_files::{Keep, clean, sweep, size, size_label, root}` (Task 1); `choice_switch`, `apply`
  (`src/preferences.rs`).
- Produces: `Appearance::temp_files_keep: Keep`.

- [ ] **Step 1: Write the failing tests:** `appearance.rs` `temp_files_keep_reads_and_defaults` (missing → `Day7`;
  `"off"` → `Off`; `"2d"` → `Day7` with a warning); `preferences.rs` the existing every-control-once test extended,
  plus `general_has_the_temp_files_group` (General's groups end with "Temp files": `[TempFiles, TempKeep]`) and the
  palette finding "tmp" → General.
- [ ] **Step 2: Run** `cargo test --bin fuxx appearance preferences` — Expected: FAIL.
- [ ] **Step 3: Implement** as listed in Files.
- [ ] **Step 4: Run** the tests and the per-task gate — Expected: PASS.
- [ ] **Step 5: Commit** `Temp files: Settings row, Clean, and deleting after N days`.

### Task 5: Scenes, review, docs

**Files:**
- Modify: `src/ui_shots/overlays.rs` (or a new sibling scenes file if it would pass +50)
- Modify: `docs/01-Overview/12 - Scope.md`, `docs/04-Development/97 - Milestone 11aw - Accounts.md`,
  `docs/04-Development/40 - Roadmap.md`, `docs/06-Progress-Log/60 - Progress Log.md`,
  `docs/01-Overview/11 - Features.md`

- [ ] **Step 1: Scenes** (both themes): `prefs-temp-files` (General scrolled to the group, a fixed size "1.4 MB", "7
  days" chosen). Run: `scripts/ui-shots.sh --changed <base>` and the new scene — Expected: all pass; look at the PNGs.
- [ ] **Step 2: The whole-branch review** (most capable model), one fix pass (each fix RED→GREEN), the scenes again.
- [ ] **Step 3: Docs:** Scope — a line: tabs' temp files live in fuxx's folder (local only; agents' own folders and
  literal `/tmp` paths not covered). Note 97 "Chore after M11aw: temp files" (what was built, the rulings: per-tab
  folders, pid ownership, 7-day default, the line for Claude and Codex only), on-screen check items continuing the
  note's numbering: a terminal's `echo $TMPDIR`; an agent asked to write a scratch file puts it there; Settings shows
  the size, Open folder opens it, Clean empties closed tabs' folders and leaves an open tab's. Roadmap line,
  Progress Log entry, a Features line.
- [ ] **Step 4: Commit** `Temp files: scenes and docs`; grep the outgoing diff for private names and emails; delete
  the PNGs, `target/ui-shots/failed`, and any test folders at the end.
