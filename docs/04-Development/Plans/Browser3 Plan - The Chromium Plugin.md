# Browser 3 — The Chromium plugin Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
> In this repo: superpowers:executing-plans (AGENTS.md, "How a milestone is built").

**Status:** approved 2026-12-31 with its four changes (your "setuju, commit dan mulai Task 1 sampai task akhir"); being built.

**Goal:** a browser tab can run on Chromium instead of WebKit, for those who want it, with everything Browser 1 and 2 do, and a
Playwright test can run in a tab you watch.

**Architecture:** a plugin brings one helper program. It finds or downloads a Chrome, runs it without a window and passes its DevTools
messages to fuxx over a private socket. fuxx speaks the protocol (a client without IO in `fuxx-browser`) behind the `Engine` trait
that WebKit is already behind, draws the page's frames with GPUI and sends your mouse and keys back.

**Tech Stack:** Rust 2024, GPUI (pinned rev, untouched), Chrome DevTools Protocol. `tungstenite` 0.30 and the `image` crate GPUI locks are in
the tree already. No crate that isn't in `Cargo.lock` today.

**Spec:** `docs/superpowers/specs/2026-12-10-agentic-browser-design.md` §1, §6, §7, with "When the download doesn't finish".

**Branch:** `browser3-chromium`, off master, once this is approved.

## Changes to the approved design

| | Design | This plan | Why |
|---|---|---|---|
| **How the helper reaches Chrome** | a DevTools port on localhost, guarded by the helper | **no port at all**: a pipe only the helper holds. A door for Playwright opens when `fuxx browser cdp` asks for it, with a secret in its address | any program on the Mac can use an open port, whoever guards it. Tried: 0 open ports |
| **An old download** | not said | Chrome for Testing never updates itself. Settings → Browser says when a newer major version is out, with **Update** (the same 202 MB). Never by itself | a browser without security fixes is a risk |
| **Pages a test opens** | "run in a tab you watch" | a page Playwright opens gets a fuxx tab beside, at most 10 | most tests open their own page; without this you would see nothing |
| **Pop Out** | not said | not for a Chromium tab: the menu item is grey and says why | the popped-out window is built around WebKit's view; a second kind of window is a milestone of its own |

## Tried in real Chrome first (2026-12-31, Chrome 159, own profile, throwaway)

| Question | Answer |
|---|---|
| Is the stream fast enough? | 60 frames a second of 900 × 700 pixels, about 80 KB each; Chrome takes 33–47% of one core on a page that repaints all of it, 4% on a still one. A click is seen in 5–16 ms |
| Is it sharp? | **Not by default:** frames come at half the pixels. Sharp (1800 × 1400) with `--force-device-scale-factor=2` and the tab's size set |
| Does the picker's own world work? | Yes: scripts and messages there, neither seen by the page |
| `confirm()`? | Heard, held and answered; a screenshot waits meanwhile, as in WebKit |
| Japanese input, ⌘A? | Yes, through `Input.imeSetComposition` and a key's `commands` |
| A `<select>`'s list? | **Never in the stream**, and keys didn't choose either. fuxx has to draw it |
| Playwright beside fuxx, on one pipe? | Yes, each with its own browser session. It clicked and typed in the tab being streamed; its leaving left the tab alone; a wrong secret was refused |
| fuxx dies? | The pipe closes and Chrome is gone in 78 ms |
| Chrome for Testing | 202 MB in 30 s here, unpacked in 0.6 s, started without a Gatekeeper question. It is **not signed by Google** (ad hoc), so a signature can't prove it; Google's server sends an MD5 with the file |

The first row's numbers were taken before the sharp setting was found: at full sharpness only a small moving page was measured (60 frames a second, 24 KB
each). Not tried: what drawing those frames costs fuxx (Task 3 measures both first), sound, and any Chrome other than 159.

## Global Constraints

