//! Which of WebKit's errors mean that nothing ran.

use super::*;

#[test]
fn only_a_syntax_error_is_retried_as_statements() {
    let exception = 4; // WKErrorJavaScriptExceptionOccurred
    let syntax = Some("SyntaxError: Unexpected keyword 'const'");
    assert!(did_not_parse("WKErrorDomain", exception, syntax));
    // The script ran and threw outside fuxx's try (a page patched JSON.stringify): never again.
    assert!(!did_not_parse(
        "WKErrorDomain",
        exception,
        Some("Error: patched")
    ));
    assert!(!did_not_parse("WKErrorDomain", exception, None));
    // Other WebKit errors (the web view went away, an unsupported result type).
    assert!(!did_not_parse("WKErrorDomain", 1, syntax));
    assert!(!did_not_parse("WKErrorDomain", 5, syntax));
    assert!(!did_not_parse("NSURLErrorDomain", exception, syntax));
}
