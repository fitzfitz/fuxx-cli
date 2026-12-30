use super::*;

#[test]
fn how_long_ago_a_commit_was() {
    let day = 86_400;
    for (secs, want) in [
        (-5, "now"),
        (59, "now"),
        (12 * 60, "12m"),
        (2 * 3600, "2h"),
        (3 * day, "3d"),
        (13 * day, "13d"),
        (21 * day, "3w"),
        (90 * day, "3mo"),
        (800 * day, "2y"),
    ] {
        assert_eq!(since(1_000_000, 1_000_000 + secs), want, "{secs}");
    }
}

#[test]
fn the_line_under_a_name() {
    let about =
        |author: Option<&str>, subject: &str, date| about(author, subject, date, 1_000_000 + 7200);
    assert_eq!(
        about(None, "Fix the cache", 1_000_000),
        "Fix the cache \u{b7} 2h"
    );
    assert_eq!(
        about(Some("Ann"), "Fix the cache", 1_000_000),
        "Ann \u{b7} Fix the cache \u{b7} 2h"
    );
    assert_eq!(about(None, "", 1_000_000), "2h", "an empty subject");
    assert_eq!(about(None, "", 0), "", "no commit yet");
}

/// The folder part is quieter; what was typed stands out, also in it.
#[test]
fn the_parts_of_a_name() {
    let parts = |name: &str, matched: &[usize]| {
        let all = parts(name, matched).into_iter();
        all.map(|(range, part)| (name[range].to_string(), part))
            .collect::<Vec<_>>()
    };
    let own = |s: &str, part| (s.to_string(), part);
    assert!(parts("main", &[]).is_empty());
    assert_eq!(parts("feature/rows", &[]), [own("feature/", Part::Folder)]);
    assert_eq!(
        parts("a/b/c", &[2, 4]),
        [
            own("a/", Part::Folder),
            own("b", Part::Typed),
            own("/", Part::Folder),
            own("c", Part::Typed)
        ]
    );
    assert_eq!(
        parts("fé/ü", &[1]),
        [
            own("f", Part::Folder),
            own("é", Part::Typed),
            own("/", Part::Folder)
        ]
    );
}
