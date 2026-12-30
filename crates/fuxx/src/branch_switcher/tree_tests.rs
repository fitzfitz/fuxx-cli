use std::path::PathBuf;

use fuxx_git::branch_list::{FileState, InWay};
use fuxx_git::worktrees::BadName;

use super::super::job::Start;
use super::super::test_kit::{Kit, Repo, Told};
use super::*;
use crate::branch_switcher::Step;

/// On main with feat beside it, Claude and Codex installed, Codex used last.
fn repo(name: &str) -> Option<(Repo, Kit)> {
    let repo = Repo::new(name)?;
    repo.git(&["branch", "feat"]);
    let mut kit = Kit::real(&repo.root);
    kit.update(|p, _| {
        p.offers_are(Offers {
            all: vec![
                (Opens::Agent(0), "Claude".into()),
                (Opens::Agent(1), "Codex".into()),
                (Opens::Terminal, "Terminal".into()),
            ],
            first: Opens::Agent(1),
        })
    });
    Some((repo, kit))
}

fn tree(kit: &mut Kit) -> Tree {
    kit.read(|p| match &p.step {
        Step::Tree(tree) => tree.clone(),
        other => panic!("{other:?}"),
    })
}

#[test]
fn it_shows_the_folder_and_the_agent_used_last() {
    let Some((repo, mut kit)) = repo("tree") else {
        return println!("skipped: no git");
    };
    kit.keys("cmd-enter");
    let own = repo.root.join(".fuxx/worktrees/feat");
    assert_eq!(
        (tree(&mut kit).at, tree(&mut kit).opens),
        (own.clone(), Opens::Agent(1))
    );
    let mut after = |keys: &str| {
        kit.keys(keys);
        tree(&mut kit).opens
    };
    assert_eq!(after("right"), Opens::Terminal);
    assert_eq!(after("right"), Opens::Agent(0), "round");
    assert_eq!(after("left left"), Opens::Agent(1));
    kit.keys("enter");
    let job = Job {
        project: repo.root.clone(),
        main: repo.root.clone(),
        branch: "feat".into(),
        start: Start::Local,
        at: own,
        opens: Opens::Agent(1),
    };
    assert_eq!(kit.events(), [Told::Open(job)]);
}

#[test]
fn a_new_branch_is_made_with_it() {
    let Some((repo, mut kit)) = repo("tree-new") else {
        return println!("skipped: no git");
    };
    kit.write("my fix");
    kit.keys("cmd-enter");
    assert_eq!(tree(&mut kit).subject.name(), "my-fix");
    kit.keys("enter");
    let Told::Open(job) = kit.events().remove(0) else {
        panic!("not opened");
    };
    let from = "refs/heads/main".to_string();
    assert_eq!(job.start, Start::New { from });
    assert_eq!(job.at, repo.root.join(".fuxx/worktrees/my-fix"));
    assert_eq!(repo.branches(), ["feat", "main"], "the window makes it");
}

/// Something else is in its folder: the next free one.
#[test]
fn a_taken_folder_gives_the_next() {
    let Some((repo, mut kit)) = repo("tree-taken") else {
        return println!("skipped: no git");
    };
    let own = repo.root.join(".fuxx/worktrees/feat");
    std::fs::create_dir_all(own.join("x")).expect("take it");
    kit.keys("cmd-enter");
    assert_eq!(tree(&mut kit).at, repo.root.join(".fuxx/worktrees/feat-2"));
}

#[test]
fn the_folder_was_taken_meanwhile() {
    let Some((repo, mut kit)) = repo("tree-meanwhile") else {
        return println!("skipped: no git");
    };
    kit.keys("cmd-enter");
    let own = tree(&mut kit).at;
    kit.keys("enter");
    kit.update(|p, cx| p.opens(Some(own.clone()), cx));
    std::fs::create_dir_all(own.join("x")).expect("take it");
    let no = NotMade::Name(BadName::Folder);
    kit.update(|p, cx| p.not_opened(&no, "words".into(), cx));
    kit.look();
    assert_eq!(tree(&mut kit).at, repo.root.join(".fuxx/worktrees/feat-2"));
    assert_eq!(kit.said().as_deref(), Some(TAKEN));
    assert_eq!(
        kit.read(|p| p.opening.clone()),
        None,
        "it can be opened again"
    );
}

