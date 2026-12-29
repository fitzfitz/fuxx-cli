---
tags: [milestone, architecture]
---

# 119 - Milestone Arch 4a - Browser Out

**Status:** 🟡 **merged to master 2026-12-28** (`776d80de`, your "yes go, merge and push") and pushed; released in v0.18.0 (2026-12-29, your "langsung tag aja"). Built and
reviewed 2026-12-27; waiting for your check on the Mac. Design approved the same day ("approved"). Your
words: "mantap? start design", "oke gas" (option 1: features first, the shell last).

- Design: `docs/superpowers/specs/2026-12-27-arch4a-browser-out-design.md`; parent
  `docs/superpowers/specs/2026-12-09-architecture-cleanup-design.md` (phase 4)
- Plan: [[Arch4a Plan - Browser Out]] (7 tasks)
- Before it: [[118 - Milestone 11bf - Agent Tab Calls]]. Next:
  [[120 - Milestone Arch 4b - Terminal Out]].
- **Renumbered 2026-12-28:** 4b became two (terminal, then files), so what this note calls 4c (agent tabs) is now 4d,
  and what it calls 4d (the shell) is now 4e.

## What it is

The first feature leaves the app crate. The small parts features share (the tooltip, the panels' sizes, selectable text,
…) go down to the UI kit; then Browser moves into two crates, one without a window (`fuxx-browser`: page scripts,
addresses, the open shims) and one with (`fuxx-browser-ui`). Nothing you see changes.

## My calls

- **Phase 4 is four milestones**, not two or three: 4a shared parts and Browser, 4b files and terminal, 4c agent tabs,
  4d `Workspace`, Git and the small screens.
- **Browser is two crates**: the command line, agent tabs and terminals need its window-free part.
- What Browser does to the workspace waits in one folder, `browser_host/`, until 4d.
- Running a page command stays in the app until 4d: moving it now would change what a command sees on a tab just closed.
- The right-click menu, the font and the cursor's painting wait for 4b, where they must be redesigned anyway.

## Built (2026-12-27)

- **`fuxx-browser`** (no window): the page scripts, what counts as an address, the open shims, reading a `browser.*`
  command.
- **`fuxx-browser-ui`**: settings, history, page, popped-out window, pane, tab, address box, links, state.
- **`browser_host/`** in the app: 1,081 lines that need the `Workspace` (limit 1,100), until 4d.
- **The kit** took the parts features shared: tooltips, boxed icons, picker rows, panel pieces, selectable text, the moving
  mark, PNGs. A word is quoted for a shell in one place instead of six.
- **Five gate rules** in `feature_crates_tests.rs`, each seen failing first; `cargo deny` keeps GPUI out of
  `fuxx-browser`.

Measured, the commit before against this branch:

| What | Before | After |
|---|---|---|
| The app's largest circle of modules (`cargo xtask cycle`) | 93 of 152, 114,644 lines | 81 of 136, 107,667 lines |
| Rebuild after touching the browser tab | 2.6 s | 2.7 s |
| Rebuild after touching `workspace.rs` | 2.5 s | 2.3 s |
| Rebuild after touching the kit | 2.9 s | 3.0 s |
| Release binary | 54.0 MB | 54.9 MB |
| `fuxx --version` | 3.8 ms | 3.8 ms |

Rebuilds are **not** faster: the differences are noise. The binary grew 1.7%, my guess being that code split over crates is
shared less. A dozen app files are up to 10 lines longer, from longer import paths.

Gate green, suite 4477/4477 (4461 before), screenshots 507/507 with all 857 pictures the same. Both browser self-tests say
what they said before, but for the page view's class, which carries its new crate's name; the pane's was also run on the
release build.

### Review and fixes

One whole-branch review (Opus): ready to merge, no Critical, no Important, six Minor. All six are fixed. Two were ways past
the new rules, so each got a test that failed first:

- A feature crate could list another as a table of its own, or under another name, unseen.
- `main.rs` passed the browser on to every file as `crate::browser_tab`.
- Two screenshot scenes named a file they don't use; six names were more public than needed; 22 Apple features only the
  browser used were still in the app's manifest; three doc lines were old.

### Your check

Nothing should look or act differently. On the real Mac, with a build of this branch:

1. Your saved browser tabs come back with their pages.
2. ⇧⌘B, type an address; then type in a tab's address field and use ⌘R, ⌘[, ⌘] and ⌘L.
3. Click a link in a terminal: it opens where "Open links in" says.
4. Pop a tab out, close its window.
5. Ask an agent to open a page and read it.

## The recipe (corrected by 4b; for 4c and 4d)

How a feature leaves the app, as it was done here. Each step compiles, passes the gate and is a commit.

1. **Baselines first:** the test count, the screenshots, each self-test's output, the rebuild after a touched file, and
   `cargo xtask cycle`. Every later check compares with them.
2. **Shared parts go down before the feature goes out.** What two features use moves to the kit (`fuxx-ui`) or a core,
   one kind per commit. The feature can't leave while it reaches sideways.
3. **The part without a window is a crate of its own** if the command line or another feature needs it
   (`fuxx-browser`). `cargo deny` keeps GPUI out of it.
4. **The rest moves from the leaves in:** settings and history, then the page and its window, then the pane, then the
   tab, and last the rules that were mixed into `impl Workspace`. A file over 800 lines becomes a folder in the app
   first, in a commit of its own; the move after it is then only a move (4b).
5. **Rules leave, wiring stays.** A function that takes plain values goes. A method that reads a workspace field stays, in
   one folder (`browser_host/`), which says when it goes.
6. **Tests go with what they test**, names and assertions as they were. Where a test's layout needs another kind of tab,
   the crate has a stand-in (`tests_kit::Other`). A test that needs terminals or agents stays in the app.
