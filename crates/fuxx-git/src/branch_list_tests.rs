use super::*;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

fn local(name: &str, up: Option<&str>, track: Track, date: i64) -> LocalRef {
    LocalRef {
        name: name.into(),
        upstream: up.map(String::from),
        track,
        date,
        subject: format!("{name} did it"),
        commit: name.into(),
        worktree: None,
    }
}
fn remote(name: &str, date: i64) -> RemoteRef {
    RemoteRef {
        name: name.into(),
        date,
        subject: format!("{name} did it"),
        author: "Ann".into(),
    }
}
fn labels(rows: &[Row]) -> Vec<&str> {
    rows.iter().map(|r| r.label.as_str()).collect()
}
fn sample() -> (Vec<LocalRef>, Vec<RemoteRef>) {
    (
        vec![
            local("main", Some("origin/main"), Track::Even, 100),
            local("spike", None, Track::None, 150),
            local(
                "feature/rows",
                Some("origin/feature/rows"),
                Track::Diverged {
                    ahead: 2,
                    behind: 1,
                },
                300,
            ),
        ],
        vec![
            remote("main", 100),
            remote("feature/rows", 300),
            remote("fix-login", 400),
            remote("old-one", 50),
        ],
    )
}

#[test]
fn refs_parse_with_their_tracking() {
    let out = "refs/heads/main\0refs/remotes/origin/main\0\x001700000300\n\
                   refs/heads/feature/rows\0refs/remotes/origin/feature/rows\0[ahead 2, behind 1]\x001700000200\n\
                   refs/heads/spike\0\0\x001700000100\n\
                   refs/heads/fix/cache\0refs/remotes/origin/fix/cache\0[gone]\x001700000050\n\
                   refs/remotes/origin/HEAD\0\0\x001700000300\n\
                   refs/remotes/origin/main\0\0\x001700000300\n\
                   refs/remotes/origin/feature/rows\0\0\x001700000200\n\
                   refs/remotes/origin/fix/cache\0\0\x001700000050\n\
                   refs/remotes/origin/fix-login\0\0\x001700000400\n";
    let (local, origin) = parse_refs(out);
    assert_eq!(
        local.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(),
        ["main", "feature/rows", "spike", "fix/cache"]
    );
    assert_eq!(local[0].track, Track::Even);
    assert_eq!(
        local[1].track,
        Track::Diverged {
            ahead: 2,
            behind: 1
        }
    );
    assert_eq!(
        (local[2].upstream.as_deref(), &local[2].track),
        (None, &Track::None)
    );
    assert_eq!(local[3].track, Track::Gone);
    assert_eq!(
        origin.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(),
        ["main", "feature/rows", "fix/cache", "fix-login"]
    );
}

#[test]
fn rows_put_the_current_first_then_local_then_origin_by_date() {
    let (l, o) = sample();
    let rows = rows(
        &Head::Branch("main".into()),
        &l,
        &o,
        &HashMap::new(),
        &HashMap::new(),
    );
    assert_eq!(
        labels(&rows),
        ["main", "feature/rows", "spike", "fix-login", "old-one"]
    );
    assert_eq!(rows[0].mark, Mark::Current);
    assert_eq!(
        rows[1].mark,
        Mark::Diverged {
            ahead: 2,
            behind: 1
        }
    );
    assert_eq!(rows[2].mark, Mark::LocalOnly);
    assert!(!rows[2].origin_section);
    assert!(rows[3].origin_section && rows[4].origin_section);
    assert_eq!(rows[3].target, Target::Origin("fix-login".into()));
    assert_eq!(rows[1].target, Target::Local("feature/rows".into()));
}

#[test]
fn a_branch_pushed_without_an_upstream_is_on_origin() {
    let l = vec![
        local("main", None, Track::None, 1),
        local("spike", None, Track::None, 2),
    ];
    let o = vec![remote("spike", 2)];
    let pushed = HashMap::from([("spike".to_string(), (1u32, 0u32))]);
    let rows = rows(
        &Head::Branch("main".into()),
        &l,
        &o,
        &pushed,
        &HashMap::new(),
    );
    let spike = rows.iter().find(|r| r.label == "spike").unwrap();
    assert_eq!(
        spike.mark,
        Mark::Diverged {
            ahead: 1,
            behind: 0
        }
    );
    assert!(!rows.iter().any(|r| r.origin_section));
}

#[test]
fn detached_and_unborn_heads() {
    let (l, o) = sample();
    let rows_d = rows(
        &Head::Detached("abc1234".into()),
        &l,
        &o,
        &HashMap::new(),
        &HashMap::new(),
    );
    assert_eq!(rows_d[0].label, "detached at abc1234");
    assert_eq!(rows_d[0].mark, Mark::Current);
    assert!(!selectable(&rows_d[0]));
    assert!(
        rows_d
            .iter()
            .filter(|r| !r.origin_section)
            .skip(1)
            .all(selectable)
    );
    assert_eq!(rows_d.iter().filter(|r| !r.origin_section).count(), 4);

    let rows_u = rows(
        &Head::Unborn("trunk".into()),
        &[],
        &[],
        &HashMap::new(),
        &HashMap::new(),
    );
    assert_eq!(labels(&rows_u), ["trunk"]);
    assert_eq!(rows_u[0].mark, Mark::Current);
    assert!(!rows_u.iter().any(|r| r.origin_section));
}

