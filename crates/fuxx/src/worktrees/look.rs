//! One look at a repository: its worktrees, its default branch and who is in each.
//!
//! Must not: run on the UI thread, or draw.

use std::path::{Path, PathBuf};

use fuxx_base::proc::alive;
use fuxx_git::worktrees::{Base, Listed, Listing, base, list};
use fuxx_term::process_cwd::process_cwd;
use fuxx_term::procs::ps_table;

use super::making::Making;
use super::place::{Mac, Placement, place};
use super::seats::{Seat, settle};

/// What it found.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    /// The project, by the folder git can always be asked in (`Listing::home`).
    pub home: PathBuf,
    pub listed: Vec<Listed>,
    pub base: Option<Base>,
    pub seats: Vec<Seat>,
    /// Each of `listed`'s.
    pub places: Vec<Placement>,
}

/// The worktrees of the repository `root` is in but those of `making`, its default branch and who is where; none: git
/// gave no list.
pub(crate) fn look(git: &Path, root: &Path, mut seats: Vec<Seat>, making: &Making) -> Option<Look> {
    let Listing {
        home,
        worktrees: listed,
    } = list(git, root)?;
    settle(&mut seats, &process_cwd);
    let table = ps_table().unwrap_or_default();
    let real = |p: &Path| real_path(p);
    let listed = making.leave_out(listed, &real);
    let alive = |pid: u32| i32::try_from(pid).is_ok_and(alive);
    let mac = Mac {
        table: &table,
        alive: &alive,
        real: &real,
        cwd: &process_cwd,
    };
    let places = place(&listed, &seats, &mac);
    // Placed: a step more is no news to the rows.
    seats.iter_mut().for_each(|s| s.turns = Vec::new());
    Some(Look {
        home,
        base: base(git, root),
        listed,
        seats,
        places,
    })
}

/// `path` with its links followed, as far down as it is there: a file since deleted is where its folder is.
pub(super) fn real_path(path: &Path) -> PathBuf {
    let there = path.ancestors().find_map(|up| {
        let real = std::fs::canonicalize(up).ok()?;
        Some(real.join(path.strip_prefix(up).ok()?))
    });
    there.unwrap_or_else(|| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file that is gone is still in the worktree it was deleted from, links followed.
    #[cfg(unix)]
    #[test]
    fn a_deleted_file_is_where_its_folder_is() {
        let dir = fuxx_base::test_temp::dir("worktrees-real-path");
        std::fs::create_dir_all(dir.join("b")).unwrap();
        let top = std::fs::canonicalize(&dir).unwrap();
        std::os::unix::fs::symlink(top.join("b"), top.join("link")).unwrap();
        assert_eq!(
            real_path(&top.join("link/src/a.rs")),
            top.join("b/src/a.rs")
        );
        assert_eq!(real_path(&top.join("link")), top.join("b"));
    }
}
