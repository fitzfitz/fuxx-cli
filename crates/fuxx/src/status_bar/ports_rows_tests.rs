use std::collections::HashMap;
use std::time::Instant;

use fuxx_term::procs::{Listener, Proc};
use fuxx_term::resources::{Owner, Roots, Sample, Usage};

use super::*;
use crate::status_bar::resources_rows::tests::fixture;
use fuxx_workspace::model::{TabId, WorkspaceId};

fn proc(pid: u32, ppid: u32, pgid: u32, tpgid: u32, args: &str) -> Proc {
    Proc {
        pid,
        ppid,
        pgid,
        tpgid,
        stat: "S".into(),
        args: args.into(),
    }
}

const TERMINAL: TabId = TabId(1);
const AGENT: TabId = TabId(2);

/// The app (1) and its service (2); terminal tab 1's shell 10 runs `npm run dev` (11) whose
/// `node` (12) is in its group, the terminal's foreground (tpgid 11); agent tab 2's root 20 runs
/// `claude` (21) and an MCP server (22) in its group, and a server a turn started (23) in a
/// group of its own.
fn table() -> Vec<Proc> {
    vec![
        proc(1, 0, 1, 0, "/Applications/fuxx.app/Contents/MacOS/fuxx"),
        proc(2, 1, 2, 0, "fuxx daemon run"),
        proc(10, 2, 10, 11, "-zsh"),
        proc(11, 10, 11, 11, "npm run dev"),
        proc(12, 11, 11, 11, "node next dev"),
        proc(20, 1, 20, 0, "node claude-agent-acp"),
        proc(21, 20, 20, 0, "claude --output-format stream-json"),
        proc(22, 21, 20, 0, "python3 mcp_server.py"),
        proc(23, 21, 23, 0, "node vite"),
    ]
}

fn roots() -> Roots<TabId> {
    Roots {
        app: 1,
        service: Some(2),
        tabs: vec![(10, TERMINAL), (20, AGENT)],
    }
}

fn agents() -> Vec<(u32, String)> {
    vec![(20, "claude".into())]
}

fn sample(procs: Vec<Proc>) -> Sample {
    let usage = procs
        .iter()
        .map(|p| {
            let usage = Usage {
                footprint: 1,
                started: u64::from(p.pid) * 7,
                ..Usage::default()
            };
            (p.pid, usage)
        })
        .collect::<HashMap<_, _>>();
    Sample::new(Instant::now(), 1, procs, usage)
}

fn rows(listeners: &[Listener]) -> Vec<PortRow> {
    port_rows(listeners, &sample(table()), &roots(), &agents())
}

fn on(pid: u32, port: u16) -> Listener {
    Listener { pid, port }
}

#[test]
fn one_row_per_port_topmost_holder() {
    let got = rows(&[on(11, 3000), on(12, 3000)]);
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].port, got[0].pid), (3000, 11), "npm, not its node");
    assert_eq!(got[0].started, 77);
}

#[test]
fn rows_sorted_with_owners() {
    let got = rows(&[on(23, 5173), on(1, 7777), on(12, 3000)]);
    let seen: Vec<_> = got
        .iter()
        .map(|r| (r.port, r.owner, r.label.as_str()))
        .collect();
    assert_eq!(
        seen,
        [
            (3000, Owner::Tab(TERMINAL), "next dev"),
            (5173, Owner::Tab(AGENT), "vite"),
            (7777, Owner::Fuxx, "fuxx"),
        ]
    );
}

#[test]
fn a_listener_with_no_usage_is_skipped() {
    let gone = [on(99, 4000), on(12, 3000)];
    let got = port_rows(&gone, &sample(table()), &roots(), &agents());
    assert_eq!(got.iter().map(|r| r.port).collect::<Vec<_>>(), [3000]);
}

#[test]
fn stop_offered_rules() {
    let t = table();
    let offer = |pid| stop_offer(&t, pid, &roots(), &agents());
    for root in [1, 2, 10, 20] {
        assert_eq!(offer(root), StopOffer::Root, "{root}");
    }
    assert_eq!(
        offer(21),
        StopOffer::Helper("claude".into()),
        "the agent's CLI"
    );
    assert_eq!(
        offer(22),
        StopOffer::Helper("claude".into()),
        "its MCP server"
    );
    assert_eq!(
        offer(23),
        StopOffer::Yes,
        "a server a turn started, its own group"
    );
    assert_eq!(offer(12), StopOffer::Yes, "a dev server in a terminal");
    // `claude` run in terminal 10 (its foreground, group 30) and its MCP server in its group.
    let mut t = table();
    t.push(proc(30, 10, 30, 30, "claude"));
    t.push(proc(31, 30, 30, 30, "node mcp-server.js"));
    t.push(proc(32, 30, 32, 30, "python3 -m http.server"));
    let offer = |pid| stop_offer(&t, pid, &roots(), &agents());
    assert_eq!(
        offer(30),
        StopOffer::Helper("claude".into()),
        "the agent itself"
    );
    assert_eq!(offer(31), StopOffer::Helper("claude".into()));
    assert_eq!(
        offer(32),
        StopOffer::Yes,
        "what it started in a group of its own"
    );
}

