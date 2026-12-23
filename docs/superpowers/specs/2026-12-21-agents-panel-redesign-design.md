# The Agents panel, redesigned (chore after M11bh)

**Status:** approved 2026-12-21 (your "oke sikat"; builder-checked; Clean up's scope your "A"); built, reviewed and fixed 2026-12-23. Size: a small change to
the 2026-12-19 chore
(`2026-12-19-agent-sessions-sidebar-design.md`), one chore under note 107, built on master.

## Why

Your words (2026-12-21), after v0.16.4: "tinggal UInya masih hancur banget, tolong redesign tab subagents di right
sidebar... bikin mockupnya dulu". Of three mockups you picked **A, a quiet list** ("A tapi poles lagi"), approved the
polished one ("oke mantap"), then asked: "kalo ada session yang udah kebuka trus di klik, langsung ke sesi itu? di this
project dan all projects?", agreed the right-click menu, and added "open in classic view". Today's panel reads like a
settings form squeezed into 300 px: faint tick boxes, "from your setup" eating the row's width, an always-on
"0 selected · 0 B" foot, a bare Project / All switch, and an open session you can't get to from the list.

The approved mockup: `.superpowers/brainstorm/94670-1797804653/content/agents-panel-a2.html` (five states: All with a
row hovered, two picked and the Delete question, This project, empty, Latte).

## Goals

1. **The look of mockup A (polished):**
   - **Header:** the agent's badge (the provider badge fuxx already draws), its name, and a count on the right — All:
     "4 sessions"; This project: "3 in fuxx-cli" (the folder's name); none: "0 in <folder>".
   - **Switch:** a full-width segmented control, **This project · All projects** (the saved keys `project` / `all`
     unchanged).
   - **Rows** (46 px): a lead column 8 px wide holding a green dot for an open session (nothing otherwise); the title
     (one line, "…" when long); under it a dim line `when · size`, with " · your setup" for a session from your setup
     and "Open now · " in green in front for an open one. No tick box, no right-hand marker column.
   - **All projects:** each project a fold header (chevron, name, a "this tab" pill on the followed tab's folder, the
     count on the right, no brackets); the fold motion as today.
   - **Foot:** "<size> on disk" (the shown sessions' known sizes) and a quiet **Clean up…** button (today's Clean,
     asking first). No foot when the list is empty. **Clean up… follows the switch** (your "A", 2026-12-21): This
     project cleans only the followed folder's sessions, All projects every project's; the rules of what goes are
     today's (`takes`: never open, held, from your setup or used in the last hour). Settings' Clean still takes every
     project.
   - **Empty:** centred, the Users icon in a rounded square, "No sessions here yet" (All: "No sessions yet") and
     "Sessions fuxx starts for <Agent> in this folder show up here." (All: "…show up here.").
   - Both themes; every text at least the sidebar's small size; dim text in the theme's `text_dim`.
2. **Hover:** a row that isn't open shows two icon buttons on its right, **↻ Resume** and **🗑 Delete…** (Lucide
   `rotate-ccw`, `trash-2`; tooltips); an open row shows one, **↗ Go to tab** (`arrow-up-right`). The row's own click:
   not open → Resume (as today); open → **Go to tab**.
3. **Go to tab** (This project and All projects): shows the tab that runs the session — its project (fuxx workspace),
   pane and tab get the focus (`select_tab`); in another fuxx window, that window comes forward first. Gone by the time
   you click (closed meanwhile): the session resumes as a closed one would.
4. **Picking several** (no tick boxes): ⌘-click a row, or its menu's **Select**, toggles it in the pick (open rows
   can't be picked). Picked rows have the theme's accent wash (mauve). While anything is picked the foot reads
   "<n> selected · <size>" with **Clear** and **Delete…**; Delete… asks below the list as today ("Delete 2 sessions
   (16.4 MB)?", "They can't be resumed afterwards.", Cancel · **Delete** in the danger colour, on the right). Clear
   (or the menu's Clear Selection) empties the pick. *My call:* no Esc — the panel has no keyboard focus and a ⌘-click
   doesn't take it (Esc belongs to the agent tab, which interrupts with it). *My call, for safety:* the pick only ever
   holds rows you can see — switching This project / All projects, another followed folder or agent empties it, and
   folding a project drops its rows from the pick — so Delete never takes a session out of sight.
5. **Right-click menu:**
   - Not open: **Resume** · **Open in Classic View** · **Select** (Deselect when picked) · ─ · **Delete…** (danger).
   - Open: **Go to Tab** · **Open in Classic View** · ─ · **Delete…** (off).
   - On a picked row while two or more are picked: **Delete <n> Sessions…** · **Clear Selection**.
6. **Open in Classic View:**
   - **Open session** (an agent tab shows it): exactly that tab's own "Open in classic view" (`open_classic`) — the tab
     pauses, a busy tab asks first, an already-open classic view is shown instead of a second.
   - **Not open:** a terminal tab in the pane Resume would use, in the session's project folder, running the provider's
     resume command (`classic_command`) with the session's account env in front (`accounts::with_env`, the record's
     `env`), only for an id of the provider's shape (else the panel's problem line says so, as `bad_id_notice`). A
     process list first: held by another process → no second one, the problem line says where it runs.
   - **Counted as open:** a terminal of this run opened as a session's classic view (from the panel or an agent tab)
     makes that session "Open now" while the terminal is there; its Go to tab shows that terminal (an agent tab that
     shows the session wins).
   - **Open only through such a terminal** (no agent tab shows it): Open in Classic View shows that terminal, as Go to
     Tab does — never a second one (*my call*, as an agent tab's own does).

## Non-goals / anti-goals

- **Settings → Agents → Sessions fuxx started stays as it is** (its tick boxes, foot and words); the shared pieces it
  uses keep working for it.
- **No new delete rules:** an open session or one another process holds is never deleted
  (`agent_sessions::model::takes`, its `held` check by process list already covers a classic view's terminal).
- No shift-click ranges, no drag, no keyboard row navigation, no search box.
- A classic view from before a restart isn't counted as open in the list (the delete still refuses it, held).
- Anti-goal: anything that writes to the Sessions record or another entity while drawing.

## Approaches (as discussed)

- **A — quiet list, actions on hover** (picked, then polished): least noise in 300 px; manage through hover, ⌘-click,
  the menu and Clean up.
- B — tick boxes kept but tidied: familiar, but the column stays and the foot competes with the list.
- C — a card per session: roomy, fewer sessions fit; set aside.

## Constraints

- AGENTS.md: reuse the shared `agent_sessions` pieces, files ≤ 800 lines (an existing file grows ≤ 50 net), the gate
  per task, ui-shots scenes for what's seen, no notify or update of another entity while drawing (defer it).
- The GPUI lease rules found on 2026-12-19: a window can't be read while it draws or handles a click; anything run
  inside a workspace update from the panel is deferred (`cx.defer` / `window.defer`). Going to a tab in another window
  goes through that window's own update (`activate_window` there).
- "ACP" never in user-facing words; Claude/Codex specifics stay in provider files.

## What's left to the builder

- Where the "classic view of a session" note lives (per window, a session id → terminal map cleared when the terminal
  closes), and how Go to tab finds a tab across windows (each window's `agent_conversation_tabs` plus that note).
- The disk total when some sizes are unknown (opencode): the known ones, as the Settings foot does today.
- The exact spacing within the mockup's numbers; scene names; which scenes change.
- How Clean's plan takes a folder filter (`tidy::plan` / `take`) while Settings keeps the whole agent.

## Testing

- Unit (GPUI-free where possible): which action a row's click takes (open → go, else resume); the menu entries for
  each case (not open / open / open only through a classic terminal / several picked); the pick's rules (open rows
  refused; scope, folder, agent change and a fold empty or trim it); Clean's plan in This project leaving other
  folders' sessions; the header count words and empty words for each scope.
- Scenes (both themes): All with a row hovered; This project with an open row; two picked with the foot, then the
  question; the empty panel; the menu for an open session; Go to tab moving the focus to the session's tab (asserted);
  Open in Classic View for a not-open session opening a terminal tab running the resume command (asserted).
- Your check on the Mac (GPU and windows can't be fully seen by tests).
