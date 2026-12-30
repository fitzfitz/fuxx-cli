//! Rules every crate's sources keep (not their tests), checked by scanning them (Arch 2c): one walk
//! (`sources`), one test per rule, each with the few files allowed to break it.
//!
//! - Every process fuxx waits on runs under a cap, through the one runner (`fuxx_base::proc`): a
//!   blocking `.output()` or `.status()` anywhere else could hang its thread forever.
//! - Your home folder is read in one place (`fuxx_base::paths::home`, which treats an empty `HOME`
//!   as unset) and shown as `~` by one helper (`paths::home_relative`).
//! - No recording or pinned snapshot names someone's home (`/Users/me` or `~` stand in): every
//!   `fixtures/` and `snapshots/` folder of every crate, so a home split across a stream's chunks
//!   is still caught in the snapshot that joins them.
//! - The time is read in one place (`fuxx_base::clock`): the screenshot scenes freeze it, so a
//!   picture that shows a time is the same every run and on every machine.
//! - A list steps in one place (`fuxx_ui::components::list::step`, Arch 3a): no `rem_euclid` or
//!   `(i + 1) % n` wrap of an index elsewhere, but for the few that aren't a list (dates, times,
//!   the snow's drift, the tokens' hues, the CLI, the graph's lanes, the split tree's leaves).
//! - A setting is its feature's own (Arch 3d): the settings file's module names no key, and each key is read in one
//!   file.
//! - WebKit is behind the browser's engine (Browser 1): its crate is named only in `fuxx-browser-ui`'s `webkit/`, in the
//!   popped-out window's folder, and where a diagram is drawn.
//! - A worktree is deleted by git alone, never forced (M11bm): no `--force`, `-f`, `-D` or `remove_dir` in the
//!   worktrees' code, and `worktree remove` in one file.
//! - A popup or tip is placed in one place (`fuxx_ui::components::popup`, Arch 3a): GPUI's
//!   `anchored()` appears nowhere else, so every popup sits and snaps the same way.

/// Each line of every source but the `allowed` ones where `breaks` holds, as `<crate>/src/<path>:<line>`.
pub(crate) fn breaking(allowed: &[&str], breaks: impl Fn(&str) -> bool) -> Vec<String> {
    let mut stray = Vec::new();
    for (rel, path) in sources() {
        if allowed.contains(&rel.as_str()) {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for (i, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            if breaks(code) {
                stray.push(format!("{rel}:{}", i + 1));
            }
        }
    }
    stray
}

/// `crates/<name>/src/**.rs` for every crate, tests left out, as `<name>/src/<path>`.
pub(crate) fn sources() -> Vec<(String, std::path::PathBuf)> {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    let mut stack: Vec<std::path::PathBuf> = std::fs::read_dir(&crates)
        .unwrap()
        .flatten()
        .map(|e| e.path().join("src"))
        .filter(|p| p.is_dir())
        .collect();
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if name != "tests" {
                    stack.push(path);
                }
                continue;
            }
            if name.ends_with(".rs") && !name.ends_with("_tests.rs") && name != "tests.rs" {
                let rel = path.strip_prefix(&crates).unwrap().display().to_string();
                out.push((rel, path));
            }
        }
    }
    out
}

/// A line that waits on a process: `.output()` anywhere, or `.status()` closing a command (alone on
/// its line in a chain, or on the line that makes the `Command`).
fn waits(code: &str) -> bool {
    code.contains(".output()")
        || (code.contains(".status()")
            && (code.trim().starts_with(".status()") || code.contains("Command::new")))
}

#[test]
fn processes_are_waited_on_only_through_the_runner() {
    let stray = breaking(&["fuxx-base/src/proc.rs"], waits);
    assert!(
        stray.is_empty(),
        "wait on processes through fuxx_base::proc (it caps them): {stray:#?}"
    );
}

/// A line that reads `$HOME` itself, or turns a path into `~/…` its own way.
fn reads_home(code: &str) -> bool {
    [
        "var_os(\"HOME\")",
        "var(\"HOME\")",
        "env_path(\"HOME\")",
        "home_dir()",
        "fn tildify",
    ]
    .iter()
    .any(|read| code.contains(read))
}

