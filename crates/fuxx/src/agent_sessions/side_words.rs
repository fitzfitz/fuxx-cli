//! The Agents panel's words (the redesign, chore 2026-12-21): its header's count, its empty title and line, and its
//! foot's size on disk.

use super::scope::Scope;
use super::tidy::ListRow;

/// The header's count: All "4 sessions"; This project "3 in fuxx-cli".
pub(crate) fn header_count(scope: Scope, n: usize, folder: &str) -> String {
    match scope {
        Scope::All if n == 1 => "1 session".into(),
        Scope::All => format!("{n} sessions"),
        Scope::Project => format!("{n} in {folder}"),
    }
}

/// The empty panel's title and line.
pub(crate) fn empty_words(label: &str, scope: Scope) -> (&'static str, String) {
    match scope {
        Scope::Project => (
            "No sessions here yet",
            format!("Sessions fuxx starts for {label} in this folder show up here."),
        ),
        Scope::All => (
            "No sessions yet",
            format!("Sessions fuxx starts for {label} show up here."),
        ),
    }
}

/// The foot's "<size> on disk": the shown rows' known sizes; none known, nothing.
pub(crate) fn disk_text(rows: &[&ListRow]) -> Option<String> {
    let known: Vec<u64> = rows.iter().filter_map(|r| r.size).collect();
    (!known.is_empty()).then(|| {
        format!(
            "{} on disk",
            crate::temp_files::size_label(known.iter().sum())
        )
    })
}

/// The panel's Delete question, as two lines: "Delete 2 sessions (16.4 MB)?" over "They can't be resumed afterwards."
pub(crate) fn ask_lines(n: usize, size: Option<u64>) -> (String, &'static str) {
    let what = if n == 1 {
        "1 session".to_string()
    } else {
        format!("{n} sessions")
    };
    let size = size.map_or(String::new(), |s| {
        format!(" ({})", crate::temp_files::size_label(s))
    });
    let they = if n == 1 {
        "It can't be resumed afterwards."
    } else {
        "They can't be resumed afterwards."
    };
    (format!("Delete {what}{size}?"), they)
}
