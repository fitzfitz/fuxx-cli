use super::*;
use fuxx_terminal_ui::layout::TerminalData;
use std::path::PathBuf;

#[test]
fn the_hint_and_the_new_menu_say_n_makes_a_workspace_and_t_a_tab() {
    assert_eq!(
        HINT_LINES[0],
        "⌘N workspace · ⌘T tab · ⇧⌘S SSH · ⇧⌘B browser"
    );
    assert_eq!(
        NEW_MENU,
        [("New Workspace", "⌘N"), ("New Workspace in Folder…", "⌘O")]
    );
}

fn folder(p: &str) -> GroupKey {
    GroupKey::Folder(PathBuf::from(p))
}

fn facts(
    label: &str,
    status: Status,
    since: Instant,
    group: Option<GroupKey>,
) -> WorkspaceFacts<'_> {
    WorkspaceFacts {
        workspace: WorkspaceId(0),
        label,
        subject: Some(0),
        agent: None,
        status,
        since,
        question: None,
        group,
        progress: None,
        note: None,
        lost: false,
        color: None,
        pinned: false,
        flying: false,
        folder: None,
        running: false,
        still: 0,
        title: None,
        here: None,
        working: false,
        who: Who::Shell("zsh".into()),
        ssh_host: None,
        branch: None,
    }
}

