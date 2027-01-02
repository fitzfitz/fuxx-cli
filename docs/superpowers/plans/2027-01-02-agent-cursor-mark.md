# The Agent's Cursor, the Lock and the Loader: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task (the repo's
> way of building, AGENTS.md). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** An agent's cursor in the browser tab is its mark, and while it works there the page is locked, with a loader as it thinks.

**Architecture:** `Driver` (sans-IO, `fuxx-browser`) knows whether the one driving acts, thinks or has left, and says what the page
is held for (`Hold`). The browser tab tells its page each time that changes and again once a new page is there; `hold.js` draws
the loader and `guard.js` keeps the person's input from the page. An agent tab turns its provider's events into `Doing`.

**Tech Stack:** Rust, GPUI (pinned), plain JavaScript in fuxx's own world. No new dependency.

**Spec:** `docs/superpowers/specs/2027-01-02-agent-cursor-mark-design.md`

## Global Constraints

- Drop 28 px, `#1b1b22`, 2 px white edge, mark 16 px. Chip: 240 px and 3 lines at most; read for 1.5 s + 45 ms a letter, 6.5 s at most.
- Loader after 0.4 s; page dimmed 25 %; cursor at 35 % meanwhile. `MAX_WHY` 160. Terminal agents: 10 s after the last step.
- Writing counts after 1.5 s. Scrolling by wheel always works.
- Built with `createElementNS`/`createElement` only: no `innerHTML`, no `<img>`, no `DOMParser`.
- Reduce Motion: no glide, press, wave, fade or turning light.
- Files at most 800 lines; no provider's quirks outside its file; no commit before the user's word.

## Review Focus

- The agent's click opens another page: the loader is on the new page too, and the lock with it.
- The agent asks you something (a permission, a question) with the page locked: the page is free while it waits for you.
- The agent writes a line between two steps: the lock doesn't blink.
- A frame of another site in a locked page: a click in it does nothing either.
- The agent's tab closes, crashes or the page is popped out while locked: the page is free.

---

### Task 1: A mark as data

**Files:** Create `crates/fuxx-browser/src/drive/mark.rs`, `mark_tests.rs`, `assets/logos/antigravity-flat.svg`. Modify `drive/mod.rs`,
`assets/logos/NOTICE.md`, `crates/fuxx/src/logos.rs` + its tests.

**Interfaces, produces:** `Mark { draws: Draws, color: u32, light: u32 }`; `Draws::{Svg(Value), Letters(String)}`;
`Mark::svg(text: &str, color: u32, light: u32) -> Option<Mark>` (None: a tag, text or reference a page shouldn't draw),
`Mark::letters(&str, u32)`, `Mark::args(&self) -> Value`; `LogoArt::mark(self) -> Mark`.

- [ ] Tests: `an_svg_is_its_elements` (tag, attributes, children of a small nested SVG); `only_shapes_and_gradients` (None for `image`,
  `filter`, `script`, `style`, `foreignObject`, an `on…` attribute, an `href`, `url(` other than `url(#…)`, text, an unclosed tag);
  `every_logo_is_a_mark` over `Logo`'s variants.
- [ ] See them fail; write it; see them pass. Colours: Claude `#d97757`, Antigravity `#3186ff`, Gemini `#a58bcb`, Codex and opencode
  `#23262d` with the light `#f1f1f5`.

### Task 2: What the page is held for

**Files:** Modify `crates/fuxx-browser/src/drive/driver.rs`, `driver_tests.rs`.

**Interfaces, produces:** `Who.thinks: bool`; `Driver::answered(who: u64, now)`; `Driver::does(who: u64, doing: Doing, now)` with
`Doing::{Elsewhere, Writes, Asks}`; `Driver::hold() -> Option<Hold>`, `Hold { who, thinks }` at `now`; `Driver::cursor_goes_at(now)`;
`Shows::Thinking(&Who)`.

- [ ] Tests: step → held, not thinking; answered → thinking; step again → not thinking; `Elsewhere` → free, and the next answered look
  by the same one holds again; `Writes` → held for 1.5 s, then free, and a step before that keeps it held; `Asks` → free at once;
  taken → free, given → as it was; ended → free; a script (`thinks: false`) never holds; a terminal's agent is free 10 s after its
  last answer and `next` says when; another agent's `does` changes nothing.
- [ ] See them fail; write it; see them pass.

### Task 3: In the page

**Files:** Modify `drive/cursor.js`, `drive/cursor.rs`, `cursor_tests.rs`, `pick/guard.js`, `pick/mod.rs` (`hide_js`). Create
`drive/mark.js`, `drive/hold.js`, `drive/hold.rs`, `hold_tests.rs`.

**Interfaces, produces:** `Cursor { mark: Mark, why, moves, clicks: bool }`; `hold::{held(&Mark, name, thinks, moves) -> Script,
free(cursor: bool) -> Script}`; the page says `{kind: "locked"}` when the person clicks or types in a held page.

- [ ] Tests: 160 letters; `clicks` only for Click, Check, Select; the constants in the scripts as in Rust; no script holds `innerHTML`,
  `DOMParser` or `<img`; nothing typed counts while the page is held.
- [ ] See them fail; write it; see them pass.

### Task 4: The tab and the agents

**Files:** Modify `fuxx-browser-ui/src/tab/{driven,mod,pick,strip}.rs`, `steps.rs`; `fuxx/src/browser_host/commands/mod.rs`;
`fuxx/src/tab_calls/deliver.rs`; `fuxx-calls/src/tools.rs` (`is_browser_call`). Create `crates/fuxx/src/agent_tab/page_work.rs` + tests.

**Interfaces:** `AgentTabEvent::Doing(Doing)`; `PageWork::hears(&mut self, &Event) -> Option<Doing>` (says each only once, and only of the
lane that last called the browser); `BrowserTab::agent_does(id, Doing, cx)`, `agent_answered(id, cx)`.

- [ ] Tests: `PageWork` for a browser call then Bash, for a subagent's Bash meanwhile, for text, a permission and a question; the
  recorded calls of every provider read as the browser's; the strip's words; the tab tells its page again once another is there.
- [ ] See them fail; write it; see them pass.

### Task 5: Seen in a real engine, and the docs

**Files:** Modify `crates/fuxx/src/browser_host/probe/cursor.rs` (+ its page), `ui_shots/browser_driven.rs` (scene `browser-thinking`);
note 127, Progress Log.

- [ ] Probe, WebKit and Chrome: a click, a key and a click in a frame reach nothing in a held page; the agent's click, fill and drag
  do; the wheel scrolls; freed at once; chip 240 px, 3 lines, inside the page in four corners; nothing in a picture; a page with
  Trusted Types and `img-src 'none'`.
- [ ] `scripts/gate.sh`, `scripts/ui-shots.sh --changed HEAD`, one review on the most capable model, one fix wave, both again.
