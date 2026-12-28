//! What an agent isn't told of a page: values that look like secrets, in an address and in an element's attributes. Each
//! becomes `•••`. What a picture shows, and the page's own text, are left as they are.
//! Must not: be the only guard: it goes by names and shapes, and a secret can have neither.

/// What a hidden value reads as.
const HIDDEN: &str = "•••";

/// Parts of a name that say its value is a secret.
const SECRET_NAMES: [&str; 14] = [
    "token",
    "secret",
    "passw",
    "pwd",
    "apikey",
    "api-key",
    "api_key",
    "csrf",
    "xsrf",
    "session",
    "credential",
    "signature",
    "jwt",
    "nonce",
];
/// Names that are a secret's only as they stand, with a value long enough to be one.
const SECRET_WHEN_LONG: [&str; 4] = ["code", "key", "sig", "state"];
const LONG: usize = 16;

/// How the keys of services that hand them out start.
const KEY_STARTS: [&str; 13] = [
    "sk-",
    "sk_",
    "rk_",
    "ghp_",
    "gho_",
    "ghs_",
    "ghu_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "AIza",
];

/// Attributes whose value is an address.
const ADDRESSES: [&str; 6] = ["href", "src", "action", "formaction", "poster", "data"];

fn is_secret(name: &str, value: &str) -> bool {
    let name = name.to_ascii_lowercase();
    // "auth" and "authorization", not "author".
    let auth = name.contains("auth") && (!name.contains("author") || name.contains("authori"));
    if value.is_empty() {
        return false;
    }
    auth || SECRET_NAMES.iter().any(|s| name.contains(s))
        || (value.len() >= LONG && SECRET_WHEN_LONG.contains(&name.as_str()))
        || looks_secret(value)
}

/// Whether `value` has a secret's shape whatever it is called: a JSON web token, a service's key.
fn looks_secret(value: &str) -> bool {
    let value = value.trim();
    let value = value.strip_prefix("Bearer ").unwrap_or(value);
    let token = value.starts_with("eyJ") && value.matches('.').count() == 2;
    let key = KEY_STARTS.iter().any(|start| value.starts_with(start));
    value.len() >= LONG && !value.contains(' ') && (token || key)
}

/// `url` with the values of secret-looking parameters hidden (after `?` and `#`), and a name and password before its host.
pub fn address(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    let (before, after) = match url.find(['?', '#']) {
        Some(at) => url.split_at(at),
        None => (url, ""),
    };
    match before.split_once("://") {
        Some((scheme, rest)) => {
            let host = rest.find('/').unwrap_or(rest.len());
            let user = rest[..host].rfind('@').map_or(0, |at| at + 1);
            out.push_str(scheme);
            out.push_str("://");
            if user > 0 {
                out.push_str(HIDDEN);
                out.push('@');
            }
            out.push_str(&rest[user..]);
        }
        None => out.push_str(before),
    }
    // Each piece starts with what separates it from the last: `?`, `#`, `&` or `;`.
    let mut rest = after;
    while let Some(separator) = rest.chars().next() {
        let piece = &rest[separator.len_utf8()..];
        let end = piece.find(['?', '#', '&', ';']).unwrap_or(piece.len());
        out.push(separator);
        match piece[..end].split_once('=') {
            // `#/route?token=…`: the route's own part has no `=`.
            Some((name, value)) if is_secret(name, value) => {
                out.push_str(name);
                out.push('=');
                out.push_str(HIDDEN);
            }
            _ => out.push_str(&piece[..end]),
        }
        rest = &piece[end..];
    }
    out
}

/// An element's outer HTML, as a browser writes it (each value in double quotes, a quote inside one as `&quot;`), its
/// secret-looking values hidden: by name, by shape, a password or hidden field's, a `meta`'s by its name. Pictures inside
/// it (`data:` addresses) are cut to their kind.
pub fn html(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        let (text, tag) = rest.split_at(open);
        out.push_str(text);
        let starts = tag[1..].starts_with(|c: char| c.is_ascii_alphabetic());
        if !starts {
            out.push('<');
            rest = &tag[1..];
            continue;
        }
        let name_end = tag
            .find(|c: char| c.is_whitespace() || c == '>')
            .unwrap_or(tag.len());
        out.push_str(&tag[..name_end]);
        let (attributes, after) = attributes(&tag[name_end..]);
        write_attributes(&tag[1..name_end], &attributes, &mut out);
        rest = after;
    }
    out.push_str(rest);
    out
}

/// A tag's attributes from after its name, each with its value if it has one, and what follows the last. A tag cut short
/// keeps what it has.
fn attributes(tag: &str) -> (Vec<(&str, Option<&str>)>, &str) {
    let mut found = vec![];
    let mut rest = tag;
    loop {
        rest = rest.trim_start();
        if rest.is_empty() || rest.starts_with('>') {
            return (found, rest);
        }
        let end = rest
            .find(|c: char| c.is_whitespace() || c == '=' || c == '>')
            .unwrap_or(rest.len());
        // A stray `=` is a name's first letter, as HTML has it.
        let end = end.max(rest.chars().next().map_or(1, char::len_utf8));
        let (name, after) = rest.split_at(end);
        match after.strip_prefix("=\"") {
            Some(value) => {
                let close = value.find('"').unwrap_or(value.len());
                found.push((name, Some(&value[..close])));
                rest = value.get(close + 1..).unwrap_or("");
            }
            None => {
                found.push((name, None));
                rest = after;
            }
        }
    }
}

fn write_attributes(tag: &str, attributes: &[(&str, Option<&str>)], out: &mut String) {
    let value_of = |name: &str| {
        let found = attributes
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name));
        found.and_then(|(_, value)| *value).unwrap_or("")
    };
    let field =
        tag.eq_ignore_ascii_case("input") && ["password", "hidden"].contains(&value_of("type"));
    // `<meta name="csrf-token" content="…">`, `<input name="api_key" value="…">`: the name says what the value is.
    let named = [value_of("name"), value_of("id")];
    for &(name, value) in attributes {
        out.push(' ');
        out.push_str(name);
        let Some(value) = value else { continue };
        let holds = name.eq_ignore_ascii_case("value") || name.eq_ignore_ascii_case("content");
        let hidden = !value.is_empty()
            && (is_secret(own_name(name), value)
                || (holds && (field || named.iter().any(|n| is_secret(n, value)))));
        out.push_str("=\"");
        if hidden {
            out.push_str(HIDDEN);
        } else if let Some(data) = value.strip_prefix("data:") {
            let kind = data.split([';', ',']).next().unwrap_or("");
            out.push_str("data:");
            out.push_str(kind);
            out.push(',');
            out.push('…');
        } else if ADDRESSES.contains(&name.to_ascii_lowercase().as_str()) {
            out.push_str(&address(value));
        } else {
            out.push_str(value);
        }
        out.push('"');
    }
}

/// An attribute's name for `is_secret`; none for those that name something else's look or role: a test id, a label, an
/// `autocomplete="current-password"`.
fn own_name(name: &str) -> &str {
    let name_only = name.starts_with("aria-") || name.starts_with("data-test") || name == "data-cy";
    if name_only { "" } else { name }
}

#[cfg(test)]
#[path = "redact_tests.rs"]
mod tests;
