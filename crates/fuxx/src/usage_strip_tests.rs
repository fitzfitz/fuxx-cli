use super::*;
use std::time::Instant;

fn read(name: &str, left: u8, resets: Option<Reset>) -> UsageLimit {
    UsageLimit::Read {
        name: name.into(),
        left_pct: left,
        resets,
    }
}

fn one(limits: Vec<UsageLimit>) -> Vec<UsageGroup> {
    vec![UsageGroup {
        name: String::new(),
        about: None,
        limits,
    }]
}

#[test]
fn the_tightest_limit_is_the_most_used_then_the_soonest_reset() {
    let now = 1_000;
    let groups = one(vec![
        read("Session", 60, Some(Reset::At(now + 7_200))),
        read("Week", 23, Some(Reset::At(now + 86_400))),
        read("Fable", 23, Some(Reset::At(now + 3_600))),
        UsageLimit::Text("Couldn't read".into()),
    ]);
    assert_eq!(
        tightest(&groups, now),
        Some((77, Some(3_600))),
        "77% used, the sooner"
    );
    let words = one(vec![read(
        "Session",
        10,
        Some(Reset::Words("Nov 17".into())),
    )]);
    assert_eq!(
        tightest(&words, now),
        Some((90, None)),
        "a reset in words: none shown"
    );
    assert_eq!(tightest(&one(vec![]), now), None);
}

#[test]
fn a_reset_says_its_largest_unit() {
    assert_eq!(short_reset(0), "now");
    assert_eq!(short_reset(59), "1m");
    assert_eq!(short_reset(51 * 60), "51m");
    assert_eq!(short_reset(23 * 3_600 + 60), "23h");
    assert_eq!(short_reset(5 * 86_400 + 12 * 3_600), "5d");
}

#[test]
fn the_strip_shows_agents_read_or_being_read() {
    let now = Instant::now();
    let mut c = Catalogs::default();
    c.set_usage(
        "claude",
        Lookup::Ready(one(vec![read("Session", 23, Some(Reset::At(4_600)))])),
        now,
    );
    c.set_usage("agy", Lookup::Failed("agy: not found".into()), now);
    let agents = strip_agents(Some(&c), 1_000);
    assert_eq!(
        agents.len(),
        1,
        "a never-read agent (not installed) isn't shown"
    );
    assert_eq!(agents[0].label, "Claude");
    assert_eq!(
        agents[0].value,
        StripValue::Used {
            used: 77,
            reset_in: Some(3_600)
        }
    );
    // Being read for the first time: shown, waiting.
    c.set_usage("agy", Lookup::Loading, now);
    let agents = strip_agents(Some(&c), 1_000);
    assert_eq!(agents[1].value, StripValue::Reading);
    assert!(strip_agents(None, 1_000).is_empty());
}
