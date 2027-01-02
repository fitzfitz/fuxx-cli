use super::*;

const SECOND: Duration = Duration::from_secs(1);

/// An agent in a terminal: nobody tells when its turn ends.
fn shell() -> Who {
    Who {
        id: 4,
        name: "Codex".into(),
        turns: false,
        thinks: true,
    }
}

/// An agent tab.
fn claude() -> Who {
    Who {
        id: 7,
        name: "Claude".into(),
        turns: true,
        thinks: true,
    }
}

/// What `may` says every time it is asked, from `asked` until it isn't Wait; and how long after `asked` that was.
fn waited(
    d: &mut Driver,
    who: &Who,
    asked: Instant,
    typed: impl Fn(Instant) -> Option<Instant>,
) -> (May, Duration) {
    let mut now = asked;
    loop {
        match d.may(who, asked, typed(now), now) {
            May::Wait(wait) => {
                assert!(wait > Duration::ZERO && wait <= LOOK, "{wait:?}");
                now += wait;
                assert!(now < asked + SECOND * 3600, "it waits for ever");
            }
            done => return (done, now - asked),
        }
    }
}

#[test]
fn an_agent_s_step_shows_who_uses_the_page() {
    let (mut d, now) = (Driver::default(), Instant::now());
    assert_eq!(d.shows(now), None);
    assert_eq!(d.may(&claude(), now, None, now), May::Go);
    assert_eq!(d.shows(now), None, "asking isn't using");
    d.step(claude(), now);
    assert_eq!(d.shows(now), Some(Shows::Using(&claude())));
}

#[test]
fn a_terminal_s_agent_uses_it_until_30_s_after_its_last_step() {
    let (mut d, start) = (Driver::default(), Instant::now());
    d.step(shell(), start);
    let last = start + SECOND * 20;
    d.step(shell(), last);
    assert_eq!(d.next(last), Some(SECOND * 30));
    let shows = |at| d.shows(at).is_some();
    assert!(shows(last + SECOND * 29) && !shows(last + SECOND * 30));
    assert_eq!(d.next(last + SECOND * 30), None);
}

#[test]
fn an_agent_tab_uses_it_until_its_turn_ends() {
    let (mut d, now) = (Driver::default(), Instant::now());
    d.step(claude(), now);
    let later = now + SECOND * 600;
    assert!(d.shows(later).is_some());
    assert_eq!(d.next(later), None, "nothing to look for meanwhile");
    // Another one's turn is nothing to this page.
    d.ended(99, later);
    assert!(d.shows(later).is_some());
    d.ended(claude().id, later);
    assert_eq!(d.shows(later), None);
}

#[test]
fn typing_holds_a_step_until_a_second_and_a_half_without_a_key() {
    let (mut d, now) = (Driver::default(), Instant::now());
    d.step(claude(), now);
    let typed = now - SECOND / 2;
    assert!(matches!(
        d.may(&claude(), now, Some(typed), now),
        May::Wait(_)
    ));
    assert_eq!(d.shows(now), Some(Shows::Typing(&claude())));
    let (said, after) = waited(&mut d, &claude(), now, |_| Some(typed));
    assert_eq!((said, after), (May::Go, SECOND));
    assert_eq!(d.shows(now + after), Some(Shows::Using(&claude())));
}

#[test]
fn someone_who_goes_on_typing_is_never_typed_over() {
    let (mut d, now) = (Driver::default(), Instant::now());
    let (said, after) = waited(&mut d, &claude(), now, Some);
    assert!(
        matches!(said, May::No(why) if why.contains("typing")),
        "{said:?}"
    );
    assert_eq!(after, SECOND * 20);
    assert_eq!(d.shows(now + after), None);
}

#[test]
fn taken_over_it_waits_until_it_is_given_back() {
    let (mut d, now) = (Driver::default(), Instant::now());
    d.step(claude(), now);
    d.take();
    let you = Shows::Yours {
        who: &claude(),
        waits: false,
    };
    assert_eq!(d.shows(now), Some(you));
    assert!(matches!(d.may(&claude(), now, None, now), May::Wait(_)));
    let (who, waits) = (&claude(), true);
    assert_eq!(d.shows(now), Some(Shows::Yours { who, waits }));
    // It stays yours however long the agent takes to come back.
    let later = now + SECOND * 120;
    assert!(matches!(d.may(&claude(), later, None, later), May::Wait(_)));
    d.give(later);
    assert_eq!(d.may(&claude(), later, None, later), May::Go);
    assert_eq!(d.shows(later), Some(Shows::Using(&claude())));
}