/// Each row's workspace is its place (as `rows` takes them).
fn numbered(mut rows: Vec<WorkspaceFacts<'_>>) -> Vec<WorkspaceFacts<'_>> {
    for (i, f) in rows.iter_mut().enumerate() {
        f.workspace = WorkspaceId(i as u64);
    }
    rows
}
fn w(i: u64) -> WorkspaceId {
    WorkspaceId(i)
}

fn session(row: &SidebarRow) -> &WorkspaceRow {
    match row {
        SidebarRow::Workspace(s) => s,
        SidebarRow::Header(h) => panic!("a header: {h:?}"),
    }
}

fn header(row: &SidebarRow) -> &HeaderRow {
    match row {
        SidebarRow::Header(h) => h,
        SidebarRow::Workspace(s) => panic!("a session: {s:?}"),
    }
}

#[test]
fn rows_build_from_sessions() {
    let now = Instant::now();
    let ago = |s: u64| now - Duration::from_secs(s);
    let api = folder("/w/api");
    let bar = (40, Some("tests".to_string()));
    let mut sessions = vec![
        facts("shell", Status::Idle, ago(900), None),
        facts("claude", Status::Waiting, ago(240), Some(api.clone())),
        facts("codex", Status::Working, ago(32), Some(api.clone())),
        facts("tests", Status::Done, ago(7200), Some(api.clone())),
        facts("agent", Status::Waiting, ago(5), Some(api.clone())),
    ];
    sessions[1].question = Some("Do you want to make this edit to auth.rs?");
    // A note and a bar: the waiting question wins over the note; others show it.
    sessions[1].note = Some("ignored while waiting");
    sessions[2].progress = Some(&bar);
    sessions[2].note = Some("3 of 7");
    sessions[2].color = Some(TabColor::Teal);
    let sessions = numbered(sessions);
    let rows = rows(&sessions, &[], Some(w(1)), &[w(1), w(3)], now);
    assert_eq!(rows.len(), 6, "{rows:?}");

    let shell = session(&rows[0]);
    assert_eq!((shell.index, shell.label.as_str()), (0, "shell"));
    assert!(!shell.grouped && !shell.active && !shell.on_screen);
    // Idle shows no age; the others how long they've been in their status.
    assert_eq!(shell.age, None);
    assert_eq!(shell.sub, None);

    assert_eq!(header(&rows[1]).label, "api");

    let claude = session(&rows[2]);
    assert!(claude.grouped && claude.active);
    // The active session isn't also marked as on screen.
    assert!(!claude.on_screen);
    assert_eq!(claude.age.as_deref(), Some("4m"));
    assert_eq!(
        claude.sub,
        Some(Sub::Question(
            "Do you want to make this edit to auth.rs?".into()
        ))
    );

    let codex = session(&rows[3]);
    assert_eq!(codex.age.as_deref(), Some("32s"));
    assert_eq!(codex.sub, Some(Sub::Note("tests · 3 of 7".into())));
    assert_eq!(codex.progress, Some(40));
    assert_eq!(codex.color, Some(TabColor::Teal));
    assert!(!codex.on_screen);

    let tests = session(&rows[4]);
    assert!(tests.on_screen && !tests.active);
    assert_eq!(tests.age.as_deref(), Some("2h"));

    // Waiting with no question found: says it needs you.
    let agent = session(&rows[5]);
    assert_eq!(agent.sub, Some(Sub::NeedsInput));
    assert_eq!(agent.index, 4);
    assert_eq!(shell.color, None);
}

#[test]
fn a_lost_session_says_not_live() {
    let now = Instant::now();
    let mut s = facts("api", Status::Waiting, now, None);
    s.question = Some("Proceed? (y/n)");
    s.lost = true;
    let rows = rows(&numbered(vec![s]), &[], None, &[], now);
    assert_eq!(session(&rows[0]).sub, Some(Sub::NotLive));
}

#[test]
fn a_workspace_with_a_remote_tab_shows_the_plane() {
    let now = Instant::now();
    let mut api = facts("api", Status::Idle, now, None);
    api.flying = true;
    let rows = rows(
        &numbered(vec![api, facts("docs", Status::Idle, now, None)]),
        &[],
        None,
        &[],
        now,
    );
    assert!(session(&rows[0]).flying);
    assert!(!session(&rows[1]).flying);
}

#[test]
fn headers_count_and_roll_up_only_when_collapsed() {
    let now = Instant::now();
    let (api, web) = (folder("/w/api"), folder("/w/web"));
    let sessions = [
        facts("a", Status::Working, now, Some(api.clone())),
        facts("b", Status::Waiting, now, Some(api.clone())),
        facts("c", Status::Done, now, Some(api.clone())),
        facts("d", Status::Done, now, Some(web.clone())),
        facts("e", Status::Idle, now, Some(web.clone())),
    ];
    let rows = rows(
        &numbered(sessions.into()),
        std::slice::from_ref(&web),
        None,
        &[],
        now,
    );
    // api open (header + 3 rows), web closed (its header only).
    assert_eq!(rows.len(), 5, "{rows:?}");
    let open = header(&rows[0]);
    assert_eq!((open.count, open.first, open.collapsed), (3, 0, false));
    assert_eq!(open.mark, None);
    let closed = header(&rows[4]);
    assert_eq!((closed.count, closed.first, closed.collapsed), (2, 3, true));
    assert_eq!(closed.label, "web");
    assert_eq!(closed.mark, Some(Status::Done));
}

#[test]
fn the_line_under_the_name_joins_label_and_note() {
    let bar = |l: Option<&str>| (40, l.map(String::from));
    assert_eq!(sub_line(None, None), None);
    assert_eq!(sub_line(Some(&bar(None)), None), None);
    assert_eq!(sub_line(None, Some("n")), Some("n".into()));
    assert_eq!(sub_line(Some(&bar(Some("l"))), None), Some("l".into()));
    assert_eq!(
        sub_line(Some(&bar(Some("l"))), Some("n")),
        Some("l · n".into())
    );
}

#[test]
fn the_first_nine_rows_show_their_shortcut() {
    assert_eq!(shortcut_label(0).as_deref(), Some("⌘1"));
    assert_eq!(shortcut_label(4).as_deref(), Some("⌘5"));
    assert_eq!(shortcut_label(8).as_deref(), Some("⌘9"));
    assert_eq!(shortcut_label(9), None);
    assert_eq!(shortcut_label(23), None);
}

#[test]
fn the_age_shows_only_on_rows_240_px_or_wider() {
    assert!(shows_age(240.0));
    assert!(shows_age(380.0));
    assert!(!shows_age(239.0));
    assert!(!shows_age(160.0)); // the narrowest sidebar's row
}

#[test]
fn width_clamps() {
    assert_eq!(clamp_width(None), SIDEBAR_DEFAULT_WIDTH);
    assert_eq!(clamp_width(Some(250.0)), 250.0);
    assert_eq!(clamp_width(Some(10.0)), SIDEBAR_MIN_WIDTH);
    assert_eq!(clamp_width(Some(9000.0)), SIDEBAR_MAX_WIDTH);
    assert_eq!(clamp_width(Some(180.0)), 180.0);
    assert_eq!(clamp_width(Some(400.0)), 400.0);
    // A hand-edited file can hold anything.
    assert_eq!(clamp_width(Some(f32::NAN)), SIDEBAR_DEFAULT_WIDTH);
    assert_eq!(clamp_width(Some(f32::INFINITY)), SIDEBAR_DEFAULT_WIDTH);
}

#[test]
fn the_dragged_row_is_drawn_at_its_gap() {
    // Rows 40 tall with 4 between: tops at 0, 44, 88, 132.
    let spans = [(0.0, 40.0), (44.0, 84.0), (88.0, 128.0), (132.0, 172.0)];
    // Up, before item 0: where item 0 was.
    assert_eq!(gap_offset(&spans, 2, 0, 44.0), -88.0);
    // Down, before item 3: the items between closed up by its size.
    assert_eq!(gap_offset(&spans, 0, 3, 44.0), 88.0);
    // To the end: after the last one.
    assert_eq!(gap_offset(&spans, 0, 4, 44.0), 132.0);
    // Where it is: no move.
    assert_eq!(gap_offset(&spans, 1, 1, 44.0), 0.0);
}

#[test]
fn a_row_dragged_into_another_run_slides_everything_between() {
    // Items: 0 an ungrouped row, 1 a header, 2 a row, 3 the dragged row, 4 a row.
    // Up, before item 0: items 0–2 slide down by its size; it and item 4 stay.
    assert_eq!(cross_offsets(5, 3, 0, 40.0), [40.0, 40.0, 40.0, 0.0, 0.0]);
    // Up, before item 1 (after the ungrouped row): only the header and row 2.
    assert_eq!(cross_offsets(5, 3, 1, 40.0), [0.0, 40.0, 40.0, 0.0, 0.0]);
    // Down from item 0, before item 4: items 1–3 slide up; at the end, item 4 too.
    assert_eq!(
        cross_offsets(5, 0, 4, 40.0),
        [0.0, -40.0, -40.0, -40.0, 0.0]
    );
    assert_eq!(
        cross_offsets(5, 0, 5, 40.0),
        [0.0, -40.0, -40.0, -40.0, -40.0]
    );
}

#[test]
fn a_row_lands_in_the_group_of_the_header_above_where_it_is_dropped() {
    use ListItem::{Header, Pinned, Row};
    let (a, b) = (folder("/w/a"), folder("/w/b"));
    // 0 pinned, 1 an ungrouped row, 2 header a, 3 a row, 4 the dragged row, 5 header b,
    // 6 a row; each 40 tall from the top (middles at 20, 60, 100…).
    let items = [
        Pinned,
        Row,
        Header(a.clone()),
        Row,
        Row,
        Header(b.clone()),
        Row,
    ];
    let spans: Vec<(f32, f32)> = (0..7)
        .map(|i| (i as f32 * 40.0, i as f32 * 40.0 + 40.0))
        .collect();
    let at = |centre| drop_place(&items, &spans, 4, centre);
    // Above everything (or the title band): out of every group, first; never among the
    // pinned rows.
    assert_eq!(at(f32::MIN), Some((1, None, 0)));
    assert_eq!(at(10.0), Some((1, None, 0)));
    // Above header a: out of every group, after the ungrouped row.
    assert_eq!(at(70.0), Some((2, None, 1)));
    // Under header a, before its row: first in a.
    assert_eq!(at(110.0), Some((3, Some(a.clone()), 0)));
    // Where it is (second in a): stays.
    assert_eq!(at(150.0), None);
    // Under header b: into another folder's group.
    assert_eq!(at(250.0), Some((6, Some(b.clone()), 0)));
    assert_eq!(at(1000.0), Some((7, Some(b), 1)));
}

#[test]
fn a_dragged_row_opens_a_gap_in_its_run_only() {
    // A header, then a run of four rows (the second, 57 px tall, dragged), then another
    // header and a row of another run.
    let run = [false, true, true, true, true, false, false];
    let shift = 57.0 + ROW_GAP;
    // At its own place (or no slot yet): nothing moves.
    assert_eq!(row_offsets(&run, 2, Some(1), 57.0), [0.0; 7]);
    assert_eq!(row_offsets(&run, 2, None, 57.0), [0.0; 7]);
    // To the top of the run: the row above slides down by its height and the gap.
    assert_eq!(
        row_offsets(&run, 2, Some(0), 57.0),
        [0.0, shift, 0.0, 0.0, 0.0, 0.0, 0.0]
    );
    // To the end: the two below slide up; the header and the other run stay.
    assert_eq!(
        row_offsets(&run, 2, Some(3), 57.0),
        [0.0, 0.0, 0.0, -shift, -shift, 0.0, 0.0]
    );
    // A shorter row opens a shorter gap: its own height, not its neighbours'.
    let short = 36.0 + ROW_GAP;
    assert_eq!(
        row_offsets(&run, 2, Some(2), 36.0),
        [0.0, 0.0, 0.0, -short, 0.0, 0.0, 0.0]
    );
}

#[test]
fn a_dragged_row_lands_in_the_gap_nearest_its_copy_within_its_run() {
    // Three 40 px rows 2 px apart from y = 100; the middle one (42 px with its gap) dragged:
    // closed up, the others' centres are 120 and (the third, moved up) 162, passed half a
    // gap later (141, 183).
    let rows = [(100.0, 140.0), (142.0, 182.0), (184.0, 224.0)];
    let size = 42.0;
    assert_eq!(row_slot(110.0, &rows, 1, size), Some(0));
    assert_eq!(row_slot(140.0, &rows, 1, size), Some(0));
    assert_eq!(row_slot(142.0, &rows, 1, size), Some(1));
    assert_eq!(row_slot(182.0, &rows, 1, size), Some(1));
    assert_eq!(row_slot(184.0, &rows, 1, size), Some(2));
    // A shaky start: a few px up or down of its own centre (162) is its own place.
    for y in [155.0, 159.0, 162.0, 165.0, 169.0] {
        assert_eq!(row_slot(y, &rows, 1, size), Some(1), "{y}");
    }
    // Half the row's room past the run's ends still counts; further off, nowhere.
    assert_eq!(row_slot(100.0 - 20.0, &rows, 1, size), Some(0));
    assert_eq!(row_slot(224.0 + 20.0, &rows, 1, size), Some(2));
    assert_eq!(row_slot(100.0 - 22.0, &rows, 1, size), None);
    assert_eq!(row_slot(224.0 + 22.0, &rows, 1, size), None);
    assert_eq!(row_slot(f32::NAN, &rows, 1, size), None);
    assert_eq!(row_slot(120.0, &[], 0, size), None);
}

#[test]
fn a_tall_row_s_copy_over_any_gap_of_its_run_lands_there() {
    // 40 px rows around a 56 px one (58 px with its gap), dragged.
    let rows = [
        (100.0, 140.0),
        (142.0, 198.0),
        (200.0, 240.0),
        (242.0, 282.0),
    ];
    let size = 58.0;
    // Each gap as it opens (closed up, the gap at the slot): its centre lands there.
    for (slot, centre) in [(0, 128.0), (1, 170.0), (2, 212.0), (3, 254.0)] {
        assert_eq!(row_slot(centre, &rows, 1, size), Some(slot), "{centre}");
    }
}

#[test]
fn a_dropped_row_goes_exactly_where_its_gap_was() {
    // Two pinned workspaces, then four unpinned: every unpinned one to every slot of its run.
    let mut m = Model::new();
    let ids: Vec<WorkspaceId> = (0..6)
        .map(|i| {
            m.new_workspace(i, TerminalData::boxed(i as u64 + 1))
                .unwrap()
                .workspace
        })
        .collect();
    for id in &ids[..2] {
        m.set_pinned(*id, true);
    }
    let order = m.display_order();
    let in_run: Vec<bool> = order.iter().map(|id| !ids[..2].contains(id)).collect();
    let run: Vec<WorkspaceId> = order[2..].to_vec();
    for (at, &dragged) in run.iter().enumerate() {
        for slot in 0..run.len() {
            let mut moved = m.clone();
            let to = run_drop_index(&in_run, slot).unwrap();
            assert!(moved.move_workspace_display(dragged, to) || slot == at);
            let after = moved.display_order();
            assert_eq!(after[..2], order[..2], "{at} to {slot}: the pinned stay");
            assert_eq!(after[2 + slot], dragged, "{at} to {slot}");
            let others = |o: &[WorkspaceId]| -> Vec<WorkspaceId> {
                o.iter().copied().filter(|w| *w != dragged).collect()
            };
            assert_eq!(others(&after), others(&order), "{at} to {slot}");
        }
    }
    // The pinned run: from its start.
    let pinned: Vec<bool> = in_run.iter().map(|r| !r).collect();
    assert_eq!(run_drop_index(&pinned, 1), Some(1));
    assert_eq!(run_drop_index(&[false, false], 0), None);
}

#[test]
fn ages_change_at_their_next_label() {
    let s = Duration::from_secs;
    let ms = Duration::from_millis;
    assert_eq!(next_age_change(ms(12_300)), ms(700));
    assert_eq!(next_age_change(s(12)), s(1));
    assert_eq!(next_age_change(s(59)), s(1));
    assert_eq!(next_age_change(s(4 * 60 + 10)), s(50));
    assert_eq!(next_age_change(s(2 * 3600 + 60)), s(3540));
    assert_eq!(next_age_change(s(3 * 86400)), s(86400));
    // The labels say what `age_label` says just after.
    for age in [ms(12_300), s(59), s(4 * 60 + 10), s(2 * 3600 + 60)] {
        let next = age + next_age_change(age);
        assert_ne!(status::age_label(age), status::age_label(next), "{age:?}");
        assert_eq!(
            status::age_label(age),
            status::age_label(next - ms(1)),
            "{age:?}"
        );
    }
}

#[test]
fn rows_cache_rebuilds_on_change_and_on_age_bucket() {
    let s = Duration::from_secs;
    let ms = Duration::from_millis;
    let start = Instant::now();
    // Two non-idle sessions: "12s" (12.3 s along) and "4m" (4 min 59.8 s along).
    let sinces = [start - ms(12_300), start - ms(299_800)];
    let bucket = |at: Duration| age_bucket(start + at, sinces);
    let built = Some((7, bucket(Duration::ZERO)));
    // Nothing changed, the same labels: the cached rows stand.
    assert!(!rows_stale(built, 7, bucket(Duration::ZERO)));
    assert!(!rows_stale(built, 7, bucket(ms(199))));
    // The workspace notified since: built again.
    assert!(rows_stale(built, 8, bucket(Duration::ZERO)));
    // Nothing built yet.
    assert!(rows_stale(None, 7, bucket(Duration::ZERO)));
    // The second's "4m" turns "5m" 200 ms on; the first's "12s" turns "13s" 700 ms on.
    assert!(rows_stale(built, 7, bucket(ms(200))));
    assert!(rows_stale(built, 7, bucket(ms(700))));
    // A label's bucket changes exactly when `next_age_change` says, at every scale.
    for age in [
        ms(12_300),
        s(59),
        s(4 * 60 + 10),
        s(2 * 3600 + 60),
        s(3 * 86400),
    ] {
        let since = start - age;
        let next = next_age_change(age);
        let at = |d: Duration| age_bucket(start + d, [since]);
        assert_eq!(at(Duration::ZERO), at(next - ms(1)), "{age:?}");
        assert_ne!(at(Duration::ZERO), at(next), "{age:?}");
    }
    // One more session with an age (its status left Idle): a different bucket.
    assert_ne!(
        age_bucket(start, [start - s(5)]),
        age_bucket(start, [start - s(5), start - s(5)])
    );
}

#[test]
fn rows_scrolled_out_of_view_are_not_in_view() {
    // A 100 px viewport at y 50, rows 28 px tall from y 50.
    let row = |i: f32| (50.0 + 28.0 * i, 50.0 + 28.0 * (i + 1.0));
    let shows = |i: f32, offset: f32| {
        let (top, bottom) = row(i);
        in_view(top, bottom, 50.0, 150.0, offset)
    };
    assert!(shows(0.0, 0.0) && shows(3.0, 0.0));
    assert!(!shows(4.0, 0.0));
    // Scrolled down by 3 rows: the first three are gone, rows 3-6 show.
    assert!(!shows(2.0, -84.0));
    assert!(shows(3.0, -84.0) && shows(6.0, -84.0));
    assert!(!shows(7.0, -84.0));
}

#[test]
fn a_workspace_without_a_terminal_keeps_its_row_and_the_rows_below_keep_theirs() {
    use fuxx_workspace::model::Model;
    let mut m = Model::new();
    let a = m.new_workspace(0, TerminalData::boxed(1)).unwrap();
    let web = fuxx_browser_ui::tab::BrowserData::new(Some("http://localhost:3000".into())).boxed();
    let b = m.new_workspace(1, web).unwrap();
    let c = m.new_workspace(2, TerminalData::boxed(2)).unwrap();
    m.focus_workspace(c.workspace);
    // Sessions s1 and s2 are at places 0 and 1 of the session list.
    let index_of = |id: u64| Some(id as usize - 1);
    let status = |id: u64| {
        if id == 2 {
            Status::Waiting
        } else {
            Status::Idle
        }
    };
    let subjects = row_subjects(&m, index_of, status, |_| Vec::new());
    assert_eq!(
        subjects,
        [
            (a.workspace, Some(0), None),
            (b.workspace, None, None),
            (c.workspace, Some(1), None)
        ]
    );
    // Its row: idle, named after the workspace (else "Browser"); c's row is still c's.
    let now = Instant::now();
    let mut browser = facts(BROWSER_NAME, Status::Idle, now, None);
    browser.subject = None;
    let mut list = vec![
        facts("api", Status::Idle, now, None),
        browser,
        facts("agent", Status::Waiting, now, None),
    ];
    for (f, (ws, subject, _)) in list.iter_mut().zip(&subjects) {
        f.workspace = *ws;
        f.subject = *subject;
    }
    let rows = rows(&list, &[], m.focused_workspace(), &[], now);
    let picked: Vec<(WorkspaceId, usize, Option<usize>, bool)> = rows
        .iter()
        .map(session)
        .map(|r| (r.workspace, r.index, r.subject, r.active))
        .collect();
    assert_eq!(
        picked,
        [
            (a.workspace, 0, Some(0), false),
            (b.workspace, 1, None, false),
            (c.workspace, 2, Some(1), true)
        ]
    );
    assert_eq!(session(&rows[1]).label, "Browser");
    assert_eq!(session(&rows[1]).status, Status::Idle);
}

/// R3: a row whose agent tab is more urgent than its terminals is about that agent tab: its
/// status, its age and (waiting) its question; its terminal rollup stays its subject.
#[test]
fn an_agent_winner_row_reads_its_status_age_and_question() {
    let now = Instant::now();
    let mut f = facts(
        "api",
        Status::Waiting,
        now - Duration::from_secs(5 * 60),
        None,
    );
    f.agent = Some(TabId(7));
    f.question = Some("Claude wants to run: ls");
    let rows = rows(&[f], &[], None, &[], now);
    let row = session(&rows[0]);
    assert_eq!(row.agent, Some(TabId(7)));
    assert_eq!(
        row.subject,
        Some(0),
        "the terminal rollup stays the subject"
    );
    assert_eq!(row.status, Status::Waiting);
    assert_eq!(row.age.as_deref(), Some("5m"));
    assert_eq!(
        row.sub,
        Some(Sub::Question("Claude wants to run: ls".into()))
    );
}

/// R3: each workspace's row subject is its terminal rollup, and its agent tab when one is
/// more urgent (a tie goes to the terminal); a workspace of agent tabs only is about its
/// first.
#[test]
fn row_subjects_take_an_agent_tab_more_urgent_than_the_terminals() {
    use fuxx_workspace::model::Model;
    use std::path::PathBuf;
    let agent = || {
        crate::agent_tab::tab_item::AgentData {
            provider: "claude".into(),
            cwd: PathBuf::from("/w"),
            conversation: None,
            mode: None,
            title: None,
            model: None,
            effort: None,
            classic: None,
            account: None,
            handle: None,
            renamed: None,
        }
        .boxed()
    };
    let mut m = Model::new();
    let a = m.new_workspace(0, TerminalData::boxed(1)).unwrap();
    let b = m.new_workspace(1, TerminalData::boxed(2)).unwrap();
    let c = m.new_workspace(2, agent()).unwrap();
    let a_tab = m.add_tab(a.pane, agent()).unwrap().tab;
    m.add_tab(b.pane, agent()).unwrap();
    let c_tab = c.tab;
    let index_of = |id: u64| Some(id as usize - 1);
    // s1 idle, s2 done.
    let status = |id: u64| if id == 2 { Status::Done } else { Status::Idle };
    let agents = |ws: WorkspaceId| {
        crate::agent_tab::tab_item::agent_tabs(&m, ws)
            .into_iter()
            .map(|t| {
                (
                    t,
                    if ws == c.workspace {
                        Status::Idle
                    } else {
                        Status::Done
                    },
                    0,
                )
            })
            .collect::<Vec<_>>()
    };
    let subjects = row_subjects(&m, index_of, status, agents);
    assert_eq!(
        subjects,
        [
            (a.workspace, Some(0), Some(a_tab)),
            (b.workspace, Some(1), None),
            (c.workspace, None, Some(c_tab)),
        ]
    );
}

#[test]
fn a_row_says_where_its_workspace_is() {
    let now = Instant::now();
    let mut api = facts("api", Status::Idle, now, Some(folder("/w/api")));
    api.folder = Some("~/w/api".into());
    let mut notes = facts("notes", Status::Idle, now, None);
    notes.folder = Some("~/notes".into());
    // Nowhere known (a browser-only workspace).
    let bare = facts("Browser", Status::Idle, now, None);
    let rows = rows(&numbered(vec![notes, bare, api]), &[], None, &[], now);
    let picked: Vec<Option<&str>> = rows
        .iter()
        .filter_map(|r| match r {
            SidebarRow::Workspace(w) => Some(w.folder.as_deref()),
            SidebarRow::Header(_) => None,
        })
        .collect();
    assert_eq!(picked, [Some("~/notes"), None, Some("~/w/api")]);
}

#[test]
fn pinned_rows_come_first_out_of_their_groups_with_their_pin() {
    let now = Instant::now();
    let (api, web) = (folder("/w/api"), folder("/w/web"));
    // Display order (the model's): pinned ones first, whatever their groups.
    let mut list = vec![
        facts("deploy", Status::Idle, now, Some(web.clone())),
        facts("review", Status::Waiting, now, Some(api.clone())),
        facts("shell", Status::Idle, now, None),
        facts("claude", Status::Working, now, Some(api.clone())),
        facts("site", Status::Idle, now, Some(web.clone())),
    ];
    list[0].pinned = true;
    list[1].pinned = true;
    let rows = rows(
        &numbered(list),
        std::slice::from_ref(&web),
        Some(w(1)),
        &[],
        now,
    );
    let shape: Vec<String> = rows
        .iter()
        .map(|r| match r {
            SidebarRow::Header(h) => format!("[{}]", h.label),
            SidebarRow::Workspace(w) => {
                format!(
                    "{}{}{}",
                    w.label,
                    ["", " pin"][w.pinned as usize],
                    ["", " g"][w.grouped as usize]
                )
            }
        })
        .collect();
    // web is closed, but its pinned workspace still shows (it's not in the group now).
    assert_eq!(
        shape,
        [
            "deploy pin",
            "review pin",
            "shell",
            "[api]",
            "claude g",
            "[web]"
        ]
    );
    // ⌘1 and ⌘2 are the pinned ones; the header counts only the unpinned.
    assert_eq!(session(&rows[1]).index, 1);
    assert!(session(&rows[1]).active);
    assert_eq!((header(&rows[3]).first, header(&rows[3]).count), (3, 1));
    assert_eq!((header(&rows[5]).first, header(&rows[5]).count), (4, 1));
}

#[test]
fn an_ssh_workspace_shows_its_host_and_a_folder_only_once_reported() {
    assert_eq!(remote_place("devbox", None), "devbox");
    assert_eq!(
        remote_place("devbox", Some(Path::new("/home/me/api"))),
        "devbox:/home/me/api"
    );
}

/// Every row has one line under its name (M11r, as the mockup): what it waits on, a note,
/// the program's title, else who is in front and where (M11al §2.4). So every row is 56.
#[test]
fn every_row_has_one_line_under_its_name() {
    let now = Instant::now();
    let under = |f: WorkspaceFacts| {
        let rows = rows(&numbered(vec![f]), &[], None, &[], now);
        let row = session(&rows[0]);
        (line_two(row), lines_under(row), row_height(row))
    };
    let zsh = Who::Shell("zsh".into());
    let mut both = facts("api", Status::Idle, now, None);
    both.folder = Some("~/api".into());
    let api = Some("api".to_string());
    let here = LineTwo::WhoWhere {
        who: zsh.clone(),
        place: api.clone(),
    };
    assert_eq!(under(both), (Some(here), 1, SIDEBAR_ROW_TWO));
    let mut waiting = facts("claude", Status::Waiting, now, None);
    waiting.folder = Some("~/api".into());
    let two = SIDEBAR_ROW_TWO;
    assert_eq!(under(waiting), (Some(LineTwo::Waiting(None)), 1, two));
    // No status words any more (the badge says it): who, whatever the status.
    for status in [Status::Idle, Status::Working, Status::Done] {
        let line = under(facts("shell", status, now, None)).0;
        let who = zsh.clone();
        assert_eq!(line, Some(LineTwo::WhoWhere { who, place: None }));
    }
    assert_eq!(under(facts("shell", Status::Idle, now, None)).2, two);
}

/// M11al §2.4: who is in front ("✳ Claude", "› npm", "›_ zsh") and where (the last part of
/// the folder it is in now; an SSH row: its host), in and out of a folder's group.
#[test]
fn line_two_says_who_and_where() {
    let now = Instant::now();
    let said = |f: WorkspaceFacts| {
        let rows = rows(&numbered(vec![f]), &[], None, &[], now);
        let row = rows
            .iter()
            .find_map(|r| match r {
                SidebarRow::Workspace(s) => Some(s.clone()),
                SidebarRow::Header(_) => None,
            })
            .expect("a row");
        match line_two(&row) {
            Some(LineTwo::WhoWhere { who, place }) => who_where(&who, place.as_deref()),
            other => panic!("not who · where: {other:?}"),
        }
    };
    let claude = Who::Agent {
        glyph: "\u{2733}",
        name: "Claude",
        logo: Some(crate::logos::Logo::Claude),
    };
    let npm = Who::Program("npm".into());
    let zsh = Who::Shell("zsh".into());
    assert_eq!(claude.label(), "\u{2733} Claude");
    // The icons chore: with its mark drawn, line two drops the glyph.
    assert_eq!(who_where_marked(&claude, Some("api")), "Claude · api");
    assert_eq!(
        who_where_marked(&zsh, Some("api")),
        who_where(&zsh, Some("api"))
    );
    assert_eq!(npm.label(), "\u{203a} npm");
    assert_eq!(zsh.label(), "\u{203a}_ zsh");
    assert_eq!(who_where(&zsh, None), "\u{203a}_ zsh");
    let at = |who: &Who, folder: Option<&str>| {
        let mut f = facts("x", Status::Working, now, None);
        f.who = who.clone();
        f.folder = folder.map(String::from);
        f
    };
    assert_eq!(
        said(at(&claude, Some("~/code/api"))),
        "\u{2733} Claude \u{b7} api"
    );
    assert_eq!(
        said(at(&npm, Some("~/my-app"))),
        "\u{203a} npm \u{b7} my-app"
    );
    assert_eq!(
        said(at(&zsh, Some("~/my-app"))),
        "\u{203a}_ zsh \u{b7} my-app"
    );
    // No folder known: who alone. Home and the root are their own last part.
    assert_eq!(said(at(&zsh, None)), "\u{203a}_ zsh");
    assert_eq!(said(at(&zsh, Some("~"))), "\u{203a}_ zsh \u{b7} ~");
    assert_eq!(said(at(&zsh, Some("/"))), "\u{203a}_ zsh \u{b7} /");
    assert_eq!(
        said(at(&zsh, Some("/tmp/scratch/"))),
        "\u{203a}_ zsh \u{b7} scratch"
    );
    // An SSH row: its host, not the folder there.
    let mut ssh = at(&Who::Shell("ssh".into()), Some("devbox:/home/me/api"));
    ssh.ssh_host = Some("devbox");
    assert_eq!(said(ssh), "\u{203a}_ ssh \u{b7} devbox");
    // In a folder's group: where it is now, not the group's folder.
    let grouped = |here: Option<&str>| {
        let mut f = at(&claude, Some("~/w/api"));
        f.group = Some(folder("/w/api"));
        f.here = here.map(String::from);
        f
    };
    assert_eq!(
        said(grouped(Some("~/w/api/src"))),
        "\u{2733} Claude \u{b7} src"
    );
    assert_eq!(said(grouped(Some("~/w/api"))), "\u{2733} Claude \u{b7} api");
    assert_eq!(said(grouped(None)), "\u{2733} Claude \u{b7} api");
    // A pinned one is out of its group: the same.
    let mut pinned = grouped(Some("~/w/api/src"));
    pinned.pinned = true;
    assert_eq!(said(pinned), "\u{2733} Claude \u{b7} src");
}

/// Who is in front (plan-time call 6): the first agent fuxx has a provider for (the row's
/// agent tab, the agent in its terminal, the workspace's agent tabs), else the program in
/// front, else the shell; an agent with no provider is just a program.
#[test]
fn who_is_the_agent_then_the_program_then_the_shell() {
    let claude = Who::Agent {
        glyph: "\u{2733}",
        name: "Claude",
        logo: Some(crate::logos::Logo::Claude),
    };
    let agy = Who::Agent {
        glyph: "A",
        name: "agy",
        logo: Some(crate::logos::Logo::Antigravity),
    };
    assert_eq!(who_in_front([Some("claude")], Some("npm"), "zsh"), claude);
    assert_eq!(who_in_front([None, Some("agy")], None, "zsh"), agy);
    assert_eq!(
        who_in_front([Some("aider"), Some("claude")], None, "zsh"),
        claude
    );
    assert_eq!(
        who_in_front([Some("aider")], Some("aider"), "zsh"),
        Who::Program("aider".into())
    );
    assert_eq!(
        who_in_front([None], Some("npm"), "zsh"),
        Who::Program("npm".into())
    );
    assert_eq!(
        who_in_front([None, None], None, "zsh"),
        Who::Shell("zsh".into())
    );
    assert_eq!(who_in_front([], Some(""), "ssh"), Who::Shell("ssh".into()));
    // The shell's name: the file name of `$SHELL`, else "shell".
    assert_eq!(shell_name(Some("/bin/zsh".as_ref())), "zsh");
    assert_eq!(shell_name(Some("-bash".as_ref())), "bash");
    assert_eq!(shell_name(Some("".as_ref())), "shell");
    assert_eq!(shell_name(None), "shell");
}

/// Plan call 6: the shell's name is the file name of the program the terminal was started
/// with; none for the default shell (its name is `$SHELL`'s).
#[test]
fn a_launch_program_names_the_shell() {
    let argv = |words: &[&str]| words.iter().map(|w| w.to_string()).collect::<Vec<_>>();
    assert_eq!(
        launch_name(Some(&argv(&["/usr/bin/fish", "-l"]))),
        Some("fish".into())
    );
    assert_eq!(launch_name(Some(&argv(&["-bash"]))), Some("bash".into()));
    assert_eq!(launch_name(Some(&argv(&["htop"]))), Some("htop".into()));
    assert_eq!(launch_name(Some(&argv(&[]))), None);
    assert_eq!(launch_name(Some(&argv(&[""]))), None);
    assert_eq!(launch_name(None), None, "the default shell: `$SHELL`'s");
}

/// Task 8b (the user's ruling): who follows the workspace's active tab. Its Claude tab
/// active: Claude, though its terminal runs npm.
#[test]
fn who_follows_the_active_agent_tab() {
    let f = WhoFacts {
        active_agent: Some("claude"),
        program: Some("npm"),
        shell: "zsh",
        ..WhoFacts::default()
    };
    let claude = Who::Agent {
        glyph: "\u{2733}",
        name: "Claude",
        logo: Some(crate::logos::Logo::Claude),
    };
    assert_eq!(who_of(&f), claude);
}

/// Its terminal running npm active: npm, though the workspace has a Claude tab.
#[test]
fn who_follows_the_active_terminal_program() {
    let f = WhoFacts {
        active_agent: None,
        program: Some("npm"),
        shell: "zsh",
        ..WhoFacts::default()
    };
    assert_eq!(who_of(&f), Who::Program("npm".into()));
    // Claude itself running in the active terminal is still Claude.
    let running = WhoFacts {
        terminal_agent: Some("claude"),
        program: Some("claude"),
        ..f
    };
    let claude = Who::Agent {
        glyph: "\u{2733}",
        name: "Claude",
        logo: Some(crate::logos::Logo::Claude),
    };
    assert_eq!(who_of(&running), claude);
}

/// M11q Task 6: a command running at the prompt is who: its short form, `› pnpm dev`, not
/// just the program in front.
#[test]
fn who_reads_the_running_commands_short_form() {
    let f = WhoFacts {
        command: Some("pnpm dev"),
        program: Some("pnpm"),
        shell: "zsh",
        ..WhoFacts::default()
    };
    let who = who_of(&f);
    assert_eq!(who, Who::Program("pnpm dev".into()));
    assert_eq!(who.label(), "› pnpm dev");
    // No program seen yet (the lookup is late): the command still says it.
    let early = WhoFacts { program: None, ..f };
    assert_eq!(who_of(&early), Who::Program("pnpm dev".into()));
}

/// An agent seen in the terminal wins over the command (the agent's own name, not its line).
#[test]
fn an_agent_in_the_terminal_wins_over_the_command() {
    let f = WhoFacts {
        terminal_agent: Some("claude"),
        command: Some("claude"),
        program: Some("claude"),
        shell: "zsh",
        ..WhoFacts::default()
    };
    let claude = Who::Agent {
        glyph: "\u{2733}",
        name: "Claude",
        logo: Some(crate::logos::Logo::Claude),
    };
    assert_eq!(who_of(&f), claude);
}

/// An active agent tab wins over the command too.
#[test]
fn an_active_agent_tab_wins_over_the_command() {
    let f = WhoFacts {
        active_agent: Some("claude"),
        command: Some("pnpm dev"),
        program: Some("pnpm"),
        shell: "zsh",
        ..WhoFacts::default()
    };
    let claude = Who::Agent {
        glyph: "\u{2733}",
        name: "Claude",
        logo: Some(crate::logos::Logo::Claude),
    };
    assert_eq!(who_of(&f), claude);
}

/// Its terminal at its prompt active: its shell, though the workspace has a Claude tab.
#[test]
fn who_is_the_shell_when_the_active_terminal_is_at_its_prompt() {
    let f = WhoFacts {
        active_agent: None,
        program: None,
        shell: "zsh",
        ..WhoFacts::default()
    };
    assert_eq!(who_of(&f), Who::Shell("zsh".into()));
}

/// A dragged row's copy shows its line two's words (`place_lines`), who · where included.
#[test]
fn place_lines_follow_who_where() {
    let now = Instant::now();
    let lines = |f: WorkspaceFacts| {
        let rows = rows(&numbered(vec![f]), &[], None, &[], now);
        place_lines(session(&rows[0]))
    };
    let mut both = facts("api", Status::Idle, now, None);
    both.folder = Some("~/api".into());
    assert_eq!(lines(both), ["\u{203a}_ zsh \u{b7} api"]);
    let mut npm = facts("api", Status::Idle, now, None);
    npm.who = Who::Program("npm".into());
    npm.folder = Some("/tmp/scratch".into());
    assert_eq!(lines(npm), ["\u{203a} npm \u{b7} scratch"]);
    let mut waiting = facts("claude", Status::Waiting, now, None);
    waiting.question = Some("Proceed?");
    assert_eq!(lines(waiting), ["Proceed?"]);
    let mut asking = facts("claude", Status::Waiting, now, None);
    asking.folder = Some("~/api".into());
    assert_eq!(lines(asking), [NEEDS_INPUT]);
    assert_eq!(
        lines(facts("shell", Status::Idle, now, None)),
        ["\u{203a}_ zsh"]
    );
}

/// M11al §2.3: every row 56 (34 avatar, 11 above and below it), roomier text and avatar.
#[test]
fn every_row_is_56() {
    assert_eq!((SIDEBAR_ROW, SIDEBAR_ROW_TWO), (56.0, 56.0));
    assert_eq!(NAME_GAP, 3.0);
    assert_eq!((NAME_LINE, SUB_LINE), (18.0, 16.0));
    assert_eq!(
        (AVATAR, AVATAR_RADIUS, AVATAR_TEXT, AVATAR_GAP),
        (34.0, 10.0, 12.0, 12.0)
    );
    assert_eq!(SIDEBAR_ROW - AVATAR, 2.0 * ROW_PAD_Y);
    // The two lines fit with 9.5 above and below them.
    assert_eq!(SIDEBAR_ROW - (NAME_LINE + NAME_GAP + SUB_LINE), 2.0 * 9.5);
    assert_eq!(
        (ROW_INSET, ROW_PAD, ROW_RADIUS, ROW_MARGIN),
        (10.0, 12.0, 12.0, 2.0)
    );
    assert_eq!(ROW_GAP, 2.0 * ROW_MARGIN);
    assert_eq!((BADGE, BADGE_RING, BADGE_OUT), (10.0, 2.5, 3.0));
    assert_eq!((SELECTED_BAR, SELECTED_BAR_INSET), (3.0, 12.0));
    assert_eq!(AGE_MIN_ROW, 240.0);
    let now = Instant::now();
    let height = |f: WorkspaceFacts| {
        let rows = rows(&numbered(vec![f]), &[], None, &[], now);
        row_height(session(&rows[0]))
    };
    assert_eq!(height(facts("shell", Status::Idle, now, None)), 56.0);
    let mut placed = facts("api", Status::Idle, now, Some(folder("/api")));
    placed.folder = Some("~/api".into());
    placed.pinned = true;
    assert_eq!(height(placed), 56.0);
    let mut waiting = facts("claude", Status::Waiting, now, None);
    waiting.folder = Some("~/api".into());
    waiting.question = Some("Proceed? (y/n)");
    assert_eq!(height(waiting), 56.0);
    let mut lost = facts("api", Status::Idle, now, None);
    lost.lost = true;
    assert_eq!(height(lost), 56.0);
    let mut noted = facts("api", Status::Working, now, None);
    noted.note = Some("3 of 7");
    assert_eq!(height(noted), 56.0);
}

#[test]
fn the_list_has_room_under_the_title_between_rows_and_above_groups() {
    assert_eq!(LIST_TOP, 10.0);
    assert_eq!(ROW_GAP, 4.0);
    assert_eq!(GROUP_GAP, 10.0);
    // A heading: 16 above its words, 8 below, 20 from the sidebar's sides (M11al §2.5).
    assert_eq!(GROUP_HEADER, 36.0);
    assert_eq!(
        (HEADING_ABOVE, HEADING_BELOW, HEADING_SIDE),
        (16.0, 8.0, 20.0)
    );
    assert_eq!(
        GROUP_HEADER,
        HEADING_ABOVE + text::GROUP_HEADER + HEADING_BELOW
    );
}

/// M11al §2.3, §2.5 and §11: names 14, line two 12.5, ages and headings 12.
#[test]
fn rows_and_headings_take_the_comfortable_text_sizes() {
    assert_eq!(
        (text::NAME, text::META, text::GROUP_HEADER),
        (14.0, 12.5, 12.0)
    );
    assert_eq!((AGE_TEXT, HEADER_COUNT), (12.0, 12.0));
    // Quiet headings: the name in capitals.
    assert_eq!(heading_words("my-app"), "MY-APP");
    assert_eq!(heading_words("devbox"), "DEVBOX");
}

/// Precedence unchanged (M11al §2.4): not live, then waiting (its question, or "Needs
/// input"), then a script's note, then the program's own title; else who · where.
#[test]
fn line_two_keeps_not_live_waiting_note_and_title_first() {
    let now = Instant::now();
    let line = |f: WorkspaceFacts| {
        let rows = rows(&numbered(vec![f]), &[], None, &[], now);
        line_two(session(&rows[0]))
    };
    let base = |status| {
        let mut f = facts("api", status, now, None);
        f.folder = Some("~/api".into());
        f.note = Some("3 of 7");
        f.question = Some("Proceed? (y/n)");
        f.title = Some("vim");
        f
    };
    // Lost beats everything, waiting included.
    let mut lost = base(Status::Waiting);
    lost.lost = true;
    assert_eq!(line(lost), Some(LineTwo::NotLive));
    // Waiting beats the note, the title and who · where; with its question, or without one.
    assert_eq!(
        line(base(Status::Waiting)),
        Some(LineTwo::Waiting(Some("Proceed? (y/n)".into())))
    );
    let mut asking = base(Status::Waiting);
    asking.question = None;
    assert_eq!(line(asking), Some(LineTwo::Waiting(None)));
    // A script's note beats the title.
    assert_eq!(
        line(base(Status::Working)),
        Some(LineTwo::Note("3 of 7".into()))
    );
    // The title beats who · where.
    let mut titled = base(Status::Idle);
    titled.note = None;
    assert_eq!(line(titled), Some(LineTwo::Title("vim".into())));
    // Else who · where.
    let mut plain = base(Status::Idle);
    plain.note = None;
    plain.title = None;
    let who = Who::Shell("zsh".into());
    let place = Some("api".into());
    assert_eq!(line(plain), Some(LineTwo::WhoWhere { who, place }));
}

/// M11bl: a finished agent tab with something still running says how many, before the title and who and where; after
/// not live, waiting and a script's note.
#[test]
fn line_two_says_what_still_runs() {
    let now = Instant::now();
    let row = |f: WorkspaceFacts| {
        let rows = rows(&numbered(vec![f]), &[], None, &[], now);
        session(&rows[0]).clone()
    };
    let base = |status| {
        let mut f = facts("api", status, now, None);
        f.folder = Some("~/api".into());
        f.title = Some("vim");
        f.still = 2;
        f
    };
    for status in [Status::Done, Status::Idle] {
        let row = row(base(status));
        assert_eq!(line_two(&row), Some(LineTwo::Running(2)));
        assert_eq!(place_lines(&row), ["2 running"]);
        assert_eq!(row.status, status, "its mark is as it was");
    }
    let mut lost = base(Status::Done);
    lost.lost = true;
    assert_eq!(line_two(&row(lost)), Some(LineTwo::NotLive));
    let waiting = row(base(Status::Waiting));
    assert_eq!(line_two(&waiting), Some(LineTwo::Waiting(None)));
    let mut noted = base(Status::Done);
    noted.note = Some("3 of 7");
    assert_eq!(line_two(&row(noted)), Some(LineTwo::Note("3 of 7".into())));
}

#[test]
fn an_idle_row_knows_whether_a_program_runs() {
    let now = Instant::now();
    let mut server = facts("server", Status::Idle, now, None);
    server.running = true;
    let shell = facts("shell", Status::Idle, now, None);
    let rows = rows(&numbered(vec![server, shell]), &[], None, &[], now);
    assert!(session(&rows[0]).running);
    assert!(!session(&rows[1]).running);
}

#[test]
fn a_narrow_waiting_row_shows_the_pill_alone() {
    assert!(shows_question(228.0));
    assert!(shows_question(200.0));
    assert!(!shows_question(199.0));
    assert!(!shows_question(168.0)); // the narrowest sidebar's row
}

#[test]
fn the_first_unpinned_row_after_the_pinned_ones_has_a_gap() {
    let now = Instant::now();
    let mut list = vec![
        facts("deploy", Status::Idle, now, None),
        facts("review", Status::Idle, now, None),
        facts("shell", Status::Idle, now, None),
        facts("claude", Status::Idle, now, Some(folder("/w/api"))),
    ];
    list[0].pinned = true;
    list[1].pinned = true;
    let rows = rows(&numbered(list), &[], None, &[], now);
    let gaps: Vec<bool> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| gap_before(i.checked_sub(1).map(|p| &rows[p]), r))
        .collect();
    // deploy, review | shell (gap), [api] (its own), claude.
    assert_eq!(gaps, [false, false, true, false, false]);
}

