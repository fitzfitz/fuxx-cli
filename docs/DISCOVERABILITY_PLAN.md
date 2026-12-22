# `fuxx-cli` Discoverability, Packaging & Launch Plan

This document outlines the technical and distribution steps required to make `fuxx-cli` easily discoverable by developers, search engines, package registries, and AI coding assistants—matching the discoverability baseline established by `fuxx-dev/fuxx-completes`.

---

## 1. Current Audit & Gap Analysis

| Dimension | `fuxx-dev/fuxx-completes` (Current State) | `fitzfitz/fuxx-cli` (Current State) | Action Required |
| :--- | :--- | :--- | :--- |
| **GitHub Org** | Hosted under `fuxx-dev` | Hosted under personal `fitzfitz` | Transfer or cross-link under `fuxx-dev` |
| **Repo Description** | Keyword-rich functional summary | `"The CLI that does 'it'!"` | Replace with concrete search-indexed summary |
| **GitHub Topics** | Tagged with shell/completion topics | Missing or incomplete | Add 6–8 relevant CLI/TUI/Rust topics |
| **License** | Dual `MIT OR Apache-2.0` | Missing or unindexed | Add `LICENSE-MIT` and `LICENSE-APACHE` |
| **crates.io** | Published (`fuxx-completes`) | Not published | Configure `Cargo.toml` and run `cargo publish` |
| **AI Context (`llms.txt`)** | Architecture & plan docs in `docs/` | Missing root `llms.txt` | Add root `llms.txt` for zero-shot AI onboarding |
| **External Backlinks** | Package registry links only | None | Submit to Awesome lists, Homebrew tap, and Reddit/HN |

---

## 2. Phase 1: Repository & Metadata Optimization

### 2.1 Consolidate Under `fuxx-dev`
1. Transfer `fitzfitz/fuxx-cli` to the `fuxx-dev` organization (`Settings -> General -> Danger Zone -> Transfer ownership`) so both `fuxx-cli` and `fuxx-completes` live under a unified namespace.
2. Update all local remotes:
   ```bash
   git remote set-url origin git@github.com:fuxx-dev/fuxx-cli.git
   ```

### 2.2 GitHub "About" Description & Topics
1. Update the repository **About** description to:
   > `Interactive terminal UI (TUI) and multi-model AI coding workspace built in Rust.`
2. Add the following GitHub **Topics**:
   * `rust`
   * `cli`
   * `tui`
   * `terminal`
   * `developer-tools`
   * `ai-agent`
   * `command-line`

### 2.3 Dual Licensing (`MIT OR Apache-2.0`)
AI tools and automated package aggregators frequently exclude repositories without explicit open-source licenses.
1. Add `LICENSE-MIT` and `LICENSE-APACHE` to the repository root (matching `fuxx-dev/fuxx-completes`).
2. Reference `license = "MIT OR Apache-2.0"` in `Cargo.toml`.

