use super::*;

fn sure(path: &str) -> Place {
    Place {
        path: path.into(),
        sure: true,
    }
}

fn guessed(path: &str) -> Place {
    Place {
        sure: false,
        ..sure(path)
    }
}

/// `/r/app` with worktree `b` inside it, and `/r/web`.
fn git(dir: &Path) -> Option<Git> {
    match dir.to_str()? {
        "/r/app" | "/r/web" => Some(Git::Main),
        "/r/app/.worktrees/b" => Some(Git::Worktree),
        _ => None,
    }
}

fn sets(sets: &[&[&str]]) -> Vec<Vec<PathBuf>> {
    let set = |s: &&[&str]| s.iter().map(PathBuf::from).collect();
    sets.iter().map(set).collect()
}

#[test]
fn a_turn_is_kept_as_the_worktrees_it_worked_in() {
    let turns = [
        vec![
            sure("/r/app/.worktrees/b/src/a.rs"),
            sure("/r/app/.worktrees/b"),
            sure("/tmp/x"),
        ],
        vec![sure("/tmp/only")],
        vec![sure("/r/web/a.ts"), sure("/r/app/src/a.rs")],
    ];
    let kept = tops(&turns, &git);
    assert_eq!(
        kept,
        sets(&[&["/r/app/.worktrees/b"], &["/r/app", "/r/web"]])
    );
}

/// Twenty turns in one worktree are one line in the sessions file.
#[test]
fn a_set_is_kept_once_where_it_came_last() {
    let (b, web) = (sure("/r/app/.worktrees/b"), sure("/r/web"));
    let turns = [vec![b.clone()], vec![web], vec![b.clone()], vec![b]];
    let kept = tops(&turns, &git);
    assert_eq!(kept, sets(&[&["/r/app/.worktrees/b"], &["/r/web"]]));
}

#[test]
fn a_guess_counts_for_a_worktree_only() {
    let turns = [vec![
        guessed("/r/app/src/a.rs"),
        guessed("/r/app/.worktrees/b/a.rs"),
    ]];
    assert_eq!(tops(&turns, &git), sets(&[&["/r/app/.worktrees/b"]]));
}

#[test]
fn what_was_kept_stands_in_until_the_chat_is_in() {
    let kept = sets(&[&["/r/app/.worktrees/b"]]);
    let stood_in = vec![vec![sure("/r/app/.worktrees/b")]];
    let web = vec![vec![sure("/r/web")]];
    assert_eq!(turns_or_kept(Vec::new(), false, Some(&kept)), stood_in);
    assert_eq!(turns_or_kept(web.clone(), false, Some(&kept)), stood_in);
    assert_eq!(turns_or_kept(web.clone(), true, Some(&kept)), web);
    assert_eq!(turns_or_kept(web.clone(), false, None), web);
    assert!(turns_or_kept(Vec::new(), true, Some(&[])).is_empty());
}

#[test]
fn only_a_whole_chat_says_an_agent_worked_nowhere() {
    let b = sets(&[&["/r/app/.worktrees/b"]]);
    assert_eq!(next(Vec::new(), false, None), None, "not known yet");
    assert_eq!(next(Vec::new(), true, None), Some(Vec::new()));
    assert_eq!(next(Vec::new(), true, Some(&b)), None, "kept as it is");
    assert_eq!(next(b.clone(), false, None), Some(b.clone()));
    assert_eq!(next(b.clone(), true, Some(&b)), None, "no change");
}

#[test]
fn the_disk_tells_a_project_s_folder_from_a_worktree() {
    let dir = fuxx_base::test_temp::dir("worked-git");
    std::fs::create_dir_all(dir.join("app/.git")).unwrap();
    std::fs::create_dir_all(dir.join("b")).unwrap();
    std::fs::write(dir.join("b/.git"), "gitdir: x").unwrap();
    assert_eq!(on_disk(&dir.join("app")), Some(Git::Main));
    assert_eq!(on_disk(&dir.join("b")), Some(Git::Worktree));
    assert_eq!(on_disk(&dir), None);
    std::fs::remove_dir_all(&dir).unwrap();
}