#[test]
fn home_is_read_only_through_paths() {
    let stray = breaking(&["fuxx-base/src/paths.rs"], reads_home);
    assert!(
        stray.is_empty(),
        "read your home folder with fuxx_base::paths::home (and show it with home_relative): {stray:#?}"
    );
}

/// A line that reads the wall clock or the machine's timezone itself.
fn reads_clock(code: &str) -> bool {
    ["SystemTime::now()", "localtime_r(", "local_utc_offset("]
        .iter()
        .any(|read| code.contains(read))
}

#[test]
fn the_time_is_read_only_through_the_clock() {
    let stray = breaking(&["fuxx-base/src/clock.rs"], reads_clock);
    assert!(
        stray.is_empty(),
        "read the time with fuxx_base::clock (scenes freeze it): {stray:#?}"
    );
}

/// A line that steps an index round a list itself: `rem_euclid`, or `(i + 1) % n` / `(i + n - 1) % n`.
fn steps_round(code: &str) -> bool {
    code.contains("rem_euclid(") || code.contains("+ 1) % ") || code.contains("- 1) % ")
}

#[test]
fn no_index_stepping_outside_the_kit() {
    let stray = breaking(
        &[
            "fuxx-ui/src/components/list.rs",
            // Not lists: calendar days, the clock's day, the snow's drift, the tokens' hues,
            // the CLI's columns, the graph's lanes, and the split tree's leaves (a GPUI-free model).
            "fuxx-base/src/dates.rs",
            "fuxx-base/src/clock.rs",
            "fuxx-ui/src/components/festive/snow.rs",
            "fuxx-ui/src/theme/tokens.rs",
            "fuxx/src/cli.rs",
            "fuxx/src/graph_panel.rs",
            "fuxx-workspace/src/model/split_tree.rs",
            // The browser's Tab key, in the JavaScript it runs in the page.
            "fuxx-browser/src/scripts.rs",
        ],
        steps_round,
    );
    assert!(
        stray.is_empty(),
        "step through a list with fuxx_ui::components::list::step: {stray:#?}"
    );
}

/// A line that filters case-blind itself (`x.to_lowercase().contains(y)` or `.starts_with(y)` on a
/// typed value), not through `fuxx_text::fuzzy::Needle`. A fixed word in quotes isn't a filter.
fn filters_by_hand(code: &str) -> bool {
    ["to_lowercase().contains(", "to_lowercase().starts_with("]
        .iter()
        .any(|call| {
            code.match_indices(call)
                .any(|(at, _)| !code[at + call.len()..].starts_with('"'))
        })
}

#[test]
fn no_plain_filter_outside_the_needle() {
    let stray = breaking(&["fuxx-text/src/fuzzy/needle.rs"], filters_by_hand);
    assert!(
        stray.is_empty(),
        "filter case-blind with fuxx_text::fuzzy::Needle: {stray:#?}"
    );
}

/// A line that anchors an element itself (GPUI's `anchored()`), not through the kit's popup.
fn anchors(code: &str) -> bool {
    code.contains("anchored()")
}

#[test]
fn no_anchored_outside_the_kit() {
    let stray = breaking(&["fuxx-ui/src/components/popup/placement.rs"], anchors);
    assert!(
        stray.is_empty(),
        "place popups and tips with fuxx_ui::components::popup (placed, Placement): {stray:#?}"
    );
}

/// Every file in a `fixtures/` or `snapshots/` folder of any crate, as `<crate>/<path>`.
fn recordings() -> Vec<(String, std::path::PathBuf)> {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut out = Vec::new();
    let mut stack = vec![(crates.clone(), false)];
    while let Some((d, inside)) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if name != "target" {
                    stack.push((path, inside || name == "fixtures" || name == "snapshots"));
                }
            } else if inside {
                let rel = path.strip_prefix(&crates).unwrap().display().to_string();
                out.push((rel, path));
            }
        }
    }
    out
}

/// The home folders a recording may name: made-up ones.
const STAND_INS: &[&str] = &["me", "you"];

