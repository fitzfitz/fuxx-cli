use super::*;

fn mark(name: &str) -> AgentMark {
    AgentMark {
        name: name.into(),
        letter: letter_of(name),
        rgb: None,
    }
}
fn p(s: &str) -> PathBuf {
    PathBuf::from(s)
}
fn secs(t: Instant, n: u64) -> Instant {
    t + Duration::from_secs(n)
}
const WS1: WorkspaceId = WorkspaceId(1);
const WS2: WorkspaceId = WorkspaceId(2);

fn edit(
    l: &mut Ledger,
    call: &str,
    who: &str,
    path: &str,
    start: Instant,
    fin: Option<Instant>,
    ok: bool,
) {
    l.edit_started(call, mark(who), vec![p(path)], start);
    if let Some(f) = fin {
        l.edit_finished(call, ok, f);
    }
}

#[test]
fn an_agent_tab_edit_since_the_last_read_is_exact() {
    let t0 = Instant::now();
    let mut l = Ledger::default();
    edit(
        &mut l,
        "c1",
        "claude",
        "/a/f.rs",
        secs(t0, 10),
        Some(secs(t0, 11)),
        true,
    );
    let (who, sure, open) = l.decide(&p("/a/f.rs"), Some(WS1), secs(t0, 5), secs(t0, 12));
    assert_eq!(who, Who::Agent(mark("claude")));
    assert_eq!(sure, Sure::Exact);
    assert!(!open);
    // another workspace than the agent's: the path is what matters
    let (who, sure, _) = l.decide(&p("/a/f.rs"), Some(WS2), secs(t0, 5), secs(t0, 12));
    assert_eq!((who, sure), (Who::Agent(mark("claude")), Sure::Exact));
    // a different path is not it
    let (who, _, _) = l.decide(&p("/a/g.rs"), Some(WS1), secs(t0, 5), secs(t0, 12));
    assert_eq!(who, Who::You);
}

#[test]
fn an_edit_finished_before_since_minus_slack_does_not_count() {
    let t0 = Instant::now();
    let mut l = Ledger::default();
    edit(
        &mut l,
        "c1",
        "claude",
        "/a/f.rs",
        secs(t0, 10),
        Some(secs(t0, 11)),
        true,
    );
    // since - SLACK = 12.5 > 11
    let since = secs(t0, 11) + SLACK + Duration::from_millis(500);
    let (who, sure, open) = l.decide(&p("/a/f.rs"), None, since, secs(t0, 30));
    assert_eq!((who, sure, open), (Who::You, Sure::Exact, false));
}

#[test]
fn one_within_the_slack_counts() {
    let t0 = Instant::now();
    let mut l = Ledger::default();
    edit(
        &mut l,
        "c1",
        "claude",
        "/a/f.rs",
        secs(t0, 10),
        Some(secs(t0, 11)),
        true,
    );
    let since = secs(t0, 11) + SLACK - Duration::from_millis(500);
    let (who, sure, _) = l.decide(&p("/a/f.rs"), None, since, secs(t0, 30));
    assert_eq!((who, sure), (Who::Agent(mark("claude")), Sure::Exact));
}

#[test]
fn an_open_edit_counts_as_exact_and_is_still_open() {
    let t0 = Instant::now();
    let mut l = Ledger::default();
    edit(&mut l, "c1", "claude", "/a/f.rs", secs(t0, 10), None, true);
    let (who, sure, open) = l.decide(&p("/a/f.rs"), None, secs(t0, 5), secs(t0, 11));
    assert_eq!(
        (who, sure, open),
        (Who::Agent(mark("claude")), Sure::Exact, true)
    );
}

#[test]
fn a_failed_edit_does_not_count() {
    let t0 = Instant::now();
    let mut l = Ledger::default();
    edit(
        &mut l,
        "c1",
        "claude",
        "/a/f.rs",
        secs(t0, 10),
        Some(secs(t0, 11)),
        false,
    );
    let (who, sure, open) = l.decide(&p("/a/f.rs"), None, secs(t0, 5), secs(t0, 12));
    assert_eq!((who, sure, open), (Who::You, Sure::Exact, false));
    assert_eq!(l.revise(&p("/a/f.rs"), secs(t0, 11)), None);
}

#[test]
fn a_working_agent_in_the_same_workspace_is_a_guess() {
    let t0 = Instant::now();
    let mut l = Ledger::default();
    l.working(WS1, mark("claude"), 7, true, secs(t0, 3));
    let (who, sure, open) = l.decide(&p("/a/f.rs"), Some(WS1), secs(t0, 5), secs(t0, 12));
    assert_eq!(
        (who, sure, open),
        (Who::Agent(mark("claude")), Sure::Guess, false)
    );
    // a span that ended before `since` does not overlap
    l.working(WS1, mark("claude"), 7, false, secs(t0, 4));
    let (who, _, _) = l.decide(&p("/a/f.rs"), Some(WS1), secs(t0, 5), secs(t0, 12));
    assert_eq!(who, Who::You);
}

