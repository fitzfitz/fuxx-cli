//! The GRAPH's git (M11w, note 74): the commits to draw, a commit's details for the hover
//! card, and its GitHub link. Every read is `run_git` (off the UI thread, capped, never
//! prompting); `read` and `details` are blocking.

use crate::git_branch::run_git;
use std::path::Path;

/// Which commits are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scope {
    /// The current branch, its upstream and origin's default branch.
    #[default]
    Auto,
    /// Every local and remote branch.
    All,
    /// The current branch only.
    Current,
}

/// A name pointing at a commit, as the row's pills show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ref {
    /// The branch checked out (`HEAD -> main`).
    Head(String),
    Local(String),
    /// An origin (or other remote) branch, `origin/main`.
    Remote(String),
    Tag(String),
}

/// One commit, as the row draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    pub parents: Vec<String>,
    pub author: String,
    /// Committed at, seconds since the epoch.
    pub time: i64,
    pub refs: Vec<Ref>,
    pub subject: String,
    /// HEAD is here (a branch checked out here, or a detached HEAD).
    pub head: bool,
}

/// What the hover card adds: the whole message and what the commit changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Details {
    pub body: String,
    pub files: u32,
    pub insertions: u32,
    pub deletions: u32,
}

/// `%D`'s refs with full names (`HEAD -> refs/heads/main, refs/remotes/origin/main, tag:
/// refs/tags/v1`) as pills with short names, in its order; a remote's `HEAD` and a bare `HEAD`
/// (detached) are left out (the bool says HEAD is here).
pub fn parse_refs(decoration: &str) -> (Vec<Ref>, bool) {
    let mut head = false;
    let mut refs = Vec::new();
    for part in decoration
        .split(", ")
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        if part == "HEAD" {
            head = true;
        } else if let Some(branch) = part.strip_prefix("HEAD -> ") {
            head = true;
            let name = branch.strip_prefix("refs/heads/").unwrap_or(branch);
            refs.push(Ref::Head(name.to_string()));
        } else if let Some(tag) = part.strip_prefix("tag: ") {
            refs.push(Ref::Tag(
                tag.strip_prefix("refs/tags/").unwrap_or(tag).to_string(),
            ));
        } else if let Some(local) = part.strip_prefix("refs/heads/") {
            refs.push(Ref::Local(local.to_string()));
        } else if let Some(remote) = part.strip_prefix("refs/remotes/")
            && !remote.ends_with("/HEAD")
        {
            refs.push(Ref::Remote(remote.to_string()));
        }
    }
    (refs, head)
}

/// `git show --shortstat`'s line (` 9 files changed, 774 insertions(+), 65 deletions(-)`) as
/// (files, insertions, deletions); a missing part is 0.
pub fn parse_shortstat(line: &str) -> (u32, u32, u32) {
    let (mut files, mut ins, mut del) = (0, 0, 0);
    for part in line.split(',') {
        let mut words = part.split_whitespace();
        let (Some(n), Some(what)) = (words.next(), words.next()) else {
            continue;
        };
        let Ok(n) = n.parse::<u32>() else {
            continue;
        };
        if what.starts_with("file") {
            files = n;
        } else if what.starts_with("insertion") {
            ins = n;
        } else if what.starts_with("deletion") {
            del = n;
        }
    }
    (files, ins, del)
}

/// The commit's page on GitHub, when `remote` (origin's URL) is a GitHub one:
/// `git@github.com:o/r.git`, `ssh://git@github.com/o/r`, `https://github.com/o/r(.git)`.
pub fn github_commit_url(remote: &str, hash: &str) -> Option<String> {
    let remote = remote.trim();
    let path = [
        "git@github.com:",
        "ssh://git@github.com/",
        "https://github.com/",
        "http://github.com/",
    ]
    .iter()
    .find_map(|prefix| remote.strip_prefix(prefix))?;
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let mut parts = path.split('/');
    let (Some(owner), Some(repo), None) = (parts.next(), parts.next(), parts.next()) else {
        return None;
    };
    if owner.is_empty() || repo.is_empty() || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("https://github.com/{owner}/{repo}/commit/{hash}"))
}

/// `git log`'s revisions for `scope`: `upstream` (the branch's, if any) and `default`
/// (origin's default branch, if known) join HEAD for Auto.
pub fn revisions(scope: Scope, upstream: Option<&str>, default: Option<&str>) -> Vec<String> {
    match scope {
        Scope::Current => vec!["HEAD".to_string()],
        Scope::All => vec!["--branches".to_string(), "--remotes".to_string()],
        Scope::Auto => {
            let mut revs = vec!["HEAD".to_string()];
            for r in [upstream, default].into_iter().flatten() {
                if !r.starts_with('-') && !revs.iter().any(|x| x == r) {
                    revs.push(r.to_string());
                }
            }
            revs
        }
    }
}

/// Up to `limit` commits for `scope`, newest first in topological order (none before the first
/// commit). None when git fails.
pub fn read(git: &Path, root: &Path, scope: Scope, limit: usize) -> Option<Vec<Commit>> {
    if run_git(git, root, &["rev-parse", "-q", "--verify", "HEAD"]).is_none() {
        return Some(Vec::new());
    }
    let short = |args: &[&str]| {
        run_git(git, root, args)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let upstream = short(&["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]);
    let default = short(&["rev-parse", "--abbrev-ref", "origin/HEAD"]);
    let revs = revisions(scope, upstream.as_deref(), default.as_deref());
    let count = limit.to_string();
    let mut args = vec![
        "log",
        "--topo-order",
        "--decorate=full",
        "--format=%H%x00%P%x00%an%x00%at%x00%D%x00%s%x1e",
        "-n",
        &count,
    ];
    args.extend(revs.iter().map(String::as_str));
    args.push("--");
    let out = run_git(git, root, &args)?;
    Some(
        out.split('\x1e')
            .map(|r| r.trim_start_matches('\n'))
            .filter(|r| !r.is_empty())
            .filter_map(|record| {
                let mut f = record.split('\0');
                let hash = f.next()?.to_string();
                let parents = f.next()?.split_whitespace().map(String::from).collect();
                let author = f.next()?.to_string();
                let time = f.next()?.parse().unwrap_or(0);
                let (refs, head) = parse_refs(f.next()?);
                let subject = f.next().unwrap_or("").to_string();
                Some(Commit {
                    hash,
                    parents,
                    author,
                    time,
                    refs,
                    subject,
                    head,
                })
            })
            .collect(),
    )
}

/// `hash`'s whole message and what it changed. None when git can't read it (gone).
pub fn details(git: &Path, root: &Path, hash: &str) -> Option<Details> {
    if hash.is_empty() || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let body = run_git(git, root, &["show", "-s", "--format=%B", hash])?;
    // A merge's change is against its first parent (as the IDEs count it); a root commit's,
    // everything in it.
    let first = format!("{hash}^1");
    let stat = run_git(git, root, &["diff", "--shortstat", &first, hash])
        .or_else(|| run_git(git, root, &["show", "--shortstat", "--format=", hash]))
        .unwrap_or_default();
    let (files, insertions, deletions) = parse_shortstat(stat.trim());
    Some(Details {
        body: body.trim_end().to_string(),
        files,
        insertions,
        deletions,
    })
}

#[cfg(test)]
#[path = "git_graph_tests.rs"]
mod tests;
