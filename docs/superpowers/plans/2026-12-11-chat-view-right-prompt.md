# fuxx's own prompt in the chat view — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (native, the chore mode). Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** In shells fuxx starts with the chat view on, the prompt is `❯ ` with no right prompt (p10k unloaded there),
so the composer's first row lines up and no timer shows; nothing changes elsewhere.

**Architecture:** A third flag, `FUXX_ZSH_CARDS=1`, travels like `FUXX_ZSH_MARKS` / `FUXX_ZSH_PLUGINS`: set by
`shell_integration::env_for`, read and unset by fuxx's `.zshenv` (kept as the global `_fuxx_cards`), acted on by
`_fuxx_precmd` and `_fuxx_line_init` in `fuxx-integration.zsh`.

**Tech Stack:** Rust (crate `fuxx`), zsh scripts in `assets/shell-integration/zsh/`, real-zsh tests
(`shell_integration::test_zsh`).

**Spec:** `docs/superpowers/specs/2026-12-11-chat-view-right-prompt-design.md`

## Global Constraints

- Your dotfiles are never written; p10k outside fuxx unchanged.
- The flag only with `shell-cards` on **and** the marks on (the card view needs both: `terminal_view.rs:2355`).
- Everything in the zsh scripts quoted (`'builtin' …`), as the files already are.
- The prompt is exactly `❯ ` (2 columns = `card_view::INDENT_COLS`).
- Per-task gate: `cargo test --workspace`, `cargo clippy --workspace --all-targets`,
  `cargo clippy -p fuxx --all-targets --features ui-shots`, `cargo fmt --all --check`, `scripts/check-file-size.sh`,
  `cargo deny check bans`. Then the affected ui-shots scenes only (chore rule).

## Review Focus

1. **A theme that rebuilds `PS1` / `RPROMPT` at every prompt** (its own precmd, after fuxx's): still fuxx's prompt.
   Test in Task 2.
2. **`shell-cards` off, marks on:** no flag; your theme and its p10k marks as today. Test in Task 1 (env) and the
   existing p10k tests (unchanged).
3. **A zsh started by hand in the tab:** no flag (unset by the first shell); its theme draws as today. Test in
   Task 2 (`FUXX_ZSH_CARDS` not passed on).
4. **p10k without its unload function** (an old p10k, or a theme named p10k by hand): nothing breaks; `PS1` is still
   replaced every prompt. Test in Task 2 (`p10k() { :; }` with no unload function).
5. **p10k's instant prompt and cache:** a fuxx start leaves it as today. Checked in Task 2 (real p10k, ignored test,
   twice: the second start reads the cache).

---

### Task 0: Confirm the cause — done

Ledger: the gap is the left prompt's width (the composer drops its cells on row 1); the right prompt is the timer.

### Task 1: The flag (`cards`) from the setting to the shell's environment

**Files:** Modify `crates/fuxx/src/shell_integration.rs` (`env_for`, `add_login_shell_env`),
`crates/fuxx/src/workspace.rs` (`ZshIntegration`, `zsh_integration`, `session_env`); tests in
`shell_integration_tests.rs` (`env_for_flags` and every `env_for` / `add_login_shell_env` call) and
`workspace_tests.rs:394`.

**Interfaces — produces:**
- `env_for(shell: &Path, user_zdotdir: Option<&OsStr>, marks: bool, plugins: bool, cards: bool, dir: Option<&Path>)`
  adds `("FUXX_ZSH_CARDS", "1")` only when `marks && cards`, after the other two keys.
- `add_login_shell_env(env, shell, user_zdotdir, marks, plugins, cards, integration)` passes it through.
- `ZshIntegration { dir, marks, plugins, cards }`, `cards = Appearance::shell_cards`.

- [ ] Test `env_for_cards`: `(marks, cards)` = `(true, true)` → last pair `FUXX_ZSH_CARDS=1`; `(false, true)` with
  plugins → no `FUXX_ZSH_CARDS`; `(true, false)` → none. Existing calls gain `false`, same expectations. See it fail.
- [ ] Implement; update every caller. Tests pass. Gate. Commit.

### Task 2: The shell uses fuxx's prompt with the flag

**Files:** Modify `assets/shell-integration/zsh/.zshenv`, `assets/shell-integration/zsh/fuxx-integration.zsh`; tests
in `shell_integration_tests.rs`.

**Interfaces — consumes:** `FUXX_ZSH_CARDS=1` (Task 1). **Produces:** global `_fuxx_cards` (1 or unset) in the shell;
`_fuxx_own_prompt` (the function below).

- [ ] Tests:
  - `zsh_f`: `own_prompt_with_cards`: `_fuxx_cards=1; PS1='long> '; RPROMPT=x; RPS1=x; _fuxx_precmd` → `PS1` is
    A-mark + `❯ ` + B-mark, `RPROMPT`, `RPS1` empty. Without `_fuxx_cards`: `PS1` keeps `long> `, `RPROMPT` `x`.
  - `zsh_f`: `p10k_is_unloaded_once_with_cards`: `p10k() { :; }; powerlevel10k_plugin_unload() { (( ++n )) }`;
    `_fuxx_cards=1; _fuxx_precmd; _fuxx_precmd` → `n` is 1; `POWERLEVEL9K_TERM_SHELL_INTEGRATION` unset. Without the
    unload function: no error, `PS1` replaced (Review Focus 4).
  - real zsh: `a_theme_that_rebuilds_its_prompt_still_gets_fuxxs`: a precmd hook setting `PS1='%# T> '` and
    `RPROMPT='[R]'`; with `FUXX_ZSH_CARDS=1` the prompt row reads `❯ ` and no `[R]`, blocks still work; without it
    `T>` and `[R]` show.
  - real zsh: `the_cards_flag_is_not_passed_on`: `print -r -- ${FUXX_ZSH_CARDS-unset}` → `unset`.
  - real p10k (ignored, like `real_p10k_gets_command_blocks`): `real_p10k_gives_way_to_fuxxs_prompt`: two starts with
    the flag: prompt row is `❯ `, blocks work; then a start without it shows p10k's prompt (cache intact).
- [ ] See them fail. Implement:
  - `.zshenv`: read `FUXX_ZSH_CARDS` with the other two, unset it, `typeset -g _fuxx_cards=1` when set and the marks
    are on.
  - `fuxx-integration.zsh`: `_fuxx_own_prompt` — once (when `$+functions[powerlevel10k_plugin_unload]`), call it;
    then `PS1='❯ ' RPROMPT= RPS1=`. `_fuxx_precmd`: with `_fuxx_cards`, skip the `POWERLEVEL9K_TERM_SHELL_INTEGRATION`
    line, run `_fuxx_own_prompt` then `_fuxx_mark_prompt` (not `_fuxx_p10k_marks`). `_fuxx_line_init`: with
    `_fuxx_cards`, the same before its redraw check.
- [ ] Tests pass. Gate. Commit.

### Task 3: Scenes, docs, push

- [ ] Ruling recorded: `card_view.rs` unchanged (a hand-started zsh still needs the crop).
- [ ] Run the composer / cards scenes (grep the ui-shots registry for card and composer scenes); any failure compared
  with master.
- [ ] Docs: note 100 chore entry (cause, fix, my calls, tests, gate, on-screen check), note 88 one line (the chat
  view uses fuxx's own `❯ ` prompt), Progress Log entry and snapshot line. Commit, push to master (chore rule), prune
  the target folder.