#[test]
fn while_it_is_made_only_esc_works() {
    let Some((_repo, mut kit)) = repo("tree-making") else {
        return println!("skipped: no git");
    };
    kit.keys("cmd-enter");
    kit.keys("enter");
    let at = tree(&mut kit).at;
    kit.update(|p, cx| p.opens(Some(at), cx));
    assert_eq!(kit.read(|p| p.doing()).as_deref(), Some("Creating\u{2026}"));
    kit.keys("enter right cmd-enter");
    assert_eq!(tree(&mut kit).opens, Opens::Agent(1), "nothing answers");
    assert_eq!(kit.events().len(), 1);
    kit.keys("escape");
    assert_eq!(kit.events()[1], Told::Cancel, "the popup closes");
}

/// Why nothing was made is said on the step, which can be tried again.
#[test]
fn a_failure_is_told_where_it_was_asked() {
    let Some((_repo, mut kit)) = repo("tree-failed") else {
        return println!("skipped: no git");
    };
    kit.keys("cmd-enter");
    kit.keys("enter");
    let at = tree(&mut kit).at;
    kit.update(|p, cx| p.opens(Some(at), cx));
    let no = NotMade::Git("no space left".into());
    kit.update(|p, cx| p.not_opened(&no, "no space left".into(), cx));
    kit.look();
    assert_eq!(tree(&mut kit).subject.name(), "feat");
    assert_eq!(kit.said().as_deref(), Some("no space left"));
    kit.keys("escape");
    assert_eq!((kit.lit().as_deref(), kit.said()), (Some("feat"), None));
}

/// A worktree nobody is in: what to open in it is asked, and nothing is made.
#[test]
fn one_that_is_there_is_only_opened() {
    let Some((repo, mut kit)) = repo("tree-there") else {
        return println!("skipped: no git");
    };
    let at = repo.root.join("beside");
    repo.git(&["worktree", "add", "-q", "beside", "feat"]);
    kit.update(|p, cx| p.read_again(cx));
    kit.look();
    kit.keys("enter");
    assert_eq!(tree(&mut kit).at, at);
    kit.keys("left enter");
    let Told::Open(job) = kit.events().remove(0) else {
        panic!("not opened");
    };
    assert_eq!((job.start, job.opens), (Start::There, Opens::Agent(0)));
}

#[test]
fn a_conflict_shows_its_files_and_leads_to_a_worktree() {
    let mut there = super::super::test_kit::snapshot("main", &["main", "feat", "old"]);
    let files: InWay = vec![
        ("a.rs".into(), FileState::Modified),
        ("b.rs".into(), FileState::New),
    ];
    there.dirty = files.iter().cloned().collect();
    let mut kit = Kit::seeded(there);
    kit.update(|p, _| {
        p.conflicts.insert("old".into(), files.clone());
        p.rebuild_rows();
    });
    kit.keys("down");
    assert_eq!(kit.lit().as_deref(), Some("old"), "it can be chosen");
    kit.keys("enter");
    let way = kit.read(|p| match &p.step {
        Step::Way(way) => way.files.clone(),
        other => panic!("{other:?}"),
    });
    assert_eq!(way, files);
    kit.keys("escape");
    assert!(kit.read(|p| p.step == Step::List));
    assert_eq!(kit.lit().as_deref(), Some("old"));
    for go in ["enter", "cmd-enter"] {
        kit.keys("enter");
        kit.keys(go);
        let at = PathBuf::from("/r/.fuxx/worktrees/old");
        assert_eq!(tree(&mut kit).at, at, "{go}");
        kit.keys("escape");
    }
}
