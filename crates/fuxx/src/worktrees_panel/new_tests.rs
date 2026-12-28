use std::path::Path;
use std::time::Instant;

use super::super::WorktreesPanel;
use super::super::rows::Known;
use super::*;
use crate::agent_detect::Found;
use fuxx_git::worktrees::Listed;

fn agent(preset: usize, name: &str, provider: Option<&'static str>, found: Found) -> AgentRow {
    AgentRow {
        preset,
        name: name.into(),
        provider,
        found,
    }
}

/// Claude is there, Codex isn't, Gemini is being looked for, and Mine has no tabs of its own.
fn agents() -> [AgentRow; 4] {
    [
        agent(0, "Claude", Some("claude"), Found::Yes),
        agent(1, "Codex", Some("codex"), Found::No),
        agent(2, "Gemini", Some("gemini"), Found::Checking),
        agent(3, "Mine", None, Found::Unknown),
    ]
}

fn paths(names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(PathBuf::from).collect()
}

#[test]
fn the_hint_says_where_and_what_is_copied() {
    let goes = "Goes in .fuxx/worktrees/x, on a new branch of the same name.";
    let said = |names: &[&str]| hint("x", &paths(names));
    assert_eq!(said(&[]), goes);
    assert_eq!(
        said(&[".env"]),
        format!("{goes} Copies .env (.worktreeinclude).")
    );
    assert_eq!(
        said(&[".env", ".env.local"]),
        format!("{goes} Copies .env and .env.local (.worktreeinclude).")
    );
    assert_eq!(
        said(&[".env", ".env.local", "a", "b", "c"]),
        format!("{goes} Copies .env, .env.local and 3 more (.worktreeinclude).")
    );
    let none = "Goes in .fuxx/worktrees/\u{2026}, on a new branch of the same name.";
    assert_eq!(hint("", &[]), none);
}

#[test]
fn a_bad_name_in_words() {
    let cases = [
        (BadName::Empty, "Type a name"),
        (BadName::Refused, "git doesn't take this name"),
        (BadName::Branch, "A branch has this name"),
        (
            BadName::Beside("feat/x".into()),
            "Branch feat/x is in the way",
        ),
        (BadName::Folder, ".fuxx/worktrees/feat is there already"),
        (
            BadName::Inside("old".into()),
            "old is a worktree: this would go inside it",
        ),
    ];
    for (bad, want) in cases {
        assert_eq!(words(&NotMade::Name(bad), "feat"), Said::Name(want.into()));
    }
}

#[test]
fn a_failure_in_words() {
    let form = |line: &str, left: Option<&str>| Said::Form {
        line: line.into(),
        left: left.map(PathBuf::from),
    };
    assert_eq!(
        words(&NotMade::NoCommit, "x"),
        form(
            "Commit something first: a worktree starts from a commit.",
            None
        )
    );
    assert_eq!(
        words(&NotMade::Git("fatal: no".into()), "x"),
        form("fatal: no\nNothing was made.", None)
    );
    let copy = NotMade::Copy {
        file: ".env".into(),
        why: "permission denied".into(),
    };
    let line = ".env couldn't be copied: permission denied. Nothing was made.";
    assert_eq!(words(&copy, "x"), form(line, None));
    let left = NotMade::Left {
        path: Some("/r/x".into()),
        why: "fatal: no".into(),
    };
    let line = "fatal: no\nNot all of it could be taken back. What is left is in /r/x.";
    assert_eq!(words(&left, "x"), form(line, Some("/r/x")));
    let left = NotMade::Left {
        path: None,
        why: "fatal: no".into(),
    };
    let line = "fatal: no\nNot all of it could be taken back: branch x is still there.";
    assert_eq!(words(&left, "x"), form(line, None));
}

#[test]
fn choices_leave_out_what_isnt_installed() {
    let names = [
        (Opens::Agent(0), "Claude"),
        (Opens::Agent(2), "Gemini"),
        (Opens::Agent(3), "Mine"),
        (Opens::Terminal, "Terminal"),
        (Opens::Nothing, "Nothing"),
    ];
    let want: Vec<_> = names.map(|(o, name)| (o, name.to_string())).into();
    assert_eq!(choices(&agents()), want);
}

#[test]
fn the_agent_used_last_is_chosen() {
    let agents = agents();
    assert_eq!(first_choice(&agents, "gemini"), Opens::Agent(2));
    assert_eq!(first_choice(&agents, "codex"), Opens::Agent(0), "not here");
    assert_eq!(first_choice(&agents[1..2], "codex"), Opens::Terminal);
}

