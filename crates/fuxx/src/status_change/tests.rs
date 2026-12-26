use super::*;

const AT: Duration = Duration::from_secs(90);

fn standing(status: Status) -> (Standing, Instant) {
    let now = Instant::now();
    let mut s = Standing::new(status);
    s.since = now - AT;
    (s, now)
}

#[test]
fn a_turn_says_how_long_it_lasted_and_worked() {
    let (mut s, now) = standing(Status::Working);
    let turn = s.turn(Status::Waiting, None, now);
    assert_eq!((turn.from, turn.to), (Status::Working, Status::Waiting));
    assert_eq!((turn.lasted, turn.worked), (AT, Some(AT)));
    assert_eq!((s.status, s.since), (Status::Waiting, now));
    // It worked before it waited, not while.
    let turn = s.turn(Status::Done, None, now + AT);
    assert_eq!((turn.lasted, turn.worked), (AT, None));
}

#[test]
fn the_same_status_is_no_change() {
    let (mut s, now) = standing(Status::Working);
    let since = s.since;
    let turn = s.turn(Status::Working, None, now);
    assert!(!turn.changed());
    assert_eq!(turn.worked, None);
    assert_eq!(s.since, since, "its age goes on");
}

#[test]
fn done_pops_once() {
    let (mut s, now) = standing(Status::Working);
    s.turn(Status::Done, Some(4), now);
    assert_eq!(s.pop, Some((4, now)));
    s.turn(Status::Done, Some(5), now + AT);
    assert_eq!(s.pop, Some((4, now)), "still that one");
    s.turn(Status::Idle, Some(6), now + AT);
    assert_eq!(s.pop, None);
    // Out of sight, it doesn't.
    s.turn(Status::Done, None, now + AT);
    assert_eq!(s.pop, None);
}

fn fact(from: Status, to: Status, news: News) -> StatusChanged {
    StatusChanged {
        who: Subject::Terminal(1),
        tab: None,
        from,
        to,
        lasted: AT,
        worked: None,
        question: None,
        ended: None,
        looking: false,
        news,
    }
}

#[test]
fn each_listener_skips_what_isnt_news_to_it() {
    use Status::*;
    // The mark and the log: all but history.
    assert!(fact(Working, Done, News::Told).happened_now());
    assert!(fact(Working, Done, News::Quiet).happened_now());
    assert!(!fact(Working, Done, News::Replayed).happened_now());
    // The edit ledger: work began or ended; a replayed start is no work, but its end closes what is open.
    assert_eq!(fact(Idle, Working, News::Told).work_turned(), Some(true));
    assert_eq!(fact(Idle, Working, News::Quiet).work_turned(), Some(true));
    assert_eq!(fact(Idle, Working, News::Replayed).work_turned(), None);
    assert_eq!(
        fact(Working, Done, News::Replayed).work_turned(),
        Some(false)
    );
    assert_eq!(fact(Waiting, Done, News::Told).work_turned(), None);
    // The notification: Done or Waiting, told, and out of your sight.
    assert!(fact(Working, Done, News::Told).worth_a_notice());
    assert!(fact(Working, Waiting, News::Told).worth_a_notice());
    assert!(!fact(Done, Working, News::Told).worth_a_notice());
    assert!(!fact(Working, Done, News::Quiet).worth_a_notice());
    assert!(!fact(Working, Done, News::Replayed).worth_a_notice());
    let seen = StatusChanged {
        looking: true,
        ..fact(Working, Done, News::Told)
    };
    assert!(!seen.worth_a_notice());
}