#[test]
fn a_working_agent_in_another_workspace_is_not() {
    let t0 = Instant::now();
    let mut l = Ledger::default();
    l.working(WS2, mark("claude"), 7, true, secs(t0, 3));
    let (who, sure, _) = l.decide(&p("/a/f.rs"), Some(WS1), secs(t0, 5), secs(t0, 12));
    assert_eq!((who, sure), (Who::You, Sure::Exact));
    let (who, _, _) = l.decide(&p("/a/f.rs"), None, secs(t0, 5), secs(t0, 12));
    assert_eq!(who, Who::You);
}

#[test]
fn two_agents_working_the_last_started_wins() {
    let t0 = Instant::now();
    let mut l = Ledger::default();
    l.working(WS1, mark("claude"), 1, true, secs(t0, 3));
    l.working(WS1, mark("codex"), 2, true, secs(t0, 6));
    let (who, sure, _) = l.decide(&p("/a/f.rs"), Some(WS1), secs(t0, 5), secs(t0, 12));
    assert_eq!((who, sure), (Who::Agent(mark("codex")), Sure::Guess));
}

#[test]
fn nothing_else_is_yours() {
    let l = Ledger::default();
    let t0 = Instant::now();
    let r = l.decide(&p("/a/f.rs"), Some(WS1), secs(t0, 1), secs(t0, 2));
    assert_eq!(r, (Who::You, Sure::Exact, false));
}

#[test]
fn two_writers_in_one_read_agent_wins() {
    let t0 = Instant::now();
    let mut l = Ledger::default();
    edit(
        &mut l,
        "c1",
        "claude",
        "/a/f.rs",
        secs(t0, 6),
        Some(secs(t0, 7)),
        true,
    );
    // your save lands in the same read; the ledger has nothing for it
    let (who, sure, _) = l.decide(&p("/a/f.rs"), Some(WS1), secs(t0, 5), secs(t0, 12));
    assert_eq!((who, sure), (Who::Agent(mark("claude")), Sure::Exact));
}

#[test]
fn revise_finds_a_late_finish() {
    let t0 = Instant::now();
    let mut l = Ledger::default();
    edit(
        &mut l,
        "c1",
        "claude",
        "/a/f.rs",
        secs(t0, 9),
        Some(secs(t0, 11)),
        true,
    );
    assert_eq!(l.revise(&p("/a/f.rs"), secs(t0, 10)), Some(mark("claude")));
    // exactly at the window's end still counts
    assert_eq!(l.revise(&p("/a/f.rs"), secs(t0, 9)), Some(mark("claude")));
}

#[test]
fn revise_ignores_one_after_the_window() {
    let t0 = Instant::now();
    let mut l = Ledger::default();
    edit(
        &mut l,
        "c1",
        "claude",
        "/a/f.rs",
        secs(t0, 9),
        Some(secs(t0, 13)),
        true,
    );
    assert_eq!(l.revise(&p("/a/f.rs"), secs(t0, 10)), None);
    // one that finished before the read is not a late finish either
    assert_eq!(l.revise(&p("/a/f.rs"), secs(t0, 14)), None);
}

/// Ruling R10: a look decided while an edit was open is settled at its 2 s check. An edit
/// still open then, or one that failed, no longer counts: the look is decided again without
/// it (a working agent in the workspace is a guess, else you).
#[test]
fn settle_an_open_edit_that_never_finishes_or_fails() {
    let t0 = Instant::now();
    let (since, read_at) = (secs(t0, 5), secs(t0, 12));
    for fin in [None, Some((secs(t0, 13), false))] {
        let mut l = Ledger::default();
        edit(&mut l, "c1", "claude", "/a/f.rs", secs(t0, 10), None, true);
        if let Some((f, ok)) = fin {
            l.edit_finished("c1", ok, f);
        }
        assert_eq!(
            l.settle(&p("/a/f.rs"), Some(WS1), since, read_at),
            (Who::You, Sure::Exact),
            "{fin:?}: nobody working: yours"
        );
        l.working(WS1, mark("codex"), 7, true, secs(t0, 3));
        assert_eq!(
            l.settle(&p("/a/f.rs"), Some(WS1), since, read_at),
            (Who::Agent(mark("codex")), Sure::Guess),
            "{fin:?}: an agent working in the workspace: a guess"
        );
    }
}