#[test]
fn conflicts_disable_a_row_and_count_the_overlap() {
    let dirty = [
        ("src/a.rs", FileState::Staged),
        ("notes.txt", FileState::Modified),
        ("new.rs", FileState::New),
    ];
    let dirty = HashMap::from(dirty.map(|(path, state)| (PathBuf::from(path), state)));
    let changed: HashSet<PathBuf> = ["src/a.rs", "new.rs", "src/b.rs"].map(PathBuf::from).into();
    let hit = in_way(&dirty, &changed);
    let want = [("new.rs", FileState::New), ("src/a.rs", FileState::Staged)];
    assert_eq!(hit, want.map(|(path, state)| (PathBuf::from(path), state)));
    let l = vec![
        local("main", None, Track::None, 2),
        local("feature/old", None, Track::None, 1),
    ];
    let conflicts = HashMap::from([("feature/old".to_string(), [hit.clone(), hit].concat())]);
    let rows = rows(
        &Head::Branch("main".into()),
        &l,
        &[],
        &HashMap::new(),
        &conflicts,
    );
    let old = rows.iter().find(|r| r.label == "feature/old").unwrap();
    assert_eq!(old.conflict, Some(4));
    assert!(!selectable(old));
    assert_eq!(conflict_text(3), "conflict 3 file(s)");
}

/// What a row says under its name, and where its branch is open.
#[test]
fn rows_carry_their_last_commit() {
    let out = "refs/heads/feat\0\0\x005\0Fix\ta \u{1f980}\0Ann\0/w/feat\0abc\n\
               refs/remotes/origin/fix\0\0\x006\0Mend it\0Ben\0\0def\n";
    let (local, origin) = parse_refs(out);
    let head = Head::Branch("main".into());
    let rows = rows(&head, &local, &origin, &HashMap::new(), &HashMap::new());
    let feat = &rows[1];
    assert_eq!((feat.subject.as_str(), feat.date), ("Fix\ta \u{1f980}", 5));
    assert_eq!(feat.author, None);
    assert_eq!(feat.worktree, Some(PathBuf::from("/w/feat")));
    assert_eq!(local[0].commit, "abc");
    let fix = &rows[2];
    assert_eq!((fix.subject.as_str(), fix.date), ("Mend it", 6));
    assert_eq!(fix.author.as_deref(), Some("Ben"));
}

#[test]
fn the_box_filters_and_offers_a_typed_name() {
    let l = vec![
        local("main", None, Track::None, 2),
        local("feature/rows", None, Track::None, 1),
    ];
    let o = vec![remote("fix-login", 5)];
    let rows = rows(
        &Head::Branch("main".into()),
        &l,
        &o,
        &HashMap::new(),
        &HashMap::new(),
    );
    let idx = rows.iter().position(|r| r.label == "feature/rows").unwrap();
    assert_eq!(visible(&rows, "rows"), [idx]);
    assert_eq!(visible(&rows, "").len(), 3);
    assert_eq!(typed_name(&rows, "rows").as_deref(), Some("rows"));
    assert_eq!(typed_name(&rows, "fix-login"), None);
    assert_eq!(typed_name(&rows, "  "), None);
}

#[test]
fn marks_and_confirmation_copy() {
    assert_eq!(
        mark_text(&Mark::Diverged {
            ahead: 2,
            behind: 1
        })
        .as_deref(),
        Some("↑2 ↓1")
    );
    assert_eq!(
        mark_text(&Mark::Diverged {
            ahead: 2,
            behind: 0
        })
        .as_deref(),
        Some("↑2")
    );
    assert_eq!(mark_text(&Mark::Even).as_deref(), Some("✓"));
    assert_eq!(mark_text(&Mark::LocalOnly).as_deref(), Some("local only"));
    assert_eq!(
        mark_text(&Mark::UpstreamGone).as_deref(),
        Some("upstream gone")
    );
    assert_eq!(mark_text(&Mark::Current).as_deref(), Some("current"));
    assert_eq!(mark_text(&Mark::None), None);
    assert_eq!(
        running_line(&["Claude Code".into()]).as_deref(),
        Some("Claude Code is running in this folder")
    );
    assert_eq!(
        running_line(&["a".into(), "b".into()]).as_deref(),
        Some("2 programs are running in this folder")
    );
    assert_eq!(running_line(&[]), None);
    assert_eq!(
        confirm_lines("feature/rows", &["Claude Code".into()], 3, 2),
        [
            "Switch to feature/rows?",
            "Claude Code is running in this folder",
            "3 uncommitted file(s) come along",
            "2 commit(s) on no branch: after switching they are only in the reflog"
        ]
    );
    assert_eq!(confirm_lines("main", &[], 0, 0), ["Switch to main?"]);
}
