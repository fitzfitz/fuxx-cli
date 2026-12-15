//! fuxx's own words through the markdown reader: shown exactly as written.

use super::*;
use crate::telegram::html::{html, plain_text};
use proptest::prelude::*;

const MAX: usize = 4096;

fn escaped(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[test]
fn snake_case_and_globs_literal() {
    assert_eq!(html(&plain("my_file_name *.rs"), MAX), "my_file_name *.rs");
    assert_eq!(
        html(
            &plain("# not a heading\n- not a bullet\n1. not a number"),
            MAX
        ),
        "# not a heading\n- not a bullet\n1. not a number"
    );
    assert_eq!(
        html(&plain("`x` **y** [z](https://a.b)"), MAX),
        "`x` **y** [z](https://a.b)"
    );
}

proptest! {
    #[test]
    fn plain_round_trips(s in "[!-~]([ -~]{0,38}[!-~])?") {
        prop_assert_eq!(plain_text(&plain(&s), MAX), s.clone());
        prop_assert_eq!(html(&plain(&s), MAX), escaped(&s));
    }
}
