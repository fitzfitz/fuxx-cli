//! Where Claude keeps a session (M11az, Claude 2.1): the transcript `projects/<project>/<id>.jsonl`, its `<id>/` folder
//! (subagents) beside it, and the entries named by the id elsewhere in its folder. Only an id's shape is joined into
//! a path.

use std::path::{Path, PathBuf};

/// The entries named by the full id outside `projects/` (note 99, Task 0).
const PER_ID: [&str; 4] = [
    "file-history/{id}",
    "session-env/{id}",
    "tasks/{id}",
    "debug/{id}.txt",
];

/// Session `id`'s files and folders under Claude's folder `home`: its transcript where `project` puts it, else under
/// any `projects/*` (a project moved or renamed since), and the per-id entries that exist.
pub(super) fn files(home: &Path, project: &Path, id: &str) -> Vec<PathBuf> {
    if !super::uuid_shaped(id) {
        return Vec::new();
    }
    let cwd = std::fs::canonicalize(project).unwrap_or_else(|_| project.to_path_buf());
    let here = super::transcript_at(home, &cwd, id);
    let transcript = if exists(&here) {
        Some(here)
    } else {
        let name = format!("{id}.jsonl");
        std::fs::read_dir(home.join("projects"))
            .ok()
            .and_then(|dirs| {
                dirs.flatten()
                    .map(|dir| dir.path().join(&name))
                    .find(|path| exists(path))
            })
    };
    let mut out = Vec::new();
    if let Some(transcript) = transcript {
        let folder = transcript.with_extension("");
        out.push(transcript);
        if exists(&folder) {
            out.push(folder);
        }
    }
    out.extend(
        PER_ID
            .iter()
            .map(|p| home.join(p.replace("{id}", id)))
            .filter(|p| exists(p)),
    );
    out
}

/// There, link or not (a link is never followed when deleting).
fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}
