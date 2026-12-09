use super::*;

fn file(path: &str, text: &str) -> (PathBuf, String) {
    (PathBuf::from(path), text.to_string())
}

#[test]
fn finds_inline_test_module() {
    let report = scan(&[
        file(
            "a.rs",
            "//! A.\nfn a() {}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n",
        ),
        file(
            "b.rs",
            "//! B.\n#[cfg(test)]\n#[path = \"b_tests.rs\"]\nmod tests;\n",
        ),
    ]);
    assert_eq!(report.inline_tests, vec![PathBuf::from("a.rs")]);
}

#[test]
fn finds_path_child_but_not_path_tests() {
    let report = scan(&[
        file("a.rs", "//! A.\n#[path = \"a_tests.rs\"]\nmod tests;\n"),
        file("b/mod.rs", "//! B.\n#[path = \"tests.rs\"]\nmod tests;\n"),
        file("c.rs", "//! C.\n#[path = \"c_child.rs\"]\nmod child;\n"),
    ]);
    assert_eq!(report.path_children, vec![PathBuf::from("c.rs")]);
}

#[test]
fn missing_doc_header_is_listed() {
    let report = scan(&[
        file("a.rs", "\n\n//! A, after blank lines.\n"),
        file("b.rs", "// a plain comment\n//! too late\n"),
        file("c.rs", "use std::io;\n"),
        file("d_tests.rs", "use super::*;\n"),
    ]);
    assert_eq!(
        report.no_header,
        vec![PathBuf::from("b.rs"), PathBuf::from("c.rs")]
    );
}

#[test]
fn counts_code_lines_without_tests_files() {
    let big = "//! Big.\n".to_string() + &"x\n".repeat(800);
    let report = scan(&[
        file("a.rs", &big),
        file("a_tests.rs", &big),
        file("b/tests.rs", &big),
        file("c.rs", "//! Small.\n"),
    ]);
    assert_eq!(report.over_800, vec![(PathBuf::from("a.rs"), 801)]);
}

#[test]
fn a_clean_tree_has_an_empty_report() {
    let report = scan(&[file(
        "a.rs",
        "//! A.\n#[cfg(test)]\n#[path = \"a_tests.rs\"]\nmod tests;\n",
    )]);
    assert!(report.is_clean(), "{report:?}");
}
