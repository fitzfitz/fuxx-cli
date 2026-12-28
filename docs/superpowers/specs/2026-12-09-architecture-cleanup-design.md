# Architecture cleanup: fuxx as layered crates with self-registering features (design, 2026-12-09)

## Intent

Your words: "I want to make our codebase the best practice, easy to read, file not bloated, clear categorization and
separation, clear intent and reusable"; then, on the first target, "we can do better than this, do very deep
research"; on the second, "fold both in" (events between features, fewer crates) and "keep the prefix".

Why: the rules of 2026-12-03 ([[50 - Agentic Workflow]], "Architecture rules for new code") say what new code should
look like, but they govern new code only, and "existing files move only in a milestone planned for it". No such
milestone exists. Most of `src/` predates the rules, and some code written after them still lands flat (19 top-level
`agent_*` files since 2026-12-03). This design is the target that milestone (a short series of them) moves to.

Nothing a user sees changes. The app behaves the same before and after; the proof is the same tests passing and the
screenshot scenes matching their reference fingerprints.

## What the codebase looks like today (measured 2026-12-09)

- One binary crate, ~320k lines: 234 flat files in `src/` plus a few folders; `crates/fuxx-acp`, `crates/fuxx-codex`.
- 123 files over 800 lines (85 after tests leave them; 29 of those are screenshot scenes). 22 files over 2,000 lines of
  code alone: `file_tab.rs` ~9.8k, `agent_tab.rs` ~7.3k, `workspace.rs` ~5k, `terminal_view.rs` ~4.4k.
  ~75k lines of tests sit inside code files. `ui_shots/` is 71k lines and reaches into 127 modules.
- **One dependency cycle holds 150 of 203 modules (~89% of the code outside the screenshots).** Its centre is
  `Workspace`: ~124 fields, `impl Workspace` in 32 other files, imported by 35 modules.
- Adding a tab kind touches ~22 files: 34 `match`es over `TabKind` in 14 files, four parallel tab maps
  (`sessions`, `browser_tabs`, `file_tabs`, `agents`), a 13-variant `Overlay` enum, a fixed right-sidebar `Panel` enum.
- Settings: one `Appearance` global (37 public fields) read 196 times in 55 files; adding a setting touches
  appearance.rs, prefs.rs and preferences.rs, and config imports feature types.
- 248 key bindings all in `main.rs`; 239 actions in 21 `actions!` lists.
- 106k lines never mention GPUI, but only 19k are GPUI-free through their dependencies: 33 small edges (`home_dir`,
  `hsla`, `temp_files::claim`, a few constants, `Logo`, `AccountId`) tie the rest to GPUI code.
- Duplicates: two capped process runners plus ~30 uncapped `.output()` calls; ~15 home-folder lookups; 8 menus that
  each anchor and dismiss themselves; 8 copies of up/down list stepping; 5 hand-rolled list filters.

## Goals

1. **Layered crates** (the tree below): every crate's dependencies point down a layer, never sideways between
   features. Cargo enforces it: a cycle between crates can't compile.
2. **Self-registering features.** `fuxx-workspace` defines the traits (`TabItem`, `Panel`, `Overlay`, `StatusItem`,
   `Session`) and their registries and names no feature. Each feature crate registers itself in `init(cx)`; the
   binary calls every `init`. Adding a tab kind = one `impl TabItem` + one `register` call in its own crate.
3. **Events between features, never direct calls.** A feature emits a past-tense fact (`StatusChanged`,
   `FileEdited`, `OpenRequested`, `QuestionAsked`, …) on the workspace bus; others subscribe in their `init`. Shared
   actions and cross-feature event types live in `fuxx-workspace/events`.
4. **Each feature owns its parts:** its settings keys (parsed through the `Setting` trait), its key bindings, its
   status items, its scripting methods, its screenshot scenes, all registered in `init`.