/// Note 60 §2: a waiting row shows its question cut to one line; the whole question is in
/// the row's tooltip, on its own line under the name (and the title, when it says more).
#[test]
fn a_waiting_rows_tooltip_has_its_whole_question() {
    let question = "Do you want to make this edit to src/auth/session_store.rs? (y/n)";
    assert_eq!(
        row_tip("api", None, Some(question)).as_deref(),
        Some(format!("api\n{question}").as_str())
    );
    assert_eq!(
        row_tip("api", Some("Editing auth"), Some(question)).as_deref(),
        Some(format!("api\nEditing auth\n{question}").as_str())
    );
    // Not waiting (no question): as before, the title only when it says more.
    assert_eq!(
        row_tip("fuxx-cli", Some("zsh \u{2014} fuxx-cli"), None).as_deref(),
        Some("fuxx-cli\nzsh \u{2014} fuxx-cli")
    );
    assert_eq!(row_tip("fuxx-cli", Some("fuxx-cli"), None), None);
    assert_eq!(
        row_tip("fuxx-cli", None, Some("  ")),
        None,
        "a blank question"
    );
}

/// An idle row's mark (dot or ring) and its name describe the same terminal: the one it is
/// named after, not the rollup's (any idle one); a busier row's mark is the rollup's.
#[test]
fn an_idle_rows_dot_is_its_named_terminals() {
    // Terminal 1 (the rollup's pick, at its prompt) and 2 (focused, named after, runs a
    // server) are both idle.
    let running = |id: u64| id == 2;
    assert!(row_running(Status::Idle, Some(1), Some(2), running));
    assert!(!row_running(Status::Idle, Some(2), Some(1), running));
    // Not idle: the subject's (the mark there isn't the idle one).
    assert!(row_running(Status::Working, Some(2), Some(1), running));
    assert!(!row_running(Status::Waiting, Some(1), Some(2), running));
    assert!(
        !row_running(Status::Idle, None, None, running),
        "no terminal"
    );
}

