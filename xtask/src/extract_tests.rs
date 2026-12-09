//! `cargo xtask extract-tests <files…>` (Arch 1, one-shot; removed once the tests are out): moves
//! a file's tail `#[cfg(test)] mod tests { … }` into a sibling test file (`foo.rs` →
//! `foo_tests.rs` with `#[path]`; `mod.rs` → `tests.rs`), the body copied verbatim (rustfmt
//! re-indents the code; a string's inside never changes). Owns the split; refuses anything that
//! isn't a plain tail test module.

/// Why a file was left alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// No top-level `mod tests {` in the file.
    NoTestModule,
    /// The module has no `#[cfg(…test…)]` above it.
    NoCfgTest,
    /// Something other than whitespace follows the module's closing brace.
    NotTail,
    /// Its braces don't balance (or a string never ends).
    Unbalanced,
    /// The sibling it would write (or a `tests/` folder) is already there.
    Taken(String),
}

/// The two files a split makes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Extracted {
    /// The code file, ending in `mod tests;`.
    pub(crate) code: String,
    /// The test file's name, beside the code file.
    pub(crate) tests_file: String,
    /// The module's body.
    pub(crate) tests: String,
}

/// The index of the `}` closing the `{` at `open`, skipping strings, raw strings, chars and
/// comments; `None` if it never closes.
fn matching_brace(src: &str, open: usize) -> Option<usize> {
    let b = src.as_bytes();
    let ident = |c: u8| c.is_ascii_alphanumeric() || c == b'_';
    let mut depth = 0usize;
    let mut i = open;
    while i < b.len() {
        match b[i] {
            b'/' if b.get(i + 1) == Some(&b'/') => {
                while i < b.len() && b[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                let mut nest = 1;
                i += 2;
                while i < b.len() && nest > 0 {
                    if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
                        nest += 1;
                        i += 1;
                    } else if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
                        nest -= 1;
                        i += 1;
                    }
                    i += 1;
                }
                continue;
            }
            b'r' if matches!(b.get(i + 1), Some(b'"' | b'#'))
                && (i == 0
                    || !ident(b[i - 1])
                    || (b[i - 1] == b'b' && (i < 2 || !ident(b[i - 2])))) =>
            {
                let mut j = i + 1;
                let mut hashes = 0;
                while b.get(j) == Some(&b'#') {
                    hashes += 1;
                    j += 1;
                }
                if b.get(j) != Some(&b'"') {
                    i += 1;
                    continue;
                }
                j += 1;
                loop {
                    if j >= b.len() {
                        return None;
                    }
                    if b[j] == b'"' && (1..=hashes).all(|k| b.get(j + k) == Some(&b'#')) {
                        i = j + hashes;
                        break;
                    }
                    j += 1;
                }
            }
            b'"' => {
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    if b[i] == b'\\' {
                        i += 1;
                    }
                    i += 1;
                }
                if i >= b.len() {
                    return None;
                }
            }
            b'\'' => {
                // A char literal ('x', '\n', '\u{7b}', '•') or a lifetime ('a).
                let rest = &src[i + 1..];
                if let Some(escaped) = rest.strip_prefix('\\') {
                    if let Some(end) = escaped.find('\'') {
                        i += 1 + 1 + end;
                    }
                } else if let Some(c) = rest.chars().next()
                    && rest[c.len_utf8()..].starts_with('\'')
                {
                    i += c.len_utf8() + 1;
                }
            }
            b'{' => depth += 1,
            b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// Splits `source` (the file `file_name`, whose folder already holds `siblings`).
pub(crate) fn extract(
    file_name: &str,
    source: &str,
    siblings: &[&str],
) -> Result<Extracted, Refusal> {
    let module = source
        .match_indices("mod tests {")
        .map(|(at, _)| at)
        .find(|&at| at == 0 || source.as_bytes()[at - 1] == b'\n')
        .ok_or(Refusal::NoTestModule)?;
    // The attribute lines right above it.
    let mut attr_start = module;
    while attr_start > 0 {
        let line_start = source[..attr_start - 1].rfind('\n').map_or(0, |n| n + 1);
        if source[line_start..attr_start].starts_with("#[") {
            attr_start = line_start;
        } else {
            break;
        }
    }
    let attrs = &source[attr_start..module];
    if !attrs
        .lines()
        .any(|l| l.starts_with("#[cfg(") && l.contains("test"))
    {
        return Err(Refusal::NoCfgTest);
    }
    let open = module + "mod tests ".len();
    let close = matching_brace(source, open).ok_or(Refusal::Unbalanced)?;
    if !source[close + 1..].trim().is_empty() {
        return Err(Refusal::NotTail);
    }
    let body_start = source[open + 1..]
        .find('\n')
        .map_or(open + 1, |n| open + 1 + n + 1);
    let body_end = source[..close].rfind('\n').map_or(close, |n| n + 1);
    let tests = source[body_start.min(body_end)..body_end].to_string();
    let (tests_file, path_line) = if file_name == "mod.rs" {
        if let Some(taken) = ["tests", "tests.rs"]
            .into_iter()
            .find(|name| siblings.contains(name))
        {
            return Err(Refusal::Taken(taken.into()));
        }
        ("tests.rs".to_string(), String::new())
    } else {
        let stem = file_name.strip_suffix(".rs").unwrap_or(file_name);
        let name = format!("{stem}_tests.rs");
        if siblings.contains(&name.as_str()) {
            return Err(Refusal::Taken(name));
        }
        let line = format!("#[path = \"{name}\"]\n");
        (name, line)
    };
    let code = format!("{}{attrs}{path_line}mod tests;\n", &source[..attr_start]);
    Ok(Extracted {
        code,
        tests_file,
        tests,
    })
}

/// Runs the split over `files`, writing both files for each; the process's exit code (1 when a
/// file can't be read or written; refusals are only reported).
pub(crate) fn run(files: &[String]) -> i32 {
    let mut code = 0;
    for file in files {
        let path = std::path::Path::new(file);
        let dir = path.parent().unwrap_or(std::path::Path::new("."));
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let siblings: Vec<String> = std::fs::read_dir(dir)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        let siblings: Vec<&str> = siblings.iter().map(String::as_str).collect();
        let Ok(source) = std::fs::read_to_string(path) else {
            eprintln!("unreadable {file}");
            code = 1;
            continue;
        };
        match extract(name, &source, &siblings) {
            Ok(out) => {
                let written = std::fs::write(dir.join(&out.tests_file), &out.tests)
                    .and_then(|()| std::fs::write(path, &out.code));
                match written {
                    Ok(()) => println!("ok {file} -> {}", out.tests_file),
                    Err(err) => {
                        eprintln!("write failed for {file}: {err}");
                        code = 1;
                    }
                }
            }
            Err(refusal) => println!("refused {file}: {refusal:?}"),
        }
    }
    code
}

#[cfg(test)]
#[path = "extract_tests_tests.rs"]
mod tests;
