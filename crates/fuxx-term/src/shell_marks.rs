//! Reads shell-integration marks (OSC 133, the FinalTerm convention) from a terminal's raw
//! output (M11l). Neither `vte` nor `alacritty_terminal` handles OSC 133, so, like
//! `detector.rs` does for OSC 7 / 9 / 99 / 777, the bytes are scanned here, one at a time, so a
//! mark split across reads is still found.
//!
//! Read (each `ESC ]133;` + letter, ended by BEL or `ESC \`):
//! - `A` the prompt starts; `B` the prompt ends (typing starts);
//! - `C` output starts, with an optional `;cmdline_url=<%-encoded command>` (Kitty's key);
//! - `D` the command finished, with an optional `;<exit>`.
//!
//! Other letters and keys are ignored. A mark longer than `MARK_CAP` bytes keeps only its
//! letter (memory stays bounded): an overlong `C` still reads as output starting, without its
//! command (`truncated`); any other overlong mark is dropped.

use memchr::{memchr, memchr2};

/// The longest mark body (what follows `ESC ]133;`) kept whole; past it only the letter is.
pub const MARK_CAP: usize = 8192;

/// The intro. It starts with ESC and holds no other ESC, so a failed partial match can only
/// restart at an ESC.
const INTRO: &[u8] = b"\x1b]133;";
const CMDLINE_URL: &[u8] = b"cmdline_url=";

/// Finds `clear`'s erase-everything pair in a terminal's output: `ESC [ 3 J` (erase the
/// scrollback), cursor homes (`ESC [ H`) and `ESC [ 2 J` (erase the screen), nothing printed
/// between — the order macOS's `clear` sends them. alacritty's 2J scrolls the screen into the
/// scrollback, which the 3J before it had just emptied, so the old screen would stay above; the
/// caller empties the scrollback again where the pair ends. A plain 2J (zsh's ⌃L) keeps it.
#[derive(Clone, Debug, Default)]
pub struct FullClear {
    /// A 3J was seen and nothing but cursor homes since.
    armed: bool,
    /// The last byte was ESC.
    esc: bool,
    /// Inside `ESC [`: its parameters so far (capped).
    csi: Option<Vec<u8>>,
}

impl FullClear {
    /// Where in `bytes` a pair ends (just past its 2J).
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<usize> {
        let mut ends = Vec::new();
        for (i, &b) in bytes.iter().enumerate() {
            if let Some(params) = &mut self.csi {
                if (0x40..=0x7e).contains(&b) {
                    let params = std::mem::take(params);
                    self.csi = None;
                    match (params.as_slice(), b) {
                        (b"3", b'J') => self.armed = true,
                        (b"2", b'J') if self.armed => {
                            self.armed = false;
                            ends.push(i + 1);
                        }
                        (b"" | b"1" | b"1;1", b'H') => {}
                        _ => self.armed = false,
                    }
                } else if params.len() < 16 {
                    params.push(b);
                }
            } else if self.esc {
                self.esc = false;
                if b == b'[' {
                    self.csi = Some(Vec::new());
                } else {
                    self.armed = false;
                }
            } else if b == 0x1b {
                self.esc = true;
            } else {
                self.armed = false;
            }
        }
        ends
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mark {
    /// `redraw`: the shell redraws its prompt after a resize, so the terminal may empty it first
    /// (`blocks::resize`): true unless the A says `redraw=0` (kitty's rule).
    PromptStart {
        redraw: bool,
    },
    CommandStart,
    /// `cmd` is the decoded command line, if the mark had a valid one no longer than
    /// `blocks::CMD_CAP` bytes; `truncated` when it had one that was longer.
    OutputStart {
        cmd: Option<String>,
        truncated: bool,
    },
    Done {
        exit: Option<i32>,
    },
}

/// Finds the marks in a terminal's raw output, across reads.
pub struct MarkScanner {
    /// `clear`'s erase-everything pair, found as it goes by (`blocks::advance` empties the
    /// scrollback again after it).
    pub full_clear: FullClear,
    /// How many leading bytes of `INTRO` have matched so far.
    matched: usize,
    /// After the intro: the mark's body so far; none while not inside one.
    body: Option<Vec<u8>>,
    /// The body ran past `MARK_CAP`: `body` holds only its first two bytes (the letter and
    /// what follows it) and takes no more.
    overflow: bool,
    /// The body's last byte was an ESC, which may start its `ESC \` end.
    esc: bool,
}

impl Default for MarkScanner {
    fn default() -> Self {
        Self::new()
    }
}

impl MarkScanner {
    pub fn new() -> Self {
        MarkScanner {
            full_clear: FullClear::default(),
            matched: 0,
            body: None,
            overflow: false,
            esc: false,
        }
    }

    /// The marks ended in `bytes`, each with the index just past its terminator. A mark split
    /// across calls is reported by the call that ends it.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<(usize, Mark)> {
        let mut found = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            if self.at_rest() {
                match memchr(0x1b, &bytes[i..]) {
                    Some(skip) => i += skip,
                    None => break,
                }
            } else if self.in_plain_body() {
                // Inside a mark, up to the next BEL, ESC, CAN or SUB every byte is just appended.
                let rest = &bytes[i..];
                let mut span = memchr2(0x07, 0x1b, rest).unwrap_or(rest.len());
                if let Some(cancel) = memchr2(0x18, 0x1a, &rest[..span]) {
                    span = cancel;
                }
                if !self.overflow
                    && let Some(body) = self.body.as_mut()
                {
                    // One past the cap is enough to know the mark overflows.
                    let room = (MARK_CAP + 1).saturating_sub(body.len());
                    body.extend_from_slice(&rest[..span.min(room)]);
                    if body.len() > MARK_CAP {
                        body.truncate(2);
                        self.overflow = true;
                    }
                }
                if span > 0 {
                    i += span;
                    continue;
                }
            }
            let b = bytes[i];
            let at = i;
            i += 1;
            if let Some(mut body) = self.body.take() {
                let esc = std::mem::take(&mut self.esc);
                match (esc, b) {
                    (false, 0x07) | (true, b'\\') => {
                        let mark = if self.overflow {
                            overlong(&body)
                        } else {
                            parse(&body)
                        };
                        if let Some(mark) = mark {
                            found.push((at + 1, mark));
                        }
                    }
                    // An ESC that doesn't end it, or a CAN / SUB (which cancel any sequence
                    // in `vte`): something else began; this one is abandoned.
                    (true, _) | (false, 0x18 | 0x1a) => {}
                    (false, 0x1b) => {
                        self.esc = true;
                        self.body = Some(body);
                    }
                    (false, _) => {
                        if !self.overflow {
                            body.push(b);
                            if body.len() > MARK_CAP {
                                body.truncate(2);
                                self.overflow = true;
                            }
                        }
                        self.body = Some(body);
                    }
                }
            }
            if self.step_intro(b) {
                self.body = Some(Vec::new());
                self.overflow = false;
                self.esc = false;
            }
        }
        found
    }