#[test]
fn initials_are_the_first_letters_of_the_first_two_words() {
    assert_eq!(initials("New Fuxxpace"), "NF");
    assert_eq!(initials("John Cena"), "JC");
    assert_eq!(initials("api-server"), "AS");
    assert_eq!(initials("web_blog.v2 extra"), "WB");
    assert_eq!(initials("fuxx"), "F");
    assert_eq!(initials("  my   app  "), "MA");
    assert_eq!(initials("éclair"), "É");
    // No letters or digits: its first character; nothing: nothing.
    assert_eq!(initials("╭∩╮"), "╭");
    assert_eq!(initials("   "), "");
}

/// M11r, back since part 10 of the chores after M11q (your words: "it has colorful avatars,
/// why we dont do that?").
#[test]
fn an_avatar_takes_the_tab_colour_else_a_stable_one_from_the_name() {
    assert_eq!(avatar_color(Some(TabColor::Red), "api"), TabColor::Red);
    assert_eq!(avatar_color(Some(TabColor::Grey), "api"), TabColor::Grey);
    assert_eq!(avatar_color(None, "api"), avatar_color(None, "api"));
    let names = [
        "a",
        "b",
        "c",
        "api",
        "web",
        "John Cena",
        "New Fuxxpace",
        "x1",
        "x2",
        "x3",
    ];
    let picks: Vec<TabColor> = names.iter().map(|n| avatar_color(None, n)).collect();
    assert!(picks.iter().all(|&c| c != TabColor::Grey), "never grey");
    let mut distinct = picks.clone();
    distinct.sort_by_key(|&c| c as usize);
    distinct.dedup();
    assert!(
        distinct.len() >= 4,
        "names spread over the colours: {picks:?}"
    );
}

