//! A shell command line cut into what runs: its segments (words unquoted, `>` targets, the heredoc read,
//! what follows each), heredocs set aside, and a script's quoted literals.

/// What follows a segment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Sep {
    /// `&&`.
    And,
    /// `|` or `|&`.
    Pipe,
    /// `;`, `||` or a new line: the next command's exit replaces this one's.
    Then,
    /// `&`: run in the background, its exit never seen.
    Background,
    /// Nothing: the last command.
    #[default]
    End,
}

/// One command between `&&`, `||`, `;`, `|` or a new line: its words (unquoted), its `>` / `>>`
/// targets, the heredoc it reads, and what follows it.
#[derive(Default)]
pub(super) struct Segment {
    pub(super) words: Vec<String>,
    pub(super) outs: Vec<String>,
    pub(super) body: Option<String>,
    pub(super) sep: Sep,
}

/// The quoted string literals in a script (one line each).
pub(super) fn literals(code: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in code.lines() {
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            if c != '\'' && c != '"' {
                continue;
            }
            let mut lit = String::new();
            let mut closed = false;
            while let Some(d) = chars.next() {
                if d == '\\' {
                    chars.next();
                } else if d == c {
                    closed = true;
                    break;
                } else {
                    lit.push(d);
                }
            }
            if closed && !lit.is_empty() {
                out.push(lit);
            }
        }
    }
    out
}

/// `command` cut into segments, heredoc bodies kept apart; None for an unclosed quote.
pub(super) fn segments(command: &str) -> Option<Vec<Segment>> {
    let (text, bodies) = cut_heredocs(command);
    Lexer {
        chars: text.chars().peekable(),
        bodies: bodies.into_iter(),
        segs: Vec::new(),
        cur: Segment::default(),
        word: String::new(),
        has_word: false,
        quote: None,
        pending: None,
    }
    .run()
}

/// What the next word is, after a redirect: a file written to, a heredoc's marker, or a word to
/// skip (an input file, a here-string).
#[derive(Clone, Copy)]
enum Next {
    Out,
    Heredoc,
    Skip,
}

/// Reading a command line a character at a time (`segments`).
struct Lexer<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    /// The heredocs' bodies, in order: each `<<` takes the next.
    bodies: std::vec::IntoIter<String>,
    segs: Vec<Segment>,
    /// The segment being read.
    cur: Segment,
    /// The word being read, and whether it has started (a quoted empty word counts).
    word: String,
    has_word: bool,
    /// The quote open, if any.
    quote: Option<char>,
    /// What the next word is, after a redirect.
    pending: Option<Next>,
}

