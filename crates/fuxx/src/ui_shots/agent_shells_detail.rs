//! M11bl's scenes (note 121): a shell's output open in the popover (its last ten lines, none yet, its file gone), what
//! else a turn left running under "Also running", and a finished tab's "2 running" in the sidebar.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use fuxx_agent::agent_process::ProcessEvent;
use fuxx_agent::providers::{Event, ShellEnd};
use fuxx_term::procs::{Proc, parse_ps};
use fuxx_term::status::Status;
use gpui::{AnyWindowHandle, Entity, VisualTestAppContext, px, size};

use super::agent::{agent_workspace, feed};
use super::agent_activity::{DIMS, click, give, part, shoot};
use super::agent_box::turn_done;
use super::agent_shells::{SOURCES as SHELL_SOURCES, ended, give_shells, run_shells};
use super::chrome::settle_frames;
use super::{Kind, Scene, Themes, frame_fresh, shoot_with, shot_theme, shot_themes};
use crate::agent_tab::AgentTab;
use crate::sidebar::{LineTwo, SidebarRow, line_two};

pub(super) const FILE: &str = file!();

const SIDEBAR_SOURCES: &[&str] = &[
    "crates/fuxx/src/agent_tab/leftovers/",
    "crates/fuxx/src/agent_tab/idle/",
    "crates/fuxx/src/workspace_agent.rs",
    "crates/fuxx/src/tab_facts.rs",
    "crates/fuxx/src/status_bar/mod.rs",
    "crates/fuxx/src/sidebar.rs",
];