7. **Fields the app used to reach become methods.** What only the app's tests need sits behind `test-support`.
8. **Repoint, never re-export:** callers name the new path, scene `sources` and the gate's file lists too.
9. **Rules last:** the feature's entry in `FEATURES` (`feature_crates_tests.rs`: the files that may name the crate, its
   host folder, the names its files had) and its line in `deny.toml`. Plant a fault for each and see it fail (4b).
10. **A function too long for the crate's lints moves whole**, with an `expect` that says so, and is divided afterwards, one
   function per commit with its scenes between. A picture that differs then names the step (4b).

What to expect:

- The new crate's lints are stricter than the app's: long functions, `Default` for a `new()`, `pub` nobody can reach.
- `cargo fix` tidies the imports, but only once the crate compiles.
- An overlay's `impl Overlay<Workspace> for …` can't leave: Rust wants the trait's parameter or the type to be local.
- A self-test that prints a type's name shows its new crate in it.
- An action's key bindings live in `main.rs`: it imports the crate's actions inside the function that binds them, not at
  the top, where every module could reach them (4b).
- Something two features draw (4b: the text cursor, a cell's size, the font) belongs to the kit, not to the first of them
  to leave.

## Found on the way (not fixed here; your call)

- **The build folder isn't pruned any more.** Since cargo 1.100 a build's objects are in `target/debug/build/<crate>/`,
  not `target/debug/deps/`, so `scripts/prune-target.sh` finds nothing ("removed 0 stale object files") and the folder
  grew to 53 GB in this milestone. Until it is fixed, `cargo clean` does it.
  **Fixed 2026-12-28** (your "okeh gas"): it reads cargo's new layout, prunes every `fuxx-*` crate and `xtask` (it only
  knew the app's own objects), prints the folder's real size before and after, and fails when a fuxx is built but no
  binary is where it looks, so a new layout can't pass as "nothing to do". Seven tests, `scripts/test_prune_target.py`.
  Measured: three rebuilds after an edit to 150 files added 198 MB; pruning gave 191 MB back.
- **Apple features nobody uses.** The app's manifest still lists some that older moves left (sounds, dragging, the
  pasteboard). It costs nothing at run time.
- **No test closes a tab while a command waits on its page.** The code answers `browser closed`, and did before. 4d
  changes that part, so the test belongs there.

## Checklist

- [x] Design
- [x] Builder check (8 findings, settled as my calls in the design)
- [x] Your word on the design
- [x] Plan
- [x] Built, reviewed
- [ ] Your check on the real Mac

## Every call I made while building

In the order made, each with what it costs if it was wrong.

- **Task 1:** binary size and startup are measured in Task 7, for the base commit and the branch one after the other in the same target folder — the release build is slow and the base commit doesn't change — cost if wrong: none, both numbers still exist. Startup is `target/release/fuxx --version` (load time): opening the real window would touch the user's own sessions.
- **Task 1:** "the same lines" of the self-tests means the same but for ports, times, temp paths and the native class's name (objc2 builds it from the module's path, `fuxx::pane_browser::PageView0.17.0`) — nothing looks it up — cost if wrong: a debugger shows another name.
- **Task 1:** Step 5's last two groups went in one commit — they repoint the same app files — costs a coarser history if one group has to be undone alone
- **Task 2:** no `drawn()`/`reset_drawn()` in the kit; `Counted::Mark` is removed instead — nothing reads that counter (the mark scenes read `MarkView::renders`, which moves along) — cost if wrong: a future scene that wants the total adds it up from `renders`
- **Task 2:** the plan names a `chrome-cache` scene; there is none, the counters are checked by the `chrome-*` scenes, which the full run includes — cost if wrong: none
- **Task 4:** `a_page_settles_once_it_stops_loading` moved without its last two asserts (they are about `page_error`, which stays in the app); those two became `a_page_s_time_limit_is_a_timeout_and_the_rest_refusals` there — nothing asserted is lost — cost if wrong: none
- **Task 4:** the temp-folder gate rule now scans both browser crates too (their tests left the app); seen failing on the 5 moved places first, then those files allowed as before — cost if wrong: none
- **Task 4:** the window self-test's two long functions carry `#[expect(clippy::too_many_lines, …, reason)]` in the new crate (its lints are stricter than the app's) — a commit that moves doesn't also improve, and the steps must run in order — cost if wrong: two long functions stay long
- **Task 5:** `BrowserTabs` derives `Default` (its hand-written one said the same) and `Browsers` has one: the new crate's clippy asks for both — cost if wrong: none
- **Task 5:** `BrowserTab`'s `showing`, `last_used` and `since` are read and set through methods, since the app is another crate now — cost if wrong: none
- **Task 5:** `browser_place`'s only test stays in the app, inside `an_agent_s_browser_is_…` (it needs terminals); the plan moves tests as they were — cost if wrong: the crate alone doesn't test it
- **Task 6:** the four rules are in `feature_crates_tests.rs`, not `source_scan_tests.rs` (692 lines; they would pass the 800 cap with 4b's), sharing its scan — cost if wrong: none
- **Final:** minors 2 and 3 (two ways past the new gate rules) are re-graded Important — 4b and 4c copy the rules — cost if wrong: a little more test code
- **Final:** the other four minors are fixed too, not deferred — the user wants a milestone closed without leftovers — cost if wrong: none, small edits under the same checks
- **Final:** no unit test closes a tab while a command waits (older than this branch) — not added here, written in note 119 for 4d, which changes `TabPage` — cost if wrong: that path is only read, not tested
- **Final:** only features the browser's bar and windows used are trimmed; ones older milestones left (sounds, drag, pasteboard) stay, in note 119 — features unify across the workspace, so the compiler can't confirm a trim — cost if wrong: a manifest that lists too much
