//! fuxx's zsh integration (M11l): the two scripts that make zsh send the command marks
//! (`shell_marks`), compiled in and written at startup to
//! `~/Library/Application Support/fuxx/shell-integration/zsh/`, and the environment that has a
//! login zsh read them first (`ZDOTDIR`, Ghostty's and Kitty's method). Your dotfiles are never
//! touched: fuxx's `.zshenv` puts your `ZDOTDIR` back and sources your own `.zshenv`, and zsh then
//! reads the rest of your files from your own folder as always. With a helper plugin on (M11z),
//! fuxx's `.zprofile` and `.zshrc` read yours with your `ZDOTDIR`, then load `plugins.zsh`.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The `.zshenv` zsh reads first when fuxx has set `ZDOTDIR` to its folder.
pub const ZSHENV: &str = include_str!("../../../assets/shell-integration/zsh/.zshenv");
/// The hooks, sourced by that `.zshenv` in an interactive shell.
pub const INTEGRATION: &str =
    include_str!("../../../assets/shell-integration/zsh/fuxx-integration.zsh");

/// With a helper plugin on (M11z): the `.zprofile` that reads yours with your `ZDOTDIR`.
pub const ZPROFILE: &str = include_str!("../../../assets/shell-integration/zsh/.zprofile");
/// With a helper plugin on: the `.zshrc` that puts your `ZDOTDIR` back, reads yours, then loads
/// `plugins.zsh` (written beside it by `plugin_shell`).
pub const ZSHRC: &str = include_str!("../../../assets/shell-integration/zsh/.zshrc");

/// Each script, by its file name in `<dir>/zsh/`.
const FILES: [(&str, &str); 4] = [
    (".zshenv", ZSHENV),
    ("fuxx-integration.zsh", INTEGRATION),
    (".zprofile", ZPROFILE),
    (".zshrc", ZSHRC),
];

/// Set once by `setup` when the scripts are in place.
static INSTALLED: OnceLock<PathBuf> = OnceLock::new();

/// `$HOME/Library/Application Support/fuxx/shell-integration`; none without `$HOME`.
pub fn integration_dir() -> Option<PathBuf> {
    let home = fuxx_base::paths::home()?;
    Some(home.join("Library/Application Support/fuxx/shell-integration"))
}

/// Write the scripts into `dir/zsh/` (`0o644`), each only when missing or different. `Ok(true)`
/// when something was written. Each file is written beside its place and renamed over it, so a
/// zsh starting meanwhile reads the old script or the new one, never half of one.
pub fn install(dir: &Path) -> io::Result<bool> {
    let zsh = dir.join("zsh");
    fs::create_dir_all(&zsh)?;
    let mut wrote = false;
    for (name, text) in FILES {
        let path = zsh.join(name);
        if fs::read(&path).is_ok_and(|now| now == text.as_bytes()) {
            continue;
        }
        let tmp = zsh.join(format!("{name}.{}.tmp", std::process::id()));
        let written = write_file(&tmp, text).and_then(|()| fs::rename(&tmp, &path));
        if written.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        written?;
        wrote = true;
    }
    Ok(wrote)
}

/// `text` as a new file at `path`, `0o644` whatever the umask.
fn write_file(path: &Path, text: &str) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o644)
        .open(path)?;
    file.write_all(text.as_bytes())?;
    file.set_permissions(fs::Permissions::from_mode(0o644))
}

/// At startup, before any terminal: install the scripts in `integration_dir`. On failure, one
/// log line, and no terminal gets the integration this run (its zsh starts as without fuxx).
pub fn setup() {
    let Some(dir) = integration_dir() else {
        eprintln!("[fuxx] shell integration: $HOME is unset; zsh starts without it");
        return;
    };
    match install(&dir) {
        Ok(_) => {
            let _ = INSTALLED.set(dir);
        }
        Err(err) => eprintln!(
            "[fuxx] shell integration: could not write {}: {err}; zsh starts without it",
            dir.display()
        ),
    }
}

