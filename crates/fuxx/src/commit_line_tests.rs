use super::*;

/// The designers' review (2026-11-22, your call B: the git words kept, each step taught in
/// plain words): the empty field says what to do next.
#[test]
fn the_empty_field_says_what_to_do() {
    // Short enough for a narrow panel (✦ and "Commit 2" beside it).
    assert_eq!(field_hint(None, None), "Describe your change");
    assert_eq!(field_hint(Some(&Busy::Committing), None), "Committing…");
    let writing = Busy::Writing(Arc::new(AtomicBool::new(false)));
    assert_eq!(
        field_hint(Some(&writing), Some("Claude")),
        "Claude is writing…"
    );
}

#[test]
fn what_stops_a_commit_is_said_under_the_field() {
    assert_eq!(
        reason_line(None, 0, None).as_deref(),
        Some("Stage files to commit: tick them above")
    );
    assert_eq!(
        reason_line(None, 2, Some("a merge")).as_deref(),
        Some("Finish a merge first")
    );
    assert_eq!(reason_line(None, 2, None), None, "ready: no line");
    assert_eq!(
        reason_line(Some(&Busy::Committing), 0, None),
        None,
        "busy: the field says it"
    );
}

/// The 2026-11-25 chores ("buttons, lightgreyed them out when disabled"): ✦ and Commit each
/// act only when they can.
#[test]
fn commit_buttons_follow_what_can_act() {
    let both = |write, commit| CommitButtons { write, commit };
    assert_eq!(commit_buttons(0, "x", false), both(false, false));
    assert_eq!(commit_buttons(2, "", false), both(true, false));
    assert_eq!(commit_buttons(2, "  \n ", false), both(true, false));
    assert_eq!(commit_buttons(2, "fix", false), both(true, true));
    assert_eq!(commit_buttons(2, "fix", true), both(false, false));
}

/// Off, a button's ink sits halfway between the dim ink and the card's fill: lighter than
/// the dim ink (the theme's faint ink is the dim one, so an off button looked on).
#[test]
fn an_off_button_is_lighter_than_dim() {
    use alacritty_terminal::vte::ansi::Rgb;
    let dim = Rgb {
        r: 100,
        g: 100,
        b: 100,
    };
    let fill = Rgb {
        r: 250,
        g: 250,
        b: 250,
    };
    assert_eq!(
        off_ink(dim, fill),
        Rgb {
            r: 175,
            g: 175,
            b: 175
        }
    );
}

/// A message pasted with five lines is kept whole (the field shows two rows of it).
#[test]
fn commit_keeps_every_line() {
    let mut s = CommitState::default();
    let (a, b) = (Path::new("/a"), Path::new("/b"));
    s.swap_draft(a, "");
    s.swap_draft(b, "a\nb\nc\nd\ne");
    s.swap_draft(a, "a\nb\nc\nd\ne");
    assert_eq!(s.swap_draft(b, "").as_deref(), Some("a\nb\nc\nd\ne"));
}

/// ✓ reads as the action, with how many it commits.
#[test]
fn the_button_says_commit() {
    assert_eq!(commit_label(2), "Commit 2");
    assert_eq!(commit_label(0), "Commit", "no count at 0");
}

#[test]
fn a_commit_says_what_stops_it() {
    assert_eq!(
        commit_blocked(2, "Fix it", Some("a merge")).as_deref(),
        Some("Finish a merge first")
    );
    assert_eq!(
        commit_blocked(0, "Fix it", None).as_deref(),
        Some("Stage files to commit: tick them above")
    );
    assert_eq!(
        commit_blocked(2, "   ", None).as_deref(),
        Some("Write a message")
    );
    assert_eq!(commit_blocked(2, "Fix it", None), None, "it can");
}

#[test]
fn each_repo_keeps_its_own_draft() {
    let mut s = CommitState::default();
    let (a, b) = (Path::new("/a"), Path::new("/b"));
    assert_eq!(
        s.swap_draft(a, "").as_deref(),
        Some(""),
        "a fresh repo: empty"
    );
    assert_eq!(s.swap_draft(a, "half"), None, "already showing a");
    assert_eq!(s.swap_draft(b, "half").as_deref(), Some(""), "b: empty");
    assert_eq!(
        s.swap_draft(a, "b's").as_deref(),
        Some("half"),
        "back: a's draft"
    );
    assert_eq!(s.drafts.get(b).map(String::as_str), Some("b's"), "b's kept");
}

#[test]
fn an_answer_lands_on_its_own_repo() {
    let mut s = CommitState::default();
    let (a, b) = (Path::new("/a"), Path::new("/b"));
    s.swap_draft(a, "");
    // Writing for a, then the panel moves to b: a's message waits as a's draft.
    let flag = Arc::new(AtomicBool::new(false));
    s.busy = Some((a.to_path_buf(), Busy::Writing(flag.clone())));
    s.swap_draft(b, "");
    assert_eq!(
        s.wrote(a, &flag, "Fix a".into()),
        None,
        "not into b's field"
    );
    assert_eq!(s.drafts.get(a).map(String::as_str), Some("Fix a"));
    // Stopped (Esc): a late answer is dropped.
    let late = Arc::new(AtomicBool::new(true));
    assert_eq!(s.wrote(b, &late, "late".into()), None);
    assert!(!s.drafts.contains_key(b), "dropped");
    // A commit for a that failed while b showed: its output is kept for a.
    s.busy = Some((a.to_path_buf(), Busy::Committing));
    assert_eq!(s.committed(a, Err("nope".into())), None);
    assert!(matches!(&s.error, Some((r, o, false)) if r == a && o == "nope"));
    assert!(s.busy.is_none());
}

/// The review's Important 4: stopping ✦ stops the shown repo's run only; another repo's
/// goes on (its answer waits as that repo's draft).
#[test]
fn stopping_stops_only_this_repos_writing() {
    let mut s = CommitState::default();
    let (a, b) = (Path::new("/a"), Path::new("/b"));
    let flag = Arc::new(AtomicBool::new(false));
    s.busy = Some((a.to_path_buf(), Busy::Writing(flag.clone())));
    assert!(!s.stop(b), "b has nothing writing");
    assert!(
        !flag.load(std::sync::atomic::Ordering::Relaxed),
        "a's goes on"
    );
    assert!(s.stop(a), "a's stops");
    assert!(flag.load(std::sync::atomic::Ordering::Relaxed) && s.busy.is_none());
}

/// The review's Important 2: each repo keeps its own reading of what stops a commit.
#[test]
fn each_repo_keeps_what_stops_it() {
    let mut s = CommitState::default();
    let (a, b) = (Path::new("/a"), Path::new("/b"));
    s.note_in_progress(a.to_path_buf(), Some("a merge"));
    s.note_in_progress(b.to_path_buf(), None);
    assert_eq!(
        s.in_progress_for(a),
        Some("a merge"),
        "b's reading leaves a's"
    );
    assert_eq!(s.in_progress_for(b), None);
}

#[test]
fn the_followed_agent_writes_else_claude_else_antigravity() {
    let name = |p: Option<&'static dyn Provider>| p.map(|p| p.info().name);
    let both = |_: &str| true;
    assert_eq!(name(message_agent(Some("agy"), both)), Some("agy"));
    assert_eq!(name(message_agent(None, both)), Some("claude"));
    assert_eq!(
        name(message_agent(Some("agy"), |n: &str| n == "claude")),
        Some("claude"),
        "the followed one can't run"
    );
    assert_eq!(name(message_agent(None, |n: &str| n == "agy")), Some("agy"));
    assert_eq!(name(message_agent(None, |_: &str| false)), None, "none");
}
