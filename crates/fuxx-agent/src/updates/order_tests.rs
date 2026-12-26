use super::*;
use std::cell::{Cell, RefCell};

const OLD: Version = Version(0, 174, 0);
const NEW: Version = Version(0, 180, 0);

/// What one install leaves on disk, and what it says.
type Install = (Option<Version>, Result<(), String>);

/// A stand-in program: the version on disk, what each install leaves there and says, and which version answers.
struct Stand {
    now: Cell<Option<Version>>,
    installs: RefCell<Vec<Install>>,
    asked: RefCell<Vec<Option<Version>>>,
    answers: fn(Option<Version>) -> bool,
}

impl Hands for Stand {
    fn version(&self) -> Option<Version> {
        self.now.get()
    }
    fn install(&self, to: Option<Version>) -> Result<(), String> {
        self.asked.borrow_mut().push(to);
        let (left, said) = self.installs.borrow_mut().remove(0);
        self.now.set(left);
        said
    }
    fn answers(&self) -> bool {
        (self.answers)(self.now.get())
    }
}

fn stand(installs: Vec<Install>, answers: fn(Option<Version>) -> bool) -> Stand {
    Stand {
        now: Cell::new(Some(OLD)),
        installs: RefCell::new(installs),
        asked: RefCell::default(),
        answers,
    }
}

#[test]
fn an_update_that_works_is_updated() {
    let s = stand(vec![(Some(NEW), Ok(()))], |_| true);
    assert_eq!(carry_out(&s, Some(NEW), true), Done::Updated(NEW));
    assert_eq!(*s.asked.borrow(), [Some(NEW)]);
}

#[test]
fn the_version_says_whether_it_changed_not_the_exit_code() {
    let s = stand(vec![(Some(NEW), Err("a warning".into()))], |_| true);
    assert_eq!(carry_out(&s, Some(NEW), true), Done::Updated(NEW));
    let s = stand(vec![(Some(OLD), Ok(()))], |_| true);
    let line = "It finished, but the version didn't change".to_string();
    assert_eq!(carry_out(&s, Some(NEW), true), Done::Failed(line));
}

#[test]
fn a_failed_update_says_the_updaters_line() {
    let s = stand(vec![(Some(OLD), Err("no space left".into()))], |_| true);
    let failed = Done::Failed("no space left".into());
    assert_eq!(carry_out(&s, Some(NEW), true), failed);
}

#[test]
fn an_updater_with_nothing_newer_changes_nothing() {
    let s = stand(vec![(Some(OLD), Ok(()))], |_| true);
    assert_eq!(carry_out(&s, None, false), Done::Same);
}

#[test]
fn a_version_that_doesnt_answer_is_put_back() {
    let s = stand(vec![(Some(NEW), Ok(())), (Some(OLD), Ok(()))], |v| {
        v == Some(OLD)
    });
    let back = Done::PutBack {
        bad: NEW,
        back: OLD,
    };
    assert_eq!(carry_out(&s, Some(NEW), true), back);
    assert_eq!(*s.asked.borrow(), [Some(NEW), Some(OLD)]);
}

#[test]
fn an_update_ended_half_way_puts_the_old_one_back_and_blames_no_version() {
    let line = "It took over 5 minutes";
    let half = || (None, Err(line.to_string()));
    let s = stand(vec![half(), (Some(OLD), Ok(()))], |_| true);
    let failed = Done::Failed(line.into());
    assert_eq!(carry_out(&s, Some(NEW), true), failed);
    assert_eq!(*s.asked.borrow(), [Some(NEW), Some(OLD)]);
    let s = stand(vec![half(), half()], |_| true);
    let gone = format!("{line}, and 0.174.0 couldn't be put back");
    assert_eq!(carry_out(&s, Some(NEW), true), Done::Failed(gone));
}

#[test]
fn a_newer_one_you_installed_meanwhile_stays() {
    for now in [NEW, Version(0, 181, 0)] {
        let s = stand(Vec::new(), |_| true);
        s.now.set(Some(now));
        assert_eq!(carry_out(&s, Some(NEW), true), Done::Same, "{now}");
        assert!(s.asked.borrow().is_empty(), "nothing is installed");
    }
}

#[test]
fn what_cant_be_put_back_is_said() {
    let s = stand(vec![(Some(NEW), Ok(()))], |_| false);
    assert_eq!(carry_out(&s, Some(NEW), false), Done::Stuck(NEW));
    let kept = (Some(NEW), Err("offline".into()));
    let s = stand(vec![(Some(NEW), Ok(())), kept], |_| false);
    assert_eq!(carry_out(&s, Some(NEW), true), Done::Stuck(NEW));
    // It said it went well and left nothing that starts: that version's doing.
    let s = stand(vec![(None, Ok(())), (Some(OLD), Ok(()))], |_| true);
    let back = Done::PutBack {
        bad: NEW,
        back: OLD,
    };
    assert_eq!(carry_out(&s, Some(NEW), true), back);
}

#[test]
fn an_update_fuxx_closed_in_the_middle_of_is_checked_at_the_next_start() {
    let settled = |now: Option<Version>, installs, answers| {
        let s = stand(installs, answers);
        s.now.set(now);
        (settle(&s, Some(OLD), Some(NEW), true), s.asked.take())
    };
    let never = |_| false;
    // It hadn't begun.
    assert_eq!(settled(Some(OLD), vec![], never), (Done::Same, vec![]));
    // It ended well without fuxx.
    let went = settled(Some(NEW), vec![], |_| true);
    assert_eq!(went, (Done::Updated(NEW), vec![]));
    // It left a version that doesn't answer.
    let back = Done::PutBack {
        bad: NEW,
        back: OLD,
    };
    let old = || vec![(Some(OLD), Ok(()))];
    let went = settled(Some(NEW), old(), never);
    assert_eq!(went, (back, vec![Some(OLD)]));
    // It left nothing that starts.
    let half = Done::Failed("fuxx closed before it ended".into());
    assert_eq!(settled(None, old(), never), (half, vec![Some(OLD)]));
}

#[test]
fn a_slow_first_answer_is_asked_once_more() {
    thread_local!(static ASKED: Cell<u32> = const { Cell::new(0) });
    let s = stand(vec![(Some(NEW), Ok(()))], |_| {
        ASKED.set(ASKED.get() + 1);
        ASKED.get() > 1
    });
    assert_eq!(carry_out(&s, Some(NEW), true), Done::Updated(NEW));
}
