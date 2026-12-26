use super::*;
use std::path::PathBuf;

const PLAIN: Updates = Updates {
    label: "An agent",
    program: "agent",
    package: Some("agent"),
    own: None,
    by_itself: false,
    lists_models: false,
};
const NOW: Version = Version(1, 9, 0);

fn npm() -> Owner {
    Owner::Npm {
        prefix: PathBuf::from("/h"),
    }
}

#[test]
fn a_newer_version_is_offered_and_taken_by_itself() {
    let to = Version(1, 10, 0);
    let newer = |by_itself| Offer::Newer { to, by_itself };
    assert_eq!(offer(NOW, Some(to), &npm(), &PLAIN, None), newer(true));
    // One that didn't work with fuxx stays yours to try.
    assert_eq!(offer(NOW, Some(to), &npm(), &PLAIN, Some(to)), newer(false));
    // The one after it is fuxx's to take again.
    let old = Some(Version(1, 9, 5));
    assert_eq!(offer(NOW, Some(to), &npm(), &PLAIN, old), newer(true));
}

#[test]
fn a_new_major_version_is_left_to_you() {
    let to = Version(2, 0, 0);
    let got = offer(NOW, Some(to), &npm(), &PLAIN, None);
    assert_eq!(got, Offer::Major(to));
}

#[test]
fn nothing_newer_is_up_to_date() {
    for latest in [None, Some(NOW), Some(Version(1, 8, 9))] {
        assert_eq!(offer(NOW, latest, &npm(), &PLAIN, None), Offer::UpToDate);
    }
}

#[test]
fn a_program_that_isnt_ours_to_update_says_so() {
    let to = Version(1, 9, 1);
    let got = offer(NOW, Some(to), &Owner::Elsewhere, &PLAIN, None);
    assert_eq!(got, Offer::ByHand(to));
}

#[test]
fn an_agent_that_updates_itself_is_never_offered() {
    let itself = Updates {
        by_itself: true,
        ..PLAIN
    };
    let got = offer(NOW, Some(Version(1, 9, 1)), &npm(), &itself, None);
    assert_eq!(got, Offer::UpdatesItself);
}