/// Part 10 of the chores after M11q (your words: "the dot (on left) is too big and no gap
/// just like in right"): an idle dot is the small dot in a disc of the row's own colour (the
/// gap), as before M11al; working keeps its halo, Done its check on the row's colour.
#[test]
fn an_idle_badge_is_a_small_dot_in_the_rows_colour() {
    let (row, grey, green) = (
        Rgb {
            r: 20,
            g: 20,
            b: 30,
        },
        Rgb {
            r: 150,
            g: 150,
            b: 150,
        },
        Rgb {
            r: 80,
            g: 200,
            b: 90,
        },
    );
    let idle = BadgeLook::Dot {
        color: grey,
        halo: false,
    };
    assert_eq!(badge_fill(idle, row), (row, true), "the disc is the row's");
    let working = BadgeLook::Dot {
        color: green,
        halo: true,
    };
    assert_eq!(
        badge_fill(working, row),
        (fuxx_ui::theme::mix(row, green, 0.35), false)
    );
    assert_eq!(badge_fill(BadgeLook::Check(grey), row), (row, true));
}

#[test]
fn the_title_says_what_it_does_under_the_name_after_the_note_and_before_who_and_where() {
    let now = Instant::now();
    let line = |f: WorkspaceFacts| {
        let rows = rows(&numbered(vec![f]), &[], None, &[], now);
        line_two(session(&rows[0]))
    };
    let mut f = facts("claude", Status::Working, now, None);
    f.title = Some("✳ Fix the sidebar drag");
    f.folder = Some("~/api".into());
    assert_eq!(
        line(f),
        Some(LineTwo::Title("✳ Fix the sidebar drag".into()))
    );
    // The same as the name: nothing more to say, so who · where.
    let mut same = facts("claude", Status::Idle, now, None);
    same.title = Some("claude");
    same.folder = Some("~/api".into());
    let (who, place) = (Who::Shell("zsh".into()), Some("api".into()));
    assert_eq!(line(same), Some(LineTwo::WhoWhere { who, place }));
    // A note and a question still come first.
    let mut noted = facts("build", Status::Working, now, None);
    noted.title = Some("cargo");
    noted.note = Some("3 of 7");
    assert_eq!(line(noted), Some(LineTwo::Note("3 of 7".into())));
    let mut asking = facts("claude", Status::Waiting, now, None);
    asking.title = Some("✳ Fix");
    asking.question = Some("Proceed?");
    assert_eq!(
        line(asking),
        Some(LineTwo::Waiting(Some("Proceed?".into())))
    );
}