#[test]
fn stop_signal_foreground_is_ctrl_c() {
    assert_eq!(
        stop_signal(&table(), 12, Some(10)),
        Some(StopSignal::Interrupt { pgid: 11 })
    );
}

#[test]
fn stop_signal_background_is_term() {
    assert_eq!(
        stop_signal(&table(), 23, None),
        Some(StopSignal::Terminate { pid: 23 })
    );
    // A background job of shell 10 (`&`): its own group, not the foreground.
    let mut t = table();
    t.push(proc(40, 10, 40, 11, "python3 -m http.server"));
    assert_eq!(
        stop_signal(&t, 40, Some(10)),
        Some(StopSignal::Terminate { pid: 40 })
    );
    // The shell at its prompt (tpgid is its own group): nothing is "foreground".
    let mut t = table();
    t[2].tpgid = 10;
    t.push(proc(41, 10, 10, 10, "node server.js"));
    assert_eq!(
        stop_signal(&t, 41, Some(10)),
        Some(StopSignal::Terminate { pid: 41 })
    );
}

#[test]
fn stop_signal_spares_a_group_with_an_agent() {
    // A server in the foreground group of a terminal-run `claude`: only it, never Ctrl-C to them.
    let mut t = table();
    t[2].tpgid = 30;
    t.push(proc(30, 10, 30, 30, "claude"));
    t.push(proc(33, 30, 30, 30, "node server.js"));
    assert_eq!(
        stop_signal(&t, 33, Some(10)),
        Some(StopSignal::Terminate { pid: 33 })
    );
}

#[test]
fn stop_signal_gone_is_none() {
    assert_eq!(stop_signal(&table(), 999, Some(10)), None);
}

#[test]
fn the_chip_says_how_many_none_too() {
    assert_eq!(chip_text(None), None, "not read yet: its icon alone");
    assert_eq!(chip_text(Some(0)).as_deref(), Some("0 ports"));
    assert_eq!(chip_text(Some(1)).as_deref(), Some("1 port"));
    assert_eq!(chip_text(Some(3)).as_deref(), Some("3 ports"));
}

/// The sidebar's workspaces in their order, fuxx's own last, each one's ports by number; a port whose tab was closed since
/// the read goes with fuxx's.
#[test]
fn ports_stand_under_their_workspaces() {
    let f = fixture();
    let (a, b, c) = f.tabs;
    let row = |port, owner| PortRow {
        port,
        pid: 1,
        started: 1,
        label: "vite".into(),
        owner,
        stop: StopOffer::Yes,
    };
    let gone = TabId(999);
    let rows = [
        row(9000, Owner::Fuxx),
        row(8080, Owner::Tab(c)),
        row(5173, Owner::Tab(b)),
        row(4000, Owner::Tab(gone)),
        row(3000, Owner::Tab(a)),
    ];
    let groups = port_groups(&rows, &f.model);
    let seen: Vec<(Option<WorkspaceId>, Vec<u16>)> = (groups.iter())
        .map(|g| (g.workspace, g.rows.iter().map(|r| r.port).collect()))
        .collect();
    assert_eq!(
        seen,
        [
            (Some(f.ws.0), vec![3000, 5173]),
            (Some(f.ws.1), vec![8080]),
            (None, vec![4000, 9000]),
        ]
    );
    assert_eq!(port_groups(&[], &f.model), []);
}

/// A reloader (40) under terminal 1's shell runs `sh -c` (41), which runs the worker (39, its pid
/// wrapped round); the reloader and the worker hold :8000, the shell between them doesn't.
fn reloader_table() -> Vec<Proc> {
    let mut t = table();
    t.extend([
        proc(40, 10, 40, 11, "python3 -m uvicorn app:app --reload"),
        proc(41, 40, 40, 11, "/bin/sh -c python3 worker.py"),
        proc(39, 41, 40, 11, "python3 worker.py"),
    ]);
    t
}

#[test]
fn topmost_holder_through_a_shell() {
    let got = port_rows(
        &[on(39, 8000), on(40, 8000)],
        &sample(reloader_table()),
        &roots(),
        &agents(),
    );
    let seen: Vec<_> = got.iter().map(|r| (r.port, r.pid)).collect();
    assert_eq!(seen, [(8000, 40)], "the reloader, not its worker");
}

#[test]
fn force_targets_the_holder_and_its_holders_below() {
    let listening = [on(12, 8000), on(39, 8000), on(40, 8000), on(39, 9000)];
    let got = force_targets(&reloader_table(), &listening, 40, 8000);
    assert_eq!(
        got,
        [40, 39],
        "the reloader first, then its worker on that port"
    );
    // A holder that isn't below it (12, another tree) is never one.
    assert_eq!(force_targets(&reloader_table(), &listening, 12, 8000), [12]);
}
