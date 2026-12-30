use std::path::Path;
use std::time::Instant;

use fuxx_git::worktrees::{BadName, Listed, Lock, NotMade, Start};

use super::super::delete::live;
use super::super::new::{Form, words};
use super::super::rows::Known;
use super::*;

const AT: &str = "/r/.fuxx/worktrees/x";

fn listed(path: &str, main: bool) -> Listed {
    Listed {
        path: path.into(),
        head: "1".into(),
        branch: Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into()),
        main,
        lock: None,
    }
}

fn known(home: &str, linked: &[&str]) -> Known {
    let linked = linked.iter().map(|path| listed(path, false));
    let all: Vec<_> = [listed(home, true)].into_iter().chain(linked).collect();
    let free = |_: &Listed| Placement::free();
    Known {
        home: home.into(),
        places: all.iter().map(free).collect(),
        listed: all,
        ..Known::default()
    }
}

/// A pass over the project at `home`.
fn read(panel: &mut WorktreesPanel, home: &str, linked: &[&str]) {
    panel.follow(Path::new(home));
    panel.read_anew();
    let pass = panel.begin(Instant::now(), Vec::new()).unwrap();
    panel.list(pass, known(home, linked));
}

/// The project `/r` with its form filled in.
fn filled() -> WorktreesPanel {
    let mut panel = WorktreesPanel::new();
    read(&mut panel, "/r", &["/r/a"]);
    let mut form = Form::new("/r".into(), "/r".into());
    form.name = "x".into();
    let start = |name: &str| Start {
        name: name.into(),
        full: format!("refs/heads/{name}"),
    };
    form.offer = Some(Offer {
        main: "/r".into(),
        starts: vec![start("master"), start("next")],
        copies: Vec::new(),
    });
    form.from = 1;
    panel.forms.push(form);
    panel
}

fn whole() -> Made {
    Made {
        at: listed(AT, false),
        left_out: Vec::new(),
        said: None,
    }
}

fn paths(panel: &WorktreesPanel) -> Vec<&Path> {
    panel.listed().map(|l| l.path.as_path()).collect()
}