/// Whether the scripts in `dir` (`installed`) can be given to a new shell, checked at each
/// spawn: each is there (a stat), or, if one was deleted while fuxx runs, installing them again
/// worked. Otherwise `ZDOTDIR` would point at a missing folder, or (with a helper plugin on) at
/// one without fuxx's `.zshrc`, and zsh would start without your own files.
pub fn usable(dir: &Path) -> bool {
    let zsh = dir.join("zsh");
    if FILES.iter().all(|(name, _)| zsh.join(name).is_file()) {
        return true;
    }
    match install(dir) {
        Ok(_) => true,
        Err(err) => {
            eprintln!(
                "[fuxx] shell integration: {} is gone and could not be written again: {err}; \
                 zsh starts without it",
                dir.display()
            );
            false
        }
    }
}

/// Where the scripts were installed at startup; none before, or if that failed.
pub fn installed() -> Option<&'static Path> {
    INSTALLED.get().map(PathBuf::as_path)
}

/// What a new shell's environment gets so zsh reads the integration: `ZDOTDIR=<dir>/zsh`,
/// `FUXX_ZSH_ZDOTDIR` with yours when fuxx's own environment has one, `FUXX_ZSH_MARKS=1` with
/// `marks` (`command-blocks`), `FUXX_ZSH_PLUGINS=1` with `plugins` (a helper plugin that runs
/// code is on, M11z) and `FUXX_ZSH_CARDS=1` with `cards` and `marks` (the chat view, `shell-cards`:
/// fuxx's own prompt). Nothing unless `shell`'s file name is exactly `zsh`, the scripts are
/// installed (`dir`) and `marks` or `plugins`.
pub fn env_for(
    shell: &Path,
    user_zdotdir: Option<&OsStr>,
    marks: bool,
    plugins: bool,
    cards: bool,
    dir: Option<&Path>,
) -> Vec<(String, String)> {
    let Some(dir) = dir.filter(|_| marks || plugins) else {
        return Vec::new();
    };
    if shell.file_name() != Some(OsStr::new("zsh")) {
        return Vec::new();
    }
    let mut env = vec![("ZDOTDIR".to_string(), dir.join("zsh").display().to_string())];
    if let Some(yours) = user_zdotdir {
        env.push((
            "FUXX_ZSH_ZDOTDIR".to_string(),
            yours.to_string_lossy().into_owned(),
        ));
    }
    for (on, key) in [
        (marks, "FUXX_ZSH_MARKS"),
        (plugins, "FUXX_ZSH_PLUGINS"),
        (marks && cards, "FUXX_ZSH_CARDS"),
    ] {
        if on {
            env.push((key.to_string(), "1".to_string()));
        }
    }
    env
}

/// For your login shell: add to `env` what `env_for` gives for `shell` (fuxx's `$SHELL`) with
/// `user_zdotdir` (fuxx's own `ZDOTDIR`), `marks`, `plugins`, `cards` and `integration` (the installed
/// folder). When it injects and you have no `ZDOTDIR`, a `FUXX_ZSH_ZDOTDIR` inherited from
/// elsewhere is removed, or fuxx's `.zshenv` would set `ZDOTDIR` to it.
pub fn add_login_shell_env(
    env: &mut crate::pty::ShellEnv,
    shell: &OsStr,
    user_zdotdir: Option<&OsStr>,
    marks: bool,
    plugins: bool,
    cards: bool,
    integration: Option<&Path>,
) {
    let added = env_for(
        Path::new(shell),
        user_zdotdir,
        marks,
        plugins,
        cards,
        integration,
    );
    if added.is_empty() {
        return;
    }
    if user_zdotdir.is_none() {
        env.remove.push("FUXX_ZSH_ZDOTDIR");
    }
    env.set.extend(added);
}

/// Whether a shell started with `env` gets fuxx's marks (M11ab: its tab can show cards).
pub(crate) fn integrated_in(env: &crate::pty::ShellEnv) -> bool {
    env.set
        .iter()
        .any(|(k, v)| k == "FUXX_ZSH_MARKS" && v == "1")
}

