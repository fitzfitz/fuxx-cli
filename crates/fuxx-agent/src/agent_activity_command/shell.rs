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
#[allow(
    clippy::too_many_lines,
    reason = "moved as is in Arch 2c; splitting it is a logic change, not part of the move"
)]
pub(super) fn segments(command: &str) -> Option<Vec<Segment>> {
    let (text, bodies) = cut_heredocs(command);
    let mut bodies = bodies.into_iter();
    let mut segs = Vec::new();
    let mut cur = Segment::default();
    let mut word = String::new();
    let mut has_word = false;
    let mut quote: Option<char> = None;
    #[derive(Clone, Copy)]
    enum Next {
        Out,
        Heredoc,
        Skip,
    }
    let mut pending: Option<Next> = None;
    let mut finish =
        |word: &mut String, has_word: &mut bool, cur: &mut Segment, pending: &mut Option<Next>| {
            if word.is_empty() && !*has_word {
                return;
            }
            let w = std::mem::take(word);
            *has_word = false;
            match pending.take() {
                Some(Next::Out) => cur.outs.push(w),
                Some(Next::Heredoc) => cur.body = bodies.next(),
                Some(Next::Skip) => {}
                None => cur.words.push(w),
            }
        };
    let end = |cur: &mut Segment, segs: &mut Vec<Segment>, sep: Sep| {
        let mut done = std::mem::take(cur);
        if !done.words.is_empty() || !done.outs.is_empty() || done.body.is_some() {
            done.sep = sep;
            segs.push(done);
        }
    };
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else if q == '"' && c == '\\' {
                if let Some(n) = chars.next() {
                    word.push(n);
                }
            } else {
                word.push(c);
            }
            continue;
        }
        match c {
            '\'' | '"' => {
                quote = Some(c);
                has_word = true;
            }
            '\\' => match chars.next() {
                Some('\n') | None => {}
                Some(n) => word.push(n),
            },
            ' ' | '\t' | '\r' | '(' | ')' => {
                finish(&mut word, &mut has_word, &mut cur, &mut pending)
            }
            '\n' | ';' => {
                finish(&mut word, &mut has_word, &mut cur, &mut pending);
                end(&mut cur, &mut segs, Sep::Then);
            }
            '|' => {
                finish(&mut word, &mut has_word, &mut cur, &mut pending);
                let sep = match chars.peek() {
                    Some('|') => {
                        chars.next();
                        Sep::Then
                    }
                    Some('&') => {
                        chars.next();
                        Sep::Pipe
                    }
                    _ => Sep::Pipe,
                };
                end(&mut cur, &mut segs, sep);
            }
            '&' => {
                finish(&mut word, &mut has_word, &mut cur, &mut pending);
                match chars.peek() {
                    Some('&') => {
                        chars.next();
                        end(&mut cur, &mut segs, Sep::And);
                    }
                    Some('>') => {
                        chars.next();
                        if chars.peek() == Some(&'>') {
                            chars.next();
                        }
                        pending = Some(Next::Out);
                    }
                    _ => end(&mut cur, &mut segs, Sep::Background),
                }
            }
            '>' => {
                if !word.is_empty() && word.chars().all(|c| c.is_ascii_digit()) {
                    word.clear(); // the fd: `2>`
                } else {
                    finish(&mut word, &mut has_word, &mut cur, &mut pending);
                }
                if matches!(chars.peek(), Some('>') | Some('|')) {
                    chars.next();
                }
                while chars.peek() == Some(&' ') {
                    chars.next();
                }
                if chars.peek() == Some(&'&') {
                    chars.next(); // `>&2`, `2>&1`: a copy of a stream, not a file
                    while chars
                        .peek()
                        .is_some_and(|c| c.is_ascii_digit() || *c == '-')
                    {
                        chars.next();
                    }
                } else {
                    pending = Some(Next::Out);
                }
            }
            '<' => {
                finish(&mut word, &mut has_word, &mut cur, &mut pending);
                if chars.peek() == Some(&'<') {
                    chars.next();
                    if chars.peek() == Some(&'<') {
                        chars.next();
                        pending = Some(Next::Skip);
                    } else {
                        if chars.peek() == Some(&'-') {
                            chars.next();
                        }
                        pending = Some(Next::Heredoc);
                    }
                } else {
                    pending = Some(Next::Skip);
                }
            }
            _ => word.push(c),
        }
    }
    if quote.is_some() {
        return None;
    }
    finish(&mut word, &mut has_word, &mut cur, &mut pending);
    end(&mut cur, &mut segs, Sep::End);
    // Separators with nothing after them (a closing new line, a trailing `;`) end it.
    if let Some(last) = segs.last_mut()
        && last.sep == Sep::Then
    {
        last.sep = Sep::End;
    }
    Some(segs)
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