/// A step that waited a minute for the page doesn't lose it for the last key you typed there.
#[test]
fn typing_counts_from_when_it_was_given_back() {
    let (mut d, now) = (Driver::default(), Instant::now());
    d.step(claude(), now);
    d.take();
    let back = now + SECOND * 60;
    d.give(back);
    assert!(matches!(
        d.may(&claude(), now, Some(back), back),
        May::Wait(_)
    ));
}

#[test]
fn a_terminal_s_agent_that_thinks_doesn_t_get_a_taken_page() {
    let (mut d, now) = (Driver::default(), Instant::now());
    d.step(shell(), now);
    d.take();
    assert_eq!(d.next(now), None, "it doesn't end by itself");
    let later = now + SECOND * 300;
    assert!(matches!(d.shows(later), Some(Shows::Yours { .. })));
    assert!(matches!(d.may(&shell(), later, None, later), May::Wait(_)));
}

/// Its cursor was on the way there when you stepped in.
#[test]
fn a_step_let_through_is_stopped_all_the_same() {
    let start = Instant::now();
    let now = start + SECOND / 5;
    let through = || {
        let mut d = Driver::default();
        assert_eq!(d.may(&claude(), start, None, start), May::Go);
        d.step(claude(), start);
        d
    };
    assert_eq!(through().still(&claude(), start, None, now), Ok(()));
    let mut taken = through();
    taken.take();
    let said = taken.still(&claude(), start, None, now);
    assert!(said.is_err_and(|why| why.contains("taken")), "{said:?}");
    let (who, waits) = (&claude(), false);
    assert_eq!(taken.shows(now), Some(Shows::Yours { who, waits }));
    let typing = through().still(&claude(), start, Some(now), now);
    assert!(
        typing.is_err_and(|why| why.contains("typing")),
        "{typing:?}"
    );
    let mut stopped = through();
    stopped.ended(claude().id, now);
    let over = stopped.still(&claude(), start, None, now);
    assert!(over.is_err_and(|why| why.contains("over")), "{over:?}");
}

#[test]
fn take_over_holds_everyone() {
    let (mut d, now) = (Driver::default(), Instant::now());
    d.step(shell(), now);
    d.step(claude(), now);
    assert_eq!(
        d.shows(now),
        Some(Shows::Using(&claude())),
        "the one acting"
    );
    d.take();
    assert!(matches!(d.may(&claude(), now, None, now), May::Wait(_)));
    assert!(matches!(d.may(&shell(), now, None, now), May::Wait(_)));
    // One is done; the other still waits, and the page is still yours.
    d.ended(claude().id, now);
    let (who, waits) = (&shell(), true);
    assert_eq!(d.shows(now), Some(Shows::Yours { who, waits }));
}

/// The last one waiting went away after the one driving was done: no strip is there to give the page back with.
#[test]
fn a_taken_page_nobody_uses_or_waits_for_is_free() {
    let (mut d, now) = (Driver::default(), Instant::now());
    d.step(claude(), now);
    d.take();
    assert!(matches!(d.may(&shell(), now, None, now), May::Wait(_)));
    d.ended(claude().id, now);
    assert!(matches!(d.may(&shell(), now, None, now), May::Wait(_)));
    let later = now + SECOND * 5;
    assert_eq!(d.shows(later), None);
    assert_eq!(d.may(&shell(), later, None, later), May::Go);
}

#[test]
fn a_taken_page_is_free_once_its_agent_s_turn_ends() {
    let (mut d, now) = (Driver::default(), Instant::now());
    d.step(claude(), now);
    d.take();
    d.ended(claude().id, now);
    assert_eq!(d.shows(now), None);
    let later = now + SECOND;
    assert_eq!(d.may(&claude(), later, None, later), May::Go);
}