/// Recordings are scrubbed (`scripts/record-agent-fixture.py`): a home folder shows as `~` or
/// a stand-in (`/Users/me`, `/Users/you`), never someone's. Pinned snapshots too: what a translator makes of a recording
/// must not carry the home of whoever recorded or ran it.
#[test]
fn no_recording_names_a_real_home() {
    let mut found = Vec::new();
    for (rel, path) in recordings() {
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for (i, _) in text.match_indices("/Users/") {
            let rest = &text[i + "/Users/".len()..];
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-'))
                .collect();
            if !STAND_INS.contains(&name.as_str()) {
                found.push(format!("{rel} at byte {i}: /Users/{name}"));
            }
        }
    }
    assert!(found.is_empty(), "a real home folder: {found:#?}");
}

/// The kinds' names as the saved file writes them.
const KIND_NAMES: &[&str] = &["\"terminal\"", "\"browser\"", "\"file\"", "\"agent\""];

fn compares_kind_string(code: &str) -> bool {
    (code.contains(".kind") || code.contains("kind()"))
        && KIND_NAMES.iter().any(|name| code.contains(name))
}

/// Arch 3b: a tab's kind is asked of the registry, never matched by its saved name (a kind compares its own `KIND`).
#[test]
fn no_tab_kind_string_compared() {
    let stray = breaking(&[], compares_kind_string);
    assert!(stray.is_empty(), "a kind's name compared: {stray:#?}");
}

/// What only a kind may name: its view's type, its `KIND`, its own predicates and getters (below: its modules, helpers
/// and state).
const KIND_WORDS: &[&str] = &[
    "TerminalView",
    "TerminalData",
    "terminal_in",
    "BrowserTab",
    "FileTab",
    "AgentTab",
    "is_agent",
    "is_browser",
    "agent_of",
    "browser_of",
    "file_of",
];

/// A kind's own modules, helpers and state, where the registry answers the same question (`agents` and `agent_busy`
/// for the `busy` hook, `pane_agent_tab` for a pane's view, `close_browser_tab` for the `close` hook, …).
const KIND_STATE: &[&str] = &[
    "agent_tab",
    "browser_tab",
    "file_tab",
    "agents",
    "agent_busy",
    "AgentSlot",
    "browsers",
    "pane_agent_tab",
    "focused_agent_tab",
    "close_agent_tab",
    "close_browser_tab",
    "close_file_tab",
];

fn names_a_kind(code: &str) -> bool {
    code.contains("::KIND")
        || code
            .split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|word| KIND_WORDS.contains(&word) || KIND_STATE.contains(&word))
}

/// The chrome: the tab bar, the pane tab menu, the palette and the right sidebar's frame, whole; the workspace's own
/// render and its panes' below.
const CHROME: &[&str] = &[
    "tab_bar.rs",
    "pane_tab_menu.rs",
    "palette.rs",
    "right_sidebar/",
];

/// The lines of `fn name`'s body in `file` (from its line to the first `}` back at its indent).
fn body_of(file: &str, name: &str) -> Vec<(usize, String)> {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src")
            .join(file),
    )
    .unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|l| {
            l.trim_start().starts_with(&format!("fn {name}("))
                || l.contains(&format!(" fn {name}("))
        })
        .unwrap_or_else(|| panic!("{file} has fn {name}"));
    let indent = lines[start].len() - lines[start].trim_start().len();
    let close = format!("{}}}", " ".repeat(indent));
    lines[start..]
        .iter()
        .enumerate()
        .take_while(|(i, l)| *i == 0 || **l != close)
        .map(|(i, l)| (start + i + 1, (*l).to_string()))
        .collect()
}

/// A chrome line's code names a kind.
fn chrome_names_a_kind(line: &str) -> bool {
    names_a_kind(line.split("//").next().unwrap_or(""))
}

