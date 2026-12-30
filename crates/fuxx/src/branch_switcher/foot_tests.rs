use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::super::act::Act;
use super::*;

#[test]
fn when_it_was_fetched() {
    let at = Instant::now();
    let later = |secs| fetched(at, at + Duration::from_secs(secs));
    assert_eq!(later(0), "Fetched just now");
    assert_eq!(later(59), "Fetched just now");
    assert_eq!(later(130), "Fetched 2m ago");
    assert_eq!(later(7300), "Fetched 2h ago");
}

#[test]
fn the_keys_say_what_they_do_on_the_lit_row() {
    let words = |lit| {
        let all = hints(lit).into_iter();
        all.map(|(key, word)| format!("{key} {word}"))
            .collect::<Vec<_>>()
    };
    assert_eq!(words(Lit::Branch(Act::Ask)), ["↵ switch"]);
    assert_eq!(words(Lit::Branch(Act::GoTo(0))), ["↵ go there"]);
    let at = PathBuf::from("/w");
    assert_eq!(words(Lit::Branch(Act::OpenWith(at.clone()))), ["↵ open"]);
    assert_eq!(words(Lit::Typed), ["↵ check out", "esc close"]);
    for nothing in [
        Lit::Nothing,
        Lit::Branch(Act::Missing(at)),
        Lit::Branch(Act::Wait),
    ] {
        assert_eq!(words(nothing), ["esc close"]);
    }
}
