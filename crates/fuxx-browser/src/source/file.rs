//! The file of the workspace's folder that a source map (or a framework) names, each bundler in its own way.
//! Reads the disk: call it off the UI thread. Must not: name a file outside the folder, whatever the page says.

use std::path::{Component, Path, PathBuf};

/// The file `source` is, from `root`: `source` as a source map names it, for the script at `script_url`, or an address or
/// path of its own. None when `root` has no such file, or it is a library's.
pub fn workspace_file(source: &str, script_url: &str, root: &Path) -> Option<PathBuf> {
    let root = root.canonicalize().ok()?;
    candidates(source, script_url)
        .iter()
        .find_map(|path| own_file(path, &root))
}

/// Where `source` may be, best first: a path from the disk's root, or one from the workspace's.
fn candidates(source: &str, script_url: &str) -> Vec<PathBuf> {
    let source = source.split(['?', '#']).next().unwrap_or(source);
    let source = percent_decoded(source);
    if let Some(path) = bundled(&source) {
        return vec![PathBuf::from(path)];
    }
    if let Some(path) = path_of(&source) {
        return on_server(path);
    }
    // Relative: beside its script, as the map's own rules say; else from the folder's top.
    let script = percent_decoded(script_url.split(['?', '#']).next().unwrap_or(""));
    let beside = path_of(&script)
        .and_then(|path| path.rsplit_once('/'))
        .map(|(folder, _)| on_server(&format!("{folder}/{source}")));
    let mut found = beside.unwrap_or_default();
    found.push(PathBuf::from(source));
    found
}

/// A path the dev server serves: one on the disk under `/@fs/`; else from the workspace's top, or already a whole path (a
/// framework's own note).
fn on_server(path: &str) -> Vec<PathBuf> {
    match path.strip_prefix("/@fs/") {
        Some(disk) => vec![PathBuf::from(format!("/{disk}"))],
        None => vec![
            PathBuf::from(path.trim_start_matches('/')),
            PathBuf::from(path),
        ],
    }
}

/// The path in a bundler's own address: `webpack://name/./src/a.tsx`, `webpack-internal:///(layer)/./src/a.tsx`,
/// `turbopack:///[project]/src/a.tsx`.
fn bundled(source: &str) -> Option<&str> {
    let (scheme, rest) = source.split_once("://")?;
    if !scheme.starts_with("webpack") && !scheme.starts_with("turbopack") {
        return None;
    }
    // The name before the first slash is the bundle's, and a layer or `[project]` may follow.
    let (_, mut path) = rest.split_once('/')?;
    while let Some((first, more)) = path.split_once('/') {
        let marker = first.is_empty()
            || first == "."
            || (first.starts_with('(') && first.ends_with(')'))
            || (first.starts_with('[') && first.ends_with(']'));
        if !marker {
            break;
        }
        path = more;
    }
    Some(path)
}

/// An address's path (`http://…/src/a.tsx`, `file:///…`), or `source` itself when it is a whole path.
fn path_of(source: &str) -> Option<&str> {
    match source.split_once("://") {
        Some((_, rest)) => rest.find('/').map(|slash| &rest[slash..]),
        None => source.starts_with('/').then_some(source),
    }
}

/// `path` from `root`, when it is a file inside it (its links followed) and not a library's.
fn own_file(path: &Path, root: &Path) -> Option<PathBuf> {
    let real = root.join(path).canonicalize().ok()?;
    let own = real.strip_prefix(root).ok()?;
    let library = own
        .components()
        .any(|c| c == Component::Normal("node_modules".as_ref()));
    (real.is_file() && !library).then(|| own.to_path_buf())
}

/// `text` with its `%20`s read; one that isn't whole, or doesn't make text, as it was.
fn percent_decoded(text: &str) -> String {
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

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;
