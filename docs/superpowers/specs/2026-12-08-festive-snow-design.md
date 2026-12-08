# Festive snow — design (chore after M11ba, 2026-12-08)

Short design (a small change). Your words: "is this possible on fuxx? … the snow is falling in animation and keep
looping" → "add it as a chore but plan it first … I want the snow falls down on the floating panel chat box but in
the background and the pile of snow is at the bottom of the panel" → "A, the whole chat pane and make sure its easy
to remove just like commenting a single line of code or maybe we can have time range setup for this (configurable on
setting "Festive On/Off")" → "yes, go with 2".

## Intent

A seasonal touch: in December, snow falls quietly behind the chat in every agent tab and settles in a drift at the
bottom of the pane. It's for delight only. It must never cost noticeable CPU, cover what you read or type, or be hard
to take out again.

- **Goals:** snow behind an agent tab's whole chat pane, looping; a pile along the pane's bottom; a Festive switch;
  only in season; removable by commenting out one line.
- **Non-goals:** snow in terminals, file tabs, the browser or the sidebar; a user-set date range; other seasons'
  themes; sounds.
- **Anti-goals:** snow over messages or the agent box; the chat redrawn every frame; snow running in a tab you can't
  see or a window that isn't in front.

## Approaches (you picked 2)

1. Inside the agent tab's own view, redrawn every display frame (like the agent box sweep). The simplest, but each
   frame would rebuild the whole chat. Fine for a 1.2-second sweep, too costly for snow that never stops.
2. **A separate snow layer behind the chat, about 30 frames a second (picked; 20 after the measure, the user's call 2026-12-08).** Only the snow and the thin
   workspace frame redraw; the chat's cached view is reused. Snow falls slowly, so 30 frames looks smooth.
3. A looping picture or video. Cheap to draw, but it doesn't fit pane sizes and the drift can't sit under the agent
   box. Ruled out.

## What gets built

- **Where it sits.** GPUI marks every view above a redrawn view as dirty (`window.rs` `mark_view_dirty`, pinned
  rev `1d2a4b3`), so the snow can't be a child of `AgentTab` without redrawing the chat each frame. It is a sibling
  instead. Where `Workspace` embeds an agent tab (`agent.cached(size_full)` in `workspace.rs`), the pane becomes a
  stack: the snow view underneath, filling the pane, and the cached agent view on top. **The one line** to take it
  out is a constant, `festive::ON = false`: every entry point checks it, so the stack isn't built and the agent tab
  paints its own page colour again.
- **The page colour.** The agent tab paints its own page colour on its root (`agent_tab.rs`, `.bg(c.page)`). While
  snow shows, the snow view paints that colour first and the agent tab's root goes clear. Messages, cards and the
  agent box keep their own fills, so the snow only shows in the gaps, behind them.
- **The flakes.** Small soft dots, 1.5–3.5 px, drifting sideways on a slow sine as they fall at 20–50 px a second.
  Their number scales with the pane's area (a 1000 × 800 pane holds about 60). Their colour comes from the theme: a
  near-white on dark pages, a pale grey-blue on light pages so they still show. Each flake's path is a pure function
  of its seed and the time, so a frame is computed, not stored.
- **The drift.** A bumpy white silhouette along the pane's bottom edge, behind the agent box. It grows from nothing
  to its full height (about 28 px) over the first minute the tab is shown, then holds.
- **The pace.** A timer loop (the pattern of the breathing cursor's `breathe` in `composer.rs`) wakes about every
  33 ms and notifies only the snow view. It stops when the snow wasn't drawn in the last frame (its tab is hidden or
  closed), when the window isn't in front (another app is active, e.g. you're in your browser, even with fuxx still
  visible beside it), or when the setting turns off, and starts again when the snow is drawn. Stopped means no timer
  and no frames: fuxx costs what it costs without snow. The snow's clock pauses with it, so the flakes go on from
  where they stopped instead of jumping (your question, 2026-12-08: "pause the animation when fuxx is not active?").
- **The season.** Snow shows from **Dec 1 to Jan 6**, by the machine's local date (`cli::local_utc_offset`,
  `activity::local_day` and `civil_date`; no new crate). One constant holds the range. Out of season, nothing is
  drawn and no timer runs, even with the switch on.
- **The switch.** Settings → Appearance → **Festive** (on/off), written to the settings file as `festive = on|off`,
  **default on** (your call to change), read like `agent-sweep`. Also in the ⌘K palette's settings, like the other
  switches.
- **Animations off or Reduce Motion.** No timer; the snow view draws one still scene (flakes where they'd be and the
  full drift), so it's still festive and costs nothing after one paint.
- **Code shape.** A new `src/festive/` folder: `snow.rs` (pure: the season check, flake positions at a time, the
  drift's outline and height), `snow_view.rs` (the GPUI view: its timer, painting on a `canvas`), tests in a sibling
  file. Under 800 lines each.

## Checks

- **Unit tests (pure):** the season edges (Nov 30 off, Dec 1 on, Jan 6 on, Jan 7 off); a flake's position is the
  same for the same seed and time, and wraps from the bottom back to the top; the flake count follows the pane's
  area; the drift's height is 0 at the start, full after a minute, then holds; the settings key reads `on`, `off`,
  missing (on) and a bad value (on, with a warning).
- **A screenshot scene,** `agent-festive-snow`, with a fixed date and time: snow behind a short chat, the drift
  under the agent box. Plus an out-of-season scene showing no snow.
- **CPU:** idle CPU with one agent tab in front, Festive on and off, measured the way M11n and M11p measured. Target:
  under 3 percentage points more with snow on.
- **On screen (yours):** it looks like snow, never covers text, stops in a hidden tab, and the Festive switch turns
  it off at once.

## Left to the builder

The exact flake speeds, sizes and drift shape within the ranges above; how the view tells it wasn't drawn (a frame
counter or the last-paint time); the scene fixture's chat.