#[test]
fn every_wait_ends() {
    let start = Instant::now();
    let taken = || {
        let mut d = Driver::default();
        d.step(claude(), start);
        d.take();
        d
    };
    let (said, after) = waited(&mut taken(), &claude(), start, |_| None);
    assert!(matches!(said, May::No(why) if why.contains("taken")));
    assert_eq!(after, SECOND * 300);
    // Its turn ended meanwhile: not even once the page is given back.
    let mut d = taken();
    assert!(matches!(d.may(&claude(), start, None, start), May::Wait(_)));
    let stopped = start + SECOND;
    d.ended(claude().id, stopped);
    d.give(stopped);
    assert!(matches!(d.may(&claude(), start, None, stopped), May::No(_)));
}

/// A caller that went away asks no more: the strip doesn't say it waits.
#[test]
fn one_that_stopped_asking_waits_no_more() {
    let (mut d, now) = (Driver::default(), Instant::now());
    d.may(&claude(), now, Some(now), now);
    assert_eq!(d.shows(now), Some(Shows::Typing(&claude())));
    let gone = d.next(now).expect("it is looked at again");
    assert!(gone <= SECOND * 2);
    assert_eq!(d.shows(now + gone), None);
}

/// `claude` has done a step on the page and has its answer.
fn at_work() -> (Driver, Instant) {
    let (mut d, now) = (Driver::default(), Instant::now());
    d.step(claude(), now);
    d.answered(claude().id, now);
    (d, now)
}

#[test]
fn a_page_is_held_from_a_step_until_the_turn_ends() {
    let (mut d, now) = (Driver::default(), Instant::now());
    let claude = claude();
    assert_eq!(d.hold(now), Hold::Free);
    d.answered(claude.id, now);
    assert_eq!(d.hold(now), Hold::Free, "a look alone isn't using it");
    d.step(claude.clone(), now);
    assert_eq!(d.hold(now), Hold::Acts(&claude));
    // At work meanwhile, as it was: the step goes on.
    d.does(claude.id, Doing::Works);
    assert_eq!(d.hold(now), Hold::Acts(&claude));
    d.answered(claude.id, now);
    // Whatever it does then: a command that runs for ten minutes, a file, its words.
    let long = now + SECOND * 600;
    assert_eq!(d.hold(long), Hold::Works(&claude));
    assert_eq!(d.shows(long), Some(Shows::Working(&claude)));
    assert_eq!(d.next(long), None, "nothing to look for meanwhile");
    d.step(claude.clone(), long);
    assert_eq!(d.hold(long), Hold::Acts(&claude));
    assert_eq!(d.shows(long), Some(Shows::Using(&claude)));
    d.ended(claude.id, long);
    assert_eq!(d.hold(long), Hold::Free);
}

#[test]
fn a_page_it_left_is_free_and_says_nothing() {
    let (mut d, now) = at_work();
    let claude = claude();
    d.leaves(shell().id);
    assert_eq!(d.hold(now), Hold::Works(&claude), "another one's");
    d.leaves(claude.id);
    assert_eq!((d.hold(now), d.shows(now)), (Hold::Away, None));
    for doing in [Doing::Works, Doing::Asks, Doing::Works] {
        d.does(claude.id, doing);
        assert_eq!(d.hold(now), Hold::Away, "{doing:?} elsewhere");
    }
    // A step of before comes to its end, and then it is back.
    d.answered(claude.id, now);
    assert_eq!(d.hold(now), Hold::Away);
    d.step(claude.clone(), now);
    assert_eq!(d.hold(now), Hold::Acts(&claude));
}

/// What you took stays yours, with the strip to give it back.
#[test]
fn a_taken_page_it_left_is_still_yours() {
    let (mut d, now) = at_work();
    d.take();
    d.leaves(claude().id);
    let (who, waits) = (&claude(), false);
    assert_eq!(d.shows(now), Some(Shows::Yours { who, waits }));
}

#[test]
fn a_question_to_you_frees_the_page_until_it_is_answered() {
    let (mut d, now) = at_work();
    let claude = claude();
    d.does(claude.id, Doing::Asks);
    assert_eq!(d.hold(now), Hold::Rests(&claude));
    assert_eq!(d.shows(now), Some(Shows::Using(&claude)));
    // Another call of its is done meanwhile.
    d.answered(claude.id, now);
    assert_eq!(d.hold(now), Hold::Rests(&claude));
    // Or runs on.
    d.step(claude.clone(), now);
    assert_eq!(d.hold(now), Hold::Rests(&claude));
    d.answered(claude.id, now);
    d.does(claude.id, Doing::Works);
    assert_eq!(d.hold(now), Hold::Works(&claude));
}