fn notice(panel: &WorktreesPanel) -> Option<(&str, &str)> {
    match panel.question.as_ref()? {
        Question::Refused {
            words: Words { title, body, .. },
            ..
        } => Some((title, body)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn create_says_what_and_where() {
    let mut panel = filled();
    let attempt = panel.attempt().expect("begun");
    let want = Attempt {
        project: "/r".into(),
        main: "/r".into(),
        name: "x".into(),
        from: "refs/heads/next".into(),
        at: AT.into(),
    };
    assert_eq!(attempt, want);
    // No branch yet to choose from: from what is checked out, and git says there is no commit.
    let mut panel = filled();
    let form = panel.form_shown_mut().unwrap();
    form.offer.as_mut().unwrap().starts.clear();
    assert_eq!(panel.attempt().expect("begun").from, "HEAD");
}

#[test]
fn a_second_create_waits() {
    let mut panel = filled();
    assert_eq!(panel.being_made(), None);
    assert!(panel.attempt().is_some());
    assert_eq!(panel.being_made(), Some("x"));
    assert_eq!(panel.attempt(), None);
    // In another project too: one at a time in a window.
    read(&mut panel, "/other", &[]);
    assert_eq!(panel.being_made(), Some("x"));
    let mut form = Form::new("/other".into(), "/other".into());
    form.name = "y".into();
    form.offer = filled().forms.remove(0).offer;
    panel.forms.push(form);
    assert!(!panel.can_create());
    assert_eq!(panel.attempt(), None);
    // What is said there is no word on the one being made.
    let no = words(&NotMade::Name(BadName::Empty), "");
    let line = panel.not_made(Path::new("/other"), no);
    assert_eq!(line.as_deref(), Some("Type a name"));
    assert_eq!(panel.being_made(), Some("x"));
}

/// What isn't in the pass is taken for used, so neither Delete nor Clean up takes one being made.
#[test]
fn clean_up_leaves_one_being_made() {
    let now = known("/r", &["/r/a"]);
    assert_eq!(live(&now, &listed(AT, false), false), (true, Lock::None));
}

#[test]
fn a_bad_name_comes_back_under_the_field() {
    let mut panel = filled();
    panel.attempt().unwrap();
    let said = words(&NotMade::Name(BadName::Branch), "x");
    assert_eq!(
        panel.not_made(Path::new("/r"), said).as_deref(),
        Some("A branch has this name")
    );
    let form = panel.form_shown().expect("the form stays");
    assert_eq!((form.name.as_str(), form.making), ("x", false));
    assert_eq!(form.said, None);
    assert!(panel.attempt().is_some(), "and can be tried again");
    // Something may be left of it: the list is read again, not at the end of a long wait.
    assert!(panel.begin(Instant::now(), Vec::new()).is_some());
    panel.not_made(Path::new("/r"), words(&NotMade::Git("no".into()), "x"));
    assert!(panel.begin(Instant::now(), Vec::new()).is_some());
}

#[test]
fn a_failure_waits_for_its_project() {
    let mut panel = filled();
    panel.attempt().unwrap();
    read(&mut panel, "/other", &[]);
    assert_eq!(
        panel.not_made(
            Path::new("/r"),
            words(&NotMade::Git("fatal: no".into()), "x")
        ),
        None
    );
    assert!(
        panel.form_shown().is_none(),
        "not said over another project"
    );
    read(&mut panel, "/r", &["/r/a"]);
    let form = panel.form_shown().expect("said on coming back");
    let (line, _) = form.said.as_ref().expect("why");
    assert_eq!(line, "fatal: no\nNothing was made.");
}

/// Its row is there at once, so a tab in it doesn't look like another project; a pass begun before says nothing.
#[test]
fn a_new_one_is_listed_at_once() {
    let mut panel = filled();
    panel.attempt().unwrap();
    let pass = panel
        .begin(Instant::now(), Vec::new())
        .expect("Create reads anew");
    panel.made(Path::new("/r"), "x", &whole(), false);
    assert!(panel.forms.is_empty(), "the form closes");
    assert_eq!(panel.being_made(), None);
    assert_eq!(paths(&panel), ["/r", "/r/a", AT].map(Path::new));
    assert!(!panel.list(pass, known("/r", &["/r/a"])), "begun before");
    panel.follow(Path::new(AT));
    assert_eq!(paths(&panel).len(), 3, "still the same project");
    let known = panel.known.as_ref().unwrap();
    assert_eq!(known.places.len(), known.listed.len());
    assert_eq!(panel.open, None);
}

#[test]
fn nothing_shows_the_new_row() {
    let mut panel = filled();
    panel.toggle_section(false);
    panel.attempt().unwrap();
    panel.made(Path::new("/r"), "x", &whole(), true);
    assert_eq!(panel.open.as_deref(), Some(Path::new(AT)));
    assert!(!panel.folded(false), "Not in use unfolded");
    // Made under another project: nothing there moves.
    let mut panel = filled();
    panel.attempt().unwrap();
    read(&mut panel, "/other", &[]);
    panel.made(Path::new("/r"), "x", &whole(), true);
    assert_eq!((panel.open.as_deref(), paths(&panel).len()), (None, 1));
}

#[test]
fn what_went_wrong_beside_it_is_said_once() {
    let mut made = whole();
    let mut panel = filled();
    panel.attempt().unwrap();
    panel.made(Path::new("/r"), "x", &made, false);
    assert_eq!(notice(&panel), None);

    made.said = Some("husky: not found".into());
    made.left_out = vec![".env".into(), "certs/a.pem".into()];
    let mut panel = filled();
    panel.attempt().unwrap();
    panel.made(Path::new("/r"), "x", &made, false);
    let body = "git said: husky: not found\nNot copied: .env and certs/a.pem";
    assert_eq!(notice(&panel), Some(("x was made", body)));

    // Another project is shown: said once its own is.
    let mut panel = filled();
    panel.attempt().unwrap();
    read(&mut panel, "/other", &[]);
    panel.made(Path::new("/r"), "x", &made, false);
    assert_eq!(notice(&panel), None);
    read(&mut panel, "/r", &["/r/a", AT]);
    assert_eq!(notice(&panel), Some(("x was made", body)));
    panel.question = None;
    read(&mut panel, "/r", &["/r/a", AT]);
    assert_eq!(notice(&panel), None);
}

/// The branch popup makes one, whatever this tab shows.
#[test]
fn one_at_a_time_with_the_popup() {
    let mut panel = filled();
    assert!(panel.begin_job("feat/x"));
    assert_eq!(panel.being_made(), Some("feat/x"), "the + is dim");
    assert!(!panel.can_create());
    assert_eq!(panel.attempt(), None);
    assert!(!panel.begin_job("other"));
    panel.end_job(Path::new("/r"), "feat/x", Ok(&whole()), false);
    assert_eq!(panel.being_made(), None);
    // The other way round.
    assert!(panel.attempt().is_some());
    assert!(!panel.begin_job("feat/x"));
}

#[test]
fn a_popups_worktree_leaves_the_form() {
    let mut panel = filled();
    panel.begin_job("feat/x");
    panel.end_job(Path::new("/r"), "feat/x", Ok(&whole()), false);
    assert_eq!(paths(&panel), ["/r", "/r/a", AT].map(Path::new));
    let form = panel.form_shown().expect("half typed, and still there");
    assert_eq!((form.name.as_str(), form.from), ("x", 1));
}

/// The popup is closed by then; `told`: it isn't, and says it itself.
#[test]
fn a_popups_failure_is_said_here_once_it_is_closed() {
    let no = NotMade::Git("fatal: no".into());
    let fail = |panel: &mut WorktreesPanel, told| {
        panel.begin_job("feat/x");
        panel.end_job(Path::new("/r"), "feat/x", Err(&no), told);
    };
    let said = Some(("feat/x has no worktree", "fatal: no\nNothing was made."));
    let mut panel = filled();
    fail(&mut panel, true);
    assert_eq!((notice(&panel), panel.being_made()), (None, None));
    fail(&mut panel, false);
    assert_eq!(notice(&panel), said);
    // Another project is shown, or none yet: once its own is.
    let mut panel = WorktreesPanel::new();
    fail(&mut panel, false);
    read(&mut panel, "/other", &[]);
    assert_eq!(notice(&panel), None);
    read(&mut panel, "/r", &["/r/a"]);
    assert_eq!(notice(&panel), said);
}

/// The tab is closed while git is at it, and next opened from another project: what came of it waits for its own.
#[test]
fn what_nobody_saw_waits_for_its_project() {
    let no = NotMade::Git("no space left".into());
    let mut panel = filled();
    assert!(panel.begin_job("x"));
    panel.end_job(Path::new("/r"), "x", Err(&no), false);
    read(&mut panel, "/other", &[]);
    assert_eq!(notice(&panel), None);
    // Another one meanwhile, of a third project.
    assert!(panel.begin_job("y"));
    panel.end_job(Path::new("/third"), "y", Err(&no), false);
    read(&mut panel, "/r", &["/r/a"]);
    let title = |panel: &WorktreesPanel| notice(panel).map(|(title, _)| title.to_string());
    assert_eq!(title(&panel).as_deref(), Some("x has no worktree"));
    read(&mut panel, "/third", &[]);
    assert_eq!(title(&panel).as_deref(), Some("y has no worktree"));
}
