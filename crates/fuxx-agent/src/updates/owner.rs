//! Who owns an installed agent program, read from where its link leads, and the command line that updates it there.

use super::Updates;
use fuxx_base::version::Version;
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

/// Who put the program there, so who can update it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Owner {
    /// npm, under this prefix (`<prefix>/lib/node_modules/<package>`), wherever it is.
    Npm { prefix: PathBuf },
    /// The agent's own installer: its own updater does it.
    Itself,
    /// Homebrew's formula or cask, pnpm, bun…: whoever put it there.
    Elsewhere,
}

/// Folders of the package managers fuxx leaves alone (a formula may hold a whole `node_modules` inside).
const OTHERS: [&str; 5] = ["Cellar", "Caskroom", "pnpm", ".pnpm", ".bun"];

/// Who owns the program at `real` (its links followed).
pub fn owner(real: &Path, updates: &Updates) -> Owner {
    let has = |name: &str| {
        real.components()
            .any(|c| matches!(c, Component::Normal(n) if n == name))
    };
    if OTHERS.into_iter().any(has) {
        return Owner::Elsewhere;
    }
    if has("node_modules") {
        return updates
            .package
            .and_then(|package| npm_prefix(real, package))
            .map_or(Owner::Elsewhere, |prefix| Owner::Npm { prefix });
    }
    match updates.own {
        Some(_) => Owner::Itself,
        None => Owner::Elsewhere,
    }
}

/// `<prefix>` of `<prefix>/lib/node_modules/<package>/…`.
fn npm_prefix(real: &Path, package: &str) -> Option<PathBuf> {
    let inside = Path::new("lib/node_modules").join(package);
    real.ancestors()
        .find(|dir| dir.ends_with(&inside))?
        .ancestors()
        .nth(inside.components().count())
        .map(Path::to_path_buf)
}

/// The command line that updates it to `to` (none: to its newest); None when it isn't fuxx's to update.
pub fn command(owner: &Owner, updates: &Updates, to: Option<Version>) -> Option<Vec<String>> {
    let version = to.map(|v| v.to_string());
    match owner {
        Owner::Npm { prefix } => {
            let package = updates.package?;
            let wanted = version.as_deref().unwrap_or("latest");
            Some(vec![
                "npm".into(),
                "install".into(),
                "-g".into(),
                "--prefix".into(),
                prefix.to_string_lossy().into_owned(),
                format!("{package}@{wanted}"),
                "--no-audit".into(),
                "--no-fund".into(),
            ])
        }
        Owner::Itself => {
            let own = updates.own.as_ref()?;
            let words = own.words.iter().map(|w| w.to_string());
            Some(words.chain(version.filter(|_| own.takes_version)).collect())
        }
        Owner::Elsewhere => None,
    }
}

/// Whether `command` can go to an exact version, so an older one can be put back.
pub fn can_pin(owner: &Owner, updates: &Updates) -> bool {
    match owner {
        Owner::Npm { .. } => updates.package.is_some(),
        Owner::Itself => updates.own.as_ref().is_some_and(|own| own.takes_version),
        Owner::Elsewhere => false,
    }
}

#[cfg(test)]
#[path = "owner_tests.rs"]
mod tests;
