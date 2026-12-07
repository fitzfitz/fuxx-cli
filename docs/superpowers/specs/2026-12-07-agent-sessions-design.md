# Agent sessions fuxx started — design (M11az, proposed)

Status: **approved 2026-12-07** ("approved"); in Scope and the Roadmap as M11az. M11az, not M11ay: the shared-commands design (same
day) asks for M11ay. A milestone (its own branch, the full screenshots, one whole-branch review), not a chore.

## Why

Your words: "so user can trace and delete everything fuxx did in one place" — the "what happens in fuxx, stays in
fuxx" idea, in its hybrid form. The temp-files chore (note 97) covered scratch files; this covers the other thing fuxx
leaves behind: the agents' sessions (transcripts and the files tied to them). On this machine Claude's sessions alone
are 5.8 GB over 708 sessions (about 8 MB each), and nothing ever removes them.

Also yours: it must not put pressure on "user's pc or maybe user's AI usage".

## Goals

- Every session a fuxx tab starts is recorded, so you can see them per agent and per project, with their size.
- You can resume one, delete the ones you tick, Clean an agent's at once, or have them go on their own after a while.
- One place: Settings → Agents.

## Non-goals

- A separate agent home for fuxx (re-logging in, linked plugins and skills): considered and set aside (Approaches).
- Sessions from before this ships, or started outside fuxx (they can't be told apart from yours).
- Claude typed by hand into a plain terminal tab (fuxx never learns its id).
- Shared files that hold every session together: Claude's `history.jsonl` (your prompt history), Codex's databases,
  plugin installs, settings changes.
- Files in your project (as the temp-files chore: they stay out).

## Anti-goals (a failure even if it works)

- Deleting a session you started outside fuxx because you opened it in fuxx once.
- Deleting a session that's open in a tab, or one another process still writes.
- Editing another program's database.
- Any AI usage: fuxx never asks an agent anything for this.
- Noticeable work on your machine: no scanning of whole agent folders on a timer; sizes measured off the UI thread.

## Approaches

**How the data is kept apart:**
- **A — A record of what fuxx made (picked).** Agents keep using your own setup (and M11aw's added accounts as they
  are); fuxx records each session its tabs start and deletes by that record. No new logins; `--resume` works in fuxx
  and in Terminal. Misses the shared files above.
- **B — A fuxx home per agent.** Everything in one folder, deleted at once; but a login again per agent, a plugin
  installed from fuxx lands in your own setup through the link (or copies go stale), old sessions invisible to fuxx's
  resume and fuxx's to Terminal's, agy impossible, five agents' layouts to handle. Set aside: more weight for little
  more than the shared files.

**What you see** (shown as mockups, 2026-12-07):
- A — one row beside Temp files (count, size, Clean): too little control.
- B — a row per agent on Settings → Agents, with Clean.
- **C — B plus a list per agent (picked, "C is cool")**: by project, each session's title, date and size; Resume it,
  or tick several and Delete.

**A session from your setup, resumed in fuxx:** **not fuxx's** (your call: "not fuxx's, go with your pick"). It is
listed, marked "from your setup"; Clean and the timer skip it; only ticking it and pressing Delete removes it.

## The design

### What is recorded

Entries are per **session**, not per tab: when an agent tab — either way, Terminal Agentic or Native — starts a new session (forks and rewinds that
begin a new id too) (it already learns the id —
that's how fuxx resumes; also each time a tab starts over, e.g. the `/new` and `/clear` the shared-commands design
adds), fuxx adds an entry, and the tab's earlier session is no longer open once the tab moved on;
when a tab resumes a session it has no entry for, it adds one marked **from your setup**. Each entry: the agent, the
account (System or an M11aw account id — they have different folders), the session id, the project folder, a title
(the tab's title as last saved), when it started, when it was last used, and whether it is from your setup. Kept in
one small file in fuxx's config folder.

A tab opened in Classic View from a Native tab carries the same session, so it is the same entry.

### What counts as open

A session is open while a fuxx tab shows it, or while fuxx's existing check finds another process holding it (the
check Native tabs already make before resuming). That check only sees an id on a process's command line — it works for
Claude and `codex resume <id>`, but not for Codex's app-server, Gemini or opencode run by another app — so **Clean and
the timer also skip any session whose files changed in the last hour** (my call: the safe side, for every agent).
Open sessions are marked "open in a tab" in the list, can't be ticked, and Clean and the timer skip them. If the
process list can't be read, nothing is deleted (as Temp files).

### What deleting removes, per agent

Only plain files and folders named by the session's id inside that agent's (or account's) own folder, links never
followed — and never a database.
- **Claude:** the transcript `projects/<project>/<id>.jsonl`, its `projects/<project>/<id>/` folder (subagents), and
  `file-history/<id>`, `session-env/<id>`, and other per-id entries the builder finds (`todos/<id>-*`, `debug/<id>*`).
- **Codex:** its rollout file under `sessions/YYYY/MM/DD/` (or `archived_sessions/`). If Codex's app-server can
  archive a thread, fuxx archives it first (so Codex's own list drops it), then deletes the archived file, so the
  space is really freed (my call). Without that, the file only; Codex's database is never touched.
- **Gemini:** its chat file under `tmp/<project>/chats/`, named with the id's first 8 characters; fuxx reads the
  file's start to confirm the full id before deleting it (my call: reading is allowed, never writing).
- **opencode:** through its own `opencode session delete <id>`. Its size is unknown, so its Clean question leaves the
  size out ("Delete 2 sessions? They can't be resumed.").
- **agy, custom agents:** not recorded.

After a delete the entry goes from the record. An entry whose files are already gone (deleted outside fuxx) drops
out of the list on the next read.

### Settings → Agents: "Sessions fuxx started"

```
Sessions fuxx started
  [C] Claude    42 sessions · 3 open        380 MB   [Show sessions] [Clean]
  [X] Codex      5 sessions · 1 open          9 MB   [Show sessions] [Clean]
  [G] Gemini     1 session                  0.4 MB   [Show sessions] [Clean]
  Delete fuxx's sessions after     [ Off | 30 days | 90 days ]
      Off keeps them until you press Clean. A deleted session can't be resumed.
```

**Show sessions** (one agent):
```
Claude · 42 sessions · 380 MB
FUXX-CLI
  [ ] Fix the sidebar scroll      Today · 12 MB        open in a tab
  [x] Temp files review           Dec 5 · 41 MB        [Resume]
MY-APP
  [x] Add the login page          Nov 28 · 6 MB        [Resume]
  [ ] Old refactor                Oct 2 · 3 MB   from your setup   [Resume]
                                        2 selected · 47 MB   [Delete]
```
- **Clean:** deletes the agent's fuxx sessions that aren't open and aren't from your setup. It asks first, saying how
  many and how much ("Delete 39 sessions (371 MB)? They can't be resumed.").
- **Delete:** deletes the ticked ones, asking first the same way.
- **Resume:** opens a new agent tab on that session in its project folder.
- **Delete fuxx's sessions after:** Off (default), 30 days, 90 days — counted from when the session was last used (the newest modified time of its files, so a session
  resumed in Terminal stays alive; the record's own time only for an agent without files, opencode). The
  same rules as Clean. Runs with the temp files' hourly sweep.

### Costs

No AI usage. On your machine: one small file, written when a tab starts or resumes a session; sizes measured off the
UI thread when the page opens; the hourly sweep reads only the record (and file times), not whole agent folders.

## Left to the builder

- The record's file format and name, and where the list view lives (a modal, or a page inside Settings).
- The full list of Claude's per-id files, checked against a current Claude install; Gemini's and opencode's exact
  layout and commands, and whether Codex's app-server can delete or archive a thread (Context7 first).
- The question's wording and the list's empty state.

## On-screen check (when built)

1. A new Claude Native tab, a message, close it: Settings → Agents lists it under Claude with its size.
2. Show sessions → Resume: a new tab continues it.
3. Tick it → Delete: its transcript and per-id folders are gone; `claude --resume` in Terminal no longer lists it.
4. Resume a session started in Terminal from a fuxx tab: it shows "from your setup"; Clean leaves it.
5. Clean with a tab open: the open one stays.
