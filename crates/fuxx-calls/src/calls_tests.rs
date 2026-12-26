use super::*;

const A: u32 = 1;
const B: u32 = 2;
const C: u32 = 3;

fn ask(c: &mut Calls<u32>, from: u32, to: u32) -> AskId {
    c.ask(from, to, format!("{from} to {to}")).unwrap()
}

/// The next ask to `to`, given to it and its turn begun.
fn run(c: &mut Calls<u32>, to: u32) -> AskId {
    let id = c.next(to).unwrap();
    c.delivered(id);
    c.turn_began(to);
    id
}

#[test]
fn asks_to_one_tab_run_in_order() {
    let mut c = Calls::default();
    let (one, two) = (ask(&mut c, A, C), ask(&mut c, B, C));
    assert_eq!(run(&mut c, C), one);
    assert_eq!(c.next(C), None, "one at a time");
    let done = c.ended(C).unwrap();
    assert_eq!((done.id, done.caller, done.waited), (one, A, true));
    assert_eq!(run(&mut c, C), two);
    assert_eq!(c.ended(C).unwrap().caller, B);
    assert!(c.ended(C).is_none());
}

#[test]
fn a_turn_not_begun_does_not_end() {
    let mut c = Calls::default();
    let id = ask(&mut c, A, B);
    let next = c.next(B).unwrap();
    c.delivered(next);
    // A tab waking up says Done first: that isn't the called turn.
    assert!(c.ended(B).is_none());
    // But one that can't start ends it.
    assert_eq!(c.gave_up(B).unwrap().id, id);
}

#[test]
fn no_chains() {
    let mut c = Calls::default();
    ask(&mut c, A, B);
    // Only waiting in B's queue: B may still ask.
    assert!(c.ask(B, C, "x".into()).is_ok());
    let mut c = Calls::default();
    ask(&mut c, A, B);
    run(&mut c, B);
    assert_eq!(c.answering(B), Some(A));
    assert_eq!(
        c.ask(B, C, "x".into()),
        Err(Refusal::Answering { caller: A })
    );
    c.ended(B);
    assert!(c.ask(B, C, "x".into()).is_ok());
}

#[test]
fn no_circles() {
    let mut c = Calls::default();
    assert_eq!(c.ask(A, A, "x".into()), Err(Refusal::Yourself));
    ask(&mut c, A, B);
    assert_eq!(
        c.ask(B, A, "x".into()),
        Err(Refusal::Circle {
            tab: A,
            direct: true
        })
    );
    let mut c = Calls::default();
    ask(&mut c, A, B);
    ask(&mut c, B, C);
    assert_eq!(
        c.ask(C, A, "x".into()),
        Err(Refusal::Circle {
            tab: A,
            direct: false
        })
    );
    // An ask nobody waits on any more holds nobody up.
    let mut c = Calls::default();
    let id = ask(&mut c, A, B);
    assert_eq!(c.timed_out(id), Some(Waiting::InQueue));
    assert!(c.ask(B, A, "x".into()).is_ok());
}

#[test]
fn ten_asks_a_turn() {
    let mut c = Calls::default();
    for _ in 0..MAX_ASKS {
        ask(&mut c, A, B);
    }
    assert_eq!(c.ask(A, C, "x".into()), Err(Refusal::TooMany));
    c.caller_turn_ended(A);
    assert!(c.ask(A, C, "x".into()).is_ok());
}

#[test]
fn an_ask_that_outlives_its_wait_is_still_a_call() {
    let mut c = Calls::default();
    let id = ask(&mut c, A, B);
    run(&mut c, B);
    assert_eq!(c.timed_out(id), Some(Waiting::Running));
    c.caller_turn_ended(A);
    assert_eq!(
        c.ask(B, C, "x".into()),
        Err(Refusal::Answering { caller: A })
    );
    // Stopping the caller still stops it.
    assert_eq!(c.withdraw(A).running, vec![(id, B)]);
    assert_eq!(c.answering(B), None);
    assert_eq!(c.timed_out(id), None);
}

#[test]
fn stopping_the_caller_withdraws_everything_it_asked() {
    let mut c = Calls::default();
    let running = ask(&mut c, A, B);
    run(&mut c, B);
    let queued = ask(&mut c, A, C);
    let other = ask(&mut c, B + 10, C);
    let gone = c.withdraw(A);
    assert_eq!(
        (gone.queued, gone.running),
        (vec![(queued, C)], vec![(running, B)])
    );
    assert_eq!(c.next(C), Some(other));
}

#[test]
fn closing_ends_both_sides() {
    let mut c = Calls::default();
    let to = ask(&mut c, A, B);
    run(&mut c, B);
    let waiting = ask(&mut c, C, B);
    let closed = c.close(B);
    assert_eq!(
        closed.asked.iter().map(|f| f.id).collect::<Vec<_>>(),
        vec![to, waiting]
    );
    let mut c = Calls::default();
    let from = ask(&mut c, A, B);
    assert_eq!(c.close(A).withdrawn.queued, vec![(from, B)]);
    assert_eq!(c.next(B), None);
}

#[test]
fn a_waiting_ask_can_be_turned_down() {
    let mut c = Calls::default();
    let id = ask(&mut c, A, B);
    assert_eq!(
        c.queued(B).map(|a| a.message.as_str()).collect::<Vec<_>>(),
        vec!["1 to 2"]
    );
    assert_eq!(c.dismiss(id).unwrap().caller, A);
    assert!(c.dismiss(id).is_none());
    assert_eq!(c.queued(B).count(), 0);
    // One already running isn't in the queue to turn down.
    let id = ask(&mut c, A, B);
    run(&mut c, B);
    assert!(c.dismiss(id).is_none());
}

#[test]
fn refusals_name_the_tabs() {
    let name = |t: u32| format!("tab-{t}");
    let say = |r: Refusal<u32>| r.words(name);
    assert_eq!(
        say(Refusal::Answering { caller: 1 }),
        "this tab is answering a call from `tab-1` and can't call other tabs now; your final message is sent back to it"
    );
    assert_eq!(
        say(Refusal::Circle {
            tab: 1,
            direct: true
        }),
        "`tab-1` is waiting on you; answer it first"
    );
    assert_eq!(
        say(Refusal::Circle {
            tab: 1,
            direct: false
        }),
        "`tab-1` is waiting on a tab that waits on you; answer first"
    );
    assert_eq!(
        say(Refusal::TooMany),
        "too many asks this turn (10 at most)"
    );
    assert_eq!(say(Refusal::Yourself), "that's this tab; ask another one");
}
