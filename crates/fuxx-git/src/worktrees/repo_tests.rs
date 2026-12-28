//! The throwaway repository the worktree tests share: `<scratch>/repo` with one commit on `main`,
//! linked worktrees beside it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::{Listed, list};

pub(super) struct Repo {
    pub(super) git: PathBuf,
    pub(super) base: PathBuf,
    pub(super) root: PathBuf,
}

impl Repo {
    /// None: no git on this Mac.
    pub(super) fn new(name: &str) -> Option<Repo> {
        let git = crate::run::find_git()?;
        let base = fuxx_base::test_temp::dir(&format!("fuxx-git-worktrees-{name}"));
        let _ = fs::remove_dir_all(&base);
        let root = base.join("repo");
        fs::create_dir_all(&root).unwrap();
        // The real path, as git prints it (`/tmp` is a link on macOS).
        let base = fs::canonicalize(&base).unwrap();
        let root = base.join("repo");
        let repo = Repo { git, base, root };
        repo.run(&repo.root, &["init", "-q", "-b", "main"]);
        repo.commit(&repo.root, "a.txt", "first");
        Some(repo)
    }

    pub(super) fn run(&self, dir: &Path, args: &[&str]) -> String {
        let out = Command::new(&self.git)
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "protocol.file.allow=always",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// Writes `file` in `dir` and commits it.
    pub(super) fn commit(&self, dir: &Path, file: &str, subject: &str) {
        fs::write(dir.join(file), format!("{subject}\n")).unwrap();
        self.run(dir, &["add", "--", file]);
        self.run(dir, &["commit", "-q", "-m", subject]);
    }

    /// A worktree at `<base>/<folder>` on a new branch `branch`.
    pub(super) fn worktree(&self, folder: &str, branch: &str) -> PathBuf {
        let at = self.base.join(folder);
        self.run(
            &self.root,
            &["worktree", "add", "-q", "-b", branch, at.to_str().unwrap()],
        );
        at
    }

    /// Another repository with one commit, at `<base>/<folder>`.
    pub(super) fn other(&self, folder: &str) -> PathBuf {
        let at = self.base.join(folder);
        fs::create_dir(&at).unwrap();
        self.run(&at, &["init", "-q", "-b", "main"]);
        self.commit(&at, "l.txt", "lib");
        at
    }

    /// A worktree with no branch, at `main`.
    pub(super) fn detached(&self, folder: &str) -> PathBuf {
        let at = self.base.join(folder);
        self.run(
            &self.root,
            &["worktree", "add", "-q", "--detach", at.to_str().unwrap()],
        );
        at
    }

    /// What git lists at `path`.
    pub(super) fn listed(&self, path: &Path) -> Listed {
        list(&self.git, &self.root)
            .unwrap()
            .worktrees
            .into_iter()
            .find(|l| l.path == path)
            .unwrap()
    }

    pub(super) fn has_ref(&self, name: &str) -> bool {
        crate::run::run_git(
            &self.git,
            &self.root,
            &["rev-parse", "-q", "--verify", name],
        )
        .is_some()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}