    /// No intro partly matched and no mark open: a byte that is not ESC changes nothing.
    fn at_rest(&self) -> bool {
        self.body.is_none() && self.matched == 0
    }

    /// Inside a mark whose last byte was not an ESC, with no intro partly matched.
    fn in_plain_body(&self) -> bool {
        self.body.is_some() && !self.esc && self.matched == 0
    }

    /// Feeds one byte to the intro match; true when the whole intro has just matched.
    fn step_intro(&mut self, b: u8) -> bool {
        if b == INTRO[self.matched] {
            self.matched += 1;
            if self.matched == INTRO.len() {
                self.matched = 0;
                return true;
            }
        } else {
            // The byte that broke the match may itself be ESC: begin a fresh match from it.
            self.matched = usize::from(b == INTRO[0]);
        }
        false
    }
}

/// A mark's body (after `ESC ]133;`, before its terminator): the letter, then `;`-separated
/// options. Unknown letters, or a letter followed by anything but `;`, give none.
fn parse(body: &[u8]) -> Option<Mark> {
    let (&letter, rest) = body.split_first()?;
    let options = match rest {
        [] => &[][..],
        [b';', options @ ..] => options,
        _ => return None,
    };
    let mut options = options.split(|&b| b == b';').filter(|o| !o.is_empty());
    match letter {
        // kitty's rule: the shell redraws its prompt after a resize unless it says `redraw=0`
        // (powerlevel10k's own marks, plain A, rely on it: its README's fix for the resize mess).
        b'A' => Some(Mark::PromptStart {
            redraw: !options.any(|o| o == b"redraw=0"),
        }),
        b'B' => Some(Mark::CommandStart),
        b'C' => {
            let url = options.find_map(|o| o.strip_prefix(CMDLINE_URL));
            let decoded = url.and_then(percent_decode).filter(|cmd| !cmd.is_empty());
            let truncated = decoded
                .as_ref()
                .is_some_and(|cmd| cmd.len() > crate::blocks::CMD_CAP);
            let cmd = decoded.filter(|_| !truncated);
            Some(Mark::OutputStart { cmd, truncated })
        }
        b'D' => {
            // The exit code is the first option, when it is a number.
            let exit = body
                .get(2..)
                .and_then(|o| o.split(|&b| b == b';').next())
                .and_then(|o| std::str::from_utf8(o).ok())
                .and_then(|o| o.parse::<i32>().ok());
            Some(Mark::Done { exit })
        }
        _ => None,
    }
}

/// A mark that ran past `MARK_CAP`, from its first two bytes: a `C` (with options) still
/// means output started, its command too long to keep; anything else is dropped.
fn overlong(start: &[u8]) -> Option<Mark> {
    (start == b"C;").then_some(Mark::OutputStart {
        cmd: None,
        truncated: true,
    })
}

