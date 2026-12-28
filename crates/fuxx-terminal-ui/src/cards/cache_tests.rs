use alacritty_terminal::event::VoidListener;
use alacritty_terminal::term::Config;
use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
use fuxx_term::blocks::{Tagger, advance};
use fuxx_term::shell_marks::MarkScanner;
use fuxx_term::term_dims::TermDims;

use super::*;

/// A 20 x 6 terminal with `history` lines of scrollback, fed through `advance`.
struct Sh {
    term: Term<VoidListener>,
    processor: Processor<StdSyncHandler>,
    tagger: Tagger,
    scanner: MarkScanner,
}

impl Sh {
    fn new(history: usize) -> Self {
        let config = Config {
            scrolling_history: history,
            ..fuxx_term::terminal::term_config()
        };
        Sh {
            term: Term::new(config, &TermDims { cols: 20, rows: 6 }, VoidListener),
            processor: Processor::new(),
            tagger: Tagger::new(),
            scanner: MarkScanner::new(),
        }
    }

    fn feed(&mut self, bytes: &[u8]) -> &mut Self {
        advance(
            &mut self.processor,
            &mut self.term,
            &mut self.tagger,
            &mut self.scanner,
            bytes,
        );
        self
    }

    fn prompt(&mut self) -> &mut Self {
        self.feed(b"\x1b]133;A\x07$ \x1b]133;B\x1b\\")
    }

    fn run(&mut self, cmd: &str) -> &mut Self {
        self.prompt()
            .feed(cmd.as_bytes())
            .feed(b"\r\n")
            .feed(format!("\x1b]133;C;cmdline_url={cmd}\x07").as_bytes())
    }

    fn command(&mut self, cmd: &str, output: &str) -> &mut Self {
        self.run(cmd)
            .feed(output.as_bytes())
            .feed(b"\x1b]133;D;0\x07")
    }
}

fn key(marks: u64, clears: u64) -> CacheKey {
    CacheKey {
        marks,
        clears,
        cols: 20,
        rows: 6,
        alt: false,
    }
}

fn card_ids(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Card(c) => Some(c.id.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn cards_rebuild_after_a_clear() {
    let mut sh = Sh::new(100);
    sh.command("ls", "a\r\n").command("pwd", "/\r\n").prompt();
    let mut cache = SegmentCache::default();
    assert_eq!(
        card_ids(&items_for(&sh.term, &mut cache, key(1, 0), 0)).len(),
        2
    );
    // `clear`: home, erase the screen, erase the scrollback; then the next prompt.
    sh.feed(b"\x1b[H\x1b[2J\x1b[3J").prompt();
    let items = items_for(&sh.term, &mut cache, key(2, 1), 0);
    assert!(
        matches!(items.as_slice(), [Item::Live { .. }]),
        "only the live box: {items:?}"
    );
}

/// The user's report (2026-11-21): macOS `clear` sends `ESC [ 3 J` first, then
/// `ESC [ H ESC [ 2 J`; alacritty's 2J scrolls the screen into the scrollback the 3J had
/// just emptied, so the first `clear` left everything. It clears all of it now.
#[test]
fn cards_rebuild_after_a_macos_clear() {
    let mut sh = Sh::new(100);
    sh.command("ls", "a\r\n").command("pwd", "/\r\n").prompt();
    let mut cache = SegmentCache::default();
    assert_eq!(
        card_ids(&items_for(&sh.term, &mut cache, key(1, 0), 0)).len(),
        2
    );
    sh.feed(b"\x1b[3J\x1b[H\x1b[2J").prompt();
    let items = items_for(&sh.term, &mut cache, key(2, 1), 0);
    assert!(
        matches!(items.as_slice(), [Item::Live { .. }]),
        "only the live box: {items:?}"
    );
}

#[test]
fn the_cache_keeps_cards_as_output_scrolls() {
    let mut sh = Sh::new(100);
    sh.command("ls", "a\r\n")
        .command("pwd", "/\r\n")
        .run("make");
    let mut cache = SegmentCache::default();
    let (_, rebuilt) = cache.segments(&sh.term, key(1, 0));
    assert!(rebuilt);
    for i in 0..30 {
        sh.feed(format!("out {i}\r\n").as_bytes());
    }
    // No new mark: the same key, and the cards are still where their tags are.
    let (segments, rebuilt) = cache.segments(&sh.term, key(1, 0));
    assert!(!rebuilt, "scrolling alone doesn't rebuild");
    for segment in &segments {
        if let Segment::Command(b) = segment {
            assert_eq!(
                tag_id_at(&sh.term, b.cmd_row).as_deref(),
                Some(b.id.as_str())
            );
        }
    }
}

#[test]
fn the_cache_rebuilds_when_the_scrollback_rotates() {
    let mut sh = Sh::new(10);
    sh.command("ls", "a\r\n")
        .command("pwd", "/\r\n")
        .run("make");
    let mut cache = SegmentCache::default();
    let _ = cache.segments(&sh.term, key(1, 0));
    // Past the 10-line cap (8 rows so far, 16 fit): 11 more drop the 3 oldest rows and move
    // every row up, `pwd`'s card still in the grid.
    for i in 0..11 {
        sh.feed(format!("out {i}\r\n").as_bytes());
    }
    assert_eq!(sh.term.grid().history_size(), 10, "at the cap");
    // Final review #7: the rotation is found by looking up from the newest card's old row
    // (no full walk), and the cached segments are shifted by it.
    let (segments, rebuilt) = cache.segments(&sh.term, key(1, 0));
    assert!(!rebuilt, "a rotation shifts the cache, no full walk");
    assert!(
        segments
            .iter()
            .any(|s| matches!(s, Segment::Command(b) if b.cmd.as_deref() == Some("pwd"))),
        "pwd's card is still read: {segments:?}"
    );
    for segment in &segments {
        if let Segment::Command(b) = segment {
            assert_eq!(
                tag_id_at(&sh.term, b.cmd_row).as_deref(),
                Some(b.id.as_str())
            );
        }
    }
}

/// #1: a prompt on the screen's last row, then lines printed under it and the cursor moved
/// back up (a completion list): the box still starts at the typing, with its column.
#[test]
fn the_crop_survives_a_scroll() {
    let mut sh = Sh::new(100);
    sh.command("ls", "a\r\nb\r\nc\r\n").prompt();
    sh.feed(b"x\r\n\r\n\r\n\x1b[3A\x1b[3C");
    let items = items_for(&sh.term, &mut SegmentCache::default(), key(2, 0), 0);
    let Some(Item::Live { typing, top, .. }) = items.last() else {
        panic!("a live box")
    };
    assert_eq!(*typing, Some(2), "the typing's column, where B was");
    assert!(
        tag_id_at(&sh.term, *top).is_some(),
        "the box starts on the tag's row"
    );
}
