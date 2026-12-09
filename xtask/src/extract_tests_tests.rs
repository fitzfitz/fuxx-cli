use super::*;

const SIMPLE: &str = "//! A.\nfn a() -> u8 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    /// One.\n    #[test]\n    fn one() {\n        assert_eq!(a(), 1);\n    }\n}\n";

#[test]
fn moves_the_tail_test_module() {
    let out = extract("a.rs", SIMPLE, &[]).expect("extracts");
    assert_eq!(out.tests_file, "a_tests.rs");
    assert_eq!(
        out.code,
        "//! A.\nfn a() -> u8 {\n    1\n}\n\n#[cfg(test)]\n#[path = \"a_tests.rs\"]\nmod tests;\n"
    );
    // The body verbatim (rustfmt re-indents code; a string's inside must never change).
    assert_eq!(
        out.tests,
        "    use super::*;\n\n    /// One.\n    #[test]\n    fn one() {\n        assert_eq!(a(), 1);\n    }\n"
    );
}

#[test]
fn keeps_braces_inside_strings() {
    let src = "//! B.\n#[cfg(test)]\nmod tests {\n    const S: &str = \"}\";\n    const C: char = '{';\n    const R: &str = r#\"{ } }\"#;\n    const L: &str = \"a\\\"}\";\n    // a } in a comment\n    /* and { here */\n    fn f<'a>(x: &'a str) -> &'a str { x }\n}\n";
    let out = extract("b.rs", src, &[]).expect("extracts");
    assert!(out.tests.contains("r#\"{ } }\"#"), "{}", out.tests);
    assert!(out.tests.contains("fn f<'a>(x: &'a str) -> &'a str { x }"));
    assert!(out.code.ends_with("mod tests;\n"), "{}", out.code);
}

#[test]
fn keeps_extra_attributes() {
    let src = "//! C.\n#[cfg(test)]\n#[allow(clippy::unwrap_used)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n";
    let out = extract("c.rs", src, &[]).expect("extracts");
    assert_eq!(
        out.code,
        "//! C.\n#[cfg(test)]\n#[allow(clippy::unwrap_used)]\n#[path = \"c_tests.rs\"]\nmod tests;\n"
    );
}

#[test]
fn refuses_a_module_that_is_not_the_tail() {
    let src = "//! D.\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() {}\n}\n\nfn after() {}\n";
    assert_eq!(extract("d.rs", src, &[]), Err(Refusal::NotTail));
}

#[test]
fn refuses_a_tests_module_without_cfg_test() {
    let src = "//! E.\nmod tests {\n    fn t() {}\n}\n";
    assert_eq!(extract("e.rs", src, &[]), Err(Refusal::NoCfgTest));
}

#[test]
fn a_file_without_inline_tests_is_refused() {
    assert_eq!(
        extract(
            "f.rs",
            "//! F.\n#[cfg(test)]\n#[path = \"f_tests.rs\"]\nmod tests;\n",
            &[]
        ),
        Err(Refusal::NoTestModule)
    );
}

#[test]
fn mod_rs_goes_to_tests_rs() {
    let out = extract("mod.rs", SIMPLE, &[]).expect("extracts");
    assert_eq!(out.tests_file, "tests.rs");
    assert!(
        out.code.ends_with("#[cfg(test)]\nmod tests;\n"),
        "{}",
        out.code
    );
}

#[test]
fn main_rs_goes_to_main_tests_rs() {
    let out = extract("main.rs", SIMPLE, &[]).expect("extracts");
    assert_eq!(out.tests_file, "main_tests.rs");
}

#[test]
fn refuses_when_tests_rs_exists() {
    assert_eq!(
        extract("mod.rs", SIMPLE, &["tests"]),
        Err(Refusal::Taken("tests".into()))
    );
    assert_eq!(
        extract("mod.rs", SIMPLE, &["tests.rs"]),
        Err(Refusal::Taken("tests.rs".into()))
    );
    assert_eq!(
        extract("a.rs", SIMPLE, &["a_tests.rs"]),
        Err(Refusal::Taken("a_tests.rs".into()))
    );
}

#[test]
fn escaped_quote_chars_are_skipped() {
    let src = "//! G.\n#[cfg(test)]\nmod tests {\n    const Q: char = '\\'';\n    const B: u8 = b'\\'';\n    const O: char = '{';\n    const S: &str = \"'\";\n}\n";
    let out = extract("g.rs", src, &[]).expect("extracts");
    assert!(out.tests.contains("const O: char = '{';"), "{}", out.tests);
}