/// A real zsh in a terminal, for the tests here and elsewhere (M11z's end-to-end plugin test).
#[cfg(test)]
pub(crate) mod test_zsh {
    use super::env_for;
    use crate::blocks::{Block, Outcome};
    use crate::term_colors::TermColors;
    use crate::term_dims::TermDims;
    use crate::terminal::{TermEvent, TerminalCore};
    use futures::channel::mpsc::{UnboundedReceiver, unbounded};
    use portable_pty::CommandBuilder;
    use std::path::Path;
    use std::time::{Duration, Instant};

    /// Poll `f` until it holds or 10 s pass.
    pub(crate) fn until(mut f: impl FnMut() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(10);
        while Instant::now() < deadline {
            if f() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    /// `/bin/zsh -il` in a terminal: `spawn_as` with `-il`.
    pub(crate) fn spawn(
        home: &Path,
        user_zdotdir: Option<&Path>,
        dir: &Path,
        marks: bool,
        plugins: bool,
    ) -> (TerminalCore, UnboundedReceiver<TermEvent>) {
        spawn_as("-il", home, user_zdotdir, dir, marks, plugins)
    }

    /// `/bin/zsh <flags>` in a terminal, `HOME` = `home`, with only the environment a fuxx
    /// terminal would add (`env_for` with `marks` and `plugins`, the scripts in `dir`) on a small
    /// fixed one, and `ZDOTDIR` = `user_zdotdir` if given.
    pub(crate) fn spawn_as(
        flags: &str,
        home: &Path,
        user_zdotdir: Option<&Path>,
        dir: &Path,
        marks: bool,
        plugins: bool,
    ) -> (TerminalCore, UnboundedReceiver<TermEvent>) {
        let zd = user_zdotdir.map(Path::as_os_str);
        let added = env_for(Path::new("/bin/zsh"), zd, marks, plugins, false, Some(dir));
        spawn_with(flags, home, user_zdotdir, &added)
    }

    /// `/bin/zsh <flags>` in a terminal as `spawn_as` starts it, with `added` in place of what
    /// `env_for` gives.
    pub(crate) fn spawn_with(
        flags: &str,
        home: &Path,
        user_zdotdir: Option<&Path>,
        added: &[(String, String)],
    ) -> (TerminalCore, UnboundedReceiver<TermEvent>) {
        let mut cmd = CommandBuilder::new("/bin/zsh");
        cmd.arg(flags);
        cmd.env_clear();
        cmd.env("HOME", home);
        cmd.env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin");
        cmd.env("TERM", "xterm-256color");
        cmd.env("LANG", "en_US.UTF-8");
        if let Some(zd) = user_zdotdir {
            cmd.env("ZDOTDIR", zd);
        }
        for (key, value) in added {
            cmd.env(key, value);
        }
        cmd.cwd(home);
        let (tx, rx) = unbounded();
        let core = TerminalCore::spawn(
            cmd,
            TermDims { cols: 80, rows: 30 },
            tx,
            TermColors::default(),
        )
        .expect("spawn zsh");
        (core, rx)
    }

    pub(crate) fn screen_text(core: &TerminalCore) -> String {
        core.snapshot()
            .lines
            .iter()
            .map(|l| l.iter().map(|c| c.ch).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Type `line` and Return at the ready prompt, then wait for its block to finish and the
    /// next prompt to be ready. The blocks then. Needs the marks (`command-blocks` on).
    pub(crate) fn run(core: &TerminalCore, line: &str) -> Vec<Block> {
        assert!(
            until(|| core.prompt_ready() && core.cursor_at_input_start()),
            "no ready prompt before {line:?}; screen:\n{}",
            screen_text(core)
        );
        let before = core.blocks().len();
        core.input(format!("{line}\r").as_bytes());
        let done = until(|| {
            let blocks = core.blocks();
            blocks.len() == before + 1
                && blocks.last().is_some_and(|b| b.outcome != Outcome::Running)
                && core.prompt_ready()
        });
        assert!(
            done,
            "{line:?} didn't finish as a block; blocks {:?}; screen:\n{}",
            core.blocks(),
            screen_text(core)
        );
        core.blocks()
    }
}

#[cfg(test)]
#[path = "shell_integration_tests.rs"]
mod tests;