#[test]
fn settle_an_open_edit_that_finishes_ok_in_time_is_exact() {
    let t0 = Instant::now();
    let (since, read_at) = (secs(t0, 5), secs(t0, 12));
    let mut l = Ledger::default();
    edit(
        &mut l,
        "c1",
        "claude",
        "/a/f.rs",
        secs(t0, 10),
        Some(secs(t0, 13)),
        true,
    );
    assert_eq!(
        l.settle(&p("/a/f.rs"), Some(WS1), since, read_at),
        (Who::Agent(mark("claude")), Sure::Exact)
    );
    // Finished ok, but after the 2 s: it did not make this look's change.
    let mut l = Ledger::default();
    edit(
        &mut l,
        "c1",
        "claude",
        "/a/f.rs",
        secs(t0, 10),
        Some(secs(t0, 15)),
        true,
    );
    assert_eq!(
        l.settle(&p("/a/f.rs"), Some(WS1), since, read_at),
        (Who::You, Sure::Exact)
    );
    // Another edit to the file that finished ok before the look still counts.
    edit(
        &mut l,
        "c0",
        "agy",
        "/a/f.rs",
        secs(t0, 6),
        Some(secs(t0, 7)),
        true,
    );
    assert_eq!(
        l.settle(&p("/a/f.rs"), Some(WS1), since, read_at),
        (Who::Agent(mark("agy")), Sure::Exact)
    );
}

#[test]
fn prune_drops_what_is_older_than_ten_minutes() {
    let t0 = Instant::now();
    let mut l = Ledger::default();
    edit(
        &mut l,
        "old",
        "claude",
        "/a/f.rs",
        t0,
        Some(secs(t0, 1)),
        true,
    );
    edit(
        &mut l,
        "new",
        "claude",
        "/a/g.rs",
        secs(t0, 590),
        Some(secs(t0, 595)),
        true,
    );
    l.working(WS1, mark("claude"), 1, true, t0); // still on
    l.working(WS1, mark("codex"), 2, true, t0);
    l.working(WS1, mark("codex"), 2, false, secs(t0, 2)); // ended long ago
    l.prune(secs(t0, 700));
    assert_eq!(l.edits.len(), 1);
    assert_eq!(l.edits[0].call, "new");
    assert_eq!(l.spans.len(), 1);
    assert_eq!(&*l.spans[0].agent.name, "claude");
}

#[test]
fn agent_mark_for_known_and_unknown_agents() {
    let claude = agent_mark_for("claude");
    assert_eq!(&*claude.name, "claude");
    assert_eq!(claude.letter, 'C');
    let badge = crate::providers::by_name("claude")
        .unwrap()
        .info()
        .badge_rgb;
    assert_eq!(claude.rgb, Some(badge));
    let aider = agent_mark_for("aider");
    assert_eq!(&*aider.name, "aider");
    assert_eq!(aider.letter, 'A');
    assert_eq!(aider.rgb, None);
}

#[test]
fn resolve_write_joins_expands_and_canonicalizes() {
    let cwd = Path::new("/nonexistent-fx/proj");
    let home = Path::new("/nonexistent-home");
    assert_eq!(resolve_write("", cwd, Some(home)), None);
    assert_eq!(resolve_write("  ", cwd, Some(home)), None);
    assert_eq!(
        resolve_write("a/b.rs", cwd, Some(home)),
        Some(p("/nonexistent-fx/proj/a/b.rs"))
    );
    assert_eq!(
        resolve_write("/x/y.rs", cwd, Some(home)),
        Some(p("/x/y.rs"))
    );
    assert_eq!(
        resolve_write("~/n.txt", cwd, Some(home)),
        Some(p("/nonexistent-home/n.txt"))
    );
    // An existing file is canonical (`..` and symlinks resolved); a new one in an existing
    // folder gets the folder's canonical path.
    let dir = std::env::temp_dir().canonicalize().unwrap();
    assert_eq!(
        resolve_write("new-file-fx.txt", &dir.join("."), None),
        Some(dir.join("new-file-fx.txt"))
    );
    assert_eq!(resolve_write(".", &dir, None), Some(dir.clone()));
}

#[test]
fn a_gone_agent_and_a_gone_terminal_leave_nothing_open() {
    let t0 = Instant::now();
    let mut l = Ledger::default();
    l.edit_started("a1:t1", mark("claude"), vec![p("/a/f.rs")], t0);
    l.edit_started("a11:t1", mark("claude"), vec![p("/a/g.rs")], t0);
    l.working(WS1, mark("claude"), agent_key(1), true, t0);
    l.working(WS1, mark("codex"), 7, true, t0);
    l.end_agent(1, secs(t0, 5));
    assert!(l.edits[0].finished == Some((secs(t0, 5), false)));
    assert!(l.edits[1].finished.is_none(), "a11 is not a1");
    assert!(l.spans[0].end.is_some());
    assert!(l.spans[1].end.is_none(), "a terminal's key is its own");
    l.end_working(7, secs(t0, 6));
    assert_eq!(l.spans[1].end, Some(secs(t0, 6)));
}