- Copy, exactly: `Chromium: a better browser, and Playwright tests in fuxx.` · `Enable Chromium` · `Keep WebKit` · `Downloading Chromium…` ·
  `Chromium didn't download:` · `Try again` · `Cancel` · `Chromium isn't downloaded yet.` · `Download` · `Chromium stopped.` · `Reload` ·
  `Engine` · `Logins don't move between engines.` · `not on WebKit: choose Chromium in Settings → Browser`.
- fuxx's download doesn't grow by more than **300 KB**. Nothing of Chromium ships in it, and the helper isn't in the app.
- The download has no total time limit; it fails after **30 s** with nothing arriving. It needs **1 GB** free before it starts and **500 MB** before it
  unpacks. It goes to `plugin-data/chromium/`, so a plugin update keeps it and an uninstall removes it.
- Only `mac-arm64` or `mac-x64`, by the real hardware (`hw.optional.arm64`), never both.
- Found in this order, in `/Applications` then `~/Applications`: Google Chrome, Chromium, Microsoft Edge, Brave. At least version **132**
  (the first whose `--headless` is the full browser; from memory, checked against Chrome's release notes in Task 4).
- Chrome never gets your own profile. With "Keep history and data" off, a tab's cookies live in memory only.
- A tab that isn't on screen streams nothing. With no Chromium tab open, no helper and no Chrome run.
- No frame is decoded on the UI thread, and at most one waits to be drawn.
- What a page says is data, as in Browser 2; a header or cookie that is a secret is redacted before an agent sees it.
- The two tools stay within **2,800 bytes** of JSON. DevTools' names appear only in `cdp/`, `chromium/` and the helper.
- Never "ACP" in user-facing words. Never run `fuxx` by name. Trials use a hidden copy with its own home.
- New files ≤ 800 lines with a `//!` header and "Must not", tests in sibling `*_tests.rs`; an existing file grows by at most 50 lines.
- Each task ends on `scripts/gate.sh` all PASS, then a commit as `fitzgeralmedia@gmail.com`, no AI trailer, files staged by name.

## Review Focus

1. Chrome or the helper dies while a script, a screenshot and an agent's step wait: each gets one plain answer, the tab says
   `Chromium stopped.` with `Reload`, and no Chrome is left behind — Task 1, `a_dead_chrome_leaves_nobody_waiting`; Task 2, probe step
   `chrome_is_killed`.
2. A page that never stops repainting, on a Mac too busy to draw it: frames are dropped, never queued — Task 3,
   `a_slow_drawer_gets_the_newest_frame`.
3. Dead keys, Japanese input, an option-key character, and fuxx's own ⌘ shortcuts while the page has the keyboard: each lands once, in the
   right place — Task 3, `keys_go_where_they_belong`.
4. The Wi-Fi drops, a hotel's login page answers in Google's place, the Mac sleeps, or fuxx quits during the download: nothing broken is ever run,
   and WebKit keeps working — Task 4, `every_bad_download`.
5. The window moves between a Retina and an ordinary screen, or a divider is dragged: the page stays sharp or is scaled, and a click lands where you
   see it — Task 3, `a_click_lands_where_it_is_seen`.

## Files

```
crates/fuxx-browser/src/cdp/            the DevTools client, without IO
  mod.rs       calls, answers, events        page.rs    what a page's events add up to
  input.rs     a mouse move, a key, a composition, as DevTools wants them
  network.rs   a request in full, its secrets redacted
crates/fuxx-browser/src/getting.rs      how a download goes, and what can go wrong with it
crates/fuxx-chromium/                   the helper (a program of its own, released in fuxx-dev/fuxx-chromium)
  main.rs      find | get | run             find.rs     which Chrome is on this Mac
  get/         the version list, the download, what can go wrong
  run/         Chrome on a pipe, the clients on it, Playwright's door
crates/fuxx-browser-ui/src/
  surface.rs   what the tab needs of a page it shows, whichever engine
  chromium/    helper.rs (starts it, one for all tabs) · page.rs (`Engine`) · view.rs (frames, `Surface`) · keys.rs · menu.rs (a select's list)
  tab/engine_bar.rs   the offer, the progress, what went wrong
crates/fuxx-plugins/src/manifest.rs     + `engine`
crates/fuxx/src/browser_host/           engine.rs (the choice, enabling) · probe/chromium.rs (the live steps)
crates/fuxx/src/ui_shots/browser_engine.rs   the scenes
```

---

### Task 1: The helper, and DevTools without IO

**Files:** Create `fuxx-browser/src/cdp/mod.rs`, `fuxx-chromium/{main.rs,run/}`, tests. Modify the workspace `Cargo.toml`, `gate.sh` if it lists crates.

**Interfaces (Produces):**

```rust
// cdp/mod.rs
pub struct SessionId(String);  pub struct CallId(u64);
pub struct Client { /* calls waiting, lines to send */ }
impl Client {
    pub fn call(&mut self, on: Option<&SessionId>, method: &str, params: Value) -> CallId;
    pub fn outgoing(&mut self) -> Vec<String>;
    pub fn incoming(&mut self, line: &str) -> Result<Incoming, CdpError>;
    pub fn closed(&mut self) -> Vec<CallId>;          // everyone still waiting
}
pub enum Incoming { Answer(CallId, Result<Value, String>), Event { on: Option<SessionId>, method: String, params: Value } }
```

The helper: `fuxx-chromium run --chrome PATH --profile DIR --socket PATH --scale N`. One line of JSON per message on the socket
(`fuxx_wire::private_socket`: 0600, same user). Every client, fuxx too, gets its own session by `Target.attachToBrowserTarget`: the helper gives its
calls numbers of their own, adds that session to those without one, takes it off the answers, and passes an event on only to the client whose
session it is. `{"fuxx":"door"}` on fuxx's connection answers `{"door":"ws://127.0.0.1:PORT/SECRET"}`, 32 random bytes, checked in
`tungstenite::accept_hdr`. fuxx's connection closing ends the helper; Chrome's exit does too.

- [ ] **Step 1: Failing tests** (`cdp/cdp_tests.rs`): answers out of order reach their calls; an error is its message; an unknown event passes; half a
  line is an error, not a panic; `a_dead_chrome_leaves_nobody_waiting` (`closed` gives every call once).
- [ ] **Step 2: Failing tests** (`run/run_tests.rs`, a fake Chrome: a script on the pipe): `two_clients_never_hear_each_other` (both use id 1);
  `a_wrong_secret_is_refused` (403, and Chrome hears nothing); `no_door_until_asked`; `the_helper_goes_with_fuxx`.
- [ ] **Step 3: Implement** both. Chrome's flags: `--headless --remote-debugging-pipe --user-data-dir --no-first-run --no-default-browser-check
  --hide-scrollbars --force-device-scale-factor`, and a user agent without "Headless".
- [ ] **Step 4: Run** `cargo test -p fuxx-browser cdp` and `cargo test -p fuxx-chromium` → PASS. With the real Chrome, by hand: `lsof` shows no listening
  port before the door; `kill -9` of the client leaves no Chrome within 1 s.
- [ ] **Step 5: Gate, commit** `feat: a helper that runs Chrome on a pipe, and a DevTools client (Browser 3)`

### Task 2: Chromium behind the engine boundary

**Files:** Create `cdp/page.rs`, `chromium/{mod,helper,page}.rs`, `surface.rs`, `probe/chromium.rs`, tests. Modify `tab/mod.rs` (`web` becomes
`shown: Option<Rc<dyn Surface>>`), `webkit/pane.rs` (implements `Surface`), `engine.rs` (its header).

**Interfaces:**
- Consumes: `Client`, the helper's `run`.
- Produces:

```rust
// surface.rs: moved from PaneWebView's own methods, same meaning
pub trait Surface { fn page(&self) -> &dyn Engine; fn place(&self, bounds: Bounds<Pixels>, content_height: Pixels, hidden: bool);
    fn hide(&self); fn remove(&self); fn has_keyboard(&self) -> bool; fn take_keyboard(&self) -> bool; fn give_keyboard_back(&self) -> bool;
    fn clicked_at(&self) -> Option<Point<Pixels>>; fn settle_click(&self); fn follow_appearance(&self); }
// cdp/page.rs
pub struct PageModel { /* address, title, loading, why it failed, history, what it asks, its two worlds */ }
pub enum Heard { Changed, Asked, Said(Value), Frame { data: String, ack: u64 }, Crashed }
impl PageModel { pub fn hears(&mut self, method: &str, params: &Value) -> Option<Heard>;
    pub fn url(&self) -> &str; pub fn title(&self) -> &str; pub fn loading(&self) -> bool; pub fn error(&self) -> Option<&str>;
    pub fn dialog(&self) -> Option<&Dialog>; pub fn world(&self, fuxx: bool) -> Option<u64>; }
// chromium/page.rs
pub struct ChromiumPage; impl Engine for ChromiumPage      // every method of the trait, no `unimplemented`
```

`World::Fuxx` is an isolated world named `fuxx`, made with `Page.addScriptToEvaluateOnNewDocument` and heard through `Runtime.addBinding`. The same
three scripts go in as in WebKit (`window_open_shim`, `recorder_js`, `guard_js`). "Keep history and data" on uses Chrome's default context; off, one
context for the run (`Target.createBrowserContext`), as WebKit's store in memory. Deleting saved data deletes the profile too, once no Chrome uses it.
Downloads are refused, as today.

- [ ] **Step 1: Failing tests** (`cdp/page_tests.rs`, from recorded messages): a page that loads, one that redirects, a refused connection
  (`the page failed to load: …`), a reload that kills the worlds, a question that is answered, a renderer that crashes.
- [ ] **Step 2: Failing probe:** the steps of `probe/drive.rs`, `pick.rs` and `comments.rs` run on an engine they are given; `__pane-browser-probe chromium`
  runs them on Chromium. → FAIL.
- [ ] **Step 3: Move** WebKit behind `Surface`. `__pane-browser-probe` passes as before, nothing else changed.
- [ ] **Step 4: Implement** the page and `helper.rs`: one helper for all tabs, started by the first and stopped with the last. New probe steps:
  `chrome_is_killed`, `cookies_go_with_the_run`, `a_kept_login_survives_a_restart`.
- [ ] **Step 5: Run** both probes → every step ok on both engines; a step that can't pass on Chromium is named in the note, not skipped quietly.
- [ ] **Step 6: Gate, commit** `feat: a page on Chromium does what one on WebKit does (Browser 3)`

### Task 3: The page in the tab

**Files:** Create `cdp/input.rs`, `chromium/{view,keys,menu}.rs`, tests. Modify `tab/mod.rs`.

**Interfaces (Produces):**

```rust
// cdp/input.rs
pub struct Call { pub method: &'static str, pub params: Value }
pub struct Fit { pub shown: (f64, f64), pub page: (f64, f64) }   // the page's place in the tab: centred, never stretched
impl Fit { pub fn to_page(&self, at: (f64, f64)) -> Option<(f64, f64)> }
pub enum Mouse { Move, Down, Up, Wheel { dx: f64, dy: f64 } }
pub struct Mods { pub cmd: bool, pub ctrl: bool, pub alt: bool, pub shift: bool }
pub fn mouse(kind: Mouse, at: (f64, f64), button: Option<u8>, clicks: u32, held: Mods) -> Call;
pub fn key(name: &str, text: Option<&str>, held: Mods, down: bool) -> Call;   // with macOS's editing commands (⌘A, ⌥←, ⌃K …)
pub fn composing(text: &str, selected: Range<usize>) -> Call;  pub fn typed(text: &str) -> Call;
// chromium/view.rs
pub struct Newest<T>;                                         // holds one; a newer one replaces it
```

A frame is decoded on the helper's reader thread, painted as a `RenderImage`, the one before it dropped (`Window::drop_image`), and answered
(`Page.screencastFrameAck`) only once painted or replaced. The keyboard is GPUI's: the tab's focus is the page's, and composing goes through
`EntityInputHandler`, as `NameInput` does.

- [ ] **Step 1: Measure before building on it:** a throwaway view playing real 1800 × 1400 frames of a page that repaints all of it. Limits: fuxx under
  **35%** of one core at 60 a second, a click seen within **50 ms** (95 of 100). Over it → `everyNthFrame: 2` (30 a second) and measure again; still
  over → stop and ask you.
- [ ] **Step 2: Failing tests:** `a_click_lands_where_it_is_seen` (1×, 2×, zoomed, a page smaller than its tab, a click beside it → none);
  `keys_go_where_they_belong` (`é` by dead key, `にほ` → `日本`, ⌥G, ⌘T is fuxx's, ⌘A and ⌘Z the page's); `a_slow_drawer_gets_the_newest_frame`.
- [ ] **Step 3: Implement** frames, mouse, wheel, keys, composing; the tab's size follows its pane; nothing streams while it is hidden.
- [ ] **Step 4: What Chrome doesn't show without a window:** a `<select>`'s list as fuxx's own menu (opened by click, Space or an arrow; set through
  `Act::Select`); the mouse pointer's shape, told by a script in fuxx's world; ⌘C, ⌘X and ⌘V with the Mac's clipboard, text only (a real `paste` event
  first, then the text).
- [ ] **Step 5: Probe steps** on Chromium: `a_select_is_chosen`, `copy_and_paste`, `typing_reaches_the_page`, `hidden_streams_nothing`,
  `popups_draw_over_the_page`.
- [ ] **Step 6: Gate, commit** `feat: a Chromium page is drawn in its tab and takes your mouse and keys (Browser 3)`

### Task 4: The engine plugin, and getting a Chrome

**Files:** Create `fuxx-chromium/{find.rs,get/}`, `fuxx-browser/src/getting.rs`, tests. Modify `fuxx-plugins/{manifest,store}.rs`, `plugins.rs`.

**Interfaces (Produces):**

```rust
// manifest.rs: `engine = bin/fuxx-chromium`, only with `format = 2` (FORMAT becomes 2, so an older fuxx says it needs a newer one)
pub struct Manifest { /* … */ pub engine: Option<String> }    // runs_code() is true; not on PATH
// fuxx-chromium find  → {"found":[{"name":"Google Chrome","path":"…","version":"159.0…","old":false}]}
// fuxx-chromium get --to DIR → one line each: {"at":84000000,"of":201509367} … {"ready":{"path":"…","version":"…"}} | {"failed":Failed}
pub enum Failed { Lost { at: u64, of: Option<u64> }, Server(u16), NoRoom { free: u64 }, DiskFull, Damaged, WontStart }
impl Failed { pub fn keeps_part(&self) -> bool }              // Lost and Server only
```

`Failed` lives in `fuxx-browser/src/getting.rs`: the helper writes it and fuxx reads it. `get` reads Google's
`last-known-good-versions-with-downloads.json`, writes `part.json` (version, address, size, MD5) beside the part it has, and calls
`/usr/bin/curl -C - --speed-limit 1 --speed-time 30`. Try again uses `part.json`, so a newer version meanwhile can't mix two files. Size and MD5
(`x-goog-hash`) are checked, `ditto` unpacks into a scratch folder, `--version` must answer, then one rename puts it in place.

- [ ] **Step 1: Failing tests** (`get/get_tests.rs`, a local server and a small zip): `every_bad_download`, one case per row of the design's table, each with what
  is left on disk; `it_carries_on` (cut at 40%, the second run asks for the rest only); `a_newer_version_meanwhile`; a login page in place of the version
  list → `Lost`; a server that ignores the range → starts over.
- [ ] **Step 2: Failing tests** (`find_tests.rs`, made-up app folders): the order, both folders, too old, a broken app. `manifest_tests.rs`: `engine` with format 1 is
  refused, a path outside is refused, it isn't on `PATH`. `store_tests.rs`: an update keeps `plugin-data/chromium`, an uninstall removes it, launch
  cleanup removes a part.
- [ ] **Step 3: Implement.** Check the minimum version against Chrome's release notes; run `find` and one page on the Edge on this Mac.
- [ ] **Step 4: Once for real:** the whole download into a throwaway home, cut once by hand and carried on; then deleted.
- [ ] **Step 5: Gate, commit** `feat: an engine plugin finds a Chrome or downloads one (Browser 3)`

### Task 5: The offer and the setting

**Files:** Create `tab/engine_bar.rs`, `browser_host/engine.rs`, `ui_shots/browser_engine.rs`, tests. Modify `settings.rs`, `preferences/{pages,own_rows}.rs`,
`plugins.rs`, the Pop Out item.

**Interfaces (Produces):**

```rust
// settings.rs: `browser-engine = webkit | chromium`; not there: never asked, so WebKit and the offer
pub engine: Option<EngineChoice>,   pub browser: Option<PathBuf>   // `browser-chromium-app`: which found one; not there: the first
// engine_bar.rs: one for fuxx, every tab draws the same
pub enum Getting { Offer, Plugin, Chrome { at: u64, of: u64 }, PluginFailed(String), ChromeFailed(Failed), NotYet, Stopped }
pub enum Button { Enable, KeepWebKit, Cancel, TryAgain, Download, Reload }
pub fn line(g: &Getting) -> (String, &'static [Button]);
```

```
Chromium: a better browser, and Playwright tests in fuxx.              [Enable Chromium] [Keep WebKit]
Downloading Chromium… 84 of 202 MB  [━━━━━━────────]                                          [Cancel]
Chromium didn't download: the connection was lost at 84 of 202 MB.           [Try again] [Keep WebKit]
```

The bar is a row of its own above the page, which stays usable; a page's question and "is using this page" keep their strip. **Enable Chromium** is the
consent: no second sheet asks about the plugin. Settings → Browser gets **Engine** (WebKit / Chromium, with `Logins don't move between engines.`), **Browser**
(those found, and Chrome for Testing) and, when due, **Update**. Open tabs keep their engine until reopened. Uninstalling the plugin sets WebKit.

- [ ] **Step 1: Failing tests:** `line` for every `Getting` and every `Failed` (snapshots); the offer shows once and never after either answer; Cancel and Keep
  WebKit set WebKit and remove the part; closing the tab doesn't stop the download, quitting does and the next tab says `Chromium isn't downloaded yet.`
  and starts nothing; a chosen browser that is gone → `NotYet`, on WebKit; an agent's tab gets WebKit meanwhile and works.
- [ ] **Step 2: Implement.**
- [ ] **Step 3: Scenes** in both themes: `browser-offer`, `browser-downloading`, `browser-download-failed`, `browser-no-room`, `browser-offer-narrow` (300 px),
  `settings-browser-engine`; looked at. The other browser scenes stay as they are (no offer in them).
- [ ] **Step 4: Gate, commit** `feat: fuxx offers Chromium once, and Settings chooses the engine (Browser 3)`

### Task 6: What only Chromium can do

**Files:** Create `cdp/network.rs`, tests. Modify `engine.rs`, `fuxx-browser/{command,tools}.rs`, `cli.rs`, `commands/`, `probe/chromium.rs`.

**Interfaces (Produces):**

```rust
// Engine, answered `not on WebKit: choose Chromium in Settings → Browser` by default
fn request(&self, number: u64) -> Answer<Value>;              // headers and body, the body cut to 20 KB
fn device(&self, device: Option<Device>) -> Answer<Value>;
pub struct Device { pub width: u32, pub height: u32, pub scale: f64, pub touch: bool }   // `phone` 390×844@3, `tablet` 820×1180@2, or WxH
```

Commands: `fuxx browser network N` (one request in full), `fuxx browser device phone|tablet|WxH|off`, `fuxx browser cdp` (the door's address, for the
workspace's Chromium tab; with none, or while it downloads, one line that says why). The two tools get `network` with `n`, and `act: device`; not `cdp`.
A page a Playwright client opens (`Target.setDiscoverTargets`) becomes a tab beside, without taking your focus, and goes with its page.

- [ ] **Step 1: Failing tests:** `authorization`, `cookie`, `set-cookie` and secret-looking values are redacted; a binary body says its type and size; the tools stay
  within 2,800 bytes; every new command on WebKit gives the one line; `cdp` in each state.
- [ ] **Step 2: Implement.**
- [ ] **Step 3: Probe steps:** `a_request_in_full`, `a_phone_sized_page` (centred, clicks land), `a_test_in_a_watched_tab` and `a_page_a_test_opens` (Playwright through
  `npx`; skipped, and said so, without it).
- [ ] **Step 4: Gate, commit** `feat: full requests, device sizes and Playwright on a Chromium tab (Browser 3)`

### Task 7: Real use, and closing

- [ ] **Step 1: The plugin's release files:** `scripts/bundle-chromium-plugin.sh` makes `fuxx-plugin-macos.zip` (both chips) with its `fuxx-plugin.conf`. The hidden trial copy
  installs that file. **Making the public repo `fuxx-dev/fuxx-chromium` and publishing it waits for your word**, and must come before the fuxx release with the
  offer.
- [ ] **Step 2: Real use** in the trial copy, on Chrome, Edge and Chrome for Testing: a site with a login, a video with sound, a long page, a local dev server; Claude and Codex each do
  Browser 2's sign-in task on Chromium; a Playwright test you could watch.
- [ ] **Step 3: Measure** against WebKit and master: fuxx's CPU and memory with a still page, a video and a hidden tab; the app's size; launch time with no browser tab.
- [ ] **Step 4:** the full `scripts/ui-shots.sh`; one whole-branch review on the most capable model; one fix pass; the full run again.
- [ ] **Step 5: Docs:** note 127 (built, seen, review, my calls, your check), Progress Log, tracker, roadmap, Scope, the design's status, the scripting and plugin notes (`engine`,
  Playwright's lower fidelity over this connection). Delete the trial copy, its profiles, downloads, pictures and scripts.

## My calls, and what they cost

| Decided | If it is wrong |
|---|---|
| GPUI draws the frames, not a native view | popups and drags just work over the page; if drawing costs too much, Task 3 finds out in its first step |
| One Chrome for all tabs | a crash of the browser itself stops every Chromium tab; a page's own crash only its tab |
| The scale is fixed when Chrome starts | on a second, ordinary screen the page is scaled down, a little softer |
| Clipboard: text only | a picture copied in a page doesn't reach the Mac |
| No right-click menu, and no pickers for dates and colours, on Chromium | a date can still be typed; a colour can't be chosen |
| File fields do nothing for a person, as on WebKit today | agents can still `upload` |

## Self-review

- §1's boundary is Tasks 2 and 3; its "only DevTools can give" is Task 6. §6: the offer and setting are Task 5; the plugin, an installed Chrome, the right build and the
  download that doesn't finish are Task 4; how it runs is Tasks 1–3; Playwright is Tasks 1 and 6; uninstalling is Tasks 4 and 5; logins is Task 5. §7: no port and the secret are Task 1,
  the profile Task 2, redaction Task 6.
- Names agree across tasks: `Client` (1) is used in 2; `Surface` (2) in 3; `Failed` (4) is worded by `line` (5); the door (1) is asked for by `cdp` (6).
- Not covered by a test: sound, and how a page looks. Both are in Task 7 and on your check list.
