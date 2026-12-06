# Agent temp files in fuxx's folder — design (a chore under M11aw)

Date: 2026-12-05. Status: waiting for your approval.

## Why

What agents and the tools they run leave behind in `/tmp` and `$TMPDIR` is scattered and untraceable. You want it in
one place fuxx owns, so you can see it and delete it without hunting. The broader "What happens in fuxx, stays in fuxx"
idea (the agents' own folders) is parked for a later talk, possibly as a hybrid.

## Goals

- Every local terminal tab and agent tab fuxx starts gets its own temp folder under fuxx's folder, through `TMPDIR`.
- One line in Settings → General shows the total size, opens the folder, and cleans it.
- Clean never breaks anything: it deletes only folders of tabs that are no longer open.
- A setting deletes closed tabs' temp folders on its own after a number of days.
- A one-line instruction asks agents to use `$TMPDIR` rather than `/tmp` for scratch files.

## Non-goals

- The agents' own folders (`~/.claude`, `~/.codex`, …): parked ("What happens in fuxx, stays in fuxx", later).
- SSH tabs: stripped out (not planned).
- Files agents write into your project: out (git and the Git tab show them).
- Forcing it (a sandbox): out. Literal `/tmp/...` paths and tools' own caches (`~/.npm`, `~/Library/Caches`, cargo's
  `target/`) still go where they go.

## Anti-goals

- Deleting a file a running tab, shell or server is using.
- Writing anything into your repo.
- Telling the user "everything" is kept in fuxx: the Settings line says what it covers.

## Approaches (picked: B)

- **A. One shared temp folder,** Clean waits until no agent is working. Rejected: an idle shell or a dev server an agent
  started can still hold a file there.
- **B. A temp folder per tab** (picked, 2026-12-05): `…/fuxx/tmp/<tab>`; Clean deletes only folders of tabs no longer
  open. Nothing open can lose a file, and each folder says which tab made it. Cost: an open tab's leftovers stay until
  it closes.

## The design

- **Where:** `~/Library/Caches/fuxx/tmp/<tab>` (changed from Application Support after the review: no space in the
  path, and short enough for sockets under it), created when the tab starts, `TMPDIR` set to it — for
  terminal panes (including those the background daemon runs) and agent tabs, every agent and both agent modes.
- **Settings → General, one line:** `Temp files: <size> · Open folder · Clean`, plus
  `Delete closed tabs' temp files after: Off / 1 day / 7 days / 30 days`.
- **Clean:** deletes the folders of tabs that are no longer open (a tab the daemon keeps running counts as open).
- **Automatic deleting:** the same rule, for folders whose tab closed longer ago than the setting.
- **The instruction line:** "For scratch files, use `$TMPDIR`, not `/tmp`." — given to an agent through its own
  instructions setting where it has one (Claude's appended system prompt, Codex's developer instructions); an agent
  without one goes without (no text added to your messages).

## My calls (check these)

- Automatic deleting defaults to **7 days** (your example), not Off.
- The days choices are Off / 1 / 7 / 30.
- The release and dev builds keep separate temp roots (like `prompt-history-dev.jsonl`), so one build's Clean never
  touches the other's open tabs.
- Local only; SSH tabs are not mentioned in the UI.

## Left to the builder

- The folder name per tab: unique and never reused (a tab id that restarts or is reused must not inherit or free
  another tab's folder); how a restored tab finds its folder again.
- How "closed for N days" is timed (when the tab closed; a folder's newest file as the fallback after a crash).
- When automatic deleting runs (at start and now and then), off the UI thread; the size likewise.
- How each agent's instructions setting is passed (check each agent's docs and flags via Context7 first).

## Docs

A line in [[12 - Scope]], the chore in note 97 (M11aw) and its roadmap line, and a Progress Log entry.