5. **Lean files:** ≤ 800 lines of code per file (tests excluded), a `//!` header on every file saying what it owns
   and what it must not do, tests in a sibling `foo_tests.rs`.
6. **One of each shared piece:** one capped process runner, one paths helper, one anchored menu, one list stepper,
   one filter box (in `fuxx-base` / `fuxx-ui`).
7. **Enforced, not by convention:** `cargo xtask tidy` (also run as a `#[test]`) and cargo-deny check the rules on
   every gate.
8. **ARCHITECTURE.md** at the repo root replaces STRUCTURE.md: a short codemap per crate plus the invariants, kept
   true by `xtask tidy`.

## Non-goals / anti-goals

- **No behaviour change.** No new feature, no UI change, no setting renamed, no file format changed (config,
  sessions.json, plugin manifests, the scripting protocol, the daemon wire stay byte-compatible).
- **Not a user plugin system.** "Self-registering" is internal: every feature is compiled into the one `fuxx` binary;
  nothing loads at runtime. User plugins (M11y–M11z, M11au) are untouched.
- **Merging duplicates keeps each caller's behaviour** (my call): the shared process runner has an uncapped mode, and
  today's uncapped calls use it (adding caps is a later, separate decision); a shared menu, list stepper or filter
  box takes options for each real difference (dismissal, wrap-around, matching) instead of settling on one.
