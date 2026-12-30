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
    let ask = words(Lit::Branch(Act::Ask));
    assert_eq!(ask, ["↵ switch", "⌘↵ worktree", "→ more"]);
    let way = words(Lit::Branch(Act::Way));
    assert_eq!(way, ["↵ what's in the way", "⌘↵ worktree", "→ more"]);
    let there = words(Lit::Branch(Act::GoTo(0)));
    assert_eq!(there, ["↵ go there", "→ more"]);
    let at = PathBuf::from("/w");
    let free = words(Lit::Branch(Act::OpenWith(at.clone())));
    assert_eq!(free, ["↵ open", "→ more"]);
    for nothing in [Act::Missing(at), Act::Making, Act::Wait] {
        assert_eq!(words(Lit::Branch(nothing)), ["→ more", "esc close"]);
    }
    assert_eq!(words(Lit::Typed), ["↵ check out", "esc close"]);
    assert_eq!(words(Lit::Renaming), ["↵ rename", "esc cancel"]);
    assert_eq!(words(Lit::Nothing), ["esc close"]);
}

#[test]
fn a_new_name_says_where_it_can_go() {
    let words = |both, bad| {
        let all = hints(Lit::New { both, bad }).into_iter();
        all.map(|(key, word)| format!("{key} {word}"))
            .collect::<Vec<_>>()
    };
    let two = ["⇥ start from", "↵ create", "⌘↵ in a worktree"];
    assert_eq!(words(true, false), two);
    assert_eq!(words(false, false), two[1..]);
    assert_eq!(words(true, true), ["esc close"]);
}