/// M11al §2.4: a row says who and where in a folder's group too (where it is now; the
/// header no longer stands in for it), in a host's group and out of any; its title still
/// comes first.
#[test]
fn rows_in_and_out_of_groups_say_who_and_where() {
    let now = Instant::now();
    let row = |f: WorkspaceFacts| {
        let rows = rows(&numbered(vec![f]), &[], None, &[], now);
        rows.into_iter()
            .find_map(|r| match r {
                SidebarRow::Workspace(s) => Some(s),
                _ => None,
            })
            .unwrap()
    };
    let placed = |group| {
        let mut f = facts("api", Status::Idle, now, group);
        f.folder = Some("~/api".into());
        f
    };
    let api = LineTwo::WhoWhere {
        who: Who::Shell("zsh".into()),
        place: Some("api".into()),
    };
    let in_folder = row(placed(Some(folder("/api"))));
    assert_eq!(line_two(&in_folder), Some(api.clone()));
    assert_eq!(row_height(&in_folder), SIDEBAR_ROW_TWO);
    let in_host = row(placed(Some(GroupKey::Host("box".into()))));
    assert_eq!(line_two(&in_host), Some(api.clone()));
    let out = row(placed(None));
    assert_eq!(line_two(&out), Some(api.clone()));
    let mut pinned = placed(Some(folder("/api")));
    pinned.pinned = true;
    assert_eq!(line_two(&row(pinned)), Some(api));
    // Its title still shows in the group.
    let mut titled = placed(Some(folder("/api")));
    titled.title = Some("vim");
    assert_eq!(line_two(&row(titled)), Some(LineTwo::Title("vim".into())));
}