const fn scene(name: &'static str, run: fn(), sources: &'static [&'static str]) -> Scene {
    Scene {
        name,
        run,
        themes: Themes::Both,
        serial: false,
        kind: Kind::State,
        sources,
    }
}

pub(super) const SCENES: &[Scene] = &[
    scene("agent-shells-detail", detail, SHELL_SOURCES),
    scene("agent-shells-detail-empty", detail_empty, SHELL_SOURCES),
    scene("agent-shells-detail-gone", detail_gone, SHELL_SOURCES),
    scene("agent-shells-also-running", also_running, SIDEBAR_SOURCES),
    scene("sidebar-still-running", still_running, SIDEBAR_SOURCES),
    scene("sidebar-shell-ended", shell_ended, SIDEBAR_SOURCES),
];

/// The agent's process in these scenes: a pid no Mac gives out.
const AGENT: u32 = 4_000_000;

/// A file in this scene's own folder with `text` in it.
fn output(n: &str, text: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir("agent-shells-detail");
    std::fs::create_dir_all(&dir).expect("a folder");
    let path = dir.join(format!("{n}.output"));
    std::fs::write(&path, text).expect("its output");
    path
}

/// Three shells, the last one done; the first writes to `file`; the popover opens, then the first row.
fn open_first(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    tab: &Entity<AgentTab>,
    n: &str,
    file: &Path,
) {
    run_shells(cx, tab, 3, &[ended(2, "completed", 0)]);
    let to = file.to_path_buf();
    feed(cx, tab, |t, cx| {
        t.shot_shells(
            |list| {
                list[0].output = Some(to);
                list[0].command = "cargo test --workspace --no-fail-fast -- --include-ignored \
                                   2>&1 | tee target/test.log | tail -20"
                    .into();
            },
            cx,
        )
    });
    let _ = frame_fresh(cx, window);
    click(cx, window, part(cx, tab, n, "shells-tab"));
    let _ = frame_fresh(cx, window);
    open_row(cx, window, tab, n);
}

/// A click on the first row, and its file read.
fn open_row(
    cx: &mut VisualTestAppContext,
    window: AnyWindowHandle,
    tab: &Entity<AgentTab>,
    n: &str,
) {
    click(cx, window, part(cx, tab, n, "shell-row"));
    settle_frames(cx, window);
    let _ = part(cx, tab, n, "shell-detail");
}

/// The last ten of twelve lines, colours out, and Open full log: it opens the file in a tab.
fn detail() {
    shoot("agent-shells-detail", DIMS, |n, cx, window, tab, told| {
        let mut log: Vec<String> = (1..=11)
            .map(|i| format!("test retry::case_{i} ... \u{1b}[32mok\u{1b}[0m"))
            .collect();
        log.push("test result: ok. 11 passed; 0 failed; finished in 2.31s".into());
        let file = output(n, &(log.join("\n") + "\n"));
        open_first(cx, window, tab, n, &file);
        click(cx, window, part(cx, tab, n, "shell-full-log"));
        let _ = frame_fresh(cx, window);
        assert_eq!(told.files.borrow().as_slice(), [file], "{n}: a file tab");
        // The popover closed with it, and forgot the open row.
        feed(cx, tab, |t, _| t.shot_forget(&["shell-detail"]));
        click(cx, window, part(cx, tab, n, "shells-tab"));
        settle_frames(cx, window);
        let open = cx.read(|cx| tab.read(cx).shot_part("shell-detail"));
        assert!(open.is_none(), "{n}: opened again, every row is closed");
        open_row(cx, window, tab, n);
    });
}

/// A `… | tail` that has written nothing: why, and no log to open.
fn detail_empty() {
    shoot(
        "agent-shells-detail-empty",
        DIMS,
        |n, cx, window, tab, _| {
            let file = output(n, "");
            open_first(cx, window, tab, n, &file);
            let log = cx.read(|cx| tab.read(cx).shot_part("shell-full-log"));
            assert!(log.is_none(), "{n}: nothing to open");
        },
    );
}

/// The agent's process ended and its output files went, with the row open: it stays, and says so.
fn detail_gone() {
    shoot("agent-shells-detail-gone", DIMS, |n, cx, window, tab, _| {
        let file = output(n, "step 1\n");
        open_first(cx, window, tab, n, &file);
        std::fs::remove_file(&file).expect("its file goes");
        feed(cx, tab, |t, cx| {
            let end = ProcessEvent::Exited {
                code: Some(0),
                stderr_tail: String::new(),
            };
            t.shot_process(end, cx)
        });
        // Closed and opened: read at once.
        for _ in 0..2 {
            click(cx, window, part(cx, tab, n, "shell-row"));
        }
        feed(cx, tab, |t, _| t.shot_forget(&["shell-full-log"]));
        settle_frames(cx, window);
        cx.read(|cx| {
            let t = tab.read(cx);
            assert!(!t.shells_running(), "{n}: stopped with its agent");
            assert!(t.shot_part("shell-full-log").is_none(), "{n}: no log");
        });
    });
}

/// The agent finished: its git monitor and, two reads in a row, `left` under it.
fn leave_running(cx: &mut VisualTestAppContext, tab: &Entity<AgentTab>, left: &str) {
    let table: Vec<Proc> = parse_ps(&format!(
        "{AGENT} 1 {AGENT} 0 S claude\n\
         4000001 {AGENT} 4000001 0 S /bin/sh -c git fsmonitor--daemon run\n\
         4000002 4000001 4000001 0 S git fsmonitor--daemon run\n{left}"
    ));
    let ages = [
        (4_000_010, Duration::from_secs(760)),
        (4_000_020, Duration::from_secs(95)),
    ];
    feed(cx, tab, move |t, cx| {
        t.shot_runs(AGENT);
        for _ in 0..2 {
            t.note_processes(&table, &ages.into(), cx);
        }
    });
}

const DEV_SERVER: &str = "4000010 4000000 4000010 0 S /bin/zsh -c eval 'npm run dev'\n\
                          4000011 4000010 4000010 0 S npm run dev\n";
const WATCHER: &str = "4000020 4000000 4000020 0 S cargo watch -x check\n";

/// One shell done, a dev server the turn left, and Claude's git monitor.
fn also_running() {
    shoot(
        "agent-shells-also-running",
        DIMS,
        |n, cx, window, tab, _| {
            run_shells(cx, tab, 1, &[ended(0, "completed", 0)]);
            give(cx, tab, vec![turn_done()]);
            leave_running(cx, tab, DEV_SERVER);
            let _ = frame_fresh(cx, window);
            let pill = cx.read(|cx| tab.read(cx).shells_pill()).expect("the pill");
            assert_eq!(pill.0, "1/2", "{n}: the leftover counts");
            click(cx, window, part(cx, tab, n, "shells-tab"));
            settle_frames(cx, window);
            assert_eq!(cx.read(|cx| tab.read(cx).still_running()), 1, "{n}");
        },
    );
}

/// A finished Claude tab beside web's idle shell, with a server and a watcher left running: the row follows it and says
/// "2 running"; its status underneath stays Done.
fn still_running() {
    in_sidebar("sidebar-still-running", |cx, view| {
        leave_running(cx, view, &format!("{DEV_SERVER}{WATCHER}"));
        Some(LineTwo::Running(2))
    });
}

/// Its one listed shell, seen running by two reads, ends in one message with nothing after it: the row says so at once.
fn shell_ended() {
    in_sidebar("sidebar-shell-ended", |cx, view| {
        give_shells(cx, view, 1, &[]);
        give(cx, view, vec![turn_done()]);
        leave_running(cx, view, DEV_SERVER);
        assert_eq!(cx.read(|cx| view.read(cx).still_running()), 1);
        let end = Event::ShellEnded {
            id: "bsh0".into(),
            end: ShellEnd::Done,
            output: None,
        };
        give(cx, view, vec![end]);
        None
    });
}

/// A finished Claude tab beside web's idle shell, then what `left` does to it: the second line of web's row it answers
/// (none: not "n running").
fn in_sidebar(
    n: &'static str,
    left: impl Fn(&mut VisualTestAppContext, &Entity<AgentTab>) -> Option<LineTwo>,
) {
    for &(slug, theme_name) in shot_themes() {
        let theme = shot_theme(theme_name);
        let slot: Rc<RefCell<Option<Entity<crate::workspace::Workspace>>>> = Rc::default();
        let build = agent_workspace(theme, slot.clone(), |ws, window, cx| {
            let web = Path::new("/Users/me/code/web");
            ws.open_shot_session("web", web, super::SHELL_TEXT, None, window, cx);
            let web = ws.sessions.position(|s| s.label() == "web").expect("web");
            let id = ws.sessions.items()[web].id;
            ws.agent_beside(id, "claude", window, cx);
        });
        let dims = size(px(960.0), px(600.0));
        let path = shoot_with(n, slug, &theme, dims, build, |cx, window| {
            let ws = slot.borrow_mut().take().expect("the workspace");
            settle_frames(cx, window);
            let (tab, view) = cx.read(|cx| {
                let ws = ws.read(cx);
                let (tab, slot) = ws.agents.slots().next().expect("web's Claude tab");
                (tab, slot.view.clone())
            });
            let said = Event::MessageDone {
                message: "m-1".into(),
                text: "The dev server is up on port 3000, and a watcher checks each save.".into(),
                parent: None,
            };
            feed(cx, &view, |t, cx| {
                t.send("Start the dev server and a watcher".into(), cx);
                t.shot_feed(vec![said, turn_done()], cx);
            });
            let want = left(cx, &view);
            settle_frames(cx, window);
            cx.read(|cx| {
                let ws = ws.read(cx);
                let slot = ws.agents.slot(tab).expect("its slot");
                assert_eq!(slot.standing.status, Status::Done, "{n}: underneath");
                let (home, _) = ws.model.locate(tab).expect("placed");
                let rows = ws.rows(Instant::now());
                let row = rows.iter().find_map(|r| match r {
                    SidebarRow::Workspace(r) if r.workspace == home => Some(r),
                    _ => None,
                });
                let row = row.expect("web's row");
                assert_eq!(row.agent, Some(tab), "{n}: the row follows it");
                let running = line_two(row).filter(|l| matches!(l, LineTwo::Running(_)));
                assert_eq!(running, want, "{n}");
            });
        });
        println!("ui-shots: {n}: {}", path.display());
    }
}
