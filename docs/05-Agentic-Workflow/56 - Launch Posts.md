---
tags: [launch, drafts]
updated: 2026-12-08
---

# 56 - Launch Posts

Drafts for you to post yourself (PR #2's Phase 4, your words 2026-12-08: "do them except moving to fuxx-dev"). Nothing
here is posted by an agent. Post when you're ready; the facts are as of v0.14.0.

## Show HN

**Title:** Show HN: fuxx – a native macOS terminal for running AI coding agents side by side

**Text:**

I run several coding agents at once (Claude Code, Codex, a couple of others) and kept flipping between windows to
check which one was stuck or waiting on me. fuxx is a terminal built for that. Each workspace shows whether its
agent is working, waiting for you or done, and pings you only when it needs a human.

It's a real terminal (alacritty_terminal underneath), drawn on the GPU with GPUI, the UI framework behind Zed. Besides
plain terminal tabs, Claude Code, Antigravity, Codex, opencode and Gemini can run in an "agent tab": a chat fuxx draws
itself, with every tool call, diff, question and subagent laid out and permissions answered inline.

macOS 11+, Apple Silicon and Intel. Download the zip from the releases page; it updates itself. MIT or Apache 2.0.

https://github.com/fitzfitz/fuxx-cli · https://fuxx.fitzfitz.site

## r/rust

**Title:** fuxx: a GPU terminal for AI coding agents, built on GPUI and alacritty_terminal

**Text:**

fuxx is a macOS terminal I've been building in Rust for running AI coding agents side by side. Some notes from the
build that may interest this sub:

- GPUI (Zed's UI framework) as a pinned git dependency: pre-1.0, so the rev is bumped on purpose, never by accident.
- `alacritty_terminal` for the grid and VT parser, `portable-pty` for the shell.
- The agent protocols (ACP, Codex's app-server) live in GPUI-free, sans-IO workspace crates with recorded fixtures.
- Every screen is checked off-screen: a harness renders each scene in both themes and compares fingerprints.

Source and releases: https://github.com/fitzfitz/fuxx-cli (MIT or Apache 2.0). Questions welcome.

## r/commandline

**Title:** fuxx – a terminal that tells you which of your AI agents is waiting on you

**Text:**

If you run Claude Code, Codex or other agents in several terminals, fuxx puts each in a workspace with a status (working,
waiting for you, done) and a notification when one needs you. Plain shells work as usual; agents can also get a native
chat tab with their tool calls and diffs. macOS only for now. https://github.com/fitzfitz/fuxx-cli

## Where else it fits

PR #2 named awesome-cli-apps, awesome-rust and awesome-tuis. None takes fuxx today: the first is archived, the second
asks for 50+ stars (fuxx has 4), the third lists apps that run inside a terminal. Lists that do fit, all active
(checked 2026-12-08), none opened yet: `hesreallyhim/awesome-claude-code` (tooling for Claude Code),
`jaywcjlove/awesome-mac` (its terminal apps), `serhii-londar/open-source-mac-os-apps` (open-source macOS apps; fuxx has
a license now). Each has its own rules: read them before a PR.