/// A header says who waits inside; its branch moved to the Changes tab's bar (M11v).
#[test]
fn a_header_knows_who_waits_inside() {
    let now = Instant::now();
    let mut a = facts("a", Status::Waiting, now, Some(folder("/api")));
    a.color = Some(TabColor::Teal);
    let b = facts("b", Status::Waiting, now, Some(folder("/api")));
    let c = facts("c", Status::Idle, now, Some(folder("/api")));
    let d = facts("d", Status::Idle, now, Some(folder("/api")));
    let rows = rows(
        &numbered(vec![a, b, c, d]),
        &[folder("/api")],
        None,
        &[],
        now,
    );
    let h = header(&rows[0]);
    assert_eq!(h.waiting, 2);
    // Closed, it says how many wait (no avatars: their colours read as status lights).
    assert_eq!(closed_mark(h), Some(ClosedMark::Waiting(2)));
}

/// Chore (2026-11-17, "nothings running but sidebar is clored like somehting is actively
/// running"): colour means activity. Only Working keeps a bright dot (with its halo) and
/// Waiting its own colour; Done is a muted ✓, never a green dot; Idle is unchanged.
#[test]
fn a_badge_is_bright_only_while_something_happens() {
    let ui = fuxx_ui::theme::Theme::default().ui();
    assert_eq!(
        badge_look(Status::Working, true, &ui),
        BadgeLook::Dot {
            color: ui.ring_working,
            halo: true
        }
    );
    assert_eq!(
        badge_look(Status::Waiting, true, &ui),
        BadgeLook::Dot {
            color: ui.ring_waiting,
            halo: false
        }
    );
    for running in [true, false] {
        assert_eq!(
            badge_look(Status::Done, running, &ui),
            BadgeLook::Check(ui.text_dim)
        );
    }
    assert_eq!(
        badge_look(Status::Idle, true, &ui),
        BadgeLook::Dot {
            color: ui.text_dim,
            halo: false
        }
    );
    assert_eq!(
        badge_look(Status::Idle, false, &ui),
        BadgeLook::Dot {
            color: ui.text_faint,
            halo: false
        }
    );
}

