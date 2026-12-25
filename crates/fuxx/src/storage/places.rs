//! The places the Storage page measures (M11be, GPUI-free): fuxx's own folders, each agent's
//! folders (and its accounts'), and the open projects with their Claude sessions and worktrees.
//! Nothing here measures or deletes.

use std::path::{Path, PathBuf};

use fuxx_git::worktrees::Worktree;

/// One of fuxx's own places.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum FuxxPlace {
    TempFiles,
    Updates,
    Plugins,
    BrowserData,
    Logs,
    Other,
}

impl FuxxPlace {
    pub(crate) const ALL: [FuxxPlace; 6] = [
        FuxxPlace::TempFiles,
        FuxxPlace::Updates,
        FuxxPlace::Plugins,
        FuxxPlace::BrowserData,
        FuxxPlace::Logs,
        FuxxPlace::Other,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            FuxxPlace::TempFiles => "Temp files",
            FuxxPlace::Updates => "Downloaded updates",
            FuxxPlace::Plugins => "Plugins",
            FuxxPlace::BrowserData => "Browser data",
            FuxxPlace::Logs => "Logs",
            FuxxPlace::Other => "Fonts and settings",
        }
    }
}

/// fuxx's places under `home` (`dev`: a debug build's temp folder), in `FuxxPlace::ALL`'s order,
/// each with the paths of it that exist. Browser data is WebKit's own folders for fuxx (its
/// bundle id, and `fuxx` for an unbundled build); "Fonts and settings" is the rest of fuxx's cache
/// and support folders (the other build's temp folder too).
pub(crate) fn fuxx_places(home: &Path, dev: bool) -> Vec<(FuxxPlace, Vec<PathBuf>)> {
    use fuxx_ui::platform::native_notify::BUNDLE_ID;
    let library = home.join("Library");
    let caches = library.join("Caches/fuxx");
    let support = library.join("Application Support/fuxx");
    let cookies = std::fs::read_dir(library.join("HTTPStorages"))
        .into_iter()
        .flat_map(|entries| entries.flatten())
        .filter(|e| {
            let name = e.file_name();
            let name = name.to_string_lossy();
            name.starts_with(BUNDLE_ID) || name.starts_with("fuxx.")
        })
        .map(|e| e.path());
    let named = |place| -> Vec<PathBuf> {
        match place {
            FuxxPlace::TempFiles => vec![fuxx_base::temp_files::store::root_for(home, dev)],
            FuxxPlace::Updates => vec![caches.join("update")],
            FuxxPlace::Plugins => vec![support.join("plugins"), support.join("plugin-data")],
            FuxxPlace::BrowserData => vec![
                caches.join("WebKit"),
                library.join("WebKit").join(BUNDLE_ID),
                library.join("WebKit/fuxx"),
                library.join("Caches").join(BUNDLE_ID),
            ],
            FuxxPlace::Logs => vec![library.join("Logs/fuxx")],
            FuxxPlace::Other => Vec::new(),
        }
    };
    let mut claimed: Vec<(FuxxPlace, Vec<PathBuf>)> =
        FuxxPlace::ALL.iter().map(|&p| (p, named(p))).collect();
    claimed[3].1.extend(cookies);
    let taken: Vec<PathBuf> = claimed
        .iter()
        .flat_map(|(_, paths)| paths.clone())
        .collect();
    let rest: Vec<PathBuf> = [&caches, &support]
        .into_iter()
        .flat_map(|dir| std::fs::read_dir(dir).into_iter().flat_map(|e| e.flatten()))
        .map(|e| e.path())
        .filter(|p| !taken.contains(p))
        .collect();
    claimed[5].1 = rest;
    for (_, paths) in &mut claimed {
        paths.retain(|p| std::fs::symlink_metadata(p).is_ok());
    }
    claimed
}

/// One agent's row: its name, the agents it stands for, and its folders (label, path).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct AgentPlaces {
    pub name: String,
    pub agents: Vec<&'static str>,
    pub places: Vec<(String, PathBuf)>,
}

/// The agents fuxx knows: a row's name, the agents it stands for, their own folders under home.
const AGENTS: [(&str, &[&str], &[&str]); 4] = [
    ("Claude", &["claude"], &[".claude"]),
    ("Codex", &["codex"], &[".codex"]),
    ("Gemini and Antigravity", &["gemini", "agy"], &[".gemini"]),
    (
        "opencode",
        &["opencode"],
        &[
            ".local/share/opencode",
            ".config/opencode",
            ".cache/opencode",
        ],
    ),
];