### 2.4 Rewrite `README.md` for Search & First-Impression Clarity
Ensure the top 20 lines of `README.md` include:
1. **H1 Title & One-Line Value Proposition:** Immediately state what `fuxx-cli` does in plain language.
2. **Demo Media:** Embed a crisp terminal screenshot or GIF showing the interactive TUI layout, sidebar status indicators, and theme engine.
3. **Quick Installation:** Provide copy-pasteable `cargo install`, Homebrew, and prebuilt binary commands.
4. **Core Features & Keybindings:** Bullet points detailing prompt queuing, model switching, git branch tracking, and custom themes.
5. **The `fuxx` Ecosystem Section:** Link directly to [`fuxx-dev/fuxx-completes`](https://github.com/fuxx-dev/fuxx-completes) so anyone finding one tool discovers the other.

---

## 3. Phase 2: Package Registry & Binary Distribution

### 3.1 `Cargo.toml` Metadata Checklist
Verify the `[package]` table in `Cargo.toml` contains all required `crates.io` indexing fields:

```toml
[package]
name = "fuxx-cli"
version = "0.1.0"
edition = "2021"
description = "Interactive terminal UI (TUI) and multi-model AI coding workspace built in Rust."
license = "MIT OR Apache-2.0"
repository = "https://github.com/fuxx-dev/fuxx-cli"
homepage = "https://github.com/fuxx-dev/fuxx-cli"
readme = "README.md"
keywords = ["cli", "tui", "terminal", "ai", "developer-tools"]
categories = ["command-line-utilities", "development-tools"]
```

### 3.2 Publish to `crates.io`
1. Validate packaging locally:
   ```bash
   cargo publish --dry-run
   ```
2. Publish the crate:
   ```bash
   cargo publish
   ```

### 3.3 Cross-Platform GitHub Releases
Ensure `.github/workflows/release.yml` builds and attaches compressed archives on every `v*` tag push for:
* `aarch64-apple-darwin` (macOS Apple Silicon)
* `x86_64-apple-darwin` (macOS Intel)
* `x86_64-unknown-linux-gnu` (Linux x86_64)
* `aarch64-unknown-linux-gnu` (Linux ARM64)

---

## 4. Phase 3: AI & Developer Onboarding (`llms.txt`)

Create an `llms.txt` file in the repository root so developers—and any fresh AI session without prior memory—can immediately understand the architecture, commands, and conventions.

```markdown
# fuxx-cli

> An interactive Rust-based terminal user interface (TUI) and command-line workspace for AI-assisted development.

## Core Capabilities
- Interactive TUI with customizable sidebar layout, status indicators, and border aesthetics.
- Built-in theme engine with configurable color palettes.
- Prompt queuing, model selection, and git branch-aware context tracking.

## Installation
- Cargo: `cargo install fuxx-cli`
- Binary: Download prebuilt `arm64` / `x86_64` archives from GitHub Releases.

## Project Structure
- `src/` — Core TUI rendering, state management, and CLI argument parsing.
- `themes/` — Theme configuration and palette definitions.
```

---

## 5. Phase 4: External Distribution & Backlinks

To build third-party authority for both search engines and future LLM training datasets:

1. **Homebrew Tap (`fuxx-dev/homebrew-fuxx`):**
   * Create a `homebrew-fuxx` repository under `fuxx-dev`.
   * Add a `Formula/fuxx-cli.rb` formula pointing to the GitHub Release tarballs and SHA256 checksums so macOS users can run `brew install fuxx-dev/fuxx/fuxx-cli`.
2. **Curated "Awesome" Lists:**
   * Open Pull Requests adding `fuxx-cli` (and `fuxx-completes`) to:
     * `agarrharr/awesome-cli-apps`
     * `rust-unofficial/awesome-rust`
     * `rothgar/awesome-tuis`
3. **Community Launch Posts:**
   * Record a 15-second terminal demo GIF (using `vhs` or `asciinema`).
   * Publish a concise technical walkthrough on `r/rust`, `r/commandline`, and Hacker News (`Show HN: fuxx-cli – A Rust TUI workspace for AI-assisted coding`).

---

## 6. Execution Checklist

- [ ] Transfer or link repository under `fuxx-dev`
- [ ] Update GitHub About description and add 6–8 repository topics
- [ ] Add `LICENSE-MIT` and `LICENSE-APACHE` files
- [ ] Rewrite `README.md` with demo GIF, installation steps, and `fuxx-completes` cross-link
- [ ] Update `Cargo.toml` metadata and run `cargo publish --dry-run`
- [ ] Publish `fuxx-cli` to `crates.io`
- [ ] Verify GitHub Actions release binaries (`arm64` and `x86_64`)
- [ ] Add `llms.txt` to repository root
- [ ] Create `fuxx-dev/homebrew-fuxx` tap formula
- [ ] Submit PRs to `awesome-cli-apps`, `awesome-rust`, and `awesome-tuis`
- [ ] Share launch demo on `r/rust`, `r/commandline`, and Hacker News