/// A closed group shows its status, not who's inside: "N waiting", else Working's live mark
/// when one works, else Done's muted ✓, else nothing; open, nothing (its rows say it).
#[test]
fn a_closed_header_shows_its_status_and_nothing_when_all_idle() {
    let now = Instant::now();
    let closed = |statuses: &[Status]| {
        let facts: Vec<_> = statuses
            .iter()
            .enumerate()
            .map(|(i, &s)| {
                let mut f = facts("x", s, now, Some(folder("/api")));
                f.color = Some(TabColor::ALL[i % TabColor::ALL.len()]);
                f
            })
            .collect();
        let rows = rows(&numbered(facts), &[folder("/api")], None, &[], now);
        closed_mark(header(&rows[0]))
    };
    use Status::*;
    assert_eq!(closed(&[Idle, Waiting, Done]), Some(ClosedMark::Waiting(1)));
    assert_eq!(closed(&[Idle, Working]), Some(ClosedMark::Live(Working)));
    // Work in progress is never hidden behind a finished one's ✓ (Done is muted now).
    assert_eq!(
        closed(&[Idle, Working, Done]),
        Some(ClosedMark::Live(Working))
    );
    assert_eq!(closed(&[Done, Working]), Some(ClosedMark::Live(Working)));
    assert_eq!(closed(&[Idle, Done]), Some(ClosedMark::Done));
    assert_eq!(closed(&[Idle, Idle]), None);
    // Open: nothing after its name.
    let f = facts("x", Working, now, Some(folder("/api")));
    let rows = rows(&numbered(vec![f]), &[], None, &[], now);
    assert_eq!(closed_mark(header(&rows[0])), None);
}

/// In a folder's group, where it is now, whatever its status (M11al: a working one no
/// longer says "Cultivating…", its badge does).
#[test]
fn a_grouped_row_with_nothing_else_to_say_shows_where_it_is() {
    let now = Instant::now();
    let line = |status, here: Option<&str>| {
        let mut f = facts("shell", status, now, Some(folder("/api")));
        f.here = here.map(String::from);
        let rows = rows(&numbered(vec![f]), &[], None, &[], now);
        line_two(session(&rows[1]))
    };
    let at = |place: Option<&str>| {
        Some(LineTwo::WhoWhere {
            who: Who::Shell("zsh".into()),
            place: place.map(String::from),
        })
    };
    assert_eq!(line(Status::Idle, Some("~/api/src")), at(Some("src")));
    assert_eq!(line(Status::Done, Some("~/api")), at(Some("api")));
    assert_eq!(line(Status::Working, Some("~/api/src")), at(Some("src")));
    assert_eq!(line(Status::Idle, None), at(None));
}

/// M11bm: in a worktree a row says its branch over its title and who and where; what is asked of you still wins.
#[test]
fn a_row_in_a_worktree_says_its_branch() {
    let t0 = Instant::now();
    let label: SharedString = "codex".into();
    let row = |f: WorkspaceFacts| session(&rows(&[f], &[], None, &[], t0)[0]).clone();
    let there = |status| WorkspaceFacts {
        title: Some("vim"),
        branch: Some("fix-login"),
        ..facts(&label, status, t0, None)
    };
    let line = |f| line_two(&row(f));
    let branch = Some(LineTwo::Branch("fix-login".into()));
    assert_eq!(line(there(Status::Idle)), branch);
    assert_eq!(place_lines(&row(there(Status::Working))), ["fix-login"]);
    assert_eq!(line(there(Status::Waiting)), Some(LineTwo::Waiting(None)));
    let lost = WorkspaceFacts {
        lost: true,
        ..there(Status::Idle)
    };
    assert_eq!(line(lost), Some(LineTwo::NotLive));
    let noted = WorkspaceFacts {
        note: Some("3 of 7"),
        ..there(Status::Working)
    };
    assert_eq!(line(noted), Some(LineTwo::Note("3 of 7".into())));
    let running = WorkspaceFacts {
        still: 2,
        ..there(Status::Done)
    };
    assert_eq!(line(running), Some(LineTwo::Running(2)));
}
