use super::*;

const T0: SystemTime = SystemTime::UNIX_EPOCH;

fn secs(n: u64) -> SystemTime {
    T0 + Duration::from_secs(n)
}

fn mark(who: Who, when: SystemTime) -> Mark {
    Mark {
        who,
        sure: Sure::Exact,
        when,
    }
}

fn agent(name: &str) -> Who {
    Who::Agent(AgentMark {
        name: name.into(),
        letter: letter_of(name),
        rgb: None,
    })
}

#[test]
fn compare_marks_inserted_and_changed_lines() {
    let c = compare(&["a", "b", "c"], &["a", "B", "c", "d"], LIMIT).unwrap();
    assert_eq!(c.blocks, vec![1..2, 3..4]);
    assert_eq!(c.new_of_old, vec![Some(0), None, Some(2)]);
}

#[test]
fn whole_rewrite_marks_only_the_changed_line() {
    let old: Vec<String> = (0..200).map(|i| format!("line {i}")).collect();
    let mut new = old.clone();
    new[120] = "changed".to_string();
    let o: Vec<&str> = old.iter().map(String::as_str).collect();
    let n: Vec<&str> = new.iter().map(String::as_str).collect();
    let c = compare(&o, &n, LIMIT).unwrap();
    assert_eq!(c.blocks, vec![120..121]);
}

#[test]
fn terminators_alone_mark_nothing() {
    let trim = |t: &'static str| -> Vec<&'static str> {
        t.split('\n').map(|l| l.trim_end_matches('\r')).collect()
    };
    let lf = "a\nb\nc";
    let crlf = "a\r\nb\r\nc";
    assert_eq!(trim(lf), trim(crlf));
    let c = compare(&trim(lf), &trim(crlf), LIMIT).unwrap();
    assert!(c.blocks.is_empty());
    // With and without a final newline: `str::lines` drops the terminator either way.
    let with: Vec<&str> = "a\nb\n".lines().collect();
    let without: Vec<&str> = "a\nb".lines().collect();
    assert_eq!(with, without);
    assert!(compare(&with, &without, LIMIT).unwrap().blocks.is_empty());
}

#[test]
fn gave_up_over_the_limit() {
    let old: Vec<String> = (0..5000).map(|i| format!("old {i}")).collect();
    let new: Vec<String> = (0..5000).map(|i| format!("new {i}")).collect();
    let o: Vec<&str> = old.iter().map(String::as_str).collect();
    let n: Vec<&str> = new.iter().map(String::as_str).collect();
    assert_eq!(compare(&o, &n, Duration::ZERO), None);
}

#[test]
fn marks_follow_their_lines() {
    let mut r = LineRecord::baseline(3);
    let first = Compared {
        blocks: vec![1..2],
        new_of_old: vec![Some(0), None, Some(2)],
    };
    r.apply(&first, 3, mark(Who::You, secs(1)));
    assert!(r.mark(1).is_some());
    let second = Compared {
        blocks: vec![0..2],
        new_of_old: vec![Some(2), Some(3), Some(4)],
    };
    r.apply(&second, 5, mark(agent("claude"), secs(2)));
    assert_eq!(r.mark(3).unwrap().who, Who::You);
    assert_eq!(r.mark(0).unwrap().who, agent("claude"));
    assert_eq!(r.mark(1).unwrap().who, agent("claude"));
    assert!(r.mark(2).is_none());
    assert!(r.mark(4).is_none());
}

#[test]
fn revise_last_changes_only_the_last_blocks() {
    let mut r = LineRecord::baseline(2);
    let c1 = Compared {
        blocks: vec![0..1],
        new_of_old: vec![None, Some(1)],
    };
    r.apply(&c1, 2, mark(Who::You, secs(1)));
    let c2 = Compared {
        blocks: vec![1..2],
        new_of_old: vec![Some(0), None],
    };
    r.apply(&c2, 2, mark(Who::You, secs(2)));
    assert_eq!(r.last_blocks(), &[1..2]);
    r.revise_last(agent("agy"), Sure::Guess);
    assert_eq!(r.mark(0).unwrap().who, Who::You);
    assert_eq!(r.mark(0).unwrap().sure, Sure::Exact);
    assert_eq!(r.mark(1).unwrap().who, agent("agy"));
    assert_eq!(r.mark(1).unwrap().sure, Sure::Guess);
}

