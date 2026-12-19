# Agent sessions in the right sidebar (chore after M11bh)

**Status:** approved 2026-12-19 (your "sikat"). Size: a small change, one chore under note 107.

## Why

Your words (2026-12-19): "kalo lagi aktif di agent tab, akan muncul 1 icon tambahan di samping folder … icon agents
(multiple users) dan disitu akan di list session2 sebelumnya tergantung lagi aktif agent apa … 2 tab lagi, project /
all, jika tab all, akan tampil accordion (dengan transisi) semua sesi group berdasarkan project, dan jika tab project,
akan tampil list saja di aktif project", then "pilih A, kerjakan sebagai chore" and "pastiin bisa manage session juga
ya di sana". Today the only list of earlier sessions is Settings → Agents → Sessions fuxx started; going back to one
means leaving the agent tab for Settings.

## Goals

1. While an agent tab has focus, the right sidebar's strip shows a fourth icon, **Agents** (Lucide `users`), after
   Files · Changes · Activity.
2. Its panel lists that tab's agent's sessions from fuxx's record (M11az), with two tabs:
   - **Project** — a plain list of the sessions in the agent tab's own folder.
   - **All** — every project of that agent as an accordion (folds with the Files tree's motion), the agent tab's
     project open first.
3. Manage them there as in Settings: Resume, tick and Delete (asking first, with count and size), Clean.

## Non-goals / anti-goals

- **Not the agents' own folders** (approach B, set aside): sessions Claude/Codex/Gemini made outside fuxx, sessions
  from before M11az, agy and custom agents don't appear — the same record as Settings.
- No new rules for what may be deleted: an open session or one held by another process is never taken; Clean and the
  timer still leave "from your setup" sessions and ones used in the last hour (`agent_sessions::model::takes`).
- The "Delete fuxx's sessions after" setting stays in Settings only.
- No rename, search or sorting choices.
- A second copy of the Settings list's rows, foot or delete flow would be a failure: one set of pieces, two places.

## Approaches

- **A — fuxx's record (picked, "oke dah pilih A").** The M11az record and its Resume/Delete/Clean; cheap and the same
  list as Settings.
- B — read each agent's own session folder: complete, but one format per agent that can change with any agent update,
  titles from the first message, folder scans; agy likely impossible. Set aside, could come later per agent.

## The design

**When it shows.** The Agents icon appears only while the sidebar follows an agent tab whose agent fuxx records
(Claude, Codex, Gemini, opencode) — the focused tab, or the last one followed while a browser or file tab is focused,
as Files already does (`RightSidebar::followed_agent`); agy and custom agents get no icon. The strip's existing per-folder rule (no Changes
outside git) is the model. If Agents is the shown panel and focus moves to a terminal, the strip shows Files; when an
agent tab has focus again, Agents comes back (the saved panel stays Agents).

**Which agent and folder.** The focused agent tab's provider and its own folder (`cwd`), not the last terminal the
sidebar followed. Project matching is the record's project folder, the same grouping Settings uses.

**Project / All.** A two-way segmented switch under the strip, the same style as the strip; the choice is saved with
the panel in `sessions.json`. In All, each project is a header (name, count, chevron) that folds open and shut with the
Files tree's fold motion, no motion under Reduce motion; the agent tab's project starts open, the others shut, and
folds are remembered for the run.

```
[📁][⇄][∿][👥]
 Project | All
 ▾ fuxx-cli (4)
   [ ] Temp files review     Dec 5 · 41 MB
   [ ] Add the login page    Nov 28 · 6 MB
       Fix the sidebar       open
 ▸ fuxx-landing (2)
 ─────────────────────────────
 2 selected · 47 MB   [Delete]   Clean
```

**A row.** Tick, title, date and size; "open" (no tick, no Resume) when a tab shows it, "from your setup" as in
Settings. A click on the row resumes it in a new agent tab in the focused pane (`Workspace::resume_session`, without
closing Settings since none is open); the tick only selects. Right-click: Resume, Delete….

**The foot.** "{n} selected · {size}" and Delete, asking first ("Delete 2 sessions? They can't be resumed."), and Clean
for this agent, asking first as in Settings. Both run off the UI thread as today.

**Empty.** "No sessions fuxx started for {Agent} in this project yet." (Project) / "… yet." (All).

**Reuse.** The Settings list's row, foot, question and delete calls move into shared pieces under
`agent_sessions/views/` that both the Settings list and the sidebar panel draw; the panel is its own module, not more
lines in `right_sidebar.rs`. The record already redraws its watchers when it changes.

## Left to the builder

The panel's exact paddings and widths (from the right sidebar's existing constants), the Lucide `users` file (lucide-
static 0.460.0, the set's pinned version), the screenshot scenes (Project, All with one fold open, a ticked row with
the foot's question, the empty state).