- No release per phase: a cleanup milestone merges to master and ships with the next feature release (my call,
  per the "no release without app changes" rule's spirit; nothing a user sees changes).
- No published crates; internal crates are path dependencies only.
- No new runtime dependencies. New dev tooling only: `xtask` (in-repo), cargo-deny, cargo-shear.
- Anti-goal: a cleanup that stalls features for weeks, or a long-lived branch that every other branch conflicts with.
- Anti-goal: crates so fine that the graph becomes a chain or Cargo.toml churn dominates (the modular-monolith
  article's warning); merge what changes together.

## The target

```
fuxx-cli/
├── Cargo.toml            virtual manifest: members = crates/* + xtask; default-members = crates/fuxx;
│                         [workspace.dependencies] (internal crates too) · [workspace.lints]
├── ARCHITECTURE.md       codemap + invariants (replaces STRUCTURE.md)
├── xtask/                `cargo xtask tidy`: //! headers, 800-line cap, layer rules, no feature→feature deps,
│                         lint conformity; cargo-deny (gpui only in layers 2–4); cargo-shear
└── crates/
    │  ── 0 · FOUNDATION ─────────────────────────────── no GPUI
    ├── fuxx-base/        ids (SessionId, TabId, AccountId…) · paths (home, ~ display) · proc (one capped
    │                     runner) · temp_files · config (key = value reader, includes, the Setting trait)
    │                     · test_temp
    │  ── 1 · CORES ──────────────────────────────────── no GPUI · data-driven tests at the boundary
    ├── fuxx-wire/        pure protocols over private sockets: scripting (requests, replies, events, waits)
    │                     · daemon frames + versions · private-socket rules
    ├── fuxx-term/        engine (alacritty core, grid snapshot, keys, mouse, links, colours) · pty · scan
    │                     (OSC 9 / 133, status heuristics) · blocks · vt_snapshot · procs (what runs, ports)
    │                     · session (local · daemon client · SSH target/hosts/control) · daemon (the service)
    ├── fuxx-agent/       fuxx's agent event language · conversation · steps · activity (command reader, check
    │                     outcomes) · lanes · providers (Claude, agy translators + fixtures) · process
    ├── fuxx-acp/         (exists) ACP client
    ├── fuxx-codex/       (exists) Codex app-server client
    ├── fuxx-git/         status · stage · commit · branches · sync · graph + lanes
    ├── fuxx-text/        highlight · diff + cards · row map · outline · live lines · edit ledger · markdown
    │                     (reader + agent subset) · mermaid blocks
    ├── fuxx-plugins/     manifest · source · fetch · store · plugin settings · plugins.zsh
    │  ── 2 · GPUI SHARED ──────────────────────────────
    ├── fuxx-ui/          theme · tokens · hsla · icons · logos · status marks · festive · components (anchored
    │                     menu, list stepper, filter box, overlay panel, menu row, scrollbar, hover delay, caret
    │                     blink) · platform (macOS: banners, reduce motion, sounds, app icon, drag out, web view)
    ├── fuxx-workspace/   the shell; names no feature
    │   ├── model/        workspaces → panes → tabs, split tree, drag gaps, groups, restore, adopt
    │   ├── registry/     traits TabItem · Panel · Overlay · StatusItem · Session + their registries
    │   ├── events/       shared actions + cross-feature events + the bus
    │   ├── scripting/    the socket server; features register their own methods (browser.* etc.)
    │   └── views/        window, panes, tab bar, sidebar, title area, status bar, overlay layer, chrome cache
    │  ── 3 · FEATURES ───────────────────────────────── lib.rs = init(cx) · model/ · views/ · settings · shots/
    ├── fuxx-terminal-ui/ terminal tab · cards · blocks view · cursor look · command names · activity panel
    ├── fuxx-agent-ui/    tab/ · box/ · cards/ · activity/ · lanes/ · accounts/ · sessions/ · usage · plan
    ├── fuxx-file-ui/     file tab (code, diff, find, selection) · preview (md, mermaid render) · ask · notes
    │                     · Files panel (tree, menu, icons)
    ├── fuxx-git-ui/      Changes panel · Graph panel · branch switcher · branch bar · commit line
    ├── fuxx-browser-ui/  browser tab · bar · history · link routing · auto open · probes
    ├── fuxx-app-ui/      palette · help · welcome · preferences (+ plugins page) · update · notifications list
    │  ── 4 · COMPOSITION ROOT ─────────────────────────
    └── fuxx/             main.rs (argv → app / cli / mcp / daemon) · app.rs (every init(cx) in order, the default
                          key map) · cli/ · mcp/ (thin clients over fuxx-wire) · the ui-shots runner
```

18 crates (2 exist). Grouping rule, from the modular-monolith article: **one crate when parts change together,
separate crates when they are truly independent.** So mux, the daemon and SSH sessions sit in `fuxx-term`; config sits
in `fuxx-base`; platform sits in `fuxx-ui`; actions and events sit in `fuxx-workspace` (every feature depends on it
anyway); the small, quiet screens share `fuxx-app-ui`. The core crates stay apart because the current cycles run
through them.

Inside a crate: `lib.rs` is the only public door (the rest `pub(crate)`); kind folders per the 2026-12-03 rules
(`model/`, `services/`, `views/`, `components/`), at most 3 folder levels under `src/`; a folder only when it has 3+
files. Crate folder name = crate name, always with the `fuxx-` prefix (your call).

### Events

```
fuxx-terminal-ui ──emit──► StatusChanged{session, Waiting} ──► bus ──► sidebar marks, tab marks, status bar,
                                                                     notifications, activity panel
fuxx-agent-ui ────emit──► FileEdited{path, by, reason} ────────────► file tab live lines, Changes panel
any feature ──────emit──► OpenRequested{Link | File | Browser} ─────► the crate that registered that kind
fuxx-agent-ui ────emit──► QuestionAsked{tab, text} ─────────────────► notifications, sidebar ring
```

Built on what GPUI already gives and fuxx already uses (`EventEmitter`, `cx.emit`, `cx.subscribe`; 14 views today).
Events are past tense, carry everything a subscriber needs, and use typed ids from `fuxx-base`.

### Invariants (written into ARCHITECTURE.md, checked by `xtask tidy`)

1. Dependencies point down only: 0 ← 1 ← 2 ← 3 ← 4. No layer-3 crate depends on another layer-3 crate.
2. `gpui` appears only in layers 2–4 (cargo-deny `wrappers`).
3. `fuxx-workspace` names no feature: no `fuxx-*-ui` dependency, no feature type in its code.
4. A crate's `lib.rs` is its only public API.
5. Code files ≤ 800 lines (tests excluded; an explicit opt-out marker for a reviewed exception), `//!` header first.
6. No blocking process or file I/O on the UI thread (`disallowed_methods` in clippy.toml, where it can be expressed).

## Approaches considered

1. **Folders only, one app crate** (the first draft; Warp's layout). Cheapest move. Rejected: boundaries hold only by
   convention; fuxx is that layout today and ended with a 150-module cycle (Helix's docs report the same decay).
2. **Many small crates, one per feature and per core, with glue files in `workspace/`** (~30 crates; the second
   draft). Enforced boundaries, but the workspace still depends on every feature, and Cargo churn is high.
3. **Layered crates + self-registering features + events, ~18 crates, merged where parts change together**
   (Zed's registration model, WezTerm's `Pane`/`Domain`-like session trait, rust-analyzer's written invariants, the
   modular-monolith article's crate-count rule and events). **Chosen** (your "fold both in").

## Sources

Zed (`crates/workspace/src/{item,dock,modal_layer,status_bar,workspace}.rs`, `crates/terminal_view`, `crates/zed`,
`crates/zed_actions`, `tooling/xtask`); rust-analyzer `docs/book/src/contributing/{architecture,style}.md` and
`xtask/src/tidy.rs`; matklad: Large Rust Workspaces, ARCHITECTURE.md, How to Test, Delete Cargo Integration Tests,
Fast Rust Builds, Inline in Rust; WezTerm `mux/src/{pane,domain,lib}.rs`; Alacritty `alacritty_terminal/src/event.rs`;
Helix `docs/architecture.md`; Warp `AGENTS.md`; TokyoXl, "Building a Production-Ready Modular Monolith in Rust"
(Medium, 2025-10-12); rustc-dev-guide "Parallel compilation"; the Rust 2025 compiler performance survey; cargo-deny
bans `wrappers`. Not verified: any measured rebuild-time gain from splitting crates (we measure our own).

## Constraints

- **Proof of no behaviour change**, on the normal milestone rhythm: the per-task gate (`cargo test --workspace`, both
  clippy runs, `cargo fmt --check`, the size check), and the full `scripts/ui-shots.sh` twice per milestone (before
  the review and after the fix wave). In this work a scene that "looks different" from `tests/ui-shots-ref/` is a
  failure to explain and fix, not a note (my call; the script itself keeps only reporting).
- **Moves conflict with every open branch.** A cleanup milestone runs alone: before it starts, every other branch and
  worktree is merged or parked, and no other session builds in this repo until it merges. At the start of each
  milestone the session lists open branches/worktrees (today: `m11ai-task9-wip`, 2 commits not on master; the
  `.worktrees/m11ba-idle-tabs` worktree, already merged) and asks you before removing any (my call).
- **Every commit builds and passes the tests** (bisectable). A move commit may carry only the edits the move needs to
  compile (paths, `pub(crate)`, `mod` lines); logic changes go in their own commits. Rename detection survives small
  edits; large mechanical commits go into `.git-blame-ignore-revs` (my call).
- **`scripts/check-file-size.sh` must understand moves:** today it treats a moved file as new (over 800 → FAIL). It
  needs rename detection (`git diff -M`) and the test-file exemption for `*_tests.rs` before the first move.
- GPUI stays the pinned git rev; no upgrade inside this work.
- The bundle script, release workflow and gate commands change their paths once (root `src/` → `crates/fuxx/`); the
  app bundle keeps its bundle id and signing so UserNotifications keep working (M11c).
- Provider quirks stay in provider files: Claude/agy specifics live in `fuxx-agent/providers/<agent>`, generic code
  asks.
- Never "ACP" in user-facing words (unchanged; this work adds none).
- Measure, don't assume: `cargo build --timings` and a touch-one-file rebuild, before the first extraction and after
  each phase, recorded in the milestone note.

## Phasing (my proposal; the order and pacing are yours to confirm)

Each milestone has 4–7 tasks, built per [[50 - Agentic Workflow]] "How a milestone is built"; a phase may take more
than one milestone (2a, 2b, …). **Big files are split as they move** (my call, from your "file not bloated"): a file
moving into a crate leaves as files ≤ 800 lines of code, so the splitting is spread over phases 2–4, not a phase of
its own. The opt-out marker is a rare exception (e.g. a data table), listed in the milestone note for you to approve
at the end review. Rough size: phase 1 one milestone, phase 2 two, phase 3 two, phase 4 two or three (`file_tab.rs`
and `agent_tab.rs` alone are ~17k lines of code to split): **about 7–8 milestones in all**.

1. **Groundwork, no new crates yet.** Root `src/` → `crates/fuxx/` (virtual manifest); tests out into `*_tests.rs`;
   `#[path]` children into real folders; `check-file-size.sh` taught renames; `xtask tidy` in report-only mode;
   `fuxx-base` with the GPUI-tying helpers moved down (one runner, one paths helper, temp files, ids); baseline
   build timings.
2. **Cores out.** Cut the back-edges (git_branch's runner vs its `impl Workspace`, file_tab's text helpers, config
   importing feature types, `status`→`cli`, `api`→`agent_conversation`, terminal ↔ daemon_client) and extract
   `fuxx-wire`, `fuxx-git`, `fuxx-text`, `fuxx-plugins`, `fuxx-term`, `fuxx-agent`.
3. **The shell.** `fuxx-ui` (one menu, one stepper, one filter box) and `fuxx-workspace` with the traits, registries,
   bus and settings trait; tab kinds move onto `TabItem` one at a time (`TabKind` and the four maps go), panels onto
   `Panel`, overlays onto `Overlay`.
4. **Features out.** The six `fuxx-*-ui` crates with their `init`, settings, key bindings and screenshot scenes;
   `ui_shots/` dissolves into per-crate `shots/`; `xtask tidy` turns strict; ARCHITECTURE.md replaces STRUCTURE.md.

**Order (your call, 2026-12-09):** Arch 1 (phase 1) → Arch 2a → Arch 2b (phase 2) → M11bb → M11bc → M11bd → M11be
→ Arch 3a → Arch 3b (phase 3) → M11bf → Arch 4a → Arch 4b (→ Arch 4c if needed) (phase 4). M11bb–M11be are built
into `fuxx-term` and the other cores once they exist; M11bf (agent tabs calling each other) comes after the shell
phase because it builds on the tab registry and the events. Feature code written between phases follows the
2026-12-03 rules inside the crate it will end in (`crates/fuxx/` until its feature crate exists). The names
"Arch 1 … 4b" are my call. **Since 2026-12-27 phase 4 is four milestones, 4a–4d**
(`2026-12-27-arch4a-browser-out-design.md`).

## Success, measured at the end

- No file over 800 lines of code without a reviewed opt-out marker; every file has a `//!` header.
- `fuxx-workspace` depends on no feature crate; `TabKind`'s 34 matches and the four tab maps are gone.
- Adding a tab kind, panel or overlay touches one crate (checked by writing down what a hypothetical new kind needs).
- `xtask tidy`, cargo-deny and cargo-shear pass in the gate; the vault's architecture rules point at ARCHITECTURE.md.
- Tests and screenshot fingerprints identical to before; rebuild timings recorded before and after.

## Left to the builder

- Exact module names and file splits inside each crate (within the rules above).
- Which event and action types exist (the four above are examples; the rule is what matters).
- How a feature's settings keys register and how Preferences lists them, as long as the config file format and every
  existing key stay the same.
- The xtask's implementation and how the opt-out marker reads.
- The order of crates inside a phase.