/// `%XX`-decodes `encoded` (as `detector::cwd_from_report` does) into UTF-8 text; bad
/// encoding or text that isn't UTF-8 gives none.
pub fn percent_decode(encoded: &[u8]) -> Option<String> {
    let mut out = Vec::with_capacity(encoded.len());
    let mut bytes = encoded.iter();
    while let Some(&b) = bytes.next() {
        if b != b'%' {
            out.push(b);
            continue;
        }
        let hex = |b: Option<&u8>| (*b? as char).to_digit(16);
        out.push((hex(bytes.next())? * 16 + hex(bytes.next())?) as u8);
    }
    String::from_utf8(out).ok()
}

/// The verbatim byte-at-a-time `feed` from before M11n: the oracle the fast one is proven against.
#[cfg(test)]
mod bytewise {
    use super::*;

    impl MarkScanner {
        pub(super) fn feed_bytewise(&mut self, bytes: &[u8]) -> Vec<(usize, Mark)> {
            let mut found = Vec::new();
            for (i, &b) in bytes.iter().enumerate() {
                if let Some(mut body) = self.body.take() {
                    let esc = std::mem::take(&mut self.esc);
                    match (esc, b) {
                        (false, 0x07) | (true, b'\\') => {
                            let mark = if self.overflow {
                                overlong(&body)
                            } else {
                                parse(&body)
                            };
                            if let Some(mark) = mark {
                                found.push((i + 1, mark));
                            }
                        }
                        (true, _) | (false, 0x18 | 0x1a) => {}
                        (false, 0x1b) => {
                            self.esc = true;
                            self.body = Some(body);
                        }
                        (false, _) => {
                            if !self.overflow {
                                body.push(b);
                                if body.len() > MARK_CAP {
                                    body.truncate(2);
                                    self.overflow = true;
                                }
                            }
                            self.body = Some(body);
                        }
                    }
                }
                if self.step_intro(b) {
                    self.body = Some(Vec::new());
                    self.overflow = false;
                    self.esc = false;
                }
            }
            found
        }
    }
}

#[cfg(test)]
mod equivalence {
    use super::*;
    use crate::detector::fixtures::*;

    /// Marks with offsets made absolute, fed in `chunks`.
    fn run(chunks: &[&[u8]], fast: bool) -> Vec<(usize, Mark)> {
        let mut s = MarkScanner::new();
        let mut at = 0;
        let mut out = Vec::new();
        for c in chunks {
            let marks = if fast { s.feed(c) } else { s.feed_bytewise(c) };
            out.extend(marks.into_iter().map(|(i, m)| (at + i, m)));
            at += c.len();
        }
        out
    }

    #[test]
    fn fast_scanners_match_bytewise_at_every_split() {
        let _ = MarkScanner::new().at_rest();
        for seed in 1..=200u64 {
            let stream = random_stream(seed);
            let ones: Vec<&[u8]> = stream.chunks(1).collect();
            let want = run(&ones, false);
            let got = run(&random_chunks(seed, &stream), true);
            assert_eq!(got, want, "marks, seed {seed}");
        }
    }

    #[test]
    fn fast_scanners_match_bytewise_split_at_every_offset() {
        for (k, stream) in exhaustive_streams().iter().enumerate() {
            let ones: Vec<&[u8]> = stream.chunks(1).collect();
            let want = run(&ones, false);
            if k == 0 {
                assert!(want.len() >= 6, "the stream holds several marks");
            }
            for cut in 0..=stream.len() {
                let (a, b) = stream.split_at(cut);
                assert_eq!(run(&[a, b], true), want, "stream {k}, cut {cut}");
            }
        }
    }

    /// The limit fixtures sit where they claim (as the oracle has it): a `D` body of
    /// `MARK_CAP` bytes is read, one byte more is dropped whole (a long `D` too), and an
    /// overlong `C` still reads as output starting, without its command.
    #[test]
    fn the_mark_cap_fixtures_straddle_the_cap() {
        let marks = |s: &[u8]| -> Vec<Mark> {
            let ones: Vec<&[u8]> = s.chunks(1).collect();
            run(&ones, false).into_iter().map(|(_, m)| m).collect()
        };
        let done = vec![Mark::Done { exit: Some(0) }];
        let overlong_c = vec![Mark::OutputStart {
            cmd: None,
            truncated: true,
        }];
        let l = limits();
        let got: Vec<Vec<Mark>> = l[5..].iter().map(|s| marks(s)).collect();
        assert_eq!(got[..4], [done.clone(), done.clone(), done, Vec::new()]);
        assert_eq!(got[4].len(), 1, "a `C` at the cap is read: {:?}", got[4]);
        assert_eq!(got[5], overlong_c);
        assert_eq!(got[6], Vec::new(), "a long `D` is dropped, not read cut");
    }
}

#[cfg(test)]
#[path = "shell_marks_tests.rs"]
mod tests;