#[test]
fn clear_drops_every_mark() {
    let mut r = LineRecord::baseline(2);
    let c = Compared {
        blocks: vec![0..2],
        new_of_old: vec![None, None],
    };
    r.apply(&c, 2, mark(Who::You, secs(1)));
    assert!(r.any());
    r.clear(4);
    assert!(!r.any());
    assert!(r.last_blocks().is_empty());
    assert!(r.mark(3).is_none());
}

#[test]
fn glow_steps() {
    let g = |ms: u64| glow_level(Duration::from_millis(ms));
    assert_eq!(g(0), Some(3));
    assert_eq!(g(14_900), Some(3));
    assert_eq!(g(15_000), Some(2));
    assert_eq!(g(34_900), Some(2));
    assert_eq!(g(35_000), Some(1));
    assert_eq!(g(59_900), Some(1));
    assert_eq!(g(60_000), None);
}

#[test]
fn age_words_say_just_now_then_seconds() {
    assert_eq!(age_words(Duration::ZERO), "just now");
    assert_eq!(age_words(Duration::from_millis(4900)), "just now");
    assert_eq!(age_words(Duration::from_secs(5)), "5 s ago");
    assert_eq!(age_words(Duration::from_secs(59)), "59 s ago");
}

#[test]
fn warm_blocks_group_by_level() {
    let mut r = LineRecord::baseline(2);
    let c1 = Compared {
        blocks: vec![0..1],
        new_of_old: vec![None, Some(1)],
    };
    r.apply(&c1, 2, mark(Who::You, secs(0)));
    let c2 = Compared {
        blocks: vec![1..2],
        new_of_old: vec![Some(0), None],
    };
    r.apply(&c2, 2, mark(Who::You, secs(20)));
    assert_eq!(r.warm_blocks(secs(20)), vec![(0..1, 2), (1..2, 3)]);
    assert_eq!(r.warm_blocks(secs(70)), vec![(1..2, 1)]);
}

/// Two separate changes side by side, glowing at one level, are two runs (one age label
/// each); the lines of one change stay one run.
#[test]
fn warm_blocks_split_neighbouring_changes() {
    let mut r = LineRecord::baseline(3);
    let c1 = Compared {
        blocks: vec![0..2],
        new_of_old: vec![None, None, Some(2)],
    };
    r.apply(&c1, 3, mark(Who::You, secs(0)));
    let c2 = Compared {
        blocks: vec![2..3],
        new_of_old: vec![Some(0), Some(1), None],
    };
    r.apply(&c2, 3, mark(Who::You, secs(5)));
    assert_eq!(r.warm_blocks(secs(10)), vec![(0..2, 3), (2..3, 3)]);
}

#[test]
fn deleted_edges_of_a_pure_deletion() {
    let edges = |old: &[&str], new: &[&str]| deleted_edges(&compare(old, new, LIMIT).unwrap());
    assert_eq!(edges(&["a", "b", "c", "d"], &["a", "d"]), vec![1]);
    assert_eq!(edges(&["a", "b", "c"], &["c"]), vec![0]);
    assert_eq!(edges(&["a", "b"], &["a"]), vec![1]);
    assert_eq!(
        edges(&["a", "b", "c", "d", "e"], &["a", "c", "e"]),
        vec![1, 2]
    );
    // A deletion beside an insertion elsewhere is still one.
    assert_eq!(
        edges(&["a", "b", "c", "d", "e"], &["a", "c", "d", "e", "N"]),
        vec![1]
    );
}

#[test]
fn deleted_edges_none_for_a_replace() {
    let edges = |old: &[&str], new: &[&str]| deleted_edges(&compare(old, new, LIMIT).unwrap());
    assert!(edges(&["a", "b", "c"], &["a", "X", "c"]).is_empty());
    assert!(edges(&["a", "b", "c", "d"], &["a", "X", "d"]).is_empty());
    assert!(edges(&["a", "b"], &["a", "b", "c"]).is_empty());
    assert!(edges(&["a", "b"], &["a", "b"]).is_empty());
}

#[test]
fn letter_of_names() {
    assert_eq!(letter_of("claude"), 'C');
    assert_eq!(letter_of("agy"), 'A');
    assert_eq!(letter_of("Fitz Gerald"), 'F');
    assert_eq!(letter_of(""), '?');
}
