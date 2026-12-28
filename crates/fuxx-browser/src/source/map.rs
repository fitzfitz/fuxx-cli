//! A source map (ECMA-426, version 3) read once, and a place of its script looked up in it: which source, which line. A
//! map in `sections` (Turbopack's) is read as one. Names and columns of the source aren't kept: nothing asks for them.
//! Must not: trust the map; whatever it holds, a bad one is no map.

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Raw {
    #[serde(default)]
    sources: Vec<Option<String>>,
    #[serde(default)]
    source_root: Option<String>,
    #[serde(default)]
    mappings: String,
    #[serde(default)]
    sections: Vec<Section>,
}

#[derive(Deserialize)]
struct Section {
    offset: Offset,
    map: Raw,
}

#[derive(Deserialize)]
struct Offset {
    line: u32,
    column: u32,
}

/// From `column` of a line of the script on (from 0): line `line` (from 0) of `source`; none: nothing of a source.
#[derive(Clone, Copy, Debug)]
struct Segment {
    column: u32,
    from: Option<(u32, u32)>,
}

pub struct SourceMap {
    sources: Vec<String>,
    /// Each line of the script, its segments by column.
    lines: Vec<Vec<Segment>>,
}

impl SourceMap {
    /// The map `json` holds; none when it isn't one.
    pub fn parse(json: &str) -> Option<SourceMap> {
        // The line some servers put before JSON so that it can't be run as a script.
        let json = match json.strip_prefix(")]}") {
            Some(guarded) => guarded.split_once('\n')?.1,
            None => json,
        };
        let raw: Raw = serde_json::from_str(json).ok()?;
        let mut map = SourceMap {
            sources: vec![],
            lines: vec![],
        };
        if raw.sections.is_empty() {
            map.add(&raw, 0, 0)?;
        }
        for section in &raw.sections {
            map.add(&section.map, section.offset.line, section.offset.column)?;
        }
        (!map.sources.is_empty()).then_some(map)
    }

    /// Where `line` and `column` of the script (both from 1, as a stack has them) come from: the source as the map names
    /// it, and its line (from 1).
    pub fn lookup(&self, line: u32, column: u32) -> Option<(&str, u32)> {
        let segments = self.lines.get(line.checked_sub(1)? as usize)?;
        let column = column.checked_sub(1)?;
        let after = segments.partition_point(|s| s.column <= column);
        let (source, line) = segments.get(after.checked_sub(1)?)?.from?;
        Some((self.sources.get(source as usize)?, line + 1))
    }

    /// Add `raw`, whose first line is `line` of the script, from `column` on.
    fn add(&mut self, raw: &Raw, line: u32, column: u32) -> Option<()> {
        let first = u32::try_from(self.sources.len()).ok()?;
        let root = raw.source_root.as_deref().unwrap_or("");
        let slash = if root.is_empty() || root.ends_with('/') {
            ""
        } else {
            "/"
        };
        self.sources.extend(raw.sources.iter().map(|source| {
            let source = source.as_deref().unwrap_or("");
            format!("{root}{slash}{source}")
        }));
        // Each number is told as its step from the one before, a source's and its line's across lines too.
        let (mut source, mut source_line) = (0i64, 0i64);
        for (i, text) in raw.mappings.split(';').enumerate() {
            let at = line as usize + i;
            let shift = if i == 0 { i64::from(column) } else { 0 };
            if text.is_empty() {
                continue;
            }
            // A line far past any real script's end is a broken map, not a reason to fill the memory.
            if at > MAX_LINES {
                return None;
            }
            if self.lines.len() <= at {
                self.lines.resize_with(at + 1, Vec::new);
            }
            let mut segment_column = shift;
            for segment in text.split(',').filter(|s| !s.is_empty()) {
                let steps = steps(segment)?;
                segment_column = segment_column.checked_add(*steps.first()?)?;
                let from = match steps.as_slice() {
                    [_] => None,
                    [_, s, l, _] | [_, s, l, _, _] => {
                        source = source.checked_add(*s)?;
                        source_line = source_line.checked_add(*l)?;
                        let own = u32::try_from(source).ok()?;
                        if own as usize >= raw.sources.len() {
                            return None;
                        }
                        Some((first + own, u32::try_from(source_line).ok()?))
                    }
                    _ => return None,
                };
                self.lines[at].push(Segment {
                    column: u32::try_from(segment_column).ok()?,
                    from,
                });
            }
            self.lines[at].sort_by_key(|s| s.column);
        }
        Some(())
    }
}

/// More lines than any script a page loads has.
const MAX_LINES: usize = 5_000_000;

/// A segment's numbers, from their base-64 digits: five bits each, lowest first, the sixth saying that more follow; a
/// number's lowest bit is its sign.
fn steps(segment: &str) -> Option<Vec<i64>> {
    let mut steps = Vec::with_capacity(5);
    let (mut value, mut shift) = (0i64, 0u32);
    for byte in segment.bytes() {
        let digit = i64::from(match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        });
        if shift > 30 {
            return None;
        }
        value |= (digit & 31) << shift;
        shift += 5;
        if digit & 32 == 0 {
            steps.push(if value & 1 == 1 {
                -(value >> 1)
            } else {
                value >> 1
            });
            (value, shift) = (0, 0);
        }
    }
    (shift == 0).then_some(steps)
}

#[cfg(test)]
#[path = "map_tests.rs"]
mod tests;
