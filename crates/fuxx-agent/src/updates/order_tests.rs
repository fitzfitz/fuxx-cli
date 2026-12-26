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
fn an_update_ended_half_way_puts_the_old_one_back() {
    let ended = Err("It took over 5 minutes".into());
    let s = stand(vec![(None, ended), (Some(OLD), Ok(()))], |_| true);
    let back = Done::PutBack {
        bad: NEW,
        back: OLD,
    };
    assert_eq!(carry_out(&s, Some(NEW), true), back);
}

#[test]
fn what_cant_be_put_back_is_said() {
    let s = stand(vec![(Some(NEW), Ok(()))], |_| false);
    let said = Done::Failed("0.180.0 didn't work with fuxx".into());
    assert_eq!(carry_out(&s, Some(NEW), false), said);
    let s = stand(
        vec![(Some(NEW), Ok(())), (Some(NEW), Err("offline".into()))],
        |_| false,
    );
    let said = "0.180.0 didn't work with fuxx, and 0.174.0 couldn't be put back";
    assert_eq!(
        carry_out(&s, Some(NEW), true),
        Done::Failed(said.to_string())
    );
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
