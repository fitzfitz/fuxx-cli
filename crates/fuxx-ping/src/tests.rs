use super::*;
use proptest::prelude::*;

fn day(s: &str) -> UtcDay {
    s.parse().expect("a day")
}

fn state(days: &[&str], notice_shown: bool) -> PingState {
    let mut s = PingState::new(MachineId::from_bytes([0x7f; 16]));
    s.notice_shown = notice_shown;
    for d in days {
        s.days.push(day(d));
    }
    s
}

proptest! {
    #[test]
    fn machine_id_round_trips(bytes in any::<[u8; 16]>()) {
        let id = MachineId::from_bytes(bytes);
        let text = id.to_string();
        prop_assert_eq!(text.len(), 32);
        prop_assert!(text.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
        prop_assert_eq!(text.parse::<MachineId>().unwrap(), id);
    }

    #[test]
    fn utc_day_round_trips(n in 0..200_000i64) {
        let d = UtcDay::from_unix_secs(n * 86_400);
        prop_assert_eq!(d.to_string().parse::<UtcDay>().unwrap(), d);
    }
}

#[test]
fn a_bad_machine_id_is_refused() {
    assert_eq!("XYZ".parse::<MachineId>(), Err(PingError::BadId));
    assert_eq!("7".repeat(31).parse::<MachineId>(), Err(PingError::BadId));
}

#[test]
fn a_utc_day_is_its_calendar_date() {
    assert_eq!(
        UtcDay::from_unix_secs(1_765_324_800).to_string(),
        "2025-12-10"
    );
    assert_eq!(
        UtcDay::from_unix_secs(1_765_324_799).to_string(),
        "2025-12-09"
    );
    assert!("2026-02-30".parse::<UtcDay>().is_err());
    assert!("2026-2-3".parse::<UtcDay>().is_err());
}

#[test]
fn recording_a_day_twice_keeps_one() {
    let mut s = state(&[], true);
    s.record(day("2026-12-10"));
    s.record(day("2026-12-10"));
    assert_eq!(s.days, [day("2026-12-10")]);
}

#[test]
fn at_most_30_days_wait() {
    let mut s = state(&[], true);
    let first = day("2026-11-01");
    for n in 0..40 {
        s.record(UtcDay::from_unix_secs(
            (first.days_since_1970() + n) * 86_400,
        ));
    }
    assert_eq!(s.days.len(), KEEP_DAYS);
    assert_eq!(KEEP_DAYS, 30);
    assert_eq!(
        s.days.last().unwrap().to_string(),
        "2026-12-10",
        "the newest kept"
    );
}

#[test]
fn days_outside_the_window_are_dropped() {
    let today = day("2026-12-10");
    let mut s = state(
        &["2026-12-11", "2026-11-10", "2026-11-11", "2026-12-10"],
        true,
    );
    s.prune(today);
    assert_eq!(
        s.days,
        [day("2026-11-11"), day("2026-12-10")],
        "today − 29 ..= today"
    );
}

#[test]
fn due_needs_the_switch_the_notice_and_a_day() {
    assert!(state(&["2026-12-10"], true).due(true));
    assert!(!state(&["2026-12-10"], true).due(false), "switched off");
    assert!(
        !state(&["2026-12-10"], false).due(true),
        "notice not shown yet"
    );
    assert!(!state(&[], true).due(true), "nothing waiting");
}

#[test]
fn the_body_has_exactly_four_fields() {
    let s = state(&["2026-12-08", "2026-12-10"], true);
    insta::with_settings!({ prepend_module_to_snapshot => false }, {
        insta::assert_snapshot!("ping_body", s.body("0.14.4", "26.5").to_json());
    });
}

#[test]
fn acknowledge_clears_only_saved_days() {
    let mut s = state(&["2026-12-08", "2026-12-09"], true);
    s.record(day("2026-12-10"));
    s.acknowledge(&[day("2026-12-08")]);
    assert_eq!(s.days, [day("2026-12-09"), day("2026-12-10")]);
}

#[test]
fn an_ack_after_forgetting_keeps_nothing() {
    let mut s = state(&["2026-12-08"], true);
    let id = s.id;
    s.forget_days();
    s.acknowledge(&[day("2026-12-08")]);
    assert!(s.days.is_empty());
    assert_eq!(s.id, id);
}

#[test]
fn state_round_trips_through_json() {
    let s = state(&["2026-12-08", "2026-12-10"], true);
    assert_eq!(PingState::from_json(&s.to_json()).unwrap(), s);
    assert!(matches!(
        PingState::from_json("{"),
        Err(PingError::BadState(_))
    ));
    assert!(matches!(
        PingState::from_json(r#"{"version":1,"id":"xyz","days":[],"notice_shown":false}"#),
        Err(PingError::BadState(_))
    ));
}

#[test]
fn read_reply_takes_the_saved_days() {
    assert_eq!(
        read_reply(true, "{\"saved\":[\"2026-12-10\"]}\n200"),
        Ok(vec![day("2026-12-10")])
    );
    assert_eq!(read_reply(false, "\n000"), Err(PingError::Offline));
    assert_eq!(read_reply(false, "x\n503"), Err(PingError::Server(503)));
}

#[test]
fn a_200_that_is_not_our_reply_clears_nothing() {
    // A captive portal's page, answered 200.
    assert_eq!(
        read_reply(true, "<html>Sign in</html>\n200"),
        Err(PingError::BadReply)
    );
    assert_eq!(
        read_reply(true, "{\"saved\":[\"soon\"]}\n200"),
        Err(PingError::BadReply)
    );
}

/// Review M7: another version's file is its own error, so the app can leave it alone.
#[test]
fn another_version_is_not_a_bad_state() {
    let text =
        r#"{"version":2,"id":"7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f7f","days":[],"notice_shown":false}"#;
    assert_eq!(PingState::from_json(text), Err(PingError::OtherVersion(2)));
}
