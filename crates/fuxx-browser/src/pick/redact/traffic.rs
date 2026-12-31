//! What an agent isn't told of what a page and its server say to each other (Browser 3): the secrets in a header and in a
//! body, by the same names and shapes as in the page (`super`). Must not: cut anything, or know what asked for it.

use super::{HIDDEN, address, inside_quotes, is_secret};

/// `value` of the header `name`. A cookie keeps its name, and what an `Authorization` is of stays.
pub fn header(name: &str, value: &str) -> String {
    let is = |other: &str| name.eq_ignore_ascii_case(other);
    if is("cookie") {
        return value.split("; ").map(cookie).collect::<Vec<_>>().join("; ");
    }
    if is("set-cookie") {
        // Chrome gives several as lines.
        let lines = value.split('\n').map(|line| match line.split_once(';') {
            Some((first, rest)) => format!("{};{rest}", cookie(first)),
            None => cookie(line),
        });
        return lines.collect::<Vec<_>>().join("\n");
    }
    if is_secret(name, value) {
        let scheme = value.split_once(' ').map(|(scheme, _)| scheme);
        let scheme = scheme.filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphabetic()));
        return scheme.map_or(HIDDEN.to_string(), |scheme| format!("{scheme} {HIDDEN}"));
    }
    words(value)
}

fn cookie(pair: &str) -> String {
    match pair.split_once('=') {
        Some((name, _)) => format!("{name}={HIDDEN}"),
        None => HIDDEN.to_string(),
    }
}

/// `text`, sent or answered as `kind` (a `Content-Type`).
pub fn body(kind: &str, text: &str) -> String {
    let kind = kind.split(';').next().unwrap_or_default().trim();
    match kind.to_ascii_lowercase().as_str() {
        "application/x-www-form-urlencoded" => address(&format!("?{text}")).split_off("?".len()),
        "multipart/form-data" => parts(text),
        "text/html" => super::html(text),
        _ => words(text),
    }
}

/// Each address in it, and each value under a name in quotes, as JSON has them.
fn words(text: &str) -> String {
    inside_quotes(text, "\"")
}

/// A form's parts, each with its name in its own headers.
fn parts(text: &str) -> String {
    const NEXT: &str = "\r\n--";
    const BLANK: &str = "\r\n\r\n";
    let hidden = text.split(NEXT).map(|part| {
        let Some((head, value)) = part.split_once(BLANK) else {
            return part.to_string();
        };
        let name = head.split_once("name=\"").map_or("", |(_, rest)| rest);
        let name = name.split('"').next().unwrap_or_default();
        let value = if is_secret(name, value) {
            HIDDEN.to_string()
        } else {
            words(value)
        };
        format!("{head}{BLANK}{value}")
    });
    hidden.collect::<Vec<_>>().join(NEXT)
}

#[cfg(test)]
#[path = "traffic_tests.rs"]
mod tests;