/// Arch 3b: the chrome asks a tab's kind what to show and do (its facts, its registered hooks); it names no kind's view,
/// `KIND` or predicate, so a new kind needs no edit here. The terminal's too, and with no exception, since Arch 3c.
#[test]
fn no_kind_in_the_chrome() {
    let mut stray: Vec<String> = sources()
        .into_iter()
        .filter(|(rel, _)| {
            CHROME
                .iter()
                .any(|f| rel.starts_with(&format!("fuxx/src/{f}")))
        })
        .flat_map(|(rel, path)| {
            let text = std::fs::read_to_string(path).unwrap();
            text.lines()
                .enumerate()
                .filter(|(_, l)| chrome_names_a_kind(l))
                .map(|(i, _)| format!("{rel}:{}", i + 1))
                .collect::<Vec<_>>()
        })
        .collect();
    for (file, body) in [("workspace.rs", "render_panes"), ("workspace.rs", "render")] {
        stray.extend(
            body_of(file, body)
                .into_iter()
                .filter(|(_, l)| chrome_names_a_kind(l))
                .map(|(n, _)| format!("fuxx/src/{file}:{n} ({body})")),
        );
    }
    assert!(stray.is_empty(), "the chrome names a kind: {stray:#?}");
}

/// Arch 3c: a session leaves the list in one place, which lets its tab's view go in the same step. Its view held past
/// it (a second handle, dropped at the next draw) is a shell that outlives its close.
#[test]
fn a_session_is_removed_with_its_view() {
    let removes = |code: &str| code.contains("sessions.remove(");
    let stray = outside(removes, &[("terminal_host/seats.rs", "remove_session")]);
    assert!(stray.is_empty(), "removed without its view: {stray:#?}");
    in_order(
        "terminal_host/seats.rs",
        "remove_session",
        &["tab_views.close(", "sessions.remove("],
    );
    let replaced = |code: &str| code.contains(".sessions = ");
    let stray = outside(replaced, &[("workspace_daemon.rs", "end_all_and_quit")]);
    assert!(stray.is_empty(), "the list replaced elsewhere: {stray:#?}");
}

/// Arch 3c: a restore's tab ids start again at 0, so no view of the old layout may stay for them, nor be there when the
/// new one is first put in step.
#[test]
fn a_restore_starts_with_no_views() {
    in_order(
        "workspace.rs",
        "set_model",
        &["self.model = ", "tab_views.clear()", ".reconcile("],
    );
    in_order(
        "workspace_daemon.rs",
        "end_all_and_quit",
        &["self.model = ", "tab_views.clear()"],
    );
    let stray = outside(
        |code| {
            ["self.model = ", "this.model = ", "ws.model = "]
                .iter()
                .any(|set| code.contains(set))
        },
        &[
            ("workspace.rs", "set_model"),
            ("workspace_daemon.rs", "end_all_and_quit"),
        ],
    );
    assert!(
        stray.is_empty(),
        "the layout replaced elsewhere: {stray:#?}"
    );
}

/// Arch 3c: sessions shown again get new views; their tabs show those before one takes the keyboard (else it goes to a
/// view that is gone).
#[test]
fn views_shown_again_are_seated_before_the_keyboard() {
    in_order(
        "workspace_daemon.rs",
        "reattach_lost",
        &["seat_terminals()", "focus_active("],
    );
}

/// The app's own lines where `breaks` holds, bar those in the `allowed` functions (a file in `fuxx/src`, a name).
fn outside(breaks: impl Fn(&str) -> bool, allowed: &[(&str, &str)]) -> Vec<String> {
    let allowed: Vec<String> = allowed
        .iter()
        .flat_map(|(file, name)| {
            body_of(file, name)
                .into_iter()
                .map(move |(line, _)| format!("fuxx/src/{file}:{line}"))
        })
        .collect();
    let mut lines = breaking(&[], breaks);
    lines.retain(|l| l.starts_with("fuxx/src/") && !allowed.contains(l));
    lines
}

/// `fn name` in `file` does each of `steps`, first met in this order.
fn in_order(file: &str, name: &str, steps: &[&str]) {
    let body = code_of(file, name);
    let at: Vec<Option<usize>> = steps
        .iter()
        .map(|step| body.iter().position(|l| l.contains(step)))
        .collect();
    assert!(
        at.iter().all(Option::is_some) && at.is_sorted(),
        "{file}, {name}: {steps:?} in this order: {body:#?}"
    );
}