/// Each agent's folders under `home` that exist (labelled as `~/…`), then each account's folder
/// (`agent`, label, folder) on its agent's row (an agent fuxx doesn't list gets its own). Each is
/// kept by its real path (a folder that is a link is measured where it points); one whose real
/// path was seen already is left out; a row with no folder too.
pub(crate) fn agent_places(
    home: &Path,
    accounts: &[(String, String, PathBuf)],
) -> Vec<AgentPlaces> {
    let mut rows: Vec<AgentPlaces> = AGENTS
        .iter()
        .map(|(name, agents, rels)| AgentPlaces {
            name: name.to_string(),
            agents: agents.to_vec(),
            places: rels
                .iter()
                .map(|rel| {
                    let path = home.join(rel);
                    (fuxx_base::paths::home_relative(&path, Some(home)), path)
                })
                .collect(),
        })
        .collect();
    for (agent, label, folder) in accounts {
        let place = (label.clone(), folder.clone());
        match rows
            .iter_mut()
            .find(|r| r.agents.iter().any(|a| a == agent))
        {
            Some(row) => row.places.push(place),
            None => rows.push(AgentPlaces {
                name: agent.clone(),
                agents: Vec::new(),
                places: vec![place],
            }),
        }
    }
    let mut seen = Vec::new();
    for row in &mut rows {
        let places = std::mem::take(&mut row.places);
        for (label, path) in places {
            if let Ok(real) = std::fs::canonicalize(&path)
                && !seen.contains(&real)
            {
                seen.push(real.clone());
                row.places.push((label, real));
            }
        }
    }
    rows.retain(|r| !r.places.is_empty());
    rows
}

/// An open project: its folder, Claude's session folders for it (`claude_shared`: one of them
/// is also another open folder's name), its repository's worktrees.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Project {
    pub root: PathBuf,
    pub claude: Vec<PathBuf>,
    pub claude_shared: bool,
    pub worktrees: Vec<Worktree>,
}

/// The projects of the `known` folders (each under its git top level `top_of`, else itself).
/// One project per root, in first-seen order. Claude's sessions are the folders that exist, in
/// each of `claude_homes`, for exactly the root, the known folders under it and its worktrees
/// (Claude names a folder by the exact path: a prefix would mix `app` with `app-old`). Two paths
/// can share a folder's name (`b.c`, `b-c`): it's counted once, under the first project, which
/// is marked `claude_shared`.
pub(crate) fn projects(
    known: &[PathBuf],
    top_of: impl Fn(&Path) -> Option<PathBuf>,
    worktrees_of: impl Fn(&Path) -> Vec<Worktree>,
    claude_homes: &[PathBuf],
) -> Vec<Project> {
    let mut roots: Vec<(PathBuf, Vec<PathBuf>)> = Vec::new();
    for folder in known {
        let root = top_of(folder).unwrap_or_else(|| folder.clone());
        match roots.iter_mut().find(|(r, _)| *r == root) {
            Some((_, under)) => under.push(folder.clone()),
            None => roots.push((root, vec![folder.clone()])),
        }
    }
    let mut claimed: Vec<PathBuf> = Vec::new();
    let mut found: Vec<Project> = Vec::new();
    for (root, under) in roots {
        let worktrees = worktrees_of(&root);
        let paths = std::iter::once(&root)
            .chain(&under)
            .chain(worktrees.iter().map(|w| &w.path));
        let mut claude: Vec<PathBuf> = Vec::new();
        for path in paths {
            for home in claude_homes {
                let folder = fuxx_agent::providers::claude::project_folder(home, path);
                if !folder.is_dir() || claude.contains(&folder) {
                    continue;
                }
                if claimed.contains(&folder) {
                    // Another project's already: that one is marked as sharing it.
                    if let Some(owner) = found.iter_mut().find(|p| p.claude.contains(&folder)) {
                        owner.claude_shared = true;
                    }
                    continue;
                }
                claimed.push(folder.clone());
                claude.push(folder);
            }
        }
        found.push(Project {
            root,
            claude,
            claude_shared: false,
            worktrees,
        });
    }
    found
}

#[cfg(test)]
#[path = "places_tests.rs"]
mod tests;
