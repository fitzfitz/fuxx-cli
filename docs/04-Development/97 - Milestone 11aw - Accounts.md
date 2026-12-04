---
tags: [milestone, agents, accounts]
---

# 97 - Milestone 11aw - Accounts

**Status:** 📝 **Task 0 done 2026-12-04** on branch `m11aw-accounts`: each agent's folder, sign-in and status checked
on this machine. Your word on the four changes below: "yes, approve all four, build tasks 1–4" (2026-12-04).

Your words: "how do I make a connection to my subscription or api key?" → "yes, add it to the plan and design it" →
"follow how orca does it" → "what about first time setting?" → "yes, go in that order. Plan it good and detailed" →
"start M11aw" → "yes, approve all four, build tasks 1–4".

- Plan: [[M11aw Plan - Accounts]]
- Builds on: [[95 - Milestone 11av - ACP Client]], [[96 - Milestone 11ax - More Agents]], the usage popover of
  [[91 - Milestone 11ap - Live Usage]]

## Task 0: what the real runs showed (2026-12-04)

Versions: Claude Code 2.1.335, claude-agent-acp 0.114.0, Codex 0.174.0, opencode 1.19.6, Gemini CLI 0.72.0,
agy 1.5.22. Each check ran against your System login (read only) and an empty scratch folder (deleted after).

| Agent | Account folder | Where its login lands | Sign-in | Status |
|---|---|---|---|---|
| Claude | `CLAUDE_CONFIG_DIR=<folder>` | Keychain item `Claude Code-credentials-<first 8 hex of sha256(folder)>`; System keeps `Claude Code-credentials` (read in its code) | ACP terminal login: `claude-agent-acp --cli auth login --claudeai`, or `--console` for Console / API billing | `claude auth status`: JSON, exit 0 logged in / 1 logged out |
| Codex | `CODEX_HOME=<folder>` | `<folder>/auth.json` (System: `~/.codex/auth.json`, file storage) | `codex login`; API key: `codex login --with-api-key` (reads the key from stdin) | `codex login status`: text on stderr, "Logged in using ChatGPT" exit 0 / "Not logged in" exit 1 |
| opencode | `XDG_DATA_HOME=<folder>/data`, `XDG_STATE_HOME=<folder>/state` | `<folder>/data/opencode/auth.json` and its database | **`opencode auth login`** (what `opencode acp` offers at `initialize`) | `opencode auth list`: text, "N credentials" and a "● Provider type" line each; **no JSON** |
| Gemini | `GEMINI_CLI_HOME=<folder>` **and `GEMINI_FORCE_FILE_STORAGE=true`** | Google login: `<folder>/.gemini/oauth_creds.json` (a file, as long as `GEMINI_FORCE_ENCRYPTED_FILE_STORAGE` is unset). An API key typed into Gemini goes to the Keychain item `gemini-cli-api-key`, **one for all folders** (yours holds your System key), unless `GEMINI_FORCE_FILE_STORAGE=true` puts it in `<folder>/.gemini/gemini-credentials.json` | `gemini` (choose a sign-in, then quit); no terminal login over ACP | No status command: `security.auth.selectedType` in `<folder>/.gemini/settings.json` (yours: `gemini-api-key`), plus `oauth_creds.json` / `gemini-credentials.json` in the folder |
| agy | — | Keychain item `gemini` / `antigravity` **for every folder**: with a scratch `--gemini-dir` it logged in as you ("authenticated via keyring") | `agy acp --login` (offered at `initialize`) | No status command: unknown |

So **agy offers System only** (its row says so), as the plan allowed. `--app-data-dir` must be a relative name under
`--gemini-dir`; an absolute one fails to start.

Every ACP agent's `initialize` reply was kept: Claude offers 2 terminal logins, opencode 1 (in the older
`_meta.terminal-auth` form, with no `type`), agy 5 (one `terminal`: `--login`, added to `agy acp`), Gemini 4 (none in a
terminal).

**Fixtures** (`src/accounts/fixtures/`, scrubbed: email, org, paths, expiry): `claude-status-logged-{in,out}.json`,
`codex-status-logged-{in,out}.txt`, `opencode-auth-list-logged-{in,out}.txt`, `gemini-settings-api-key.json`,
`{claude,opencode,agy,gemini}-acp-initialize.json`.

**Not done here:** a real sign-in into a scratch folder. Each needs your browser. The folder rules above come from
each agent's own code and from logged-out reads in an empty folder. Task 2's by-hand check (a Claude tab on an added
account) is the first real sign-in.

### Changes to the plan (approved 2026-12-04)
1. **Gemini:** added accounts also set `GEMINI_FORCE_FILE_STORAGE=true`. Without it, an API key entered in an added
   account would overwrite your System key in the Keychain. With it, the key is an encrypted file in the account's
   `0700` folder (Gemini's own fallback; its encryption key comes from the host and user names, so the folder's
   permissions are what really protect it). Google logins are unaffected (a file in the folder either way). The plan's
   rule stays: fuxx never sets `GEMINI_FORCE_ENCRYPTED_FILE_STORAGE`, which would send Google logins to the shared
   Keychain item `gemini-cli-oauth`.
2. **opencode's sign-in** is `opencode auth login`, not `opencode acp --login`. fuxx reads it from `initialize`.
3. **opencode's status** is read from the text list (`opencode auth list --format json` doesn't exist).
4. **agy: System only.**

## Related
- [[40 - Roadmap]] · [[12 - Scope]] · [[60 - Progress Log]]
