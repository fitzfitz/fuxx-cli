//! Where a terminal the background service runs is, once its shell moved: the folder above its live box, its row's and the
//! status bar's.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use fuxx_term::daemon_client::{DaemonClient, test_support};
use gpui::{App, VisualTestAppContext};

use super::chrome_parts::chrome_window;
use super::{Kind, Scene, Themes};
use crate::restore::{Launch, SavedSession};
use crate::workspace::At;
use crate::workspace_daemon::Service;
use crate::workspace_git::CHECK;

/// This file, as `file!()` gives it (`registry::AREAS`).
pub(super) const FILE: &str = file!();

/// This area's scenes (`registry.rs` runs them in its `ORDER`).
pub(super) const SCENES: &[Scene] = &[Scene {
    name: "terminal-service-folder",
    run: terminal_service_folder,
    themes: Themes::One,
    serial: false,
    kind: Kind::State,
    sources: &[
        "crates/fuxx/src/workspace.rs",
        "crates/fuxx/src/workspace_git.rs",
        "crates/fuxx/src/status_bar/resources_watch.rs",
        "crates/fuxx-terminal-ui/src/view/events.rs",
        "crates/fuxx-term/src/daemon_session.rs",
    ],
}];

/// A shell in the real background service `cd`s twice: first saying nothing (bash, or a shell opened before fuxx's
/// integration said its folder), then saying it (OSC 7).
///
/// Panics unless the first is found by the process id the service gave, and the second shows at once, with no timer run.
/// Before 2027-01-02 both kept the folder the tab started in.
fn terminal_service_folder() {
    let n = "terminal-service-folder";
    let dir = fuxx_base::test_temp::dir(&format!("fuxx-{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    for sub in ["a", "b", "c"] {
        std::fs::create_dir_all(dir.join(sub)).expect("the fixture's folders");
    }
    let dir = dir.canonicalize().expect("the fixture's folder");
    let (a, b, c) = (dir.join("a"), dir.join("b"), dir.join("c"));
    let (_service, socket) = test_support::daemon(n);
    let client = DaemonClient::connect(&socket).expect("the service");
    // Each step waits for its file; the last read ends with the terminal.
    let script = r#"on() { while [ ! -e "$1" ]; do sleep 0.05; done; }
on "$0/quiet"; cd "$0/b"; on "$0/says"; cd "$0/c"; printf '\033]7;file://%s\a' "$0/c"; read -r _"#;
    let program = ["/bin/sh", "-c", script]
        .map(String::from)
        .into_iter()
        .chain([dir.display().to_string()])
        .collect();
    let (on, start) = (client.clone(), a.clone());
    let (mut cx, _window, ws) = chrome_window(move |ws, window, cx| {
        // Looked up for real here.
        ws.places.frozen = false;
        ws.resources.frozen = false;
        ws.service.set_link(Service::On(on));
        let launch = Launch {
            saved: SavedSession {
                project: Some(start),
                ..Default::default()
            },
            run_preset: false,
        };
        ws.open_in_daemon(launch, At::New, Some(program), None, window, cx);
    });
    // The folder its box shows, and the one its row and the bar read.
    let shown = |cx: &App| -> Option<(PathBuf, PathBuf)> {
        let ws = ws.read(cx);
        let id = ws.focused_terminal()?;
        let view = ws.sessions.items()[ws.index_of(id)?].view.read(cx);
        let found = ws.places.folder(id)?;
        Some((view.folder()?.to_path_buf(), found.to_path_buf()))
    };
    let until = |cx: &mut VisualTestAppContext, folder: &Path, tick: Duration, what: &str| {
        let (asked, both) = (Instant::now(), (folder.to_path_buf(), folder.to_path_buf()));
        while cx.read(|cx| shown(cx)).as_ref() != Some(&both) {
            assert!(
                asked.elapsed() < Duration::from_secs(20),
                "{n}: {what}: {folder:?} isn't shown, but {:?}",
                cx.read(|cx| shown(cx))
            );
            super::prof::sleep(Duration::from_millis(20));
            if !tick.is_zero() {
                cx.advance_clock(tick);
            }
            cx.run_until_parked();
        }
        println!("ui-shots: {n}: {what}: {} ms", asked.elapsed().as_millis());
    };
    until(&mut cx, &a, CHECK, "where it started");
    std::fs::write(dir.join("quiet"), "").expect("the first step");
    until(&mut cx, &b, CHECK, "a cd it didn't say");
    std::fs::write(dir.join("says"), "").expect("the second step");
    until(&mut cx, &c, Duration::ZERO, "a cd it said, no timer run");
    for session in client.list().expect("its sessions") {
        client.close(session.id);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
