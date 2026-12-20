use super::*;
use crate::restore::decode;
use std::path::{Path, PathBuf};

#[test]
fn a_file_without_the_right_sidebar_opens_it_closed_and_300_wide() {
    let saved = decode(r#"{"version":2,"sessions":[{}]}"#).expect("loads");
    let mut state = RightSidebarState::new();
    state.hidden = false;
    state.width = 410.0;
    state.load(&saved);
    assert!(state.hidden);
    assert_eq!(state.width, 300.0);
    // As saved: shown, and a width out of range comes back in it.
    let saved =
        decode(r#"{"version":2,"right_sidebar_hidden":false,"right_sidebar_width":1200.0}"#)
            .expect("loads");
    state.load(&saved);
    assert!(!state.hidden);
    assert_eq!(state.width, 560.0);
}

#[test]
fn an_agent_tab_is_followed_by_its_folder() {
    // Your report: "agent tab doesnt update the right panel": a terminal is followed, an agent
    // tab by its folder, a browser or file tab keeps what was followed.
    use crate::layout_model::{FileMode, TabKind};
    assert_eq!(Follow::of(&TabKind::Terminal(7)), Follow::Terminal(7));
    let agent = TabKind::Agent {
        provider: "claude".into(),
        cwd: PathBuf::from("/w/api"),
        conversation: None,
        mode: None,
        title: None,
        model: None,
        effort: None,
    };
    assert_eq!(Follow::of(&agent), Follow::Folder(PathBuf::from("/w/api")));
    let file = TabKind::File {
        path: PathBuf::from("/w/api/a.rs"),
        mode: FileMode::default(),
    };
    assert_eq!(Follow::of(&file), Follow::Keep);
    assert_eq!(Follow::of(&TabKind::Browser { url: None }), Follow::Keep);
}

#[test]
fn the_git_tab_hides_outside_a_repo() {
    // Your words: "hide git tab if the folder is not git". Only once that's known: while
    // the folder's root is being looked up the tab stays (no flicker).
    assert_eq!(
        Panel::shown(Some(false), true),
        vec![Panel::Files, Panel::Activity, Panel::Agents]
    );
    assert_eq!(Panel::shown(Some(true), true), Panel::ALL.to_vec());
    assert_eq!(
        Panel::shown(None, true),
        Panel::ALL.to_vec(),
        "not known yet"
    );
    // Changes chosen in a folder that isn't a repo: Files shows.
    assert_eq!(Panel::Changes.shown_as(Some(false), false), Panel::Files);
    assert_eq!(Panel::Changes.shown_as(None, false), Panel::Changes);
    assert_eq!(
        Panel::Activity.shown_as(Some(false), false),
        Panel::Activity
    );
}

#[test]
fn panels_are_files_changes_activity_and_load_by_key() {
    assert_eq!(
        Panel::ALL,
        [Panel::Files, Panel::Changes, Panel::Activity, Panel::Agents]
    );
    let labels = Panel::ALL.map(Panel::label);
    assert_eq!(labels, ["Files", "Changes", "Activity", "Agents"]);
    let keys = Panel::ALL.map(Panel::key);
    assert_eq!(keys, ["files", "changes", "activity", "agents"]);
    for panel in Panel::ALL {
        assert_eq!(Panel::from_key(Some(panel.key())), panel);
    }
    assert_eq!(Panel::from_key(Some("changes")), Panel::Changes);
    // Missing or unknown (a newer or hand-edited file): Files.
    assert_eq!(Panel::from_key(None), Panel::Files);
    assert_eq!(Panel::from_key(Some("bogus")), Panel::Files);
    assert_eq!(Panel::from_key(Some("Changes")), Panel::Files);
    assert_eq!(Panel::default(), Panel::Files);
    // Loaded with the rest of the sidebar's state.
    let mut state = RightSidebarState::new();
    let saved = decode(r#"{"version":2,"right_sidebar_panel":"activity"}"#).expect("loads");
    state.load(&saved);
    assert_eq!(state.panel, Panel::Activity);
    state.load(&decode(r#"{"version":2}"#).expect("loads"));
    assert_eq!(state.panel, Panel::Files);
}

#[test]
fn its_width_stays_between_220_and_560() {
    assert_eq!(clamp(Some(100.0)), 220.0);
    assert_eq!(clamp(Some(900.0)), 560.0);
    assert_eq!(clamp(Some(333.0)), 333.0);
    assert_eq!(clamp(None), 300.0);
    assert_eq!(clamp(Some(f32::NAN)), 300.0);
}

#[test]
fn its_left_edge_follows_the_pointer() {
    // M11al §6.7: the pointer is on the 1 px hairline left of the panel, and the panel
    // ends where the card does, `CARD_INSET` short of the window's right. In a 1280 pt
    // window, the pointer at x = 971.5 (the middle of the line at 971) makes it 300 wide
    // (972 to 1272); 80 left, 80 wider.
    assert_eq!(width_for_edge(1280.0, 971.5), 300.0);
    assert_eq!(width_for_edge(1280.0, 891.5), 380.0);
    // Never past its bounds.
    assert_eq!(width_for_edge(1280.0, 1270.0), 220.0);
    assert_eq!(width_for_edge(1280.0, 10.0), 560.0);
}

#[test]
fn a_local_terminal_folder_is_its_report_else_the_kernels_else_where_it_started() {
    let report = Some(PathBuf::from("/a/reported"));
    let cwd = || Some(PathBuf::from("/a/cwd"));
    let project = Some(PathBuf::from("/a/project"));
    let got = resolve_folder(report.clone(), false, cwd, project.clone());
    assert_eq!(got.as_deref(), Some(Path::new("/a/reported")));
    let got = resolve_folder(None, false, cwd, project.clone());
    assert_eq!(got.as_deref(), Some(Path::new("/a/cwd")));
    let got = resolve_folder(None, false, || None, project.clone());
    assert_eq!(got.as_deref(), Some(Path::new("/a/project")));
    assert_eq!(resolve_folder(None, false, || None, None), None);
}

#[test]
fn an_ssh_terminal_folder_is_only_what_it_reported() {
    // The kernel's answer and the start folder are this Mac's, not the far machine's.
    let asked = std::cell::Cell::new(false);
    let cwd = || {
        asked.set(true);
        Some(PathBuf::from("/local/cwd"))
    };
    let project = Some(PathBuf::from("/local/project"));
    assert_eq!(resolve_folder(None, true, cwd, project.clone()), None);
    assert!(!asked.get(), "no kernel lookup for an ssh terminal");
    let got = resolve_folder(Some(PathBuf::from("/srv/app")), true, || None, project);
    assert_eq!(got.as_deref(), Some(Path::new("/srv/app")));
}

#[test]
fn a_narrow_window_keeps_the_panes_200_wide() {
    // Room for it: drawn as wide as saved.
    assert_eq!(drawn_width(300.0, 1280.0, 240.0), 300.0);
    // 700 wide with the left sidebar's 240: the card is flush against the sidebar and
    // `CARD_INSET` from the window's right, the card's left edge and the hairline take 1
    // each, the panes keep 200, so 250 is drawn.
    assert_eq!(drawn_width(300.0, 700.0, 240.0), 250.0);
    // Without the left sidebar (the card `CARD_INSET` from the window's left too): 500
    // wide leaves it 282.
    assert_eq!(drawn_width(300.0, 518.0, 0.0), 300.0);
    assert_eq!(drawn_width(300.0, 500.0, 0.0), 282.0);
    assert_eq!(drawn_width(560.0, 500.0, 0.0), 282.0);
    // Too narrow for any of it: none drawn, never less.
    assert_eq!(drawn_width(300.0, 300.0, 240.0), 0.0);
    assert_eq!(PANE_COLUMN_MIN, 200.0);
}

/// Where the hairline left of the panel is drawn (its left x) for a panel `width` wide in
/// a window `window_width` wide (M11al §3.2): the panel runs to the card's outer right,
/// `CARD_INSET` from the window's right, the 1 px line just left of it.
fn hairline_left(window_width: f32, width: f32) -> f32 {
    window_width - CARD_INSET - width - HAIRLINE
}

/// The panes' width from inside the card's 1 px left edge to the hairline (M11al §3.1: the
/// card is flush against a shown left sidebar `left` wide, else `CARD_INSET` from the
/// window's left).
fn panes_width(width: f32, window_width: f32, left: f32) -> f32 {
    let card_left = if left > 0.0 { left } else { CARD_INSET };
    let line = if width > 0.0 {
        hairline_left(window_width, width)
    } else {
        window_width - CARD_INSET
    };
    line - card_left - HAIRLINE
}

#[test]
fn width_for_edge_puts_the_hairline_under_the_pointer() {
    // M11al §6.7: the 6 pt grab strip is centred on the hairline, so the pointer is on the
    // line: the panel's width for pointer x puts the line's middle at x, less than half a
    // point off (the old maths, a 6 pt gap's middle, missed it by exactly that). The same
    // with the left sidebar hidden or 290 wide: the panel's right is the card's, which no
    // left sidebar moves.
    let window = 1280.0;
    for left in [0.0, 290.0] {
        for x in [720.0, 760.25, 900.5, 971.5, 1000.0, 1050.0] {
            let width = width_for_edge(window, x);
            // Room for it in this window: drawn as wide as it is.
            assert_eq!(
                drawn_width(width, window, left),
                width,
                "x {x}, left {left}"
            );
            let middle = hairline_left(window, width) + HAIRLINE / 2.0;
            assert!(
                (middle - x).abs() < 0.5,
                "x {x}, left {left}: the hairline's middle at {middle}"
            );
        }
    }
}

#[test]
fn drawn_width_keeps_the_panes_their_minimum() {
    // An 800 pt window beside a 290 pt left sidebar: 300 drawn, the panes keep at least
    // `PANE_COLUMN_MIN`.
    let drawn = drawn_width(300.0, 800.0, 290.0);
    assert_eq!(drawn, 300.0);
    assert!(panes_width(drawn, 800.0, 290.0) >= PANE_COLUMN_MIN);
    // Narrower: the panel gives way, the panes keep exactly their minimum.
    for (window, left) in [(520.0, 290.0), (700.0, 290.0), (600.0, 0.0), (450.0, 0.0)] {
        let drawn = drawn_width(560.0, window, left);
        assert!(drawn > 0.0 && drawn < 560.0, "{window}, {left}: {drawn}");
        assert_eq!(
            panes_width(drawn, window, left),
            PANE_COLUMN_MIN,
            "{window}, {left}"
        );
    }
    // 520 beside 290 leaves the panel 20 (520 − 290 − 200 − `CARD_INSET` − the card's left
    // edge − the hairline).
    assert_eq!(drawn_width(300.0, 520.0, 290.0), 20.0);
    // No room left for it: none drawn (never less), the panes keep the whole card.
    for (window, left) in [(499.0, 290.0), (440.0, 240.0), (217.0, 0.0), (200.0, 0.0)] {
        assert_eq!(drawn_width(300.0, window, left), 0.0, "{window}, {left}");
    }
    assert!(panes_width(0.0, 499.0, 290.0) >= PANE_COLUMN_MIN);
}

#[test]
fn it_refreshes_on_a_new_terminal_or_every_two_seconds() {
    use std::time::{Duration, Instant};
    let now = Instant::now();
    // Never looked up, or for another terminal: now.
    assert!(lookup_due(None, 7, now));
    assert!(lookup_due(Some((6, now)), 7, now));
    // The same terminal: once 2 s have passed.
    assert!(!lookup_due(
        Some((7, now)),
        7,
        now + Duration::from_millis(1999)
    ));
    assert!(lookup_due(Some((7, now)), 7, now + REFRESH));
}

#[test]
fn a_failed_status_backs_off_to_30_s_and_a_good_one_resets_it() {
    let mut wait = REFRESH;
    let mut seen = Vec::new();
    for _ in 0..6 {
        wait = back_off(wait, false);
        seen.push(wait.as_secs());
    }
    assert_eq!(seen, [4, 8, 16, 30, 30, 30]);
    assert_eq!(back_off(wait, true), REFRESH);
    assert_eq!(back_off(REFRESH, true), REFRESH);
}

fn entry(name: &str, is_dir: bool) -> DirEntry {
    DirEntry {
        name: name.into(),
        is_dir,
    }
}

fn mark_of(files: &FilesPanel, rel: &str) -> Option<Mark> {
    let tree = files.tree.as_ref().unwrap();
    tree.rows("")
        .into_iter()
        .find(|r| r.rel == Path::new(rel))
        .and_then(|r| r.mark)
}

fn shown(files: &FilesPanel) -> Vec<String> {
    let tree = files.tree.as_ref().unwrap();
    tree.rows("")
        .into_iter()
        .map(|r| r.rel.display().to_string())
        .collect()
}

/// git's answer to "which repo is this folder in": a top folder (a repo's root), "not a
/// repo" (exit 128, or no git: the folder is the root), or no answer (failed, slower than
/// the cap): no root, to ask again later.
#[test]
fn a_root_is_a_repo_s_top_else_the_folder_and_no_answer_is_none() {
    let real = Path::new("/w/app/src");
    assert_eq!(
        root_from(real, Some(Some(PathBuf::from("/w/app")))),
        Some((PathBuf::from("/w/app"), true, Some(PathBuf::from("src"))))
    );
    assert_eq!(
        root_from(real, Some(None)),
        Some((real.to_path_buf(), false, Some(PathBuf::new())))
    );
    assert_eq!(root_from(real, None), None);
}

/// A folder's root lookup that got no answer leaves it un-rooted: it is asked again on a
/// later tick, each time waiting longer (`back_off`: 4, 8 … s); another folder at once.
#[test]
fn files_asks_for_an_unanswered_root_again_backing_off() {
    let folder = Path::new("/w/app/src");
    let s = Duration::from_secs;
    let now = Instant::now();
    let mut files = FilesPanel::new();
    assert!(files.needs_root(folder, now), "a new folder at once");
    files.folder = Some(folder.to_path_buf());
    files.rooting = true;
    assert!(!files.needs_root(folder, now), "under way");
    files.unanswered(now);
    assert!(!files.rooting);
    assert!(files.tree.is_none(), "un-rooted");
    assert!(!files.needs_root(folder, now + s(3)));
    assert!(
        files.needs_root(folder, now + s(4)),
        "asked again after 4 s"
    );
    files.rooting = true;
    files.unanswered(now + s(4));
    assert!(!files.needs_root(folder, now + s(11)));
    assert!(files.needs_root(folder, now + s(12)), "then after 8 s");
    assert!(files.needs_root(Path::new("/w/other"), now + s(2)));
    // Answered: rooted, not asked again for this folder.
    files.rooted(PathBuf::from("/w/app"), true, Some(PathBuf::from("src")));
    assert!(!files.needs_root(folder, now + s(60)));
}

#[test]
fn a_failed_git_answer_keeps_the_last_marks_and_ignored_files() {
    let root = PathBuf::from("/repo");
    let mut files = FilesPanel::new();
    files.rooted(root.clone(), true, None);
    let good = Listed {
        entries: vec![entry("a.rs", false)],
        more: 0,
        ignored: Some(HashSet::from([PathBuf::from("target")])),
        nested: HashSet::new(),
    };
    let marks = HashMap::from([(PathBuf::from("a.rs"), Mark::Modified)]);
    files.refreshing = true;
    assert!(files.apply_refresh(&root, vec![(PathBuf::new(), good)], Some(marks)));
    assert_eq!(mark_of(&files, "a.rs"), Some(Mark::Modified));
    assert_eq!(files.wait, REFRESH);
    // git timed out on both: the listing shows `target` (unfiltered), status said nothing.
    let failed = Listed {
        entries: vec![entry("target", true), entry("a.rs", false)],
        more: 0,
        ignored: None,
        nested: HashSet::new(),
    };
    files.refreshing = true;
    assert!(files.apply_refresh(&root, vec![(PathBuf::new(), failed)], None));
    assert!(!files.refreshing);
    assert_eq!(mark_of(&files, "a.rs"), Some(Mark::Modified), "marks kept");
    assert_eq!(shown(&files), ["a.rs"], "target stays hidden");
    assert_eq!(files.wait, Duration::from_secs(4), "backed off");
    // A good answer again: applied, and the wait is 2 s again.
    assert!(files.apply_refresh(&root, Vec::new(), Some(HashMap::new())));
    assert_eq!(mark_of(&files, "a.rs"), None);
    assert_eq!(files.wait, REFRESH);
    // Another root's answer is dropped.
    assert!(!files.apply_refresh(Path::new("/other"), Vec::new(), None));
    assert_eq!(files.wait, REFRESH);
}

/// Opening a folder by click, → or Return shows its kept listing at once and lists it
/// again in the background (the tree asks for nothing: Task 6 review), so a file made in
/// it while it was closed shows.
#[test]
fn opening_a_folder_with_a_kept_listing_lists_it_again() {
    let mut files = FilesPanel::new();
    files.rooted(PathBuf::from("/repo"), true, None);
    let tree = files.tree.as_mut().unwrap();
    tree.relist(
        PathBuf::new(),
        vec![entry("docs", true), entry("src", true)],
        0,
    );
    tree.toggle(Path::new("src"));
    tree.relist(PathBuf::from("src"), vec![entry("main.rs", false)], 0);
    tree.collapse(Path::new("src"));
    // Opened again (a click): no Want, its rows at once, and a re-list of it.
    let (want, list) = files.act(|tree, _| tree.toggle(Path::new("src")));
    assert_eq!(want, None);
    assert_eq!(list, vec![PathBuf::from("src")]);
    assert_eq!(shown(&files), ["docs", "src", "src/main.rs"]);
    // Closed (Return): nothing to list.
    let (want, list) = files.act(|tree, _| tree.toggle(Path::new("src")));
    assert_eq!((want, list), (None, vec![]));
    // → on it: opened again, listed again.
    files.tree.as_mut().unwrap().select(Path::new("src"));
    let (_, list) = files.act(|tree, query| tree.expand_selected(query));
    assert_eq!(list, vec![PathBuf::from("src")]);
    // A folder never listed: the tree asks, and it is listed once.
    let (want, list) = files.act(|tree, _| tree.toggle(Path::new("docs")));
    assert_eq!(want, Some(Want::List(PathBuf::from("docs"))));
    assert_eq!(list, vec![PathBuf::from("docs")]);
    // A move opens nothing: nothing to list.
    let (want, list) = files.act(|tree, query| {
        tree.select_next(query);
        None
    });
    assert_eq!((want, list), (None, vec![]));
}

#[test]
fn a_collapsed_root_is_remembered_across_a_re_root() {
    let (repo, other) = (PathBuf::from("/repo"), PathBuf::from("/other"));
    let mut files = FilesPanel::new();
    files.rooted(repo.clone(), true, Some(PathBuf::from("src")));
    files.tree.as_mut().unwrap().set_root_collapsed(true);
    // A cd elsewhere: that root starts open.
    files.rooted(other.clone(), true, None);
    assert!(!files.tree.as_ref().unwrap().root_collapsed());
    // Back: collapsed as it was left, its folders remembered too.
    files.rooted(repo, true, None);
    let tree = files.tree.as_ref().unwrap();
    assert!(tree.root_collapsed());
    assert!(tree.expanded_set().expanded.contains(Path::new("src")));
    assert!(tree.rows("").is_empty());
    // And the other root comes back open.
    files.rooted(other, true, None);
    assert!(!files.tree.as_ref().unwrap().root_collapsed());
}

/// M11ac: the panel follows the focused pane's file tab: a new one (or the same one after
/// a terminal had the focus) is revealed once, with its unlisted folders to list; while it
/// stays, the tree is left to the keys and clicks; a terminal focused keeps the selection;
/// a file outside the root changes nothing.
#[test]
fn files_follows_the_active_file_tab_once_per_change() {
    let mut files = FilesPanel::new();
    let (repo, src) = (PathBuf::from("/repo"), PathBuf::from("src"));
    files.rooted(repo, true, Some(src.clone()));
    let tree = |f: &FilesPanel| f.tree.as_ref().unwrap().selected().map(Path::to_path_buf);
    assert_eq!(files.follow(None), None);
    assert_eq!(tree(&files), Some(src.clone()));
    let guide = Path::new("/repo/docs/guide.md");
    files.reveal = None;
    assert_eq!(files.follow(Some(guide)), Some(vec![PathBuf::from("docs")]));
    assert_eq!(tree(&files), Some(PathBuf::from("docs/guide.md")));
    assert_eq!(files.reveal, Some(ScrollStrategy::Nearest));
    // Still the same tab: the tree is the user's (a key moved the selection).
    files.tree.as_mut().unwrap().select(Path::new("src"));
    assert_eq!(files.follow(Some(guide)), None);
    assert_eq!(tree(&files), Some(src.clone()));
    // A terminal: the selection stays. Back to the file: revealed again.
    assert_eq!(files.follow(None), None);
    assert_eq!(tree(&files), Some(src.clone()));
    assert!(files.follow(Some(guide)).is_some());
    assert_eq!(tree(&files), Some(PathBuf::from("docs/guide.md")));
    // Outside the root: nothing.
    assert_eq!(files.follow(Some(Path::new("/elsewhere/x.md"))), None);
    assert_eq!(tree(&files), Some(PathBuf::from("docs/guide.md")));
}

/// Review fix: the frame only asks whether a follow is due (`wants_follow`, a read); the
/// follow itself runs outside the frame. Due for a file (or none) not yet followed under
/// this root; never without a tree.
#[test]
fn a_follow_is_due_only_for_a_change() {
    let mut files = FilesPanel::new();
    let guide = Path::new("/repo/docs/guide.md");
    assert!(!files.wants_follow(Some(guide)), "no tree yet");
    files.rooted(PathBuf::from("/repo"), true, None);
    assert!(
        !files.wants_follow(None),
        "nothing followed, nothing focused"
    );
    assert!(files.wants_follow(Some(guide)));
    files.follow(Some(guide));
    assert!(!files.wants_follow(Some(guide)), "followed");
    assert!(files.wants_follow(None), "a terminal now");
    files.follow(Some(Path::new("/elsewhere/x.md")));
    assert!(
        !files.wants_follow(Some(Path::new("/elsewhere/x.md"))),
        "outside: settled"
    );
    files.rooted(PathBuf::from("/other"), true, None);
    assert!(
        files.wants_follow(Some(Path::new("/elsewhere/x.md"))),
        "a new root"
    );
}

/// Every colour a Files row draws over its fills (`side`, hovered, selected) reaches
/// `MARK_MIN` on each, in every built-in theme (Task 1 review: the tints and git marks on
/// the hovered and selected fills; M11al Task 10: those are now `side_hover` and
/// `side_selected`).
#[test]
fn type_tints_and_marks_read_on_every_files_row_fill() {
    use crate::ui_tokens::contrast;
    let mut failures = vec![];
    for (name, theme) in crate::theme::every_theme() {
        let ui = theme.ui();
        let fills = [
            ("side", ui.side),
            ("side_hover", ui.side_hover),
            ("side_selected", ui.side_selected),
        ];
        // (The icons chore, 2026-12-04: the type tints are gone; files show their logos.)
        let marks = [Mark::Modified, Mark::Added, Mark::Deleted]
            .map(|m| (format!("{m:?}"), mark_color(m, &theme)));
        for (what, ink) in &marks {
            for (fill_name, fill) in fills {
                let ratio = contrast(*ink, fill);
                if ratio < MARK_MIN {
                    failures.push(format!("{name}: {what} on {fill_name} is {ratio:.2}"));
                }
            }
        }
    }
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

#[test]
fn the_rows_inks_are_the_marks() {
    // (Part 4: the tree's icons are one quiet grey; the type tints are the palette's.)
    for (name, theme) in crate::theme::every_theme() {
        let inks = RowInks::of(&theme);
        for mark in [Mark::Modified, Mark::Added, Mark::Deleted] {
            assert_eq!(
                inks.mark(mark),
                mark_color(mark, &theme),
                "{name}: {mark:?}"
            );
        }
    }
}

/// Part 4: no chevron column; each level is 16 pt, and a guide runs down the middle of
/// that level's 16 pt icon (from the pill's left: its 12 pt padding, then the levels).
#[test]
fn guides_sit_at_each_ancestor_level_s_icon_centre() {
    assert!(guides(0).is_empty(), "none at the top level");
    // At the 12 pt icon's centre (the Git tab's size since 2026-11-22).
    // Down the middle of the Files tree's 14 pt icons (the fold motion chore: "slighly bigger").
    assert_eq!(guides(1), vec![19.0]);
    assert_eq!(guides(3), vec![19.0, 35.0, 51.0]);
}

/// Part 4 (Files A): only changed files carry colour, a file's name and its letter; a
/// deleted file's name is struck through; a folder holding changes only shows a dot.
#[test]
fn a_changed_file_is_coloured_and_a_folder_with_changes_gets_a_dot() {
    let file = |m| mark_look(false, m);
    let folder = |m| mark_look(true, m);
    assert_eq!(file(None), MarkLook::default(), "unchanged: plain");
    assert_eq!(folder(None), MarkLook::default());
    assert_eq!(
        file(Some(Mark::Modified)),
        MarkLook {
            tail: Some("M"),
            name_marked: true,
            struck: false
        }
    );
    assert_eq!(
        file(Some(Mark::Added)),
        MarkLook {
            tail: Some("A"),
            name_marked: true,
            struck: false
        }
    );
    assert_eq!(
        file(Some(Mark::Deleted)),
        MarkLook {
            tail: Some("D"),
            name_marked: true,
            struck: true
        }
    );
    for m in [Mark::Modified, Mark::Added, Mark::Deleted] {
        assert_eq!(
            folder(Some(m)),
            MarkLook {
                tail: Some("\u{2022}"),
                name_marked: false,
                struck: false
            },
            "{m:?}: a dot, the name plain"
        );
    }
}

/// Part 4: one system for the three panels (note 73): 28 pt rows, a 42 pt header, 14 / 12 pt
/// text, 16 pt icons, pills inset 6 pt so everything starts on the 12 pt edge.
#[test]
fn the_switch_shows_each_panel_as_an_icon_with_its_name_in_the_tooltip() {
    // Your call (2026-11-20): "a full width tab with icons only, tooltip for the label".
    use crate::icons::Icon;
    assert_eq!(
        Panel::ALL.map(Panel::icon),
        [Icon::Folder, Icon::GitCompare, Icon::Activity, Icon::Users]
    );
    assert_eq!(
        Panel::ALL.map(Panel::label),
        ["Files", "Changes", "Activity", "Agents"]
    );
}

#[test]
fn the_panels_share_one_set_of_sizes() {
    // M11al §6.5: roomier rows, pills inset 10 with 12 inside, names 13.5.
    assert_eq!((PILL_INSET, PILL_PAD, PILL_RADIUS), (10.0, 12.0, 9.0));
    // (The Git tab's rows are smaller since 2026-11-20: `changes_panel::GIT_*`.)
    assert_eq!(NAME, crate::changes_panel::GIT_NAME);
    // The designer's redesign (your words: "yes build it"): one quiet field 30 tall, 8 in
    // from the sides, corners 8.
    assert_eq!((FILTER, FILTER_RADIUS, FILTER_SIDE), (30.0, 8.0, 8.0));
    // A plain 36 pt header row (no repo card), Changes' 8 more for its bar; the folder's
    // name a button padded 6, so its words land on the 12 pt edge.
    assert_eq!(HEADER, 36.0);
    assert_eq!(crate::changes_panel::HEADER, 44.0);
    assert_eq!(TITLE_PAD, 6.0);
    // The tabs: no track, 28 pt squares as the pane tabs, corners 8, 2 apart, 8 from the
    // strip's side, left-aligned.
    assert_eq!((SWITCH_SIDE, SWITCH_GAP, SWITCH_SEGMENT), (8.0, 2.0, 28.0));
    assert_eq!(SWITCH_SEGMENT_RADIUS, 8.0);
    assert_eq!(SWITCH_SEGMENT, crate::tab_bar::TAB);
    // The Git tab's sizes (2026-11-22).
    assert_eq!((TEXT, SMALL, TITLE), (12.0, 11.0, 14.0));
    assert_eq!(ICON, 12.0);
    // The Files tree slightly bigger (the fold motion chore, your words: "make the file tree on the right bar
    // slighly bigger"): its own rows, names and icons; Changes and Activity keep the sizes above.
    assert_eq!((FILE_ROW, FILE_NAME, FILE_ICON), (26.0, 13.0, 14.0));
    // A row's content starts 22 in (10 + 12); the headers keep the 12 pt edge.
    assert_eq!(PILL_INSET + PILL_PAD, 22.0);
    assert_eq!(EDGE, 12.0);
    assert_eq!((HEADER_BUTTON, HEADER_ICON), (26.0, 15.0));
    assert_eq!(INDENT, 16.0);
}

#[test]
fn the_root_s_path_is_home_relative_and_cut_at_its_start() {
    let home = Some(Path::new("/Users/me"));
    let root = Path::new("/Users/me/code/proj/fuxx-cli");
    let all = |_: &str| true;
    assert_eq!(root_path_line(root, home, all), "~/code/proj/fuxx-cli");
    // Room for 17 characters: its start cut at a folder boundary (not `…de/proj/fuxx-cli`,
    // which a cut by characters would give).
    let room = |n: usize| move |s: &str| s.chars().count() <= n;
    assert_eq!(root_path_line(root, home, room(17)), "…/proj/fuxx-cli");
    assert_eq!(root_path_line(root, home, room(14)), "…/fuxx-cli");
    assert_eq!(root_path_line(root, home, room(10)), "…/fuxx-cli");
    // No whole folder fits: cut by characters, never shorter than the folder's own name.
    assert_eq!(root_path_line(root, home, room(9)), "…fuxx-cli");
    let none = |_: &str| false;
    assert_eq!(root_path_line(root, home, none), "…fuxx-cli");
    // A full path outside the home folder is cut the same way.
    let long = Path::new("/private/var/folders/5n96dq4xpg82l70gnjh0000gp/T/fuxx-ui-shots-files");
    assert_eq!(
        root_path_line(long, home, room(30)),
        "…/T/fuxx-ui-shots-files"
    );
    // Outside the home folder: the whole path; the home folder itself: ~.
    assert_eq!(root_path_line(Path::new("/tmp/x"), home, all), "/tmp/x");
    assert_eq!(root_path_line(Path::new("/Users/me"), home, all), "~");
}

#[test]
fn agents_panel_only_while_an_agent_is_followed() {
    assert_eq!(
        Panel::shown(Some(true), false),
        [Panel::Files, Panel::Changes, Panel::Activity]
    );
    assert_eq!(
        Panel::shown(Some(false), true),
        [Panel::Files, Panel::Activity, Panel::Agents]
    );
    assert_eq!(Panel::Agents.shown_as(Some(true), false), Panel::Files);
    assert_eq!(Panel::Agents.shown_as(None, true), Panel::Agents);
    assert_eq!(Panel::Changes.shown_as(Some(false), true), Panel::Files);
    assert_eq!(Panel::Agents.icon(), crate::icons::Icon::Users);
}

#[test]
fn an_agent_tab_lists_its_agent_and_folder_only_when_recorded() {
    use crate::layout_model::TabKind;
    use crate::right_sidebar_agents::agent_sessions_of;
    let agent = |provider: &str| TabKind::Agent {
        provider: provider.into(),
        cwd: PathBuf::from("/w/api"),
        conversation: None,
        mode: None,
        title: None,
        model: None,
        effort: None,
    };
    assert_eq!(
        agent_sessions_of(&agent("claude")),
        Some(("claude".to_string(), PathBuf::from("/w/api")))
    );
    // A Native tab's id names its protocol too; the record keeps the agent's plain name (review finding 1).
    assert_eq!(
        agent_sessions_of(&agent("claude+native")),
        Some(("claude".to_string(), PathBuf::from("/w/api")))
    );
    assert_eq!(
        agent_sessions_of(&agent("codex+native")),
        Some(("codex".to_string(), PathBuf::from("/w/api")))
    );
    assert_eq!(agent_sessions_of(&agent("agy")), None);
    assert_eq!(agent_sessions_of(&agent("my-own-agent")), None);
    assert_eq!(agent_sessions_of(&TabKind::Terminal(3)), None);
}

#[test]
fn the_agents_scope_loads_with_the_sidebar() {
    use crate::agent_sessions::Scope;
    let mut state = RightSidebarState::new();
    assert_eq!(state.agents_scope, Scope::Project);
    let saved = decode(r#"{"version":2,"right_sidebar_agents_scope":"all"}"#).expect("loads");
    state.load(&saved);
    assert_eq!(state.agents_scope, Scope::All);
    state.load(&decode(r#"{"version":2}"#).expect("loads"));
    assert_eq!(state.agents_scope, Scope::Project);
}

#[test]
fn agents_chosen_refreshes_files_at_once() {
    // With Agents chosen but no agent tab followed, Files stands in: "refresh now" must reach it.
    let mut state = RightSidebarState::new();
    state.panel = Panel::Agents;
    state.files.refreshed = Some(std::time::Instant::now());
    state.refresh_now();
    assert!(state.files.refreshed.is_none());
}

#[test]
fn the_agents_list_is_made_only_once_its_panel_shows() {
    use crate::right_sidebar_agents::agents_group_wanted;
    assert!(agents_group_wanted(Panel::Agents, false));
    assert!(!agents_group_wanted(Panel::Agents, true), "sidebar closed");
    assert!(!agents_group_wanted(Panel::Files, false));
}