/// What you picked stays, as long as it is there to pick.
#[test]
fn a_pick_stays_while_it_is_there() {
    let mut form = Form::new("/r".into(), "/r".into());
    let agents = agents();
    assert_eq!(form.opens(&agents, "claude"), Opens::Agent(0));
    form.picked = Some(Opens::Nothing);
    assert_eq!(form.opens(&agents, "claude"), Opens::Nothing);
    form.picked = Some(Opens::Agent(1));
    assert_eq!(form.opens(&agents, "claude"), Opens::Agent(0));
}

#[test]
fn escape_closes_an_open_list_first() {
    let mut form = Form::new("/r".into(), "/r".into());
    form.menu = Some(Menu::From);
    assert!(!form.escape());
    assert_eq!(form.menu, None);
    assert!(form.escape());
    form.making = true;
    assert!(!form.escape(), "git is at it");
}

/// Create waits for a name and for the branches.
#[test]
fn create_needs_a_name_and_the_branches() {
    let mut form = Form::new("/r".into(), "/r".into());
    form.offer = Some(Offer {
        main: "/r".into(),
        starts: vec![],
        copies: vec![],
    });
    assert!(!form.ready());
    form.name = "x".into();
    assert!(form.ready());
    form.making = true;
    assert!(!form.ready());
    form.making = false;
    form.offer = None;
    assert!(!form.ready());
}

/// Nothing can be made without it, so it stays said until Create reads again.
#[test]
fn a_silent_git_stays_said() {
    let mut form = Form::new("/r".into(), "/r".into());
    form.offered(None);
    assert_eq!(form.says(), Some("git gave no answer"));
    assert!(form.typed("x".into()));
    assert_eq!(form.says(), Some("git gave no answer"));
    assert!(form.ready(), "Create reads again");
    assert!(form.reads_again());
    assert_eq!((form.says(), form.ready()), (None, false));
    assert!(!form.reads_again(), "once");
    form.offered(Some(Offer {
        main: "/r".into(),
        starts: vec![],
        copies: vec![],
    }));
    assert_eq!((form.says(), form.ready()), (None, true));
}

/// What was wrong with one name says nothing of the next.
#[test]
fn typing_takes_what_was_said_away() {
    let mut form = Form::new("/r".into(), "/r".into());
    form.said = Some(("fatal: no".into(), None));
    assert!(!form.typed(String::new()), "the same name");
    assert_eq!(form.says(), Some("fatal: no"));
    assert!(form.typed("y".into()));
    assert_eq!((form.name.as_str(), form.says()), ("y", None));
}

/// The panel at `/r`, a git project with (or, bare, without) a main folder.
fn panel(main: bool) -> WorktreesPanel {
    let mut panel = WorktreesPanel::new();
    panel.follow(Path::new("/r"));
    let pass = panel.begin(Instant::now(), Vec::new()).unwrap();
    let listed = Listed {
        path: "/r".into(),
        head: "1".into(),
        branch: None,
        main,
        lock: None,
    };
    let known = Known {
        home: "/r".into(),
        listed: vec![listed],
        ..Known::default()
    };
    panel.list(pass, known);
    panel
}

#[test]
fn plus_needs_a_main_folder() {
    assert_eq!(panel(true).makes_in(), Some(Path::new("/r")));
    assert_eq!(panel(false).makes_in(), None);
    assert_eq!(WorktreesPanel::new().makes_in(), None, "not listed yet");
    // git's own folder is elsewhere, and says nothing of a working one.
    let mut apart = panel(true);
    apart.known.as_mut().unwrap().home = "/r.git".into();
    assert_eq!(apart.makes_in(), Some(Path::new("/r")));
}

/// A look at another project costs nothing typed here.
#[test]
fn each_project_keeps_its_form() {
    let mut there = panel(true);
    let mut form = Form::new("/r".into(), "/r".into());
    form.typed("fix".into());
    form.menu = Some(Menu::From);
    there.forms.push(form);
    assert!(there.form_shown().is_some());
    there.follow(Path::new("/other"));
    assert!(there.form_shown().is_none());
    there.project = Some("/other".into());
    assert!(there.form_shown().is_none(), "not over another project");
    let other = Form::new("/other".into(), "/other".into());
    there.forms.push(other);
    assert_eq!(there.form_shown().unwrap().name, "");
    there.follow(Path::new("/r"));
    there.project = Some("/r".into());
    let form = there.form_shown().expect("kept");
    assert_eq!((form.name.as_str(), form.menu), ("fix", None));
    // Closed, the other project's stays.
    there.close_form();
    assert!(there.form_shown().is_none());
    assert_eq!(there.forms.len(), 1);
}
