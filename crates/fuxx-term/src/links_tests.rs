use super::*;
use crate::term_dims::TermDims;
use alacritty_terminal::event::VoidListener;
use alacritty_terminal::index::{Column, Line};
use alacritty_terminal::term::Config;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};

fn term_with(bytes: &[u8], cols: usize) -> Term<VoidListener> {
    let mut term = Term::new(Config::default(), &TermDims { cols, rows: 3 }, VoidListener);
    let mut processor: Processor<StdSyncHandler> = Processor::new();
    processor.advance(&mut term, bytes);
    term
}

#[test]
fn url_under_point_is_found_and_trimmed() {
    let term = term_with(b"see https://example.com/a). ok", 40);
    let link = LinkFinder::new()
        .find(&term, Point::new(Line(0), Column(8)))
        .unwrap();
    assert_eq!(link.url, "https://example.com/a");
    assert_eq!((link.start.column.0, link.end.column.0), (4, 24));
}

#[test]
fn osc8_link_is_found() {
    let term = term_with(b"\x1b]8;;https://x.dev\x1b\\link\x1b]8;;\x1b\\ plain", 40);
    let link = LinkFinder::new()
        .find(&term, Point::new(Line(0), Column(1)))
        .unwrap();
    assert_eq!(
        (link.url.as_str(), link.start.column.0, link.end.column.0),
        ("https://x.dev", 0, 3)
    );
}

#[test]
fn disallowed_schemes_never_open() {
    let term = term_with(
        b"\x1b]8;;file:///Applications/Calculator.app\x1b\\calc\x1b]8;;\x1b\\ file:///etc/passwd",
        60,
    );
    let mut finder = LinkFinder::new();
    assert_eq!(finder.find(&term, Point::new(Line(0), Column(1))), None);
    assert_eq!(finder.find(&term, Point::new(Line(0), Column(10))), None);
    assert!(
        allowed("HTTPS://a.b")
            && allowed("mailto:x@y.z")
            && !allowed("javascript:x")
            && !allowed("ssh://h")
    );
}

#[test]
fn a_path_keeps_its_line_and_column_and_loses_trailing_punctuation() {
    let r = |path: &str, line, col| {
        Some(PathRef {
            path: path.into(),
            line,
            col,
        })
    };
    assert_eq!(path_ref("src/main.rs:42"), r("src/main.rs", Some(42), None));
    assert_eq!(
        path_ref("src/main.rs:42:7:"),
        r("src/main.rs", Some(42), Some(7))
    );
    assert_eq!(path_ref("./a/b.txt."), r("./a/b.txt", None, None));
    assert_eq!(path_ref("main.rs,"), r("main.rs", None, None));
    assert_eq!(path_ref("(src/lib.rs)"), r("src/lib.rs", None, None));
    assert_eq!(path_ref("..."), None);
    assert_eq!(path_ref(""), None);
}

#[test]
fn a_path_resolves_against_the_folder_and_home() {
    let cwd = Path::new("/code/my-app");
    let home = Path::new("/Users/me");
    assert_eq!(
        resolve_path("src/main.rs", Some(cwd), Some(home)),
        Some(PathBuf::from("/code/my-app/src/main.rs"))
    );
    assert_eq!(
        resolve_path("/etc/hosts", None, None),
        Some(PathBuf::from("/etc/hosts"))
    );
    assert_eq!(
        resolve_path("~/notes.md", Some(cwd), Some(home)),
        Some(PathBuf::from("/Users/me/notes.md"))
    );
    assert_eq!(resolve_path("src/main.rs", None, Some(home)), None);
}

#[test]
fn a_path_in_the_output_is_found_under_the_point() {
    let term = term_with(b"error at src/main.rs:42:7: oops", 40);
    let mut finder = PathFinder::new();
    let link = finder.find(&term, Point::new(Line(0), Column(12))).unwrap();
    assert_eq!(link.url, "src/main.rs:42:7");
    assert_eq!((link.start.column.0, link.end.column.0), (9, 24));
    assert_eq!(finder.find(&term, Point::new(Line(0), Column(1))), None);
}

#[test]
fn plain_text_has_no_link() {
    assert_eq!(
        LinkFinder::new().find(
            &term_with(b"just words", 20),
            Point::new(Line(0), Column(2))
        ),
        None
    );
}

#[test]
fn block_tags_are_not_links() {
    // A command block's tag on column 0 of a row whose text is a URL (M11l).
    let term = term_with(
            b"\x1b]8;id=fuxx-block-1;fuxx-block:?v=1&s=done&p=0&cmd=https%3A%2F%2Fx.io\x1b\\h\x1b]8;;\x1b\\ttps://x.io",
            40,
        );
    assert!(term.grid()[Line(0)][Column(0)].hyperlink().is_some());
    let mut finder = LinkFinder::new();
    for col in [0, 3] {
        let link = finder.find(&term, Point::new(Line(0), Column(col)));
        assert_eq!(
            link,
            Some(Link {
                url: "https://x.io".into(),
                start: Point::new(Line(0), Column(0)),
                end: Point::new(Line(0), Column(11)),
            }),
            "column {col}"
        );
    }
    // A tag on plain text is no link at all.
    let term = term_with(
        b"\x1b]8;id=fuxx-block-2;fuxx-block:?v=1&s=prompt&p=0\x1b\\$\x1b]8;;\x1b\\ ls",
        40,
    );
    assert_eq!(finder.find(&term, Point::new(Line(0), Column(0))), None);
}
