//! The cycle counter's rules, on made-up modules and source lines.

use std::path::PathBuf;

use super::*;

fn module(name: &str, lines: usize, uses: &[&str]) -> Module {
    Module {
        name: name.into(),
        lines,
        uses: uses.iter().map(|u| u.to_string()).collect(),
    }
}

fn file(path: &str, text: &str) -> (PathBuf, String) {
    (PathBuf::from(path), text.to_string())
}

#[test]
fn two_modules_that_use_each_other_are_a_cycle() {
    let modules = [
        module("a", 10, &["b"]),
        module("b", 5, &["a"]),
        module("c", 99, &["a"]),
    ];
    assert_eq!(largest_cycle(&modules), ["a", "b"]);
}

#[test]
fn a_chain_is_none() {
    let modules = [
        module("a", 10, &["b"]),
        module("b", 5, &["c", "b"]),
        module("c", 1, &["gone"]),
    ];
    assert!(largest_cycle(&modules).is_empty());
}

#[test]
fn the_largest_wins_by_lines() {
    let modules = [
        module("a", 1, &["b"]),
        module("b", 1, &["c"]),
        module("c", 1, &["a"]),
        module("x", 50, &["y"]),
        module("y", 50, &["x"]),
    ];
    assert_eq!(largest_cycle(&modules), ["x", "y"]);
}

#[test]
fn a_comment_or_a_test_file_makes_no_edge() {
    let files = [
        file(
            "a.rs",
            "// crate::b::x\n//! crate::b\nfn f() {} // crate::b\n",
        ),
        file("a_tests.rs", "use crate::b::x;\n"),
        file("b/mod.rs", "use crate::{a::{self, y}, c};\n"),
        file("b/part.rs", "fn g() { crate::c::go(); super::h() }\n"),
        file("b/tests.rs", "use crate::d::x;\n"),
        file("c.rs", "use super::a;\n"),
        file("d.rs", "\n"),
        file("main.rs", "use crate::a::z;\n"),
        file("ui_shots/scene.rs", "use crate::a::z;\n"),
    ];
    let modules = modules_of(&files);
    let of = |name: &str| modules.iter().find(|m| m.name == name).unwrap();
    assert_eq!(
        modules.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(),
        ["a", "b", "c", "d"]
    );
    assert!(of("a").uses.is_empty(), "{:?}", of("a").uses);
    assert_eq!(of("b").uses.iter().collect::<Vec<_>>(), ["a", "c"]);
    assert_eq!(of("b").lines, 2, "its files, without the tests");
}
