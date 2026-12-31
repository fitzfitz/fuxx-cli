//! A stack's frames, each `name@address:line:column` in WebKit and `at name (address:line:column)` in Chromium, those of libraries left out where their address says so.
//! Must not: decide which frame is yours; a bundle's address can't say, its source map does.

/// How many frames are worth looking up: yours comes first, right after the framework's own.
const MAX_FRAMES: usize = 8;

/// A place in a script the page loaded; `line` and `column` start at 1.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub url: String,
    pub line: u32,
    pub column: u32,
}

/// `stack`'s frames that may be yours, in order: not a library's, not React's own, none without an address.
pub fn own_frames(stack: &str) -> Vec<Frame> {
    stack
        .lines()
        .filter_map(frame)
        .filter(|f| !is_library(&f.url))
        .take(MAX_FRAMES)
        .collect()
}

/// One line of a stack; React's own frames, and those with no address, are none.
fn frame(line: &str) -> Option<Frame> {
    let line = line.trim();
    let (name, rest) = match line.strip_prefix("at ") {
        Some(chromium) => match chromium.strip_suffix(')').and_then(|l| l.split_once(" (")) {
            // `Object.name`, `exports.name`, `async name`.
            Some((name, rest)) => (name.rsplit(['.', ' ']).next().unwrap_or(name), rest),
            None => ("", chromium.strip_prefix("async ").unwrap_or(chromium)),
        },
        None => {
            // The address may hold an `@` of its own (`/@fs/…`), after its `://`.
            let scheme = line.find("://")?;
            match line[..scheme].rfind('@') {
                Some(at) => (&line[..at], &line[at + 1..]),
                None => ("", line),
            }
        }
    };
    if !rest.contains("://") {
        return None;
    }
    if name.starts_with("react_stack_bottom_frame") || name.starts_with("react-stack-") {
        return None;
    }
    let mut parts = rest.trim().rsplitn(3, ':');
    let column = parts.next()?.parse().ok()?;
    let line = parts.next()?.parse().ok()?;
    let url = parts.next()?.to_string();
    (line > 0 && column > 0).then_some(Frame { url, line, column })
}

/// Whether a script's address says it is a library's: a package folder, or Vite's bundled packages.
fn is_library(url: &str) -> bool {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    path.contains("/node_modules/") || path.contains("/.vite/deps/") || path.contains("/@vite/")
}

#[cfg(test)]
#[path = "stack_tests.rs"]
mod tests;