/// Arch 3c: seating a view never moves the keyboard (an SSH session connected again by its timer must not take it from
/// the box you type in).
#[test]
fn seating_never_focuses() {
    let body = code_of("terminal_host/seats.rs", "seat_terminals");
    assert!(
        !body
            .iter()
            .any(|l| l.contains("focus") || l.contains("window")),
        "{body:#?}"
    );
}

/// `fn name`'s body in `file`, its comments left out.
fn code_of(file: &str, name: &str) -> Vec<String> {
    body_of(file, name)
        .into_iter()
        .map(|(_, l)| l.split("//").next().unwrap_or("").to_string())
        .collect()
}

/// Every overlay's type: the `X` of each `impl Overlay<Workspace> for X` (or `for Entity<X>`).
fn overlay_types() -> Vec<String> {
    sources()
        .iter()
        .flat_map(|(_, path)| {
            let text = std::fs::read_to_string(path).unwrap();
            text.lines()
                .filter_map(|l| l.strip_prefix("impl Overlay<Workspace> for "))
                .map(|of| {
                    idents(of.trim_start_matches("Entity<"))
                        .next()
                        .unwrap()
                        .to_string()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The names in a line of code.
fn idents(code: &str) -> impl Iterator<Item = &str> {
    code.split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| !w.is_empty())
}

/// Arch 3c: the root's render, the keyboard's way to the focused tab and a session's close ask the open overlay, whatever
/// it is; what only one of them does is in its `impl Overlay`. So a new one changes none of these.
#[test]
fn the_root_render_names_no_overlay() {
    let types = overlay_types();
    assert!(types.len() >= 13, "{types:?}");
    for name in ["render", "focus_active", "remove_at"] {
        let mut stray = code_of("workspace.rs", name);
        stray.retain(|l| idents(l).any(|word| types.iter().any(|t| t == word)));
        assert!(stray.is_empty(), "{name} names an overlay: {stray:#?}");
    }
}

/// Arch 3c: the right sidebar's frame draws whichever panel is chosen and runs each one's hooks; it names none (nor what
/// one keeps), so a new panel changes nothing here.
#[test]
fn the_sidebar_frame_names_no_panel() {
    let keys: Vec<&str> = crate::workspace_panels::panel_list()
        .all()
        .iter()
        .map(|p| p.key)
        .collect();
    assert!(keys.len() >= 4, "{keys:?}");
    let mut stray = breaking(&[], |code| {
        let code = code.to_lowercase();
        code.contains(".panels")
            || idents(&code).any(|word| keys.iter().any(|key| word.contains(key)))
    });
    stray.retain(|l| l.starts_with("fuxx/src/right_sidebar/"));
    assert!(stray.is_empty(), "the frame names a panel: {stray:#?}");
}

/// Arch 3c: the status bar fits and draws whatever its list holds, and the root's Escape closes whichever popover is open;
/// neither names an item, so a new one changes neither.
#[test]
fn the_status_bar_names_no_item() {
    let bar = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/status_bar/mod.rs");
    let text = std::fs::read_to_string(bar).unwrap();
    let items: Vec<&str> = text
        .lines()
        .filter_map(|l| l.strip_prefix("mod ")?.strip_suffix("_item;"))
        .collect();
    assert!(items.len() >= 4, "{items:?}");
    // `update` is GPUI's word, and the root's for its pages: only `update_item` is the pill.
    let names = |line: &str| {
        idents(line).any(|w| {
            let of = |item: &&str| match *item {
                "update" => w == "update_item",
                item => w.starts_with(item),
            };
            items.iter().any(of)
        })
    };
    for (file, body) in [
        ("status_bar/mod.rs", "render_status_bar"),
        ("status_bar/mod.rs", "close_status_popovers"),
        ("workspace.rs", "render"),
    ] {
        let mut stray = code_of(file, body);
        stray.retain(|l| names(l));
        assert!(stray.is_empty(), "{body} names an item: {stray:#?}");
    }
}

/// Arch 3c: the layout's rules are plain data and functions (tested without a window), so they never name GPUI.
#[test]
fn no_gpui_in_the_model() {
    let mut stray = breaking(&[], |code| code.contains("gpui"));
    stray.retain(|l| l.starts_with("fuxx-workspace/src/model/"));
    assert!(stray.is_empty(), "GPUI in the layout model: {stray:#?}");
}

/// The fuxx crates the shell may use: the base and the kit. Never the app, never a feature core.
const SHELL_MAY_USE: &[&str] = &["fuxx-base", "fuxx-ui"];

/// Arch 3b: `fuxx-workspace` names no app type and no feature (the dependency rule): its manifest lists no fuxx crate
/// beyond the base and the kit.
#[test]
fn no_app_crate_in_the_workspace() {
    let manifest =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../fuxx-workspace/Cargo.toml");
    let text = std::fs::read_to_string(manifest).unwrap();
    let stray: Vec<&str> = text
        .lines()
        .filter_map(|l| l.split('=').next())
        .map(str::trim)
        .filter(|name| {
            (*name == "fuxx" || name.starts_with("fuxx-")) && !SHELL_MAY_USE.contains(name)
        })
        .collect();
    assert!(stray.is_empty(), "the shell depends on: {stray:?}");
}

/// Every key a feature reads (`settings_file::app_settings`), quoted.
fn quoted_keys() -> Vec<String> {
    let keys = crate::settings_file::app_settings().keys();
    keys.iter().map(|k| format!("\"{k}\"")).collect()
}

/// Arch 3d: the settings file's module reads and writes lines; what a line means is its feature's.
#[test]
fn settings_file_names_no_key() {
    let keys = quoted_keys();
    let named: Vec<String> = breaking(&[], |code| keys.iter().any(|k| code.contains(k)));
    let named: Vec<&String> = named
        .iter()
        .filter(|l| l.starts_with("fuxx/src/settings_file.rs:"))
        .collect();
    assert!(named.is_empty(), "a key belongs to its feature: {named:?}");
}

/// Arch 3d: one reader per key (`_from_entries(entries, "key"…` or `.key == "key"`), so no two can disagree. The kit's
/// theme reads `cursor-color` too: a colour there is the theme's, `status` and `theme` the cursor's.
#[test]
fn a_key_is_read_in_one_file() {
    let files: Vec<(String, String)> = sources()
        .into_iter()
        .map(|(rel, path)| {
            let text = std::fs::read_to_string(path).unwrap();
            let code = text.lines().map(|l| l.split("//").next().unwrap_or(""));
            let words: Vec<&str> = code.flat_map(str::split_whitespace).collect();
            (rel, words.join(" "))
        })
        .collect();
    for key in quoted_keys() {
        let reads = [format!("entries, {key}"), format!("key == {key}")];
        let readers: Vec<&str> = files
            .iter()
            .filter(|(_, code)| reads.iter().any(|r| code.contains(r)))
            .map(|(rel, _)| rel.as_str())
            .collect();
        assert!(readers.len() <= 1, "{key} is read in {readers:?}");
    }
}

/// Arch 3d: a changed status is told to scripts by one listener, and a terminal's or an agent tab's notification by one
/// function; a script's own `notify` (`workspace_api`) is the one other. A second place would be a second set of rules.
#[test]
fn a_status_is_told_in_one_place() {
    for (event, places) in [
        (
            "Event::StatusChanged",
            &["fuxx/src/status_change/listeners.rs"][..],
        ),
        (
            "Event::Notification",
            &[
                "fuxx/src/status_change/notice.rs",
                "fuxx/src/workspace_api.rs",
            ],
        ),
    ] {
        // The view's own report of a terminal's status is another enum.
        let other = format!("Terminal{event}");
        let mut built = breaking(&[], |code| code.contains(event) && !code.contains(&other));
        built.retain(|l| l.starts_with("fuxx/src/"));
        let mut built: Vec<&str> = built.iter().filter_map(|l| l.split(':').next()).collect();
        built.sort_unstable();
        assert_eq!(built, places, "{event}");
    }
}

/// Arch 3d: a remote chat's watch on an agent tab is what tells the phone that the tab closed, so it outlives the
/// tab's slot: `sync` and `AgentTabs`, which drop the slot, leave `flying` alone.
#[test]
fn the_remote_watch_outlives_the_slot() {
    let sync = code_of("workspace.rs", "sync");
    assert!(sync.iter().any(|l| l.contains("agents.keep(")), "{sync:#?}");
    let mut named = breaking(&[], |code| code.contains("flying"));
    named.retain(|l| l.starts_with("fuxx/src/agent_tabs.rs:"));
    named.extend(sync.into_iter().filter(|l| l.contains("flying")));
    assert!(named.is_empty(), "the watch goes with the slot: {named:?}");
}

/// The fields the window may have (Arch 3d: 116 before it). A feature's state is a struct of its own, one field here.
const WORKSPACE_FIELDS: usize = 70;

#[test]
fn workspace_stays_small() {
    let text = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/workspace.rs"),
    )
    .unwrap();
    let fields: Vec<&str> = text
        .lines()
        .skip_while(|l| *l != "pub struct Workspace {")
        .skip(1)
        .take_while(|l| *l != "}")
        // A field's line is one step in; what it holds may run over deeper ones.
        .filter(|l| l.starts_with("    ") && !l.starts_with("     "))
        .map(str::trim)
        .filter(|l| !l.starts_with("//") && !l.starts_with("#[") && l.contains(": "))
        .collect();
    assert!(!fields.is_empty(), "the struct moved");
    assert!(
        fields.len() <= WORKSPACE_FIELDS,
        "{} fields: keep a feature's state in its own struct",
        fields.len()
    );
}

/// Browser 1: a browser tab, its bar and the app talk to a page through `Engine`, so a second engine can stand beside
/// WebKit. The window a page is popped out into is WebKit's own.
#[test]
fn webkit_is_named_only_behind_the_engine() {
    let mut named = breaking(&["fuxx/src/mermaid_render.rs"], |code| {
        code.contains("objc2_web_kit")
    });
    named.retain(|l| {
        !l.starts_with("fuxx-browser-ui/src/webkit/")
            && !l.starts_with("fuxx-browser-ui/src/window/")
    });
    assert!(named.is_empty(), "WebKit outside its folder: {named:#?}");
}

/// A line that could delete work: a forced git, a forced branch, or a folder removed by fuxx itself.
fn forces(code: &str) -> bool {
    ["--force", "\"-f\"", "\"-D\"", "\"-M\"", "remove_dir"]
        .iter()
        .any(|w| code.contains(w))
}

#[test]
fn worktrees_go_only_through_git() {
    let folders = [
        "worktrees",
        "worktrees_panel",
        "branch_edit",
        "branch_switcher",
    ];
    let of_worktrees = |rel: &str| folders.iter().any(|f| rel.contains(&format!("/{f}/")));
    let mut stray = breaking(&[], forces);
    stray.retain(|at| of_worktrees(at));
    assert!(
        stray.is_empty(),
        "a worktree or a branch goes only by git's own unforced way: {stray:#?}"
    );
    let removes = |code: &str| code.contains("\"worktree\", \"remove\"");
    let stray = breaking(&["fuxx-git/src/worktrees/remove.rs"], removes);
    assert!(
        stray.is_empty(),
        "delete a worktree through fuxx_git::worktrees::remove (it judges first): {stray:#?}"
    );
    let adds = |code: &str| code.contains("\"worktree\", \"add\"");
    let made = breaking(&[], adds);
    assert!(
        made.len() == 1 && made[0].starts_with("fuxx-git/src/worktrees/make.rs"),
        "make a worktree through fuxx_git::worktrees::make (it takes back what fails): {made:#?}"
    );
    let renames = |code: &str| code.contains("\"branch\", \"-m\"");
    let named = breaking(&[], renames);
    assert!(
        named.len() == 1 && named[0].starts_with("fuxx-git/src/branch_edit/rename.rs"),
        "rename a branch through fuxx_git::branch_edit::rename (it looks at origin first): {named:#?}"
    );
    // The rule reads the folders it is about.
    for folder in folders {
        let there = |rel: &str| rel.contains(&format!("/{folder}/"));
        assert!(sources().iter().any(|(rel, _)| there(rel)), "{folder}");
    }
}