#[test]
fn a_page_taken_over_is_free_until_it_is_given_back() {
    let (mut d, now) = at_work();
    d.take();
    assert_eq!(d.hold(now), Hold::Free);
    d.give(now);
    assert_eq!(d.hold(now), Hold::Works(&claude()));
}

/// Nobody says whether it is at work, or still there.
#[test]
fn an_agent_nobody_tells_of_holds_it_for_10_s_after_an_answer() {
    let (mut d, now) = (Driver::default(), Instant::now());
    let codex = shell();
    d.step(codex.clone(), now);
    let answered = now + SECOND * 29;
    d.answered(codex.id, answered);
    let last = answered + Duration::from_millis(9999);
    assert_eq!(d.hold(last), Hold::Works(&codex));
    assert_eq!(d.next(last), Some(Duration::from_millis(1)));
    let over = answered + SECOND * 10;
    assert_eq!(d.hold(over), Hold::Rests(&codex));
    assert_eq!(d.shows(over), Some(Shows::Using(&codex)));
    // A step that takes longer than it counts as using the page: no lock without its strip.
    d.step(codex, over);
    let lost = over + IDLE;
    assert_eq!((d.hold(lost), d.shows(lost)), (Hold::Free, None));
}

/// Its terminal was quiet as it took the step, and then wasn't: whoever says so says when it is done, too.
#[test]
fn a_terminal_s_agent_at_work_holds_it_until_it_is_done() {
    let (mut d, now) = (Driver::default(), Instant::now());
    d.step(shell(), now);
    d.does(shell().id, Doing::Works);
    d.answered(shell().id, now);
    let long = now + SECOND * 600;
    assert!(matches!(d.hold(long), Hold::Works(who) if who.id == shell().id));
    assert_eq!(d.next(long), None);
    d.does(shell().id, Doing::Done);
    assert_eq!((d.hold(long), d.shows(long)), (Hold::Free, None));
    // You stopped it while a command of its ran: that ends after it. And its next work has nothing to do with the page yet.
    d.answered(shell().id, long);
    d.does(shell().id, Doing::Works);
    assert_eq!((d.hold(long), d.shows(long)), (Hold::Free, None));
}

#[test]
fn a_page_taken_from_a_terminal_s_agent_is_free_once_it_is_done() {
    let (mut d, now) = (Driver::default(), Instant::now());
    d.step(shell(), now);
    d.does(shell().id, Doing::Works);
    d.take();
    d.does(shell().id, Doing::Done);
    assert_eq!(d.shows(now), None);
    assert_eq!(d.may(&shell(), now, None, now), May::Go);
}

/// Its terminal is done as soon as the script is, and at work for any reason.
#[test]
fn a_script_locks_nothing_and_counts_for_30_s() {
    let script = Who {
        thinks: false,
        ..shell()
    };
    let (mut d, now) = (Driver::default(), Instant::now());
    d.step(script.clone(), now);
    assert_eq!(d.hold(now), Hold::Rests(&script));
    d.answered(script.id, now);
    for doing in [Doing::Works, Doing::Asks, Doing::Done] {
        d.does(script.id, doing);
        let last = now + SECOND * 29;
        assert_eq!(d.hold(last), Hold::Rests(&script), "{doing:?}");
        assert_eq!(d.shows(last), Some(Shows::Using(&script)));
    }
    assert_eq!(d.hold(now + IDLE), Hold::Free);
    d.leaves(script.id);
    assert_eq!(d.hold(now), Hold::Away);
}

/// It is there again on the page its click led to, and in its next turn; another one's is not.
#[test]
fn where_its_cursor_was_is_kept() {
    let (mut d, now) = at_work();
    assert_eq!(d.cursor(), None);
    d.cursor_at((120, 40));
    d.step(claude(), now);
    assert_eq!(d.cursor(), Some((120, 40)));
    d.step(shell(), now);
    assert_eq!(d.cursor(), None);
}
