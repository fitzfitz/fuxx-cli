# fuxx's own prompt in the chat view (chore after M11ba) — short design

Approved 2026-12-11 ("yes do it as a chore"; widened after the cause check: "okay, but still do it as a chore").
Lands in note 100 as a chore after M11ba, on master.

## Why

Your report (a screenshot of the shell tab's composer): the first typed row stops short with a gap on its right,
and "sometimes the timer shows up". You use powerlevel10k and want to keep it as it is in Terminal.app, Ghostty and
the rest; only fuxx's chat view changes.

**The cause (checked 2026-12-11, a real zsh with your `~/.zshrc`):** zsh fills the first row to the edge once the
typing reaches the right prompt (it drops it). The composer hides your left prompt's cells on that row and draws its
own `❯` (2 columns) in their place (`terminal_view.rs` ~4030), while the rows under it show every cell. So the first
row is short by your left prompt's width less 2: that is the gap. The right prompt, cut by a guess
(`card_view::crop`, `remembered_cut`), is what shows through as the timer when the guess misses.

## Goals

- In a shell fuxx starts with the chat view on (`shell-cards`, with the marks on), the prompt is fuxx's: `❯ `
  (exactly the 2 columns the composer reserves) and no right prompt, at every prompt.
- powerlevel10k is unloaded in that shell with its own unload function (`powerlevel10k_plugin_unload`, the zsh
  plugin standard), once, at the first prompt; any other theme's `PS1` / `RPROMPT` / `RPS1` replaced at every prompt.
- Your dotfiles are never touched; other terminals, and fuxx with `shell-cards` off, are unchanged.

## Non-goals

- A fuxx-owned text box, or a shell of our own (discussed and set aside, below).
- bash, fish, SSH shells; a zsh you start by hand inside the tab (it gets no flag and draws your theme: the
  composer's existing crop still handles it).
- Showing p10k's segments as pills.

## Anti-goals

- A dotfile edited, or p10k changed outside fuxx (its instant-prompt cache included).
- Anything else in the live box behaving differently (the M11ab anti-goals stand): completion, ⌃R, vi mode,
  autosuggestions stay zsh's.

## Approaches

1. **Right prompt off only** (first pick, before the cause check): fixes the timer, not the gap.
2. **fuxx's own small prompt in the chat view, both sides (chosen after the check).** The composer already hides your
   left prompt and shows its own `❯` and pills, so nothing you see is lost; the gap and the timer both go.
3. **A fuxx-owned text box** (Warp's way): reverses note 88; set aside. A shell of our own also set aside: Orca,
   Agentastic and Antigravity all run your own shell.

## Decided

- The flag travels like the other two: `shell_integration::env_for` gains `cards` (`FUXX_ZSH_CARDS=1` only with
  the marks); fuxx's `.zshenv` reads and unsets it; `fuxx-integration.zsh` acts on it in `_fuxx_precmd` (last at every
  prompt) and `_fuxx_line_init` (after late hooks).
- With the flag, fuxx's prompt is marked by `_fuxx_mark_prompt` (not p10k's own marks), and
  `POWERLEVEL9K_TERM_SHELL_INTEGRATION` is not set (p10k is unloaded anyway).
- Changing `shell-cards` applies to new tabs, like plugins; a tab open while you switch it off shows `❯ ` until
  you open a new one.

## Left to the builder (answered while building)

- The composer's crop code stays: a hand-started zsh still draws a theme there.
- p10k's instant-prompt cache: unloaded before its instant prompt is finished (at the first precmd, where p10k's own
  hook runs after fuxx's), p10k deletes its saved instant prompt; so it is unloaded at the line-init hook, once that
  is done. And with the chat view on, `POWERLEVEL9K_TERM_SHELL_INTEGRATION` is not set, so p10k's config signature
  matches other terminals' and it keeps their saved instant prompt. Both checked with the real-p10k test.
- Known limitation (review): themes that redraw their prompt asynchronously (pure, spaceship) can put theirs back
  until the next prompt; not covered (no `line-pre-redraw` hook), already broken in the composer before.
- `❯` is written `%{❯%G%}` so zsh counts it as one column in the C locale too.
