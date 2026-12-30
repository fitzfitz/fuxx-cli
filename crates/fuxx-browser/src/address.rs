//! M10c: the one place an address typed for the agent browser becomes a URL. Only `http` and
//! `https` get through. No GPUI, no WebKit.

/// The refusal for every other scheme.
const ONLY_HTTP: &str = "only http and https addresses can be opened";

/// Turn what was typed into an `http(s)` URL, or say why not. A bare host gets `http://` when
/// it is `localhost`, `*.localhost`, an IPv4 or a bracketed IPv6 address, else `https://`.
/// Only the scheme is lowercased; a path, query and fragment stay as given. `about:blank` is
/// the one internal address that is let through.
pub fn normalize_url(input: &str) -> Result<String, String> {
    let input = input.trim();
    if input.is_empty() {
        return Err("empty address".to_string());
    }
    if input.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("an address can't contain spaces or control characters".to_string());
    }
    if input.eq_ignore_ascii_case("about:blank") {
        return Ok("about:blank".to_string());
    }
    // Only a leading `scheme://` is one: a `://` after a `/`, `?` or `#` is in the path.
    if let Some((scheme, rest)) = input.split_once("://")
        && !scheme.contains(['/', '?', '#'])
    {
        let scheme = scheme.to_ascii_lowercase();
        return if (scheme == "http" || scheme == "https") && !rest.is_empty() {
            Ok(format!("{scheme}://{rest}"))
        } else {
            Err(ONLY_HTTP.to_string())
        };
    }
    // No `://`: a scheme-like prefix (`javascript:`, `about:`, `data:`) is refused, but
    // `host:port` is a bare host. A port is digits, at least one: `javascript:` alone is no
    // host with an empty port.
    let authority = input.split(['/', '?', '#']).next().unwrap_or("");
    if let Some((before, after)) = authority.split_once(':')
        && !before.is_empty()
        && !before.starts_with('[')
        && (after.is_empty() || !after.chars().all(|c| c.is_ascii_digit()))
    {
        return Err(ONLY_HTTP.to_string());
    }
    if authority.is_empty() {
        return Err("an address needs a host".to_string());
    }
    let scheme = if is_local(host_of(authority)) {
        "http"
    } else {
        "https"
    };
    Ok(format!("{scheme}://{input}"))
}

/// The host part of `host[:port]`, brackets kept for IPv6, any `user@` dropped.
fn host_of(authority: &str) -> &str {
    let authority = authority.rsplit('@').next().unwrap_or(authority);
    if authority.starts_with('[') {
        return match authority.find(']') {
            Some(end) => &authority[..=end],
            None => authority,
        };
    }
    authority.split(':').next().unwrap_or(authority)
}

/// `localhost`, `*.localhost`, an IPv4 address or a bracketed IPv6 address.
fn is_local(host: &str) -> bool {
    let lower = host.to_ascii_lowercase();
    if lower == "localhost" || lower.ends_with(".localhost") {
        return true;
    }
    if lower.starts_with('[') && lower.ends_with(']') {
        return true;
    }
    let parts: Vec<&str> = lower.split('.').collect();
    parts.len() == 4
        && parts.iter().all(|p| {
            !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) && p.parse::<u8>().is_ok()
        })
}

/// `text` with every byte but ASCII letters, digits, `-_.~` and `keep` written `%XX`.
pub fn percent_encode(text: &str, keep: &[u8]) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') || keep.contains(&b)
        {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `text` with its `%20`s read; one that isn't whole, or doesn't make text, as it was.
pub(crate) fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| bytes.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(bytes[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_string())
}

/// Whether `name` ends in `.html` or `.htm` (any case): a page fuxx's browser shows (chore 35).
pub fn is_page_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".html") || lower.ends_with(".htm")
}

/// Chore 35: the `file://` address of the page at absolute `path`; none for a relative path or
/// a file that isn't a page (`is_page_name`).
pub fn page_url(path: &std::path::Path) -> Option<String> {
    let text = path.to_str()?;
    (path.is_absolute() && is_page_name(text))
        .then(|| format!("file://{}", percent_encode(text, b"/")))
}

/// Chore 35: whether `url` is a local page's address, `file://` and a path (before any `?` or
/// `#`) that `is_page_name`. The one `file://` a program's own opening may show in fuxx.
pub fn is_local_page(url: &str) -> bool {
    let Some(scheme) = url.get(..7) else {
        return false;
    };
    let path = url[7..].split(['?', '#']).next().unwrap_or("");
    scheme.eq_ignore_ascii_case("file://") && is_page_name(path)
}

/// The page on disk `url` is, as `page_url` names it, its links followed, and what follows it (`?v=3`, `#part`) kept; `url`
/// itself for anything else, or a file that isn't there. Reads the disk.
pub fn real_page(url: &str) -> String {
    let end = url.find(['?', '#']).unwrap_or(url.len());
    is_local_page(url)
        .then(|| std::fs::canonicalize(percent_decoded(&url[7..end])).ok())
        .flatten()
        .and_then(|file| page_url(&file))
        .map_or_else(|| url.to_string(), |page| page + &url[end..])
}

/// Whether `a` and `b` are the same page on disk, whatever follows its file (`?v=3`, `#part`).
pub fn same_local_page(a: &str, b: &str) -> bool {
    let file = |url: &str| {
        let end = url.find(['?', '#']).unwrap_or(url.len());
        is_local_page(url).then(|| percent_decoded(&url[7..end]))
    };
    file(a).is_some_and(|a| file(b) == Some(a))
}

/// Whether a browser page may go to `url` (the navigation policy, after the chores 33–35
/// review): anywhere but a `file://` that isn't a page (`is_local_page`), so a local page's tab
/// can't be steered (a link, a script, `browser.eval`) to show another file on disk.
pub fn may_navigate(url: &str) -> bool {
    let file = url
        .get(..5)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("file:"));
    !file || is_local_page(url)
}

#[cfg(test)]
#[path = "address_tests.rs"]
mod tests;
