use super::super::test_kit::{Kit, Repo};
use super::*;
use crate::branch_switcher::Step;

/// On main, with done and spike beside it: main has all of done, and spike has a commit of its own.
fn repo(name: &str) -> Option<(Repo, Kit)> {
    let repo = Repo::new(name)?;
    repo.git(&["branch", "done"]);
    repo.git(&["switch", "-q", "-c", "spike"]);
    repo.commit("b.txt", "b\n");
    repo.git(&["switch", "-q", "main"]);
    let kit = Kit::real(&repo.root);
    Some((repo, kit))
}

/// Lights `name` and opens its menu.
fn menu_of(kit: &mut Kit, name: &str) {
    for _ in 0..5 {
        if kit.lit().as_deref() == Some(name) {
            return kit.keys("right");
        }
        kit.keys("down");
    }
    panic!("no {name}");
}

/// The box in the row, its text, and the words under it.
fn renaming(kit: &mut Kit) -> Option<(String, Option<String>)> {
    kit.update(|p, cx| {
        let rename = p.rename.as_ref()?;
        let text = rename.input.read(cx).text().to_string();
        Some((text, rename.why.clone()))
    })
}

#[test]
fn a_new_name_is_typed_in_the_row() {
    let Some((repo, mut kit)) = repo("rename") else {
        return println!("skipped: no git");
    };
    repo.git(&["branch", "-m", "spike", "try/spike"]);
    kit.update(|p, cx| p.read_again(cx));
    kit.look();
    menu_of(&mut kit, "try/spike");
    // Copy name, Rename: Delete can't be chosen.
    kit.keys("up enter");
    assert_eq!(renaming(&mut kit), Some(("try/spike".into(), None)));
    // Its last part is selected: typing replaces that.
    kit.write("ring two");
    kit.keys("enter");
    assert_eq!(repo.branches(), ["done", "main", "try/ring-two"]);
    assert_eq!(renaming(&mut kit), None);
    assert_eq!(kit.said().as_deref(), Some("Renamed to try/ring-two"));
    assert_eq!(kit.lit().as_deref(), Some("try/ring-two"), "it stays lit");
    assert!(kit.events().is_empty(), "the popup stays open");
    kit.write("do");
    assert_eq!(kit.read(|p| p.query.clone()), "do", "the box has the keys");
}

#[test]
fn esc_leaves_the_name_and_a_refusal_is_said_in_the_row() {
    let Some((repo, mut kit)) = repo("rename-no") else {
        return println!("skipped: no git");
    };
    menu_of(&mut kit, "spike");
    kit.keys("up enter");
    kit.write("done");
    kit.keys("enter");
    let taken = Some("A branch has this name".to_string());
    assert_eq!(renaming(&mut kit), Some(("done".into(), taken)));
    // Another try takes the words away; Esc leaves it as it was.
    kit.write("r");
    assert_eq!(renaming(&mut kit), Some(("doner".into(), None)));
    kit.keys("up down cmd-enter escape");
    assert_eq!(renaming(&mut kit), None);
    assert!(kit.events().is_empty());
    assert_eq!(kit.lit().as_deref(), Some("spike"));
    assert_eq!(repo.branches(), ["done", "main", "spike"]);
    kit.keys("escape");
    assert_eq!(kit.events().len(), 1, "then the popup closes");
}

#[test]
fn the_same_name_changes_nothing() {
    let Some((_repo, mut kit)) = repo("rename-same") else {
        return println!("skipped: no git");
    };
    menu_of(&mut kit, "spike");
    kit.keys("up enter enter");
    assert_eq!((renaming(&mut kit), kit.said()), (None, None));
}

#[test]
fn a_merged_branch_goes_after_the_question() {
    let Some((repo, mut kit)) = repo("delete") else {
        return println!("skipped: no git");
    };
    menu_of(&mut kit, "done");
    kit.keys("up enter");
    let step = kit.read(|p| match &p.step {
        Step::Delete(d) => (d.name.clone(), d.main.clone()),
        other => panic!("{other:?}"),
    });
    assert_eq!(step, ("done".to_string(), "main".to_string()));
    kit.keys("escape");
    assert_eq!(
        (kit.lit().as_deref(), repo.branches().len()),
        (Some("done"), 3)
    );
    menu_of(&mut kit, "done");
    kit.keys("up enter enter");
    assert_eq!(repo.branches(), ["main", "spike"]);
    assert_eq!(kit.said().as_deref(), Some("Deleted done"));
    assert_eq!(kit.lit().as_deref(), Some("spike"), "the next row");
    assert!(kit.events().is_empty(), "the popup stays open");
}

/// Someone commits to it between the question and the answer: it stays.
#[test]
fn a_refusal_is_in_the_foot_over_a_list_read_again() {
    let Some((repo, mut kit)) = repo("delete-moved") else {
        return println!("skipped: no git");
    };
    menu_of(&mut kit, "done");
    kit.keys("up enter");
    repo.git(&["update-ref", "refs/heads/done", "spike"]);
    let before = kit.read(|p| p.generation);
    kit.keys("enter");
    assert_eq!(repo.branches(), ["done", "main", "spike"]);
    assert_eq!(
        kit.said().as_deref(),
        Some("done has changed: it was left as it is")
    );
    assert!(kit.read(|p| p.step == Step::List && p.generation > before));
}

#[test]
fn how_far_ahead_is_counted_when_the_menu_opens() {
    let Some((_repo, mut kit)) = repo("ahead") else {
        return println!("skipped: no git");
    };
    let last = |kit: &mut Kit| kit.read(|p| p.menu_items().last().map(|i| i.said()));
    menu_of(&mut kit, "spike");
    assert_eq!(
        last(&mut kit).as_deref(),
        Some("Delete: 1 commit isn't in main")
    );
    kit.keys("escape");
    menu_of(&mut kit, "done");
    assert_eq!(last(&mut kit).as_deref(), Some("Delete…"));
}

#[test]
fn nothing_answers_while_git_is_at_it() {
    let Some((_repo, mut kit)) = repo("busy") else {
        return println!("skipped: no git");
    };
    menu_of(&mut kit, "done");
    kit.keys("up enter");
    kit.update(|p, _| p.busy = Some(DELETING.into()));
    kit.keys("escape enter right down cmd-enter");
    assert!(kit.read(|p| matches!(p.step, Step::Delete(_))));
    assert!(kit.events().is_empty());
}

#[test]
fn why_nothing_was_done_in_words() {
    let said = |no: NotDone| not_done(&no, "feat", "main");
    assert_eq!(
        said(NotDone::Moved),
        "feat has changed: it was left as it is"
    );
    assert_eq!(said(NotDone::Git("fatal: no".into())), "fatal: no");
    assert_eq!(
        said(NotDone::Rename(NoRename::OnOrigin)),
        "It is on origin too"
    );
    assert_eq!(
        said(NotDone::Delete(NoDelete::Ahead(2))),
        "2 commits aren't in main"
    );
}