impl Lexer<'_> {
    fn run(mut self) -> Option<Vec<Segment>> {
        while let Some(c) = self.chars.next() {
            if let Some(q) = self.quote {
                self.quoted(q, c);
                continue;
            }
            match c {
                '\'' | '"' => {
                    self.quote = Some(c);
                    self.has_word = true;
                }
                '\\' => match self.chars.next() {
                    Some('\n') | None => {}
                    Some(n) => self.word.push(n),
                },
                ' ' | '\t' | '\r' | '(' | ')' => self.finish(),
                '\n' | ';' => {
                    self.finish();
                    self.end(Sep::Then);
                }
                '|' => self.pipe(),
                '&' => self.ampersand(),
                '>' => self.redirect_out(),
                '<' => self.redirect_in(),
                _ => self.word.push(c),
            }
        }
        if self.quote.is_some() {
            return None;
        }
        self.finish();
        self.end(Sep::End);
        // Separators with nothing after them (a closing new line, a trailing `;`) end it.
        if let Some(last) = self.segs.last_mut()
            && last.sep == Sep::Then
        {
            last.sep = Sep::End;
        }
        Some(self.segs)
    }

    /// `c` inside quote `q`: the quote closes, a `\` in double quotes escapes, the rest is the
    /// word's.
    fn quoted(&mut self, q: char, c: char) {
        if c == q {
            self.quote = None;
        } else if q == '"' && c == '\\' {
            if let Some(n) = self.chars.next() {
                self.word.push(n);
            }
        } else {
            self.word.push(c);
        }
    }

    /// The word ends: it is a redirect's file, a heredoc (its body taken), skipped, or a word.
    fn finish(&mut self) {
        if self.word.is_empty() && !self.has_word {
            return;
        }
        let w = std::mem::take(&mut self.word);
        self.has_word = false;
        match self.pending.take() {
            Some(Next::Out) => self.cur.outs.push(w),
            Some(Next::Heredoc) => self.cur.body = self.bodies.next(),
            Some(Next::Skip) => {}
            None => self.cur.words.push(w),
        }
    }

    /// The segment ends with `sep` (one with nothing in it is dropped).
    fn end(&mut self, sep: Sep) {
        let mut done = std::mem::take(&mut self.cur);
        if !done.words.is_empty() || !done.outs.is_empty() || done.body.is_some() {
            done.sep = sep;
            self.segs.push(done);
        }
    }

    /// `|` (a pipe), `||` (then), `|&` (a pipe of both streams).
    fn pipe(&mut self) {
        self.finish();
        let sep = match self.chars.peek() {
            Some('|') => {
                self.chars.next();
                Sep::Then
            }
            Some('&') => {
                self.chars.next();
                Sep::Pipe
            }
            _ => Sep::Pipe,
        };
        self.end(sep);
    }

    /// `&&` (and), `&>` / `&>>` (both streams to a file), `&` (the background).
    fn ampersand(&mut self) {
        self.finish();
        match self.chars.peek() {
            Some('&') => {
                self.chars.next();
                self.end(Sep::And);
            }
            Some('>') => {
                self.chars.next();
                if self.chars.peek() == Some(&'>') {
                    self.chars.next();
                }
                self.pending = Some(Next::Out);
            }
            _ => self.end(Sep::Background),
        }
    }

    /// `>`, `>>`, `>|`, an fd's (`2>`): the next word is a file written to; `>&2`, `2>&1` copy a
    /// stream instead (no file).
    fn redirect_out(&mut self) {
        if !self.word.is_empty() && self.word.chars().all(|c| c.is_ascii_digit()) {
            self.word.clear(); // the fd: `2>`
        } else {
            self.finish();
        }
        if matches!(self.chars.peek(), Some('>') | Some('|')) {
            self.chars.next();
        }
        while self.chars.peek() == Some(&' ') {
            self.chars.next();
        }
        if self.chars.peek() == Some(&'&') {
            self.chars.next(); // `>&2`, `2>&1`: a copy of a stream, not a file
            while self
                .chars
                .peek()
                .is_some_and(|c| c.is_ascii_digit() || *c == '-')
            {
                self.chars.next();
            }
        } else {
            self.pending = Some(Next::Out);
        }
    }

    /// `<` (an input file), `<<` / `<<-` (a heredoc), `<<<` (a here-string): the next word.
    fn redirect_in(&mut self) {
        self.finish();
        if self.chars.peek() == Some(&'<') {
            self.chars.next();
            if self.chars.peek() == Some(&'<') {
                self.chars.next();
                self.pending = Some(Next::Skip);
            } else {
                if self.chars.peek() == Some(&'-') {
                    self.chars.next();
                }
                self.pending = Some(Next::Heredoc);
            }
        } else {
            self.pending = Some(Next::Skip);
        }
    }
}

/// `command` without its heredoc bodies, and the bodies in the order their `<<` comes.
pub(super) fn cut_heredocs(command: &str) -> (String, Vec<String>) {
    let mut text = String::new();
    let mut bodies = Vec::new();
    let mut quote: Option<char> = None;
    let mut lines = command.split('\n');
    while let Some(line) = lines.next() {
        let starts = heredoc_starts(line, &mut quote);
        text.push_str(line);
        text.push('\n');
        for (delimiter, dash) in starts {
            let mut body = String::new();
            for l in lines.by_ref() {
                let probe = if dash { l.trim_start_matches('\t') } else { l };
                if probe.trim() == delimiter {
                    break;
                }
                body.push_str(l);
                body.push('\n');
            }
            bodies.push(body);
        }
    }
    (text, bodies)
}

/// The heredocs a line opens (`<<WORD`, `<<'WORD'`, `<<-WORD`): each delimiter and whether it
/// is the `<<-` kind. `quote` carries an open quote across lines.
pub(super) fn heredoc_starts(line: &str, quote: &mut Option<char>) -> Vec<(String, bool)> {
    let chars: Vec<char> = line.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if let Some(q) = *quote {
            if c == q {
                *quote = None;
            } else if q == '"' && c == '\\' {
                i += 1;
            }
            i += 1;
            continue;
        }
        match c {
            '\'' | '"' => *quote = Some(c),
            '\\' => i += 1,
            '<' if chars.get(i + 1) == Some(&'<') && chars.get(i + 2) != Some(&'<') => {
                i += 2;
                let dash = chars.get(i) == Some(&'-');
                if dash {
                    i += 1;
                }
                while chars.get(i) == Some(&' ') {
                    i += 1;
                }
                let mut delimiter = String::new();
                if let Some(&q) = chars.get(i).filter(|c| **c == '\'' || **c == '"') {
                    i += 1;
                    while let Some(&d) = chars.get(i) {
                        i += 1;
                        if d == q {
                            break;
                        }
                        delimiter.push(d);
                    }
                } else {
                    while let Some(&d) = chars.get(i) {
                        if d.is_whitespace() || ";|&<>()".contains(d) {
                            break;
                        }
                        if d != '\\' {
                            delimiter.push(d);
                        }
                        i += 1;
                    }
                }
                if !delimiter.is_empty() {
                    out.push((delimiter, dash));
                }
                continue;
            }
            '<' if chars.get(i + 1) == Some(&'<') => i += 2, // `<<<`
            _ => {}
        }
        i += 1;
    }
    out
}
