# Icons: file logos, agent marks and icons in menus — design

**Date:** 2026-12-04 · **Kind:** chore batch under M11aw (your call: "Chore under M11aw"), built on master, recorded in
note 97 "Chores after M11aw". · **Status:** approved in the browser mockups ("go with B", "all good, use them
everywhere").

## Intent

Your words: "now let's enrich our icons" → "it looks plain, make it easier to scan". fuxx should be quicker to read at
a glance: what kind of file a row is, which agent a tab runs, what a menu row does. Success is a person finding the
Python file, the Codex tab or Split Right by its picture before reading its words.

## Goals

1. **File logos everywhere a file is named.** Each file and folder shows its kind's full-colour logo from the
   Material icon set (VS Code's "Material Icon Theme", MIT): Rust's crab, React, Python, a `src` folder, … In: the
   Files tree (files and folders), file tabs, Changes (both groups), the ⌘K palette's file rows, and file chips (the
   composer's and the agent's file pills). Wherever fuxx draws the generic page or folder icon to stand for one
   particular file or folder today, it becomes that file's logo.
2. **Agent marks for every built-in agent.** Codex, opencode and Gemini get their own marks in place of their letter
   tiles, drawn the way Claude's and Antigravity's are today, everywhere a letter tile shows now (tabs, the + menu,
   the usage popover and its strip, agent rows, the edit ledger). **Sidebar rows** (your call, 2026-12-04): line two's
   agent glyph ("✳ Claude", "◆ Codex") becomes a small inline mark for all five agents; the workspace's colour avatar,
   its badge and close × stay as they are.
3. **Icons in Settings and in every menu.** Each Settings section gets an outline icon before its name; every row of
   every right-click and ⋯ menu gets one (tab, pane, sidebar row / workspace, Files, Changes, the browser pane, the
   agent box's menus where rows have none yet). These come from fuxx's own outline set (Lucide), tinted like today's.

## Non-goals

- No icon theme setting or choice between sets; no downloading icons at run time.
- No change to the app's own icon, the terminal's prompt glyphs, or Lucide's look (weight, size) elsewhere.
- Added `custom-agent` agents keep their letter tiles (fuxx has no mark for them).
- No new menu rows or actions: only icons on what exists.

## Anti-goals (a failure even if it works)

- An icon that can't be seen on a theme (light or dark).
- Rows that jump or misalign: every icon fills the slot today's icon fills, at the same size; menu rows without a
  fitting icon keep an empty slot so names line up.
- A slower Files tree or palette: each logo is drawn once per size and reused (as `src/logos.rs` does).
- Shipping the whole 1147-icon set, or any icon or mark without its licence and notice.

## Approaches (decided)

- **A — outline shapes tinted by type** (fuxx's Lucide set, the theme's colour per kind). Same style as the rest of the
  app, follows every theme. Not picked.
- **B — full-colour language logos** (the Material set). The fastest to recognise; fixed brand colours, a filled
  style beside fuxx's outlines, more files to ship, light variants needed. **Picked by you** ("go with B") after its
  cost was laid out: scanning speed over one look.
- **C — shapes only, one quiet grey** (today's "Files A" calm, new shapes). Helps scanning least. Not picked.

B replaces part of M11v part 4's "Files A" call: the tree's icons are no longer one quiet grey. Changed files keep
their git colour in their **names and marks** (the letter at the right), as now; the colour of the icon is now its kind's.

Agent marks and menu icons had one sensible way each and were approved as shown.

## Constraints

- **Drawing:** GPUI's `svg()` paints one colour (tinted); multi-colour logos are drawn as images (`img()`), as
  `src/logos.rs` already does for Claude and Antigravity (`sized_svg` + a per-size image cache). That machinery is to be
  **shared**, not copied: one place that turns an embedded SVG into a cached image at a size, used by agent marks and
  file logos alike (the repo's reuse rule).
- **Light theme:** where the Material set ships a `_light` variant of an icon (50 do, e.g. `toml_light.svg`), the light
  theme uses it; otherwise the one icon serves both. A single-colour agent mark (OpenAI's) is tinted with the theme's
  text colour (dark on light, light on dark); opencode ships `mark.svg` and `mark-light.svg` and is chosen by theme.
- **Architecture rules for new code** (note 50): the file-logo rules are new code — their own feature folder with one
  door (e.g. `src/file_icons/`: the pure name → icon table, the embedded assets, the drawing), tests in sibling files,
  files ≤ 800 lines; existing big files (`right_sidebar.rs`, `tab_bar.rs`, …) only gain the call, within their +50 cap.
- **Provider-specific code stays in provider files:** an agent's mark is named in its own provider/profile info
  (`ProviderInfo::logo`, as Claude's and agy's are), never in generic drawing code.
- **Sources and licences:**
  - Material icons: `github.com/material-extensions/vscode-material-icon-theme` (MIT, "Copyright (c) 2025 Material
    Extensions"), a pinned release; its `LICENSE` copied beside the subset, and a NOTICE saying the logos are their
    owners' trademarks.
  - Codex: Simple Icons `openai` (CC0) from **v15.22.0**, the last release that has it (removed in 16.0.0; your call,
    2026-12-04, to use that copy; NOTICE names the version). Gemini: Simple Icons `googlegemini` (CC0, brand colour
    `#8E75B2`) at 16.38.0, the version Claude's came from. opencode: `packages/identity/mark.svg` and `mark-light.svg`
    from `github.com/anomalyco/opencode` (MIT), at a pinned commit. Each gets its line in `assets/logos/NOTICE.md`.
- **Never "ACP"** on screen; the menus' words stay as they are.

## The parts of the how you decided

- File logos from the Material set, everywhere a file or folder is named (goal 1's list).
- Agent marks: OpenAI's for Codex, Gemini's sparkle, opencode's own. Sidebar: the inline mark on line two, not the
  avatar.

## Calls I made (after the builder check)

- **No new tile behind marks.** Claude's and agy's logos are drawn bare at every site today (tab tile, agent rows,
  + menu, empty state); the three new marks join that same `logo` path and look the same. The mockup's bordered tile
  was illustration only.
- **"Every menu" means the shared menu too.** The icon goes on the shared menu row (`context_menu.rs`'s item), so the
  terminal's, file tab's, Preview's and agent chat's menus (Copy, Paste, Add to Chat, …) gain icons along with the
  listed ones; plus the + new-tab menu and the agent box's model/mode/attach menus where rows have none.
- Settings sections: General → settings (gear), Agents → bot, Appearance → palette, Sessions → layers, Browser → globe,
  Sound → volume, Plugins → puzzle (as in the mockup).
- Menus: an icon on every row, Close (and other destructive rows) in the danger colour with its icon, an empty slot
  where nothing fits.

## Left to the builder

- **The subset and its table.** About 60–80 icons: the common languages (Rust, TypeScript/TSX, JavaScript/JSX, Python,
  Go, Ruby, Swift, Kotlin, Java, C/C++/headers, C#, PHP, Lua, shell, HTML, CSS/SCSS, Vue, Svelte, SQL), data and config
  (JSON, YAML, TOML, XML, `.env`, lock files), docs and media (Markdown, README, LICENSE, text, PDF, images), special
  names (`Cargo.toml`/`Cargo.lock`, `package.json`, `Dockerfile`, `Makefile`, `.gitignore`/`.gitattributes`, …), and
  folders (`src`, `test(s)`, `assets`/`images`, `docs`, `scripts`, `.github`, `node_modules`, `target`/`dist`/`build`,
  `config`), each open and closed; a default file and a default folder (`folder-base`, `folder-base-open`). Which icon a
  name gets follows the Material set's own manifest (its file-name, extension and folder-name tables), copied for the
  subset: an exact file name first, then the longest extension, then the default; folder names likewise; any case.
- The Lucide icon for each menu row (in the mockup's spirit), and adding those Lucide files to `assets/icons/lucide`.
- Sizes per place (match today's slot in each), and the scenes to add or update.
- Whether Activity and the agent's tool rows, which name files in text, also gain the logo where they show the generic
  file icon today (goal 1 says yes wherever the generic icon stands for one file).

## How it's checked

- Unit tests: the name → icon table (exact names before extensions, longest extension, case, dotfiles, folders open
  and closed, the default), the light-variant choice, every icon the table names is embedded (no missing file), each
  built-in agent has a mark and an added one has none.
- Scenes: the Files tree, a file tab, Changes, the ⌘K file list, file chips, Settings' nav, each menu, agent tabs and
  sidebar rows for all five agents — in both themes.
- Your on-screen check (note 97): the tree scans faster; marks on every agent; icons in Settings and menus; nothing
  vanishes on the light theme.
- Docs: note 97 "Chores after M11aw", the Progress Log, `assets/logos/NOTICE.md` and the Material NOTICE; Features
  gains a line.
