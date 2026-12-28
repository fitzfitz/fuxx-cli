//! Agent updates' I/O: an installed program and its version, npm's registry, and the state file
//! (`~/Library/Application Support/fuxx/agent-updates.json`). Blocks: called on the background executor (the state file
//! is read once, at launch).

use crate::agent_catalog::{PROBE_DEADLINE, run_probe};
use fuxx_agent::providers::{Provider, program_path};
use fuxx_agent::updates::{
    Hands, Owner, StateError, Updates, UpdatesState, can_pin, command, latest_in, latest_url,
    owner, why,
};
use fuxx_base::proc::{self, Ran, RunOptions};
use fuxx_base::version::{Version, version_in};
use fuxx_plugins::fetch::Net;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// How long a program may take to say its version.
const VERSION_CAP: Duration = Duration::from_secs(10);

/// An installed agent program.
pub(super) struct Here {
    pub(super) updates: &'static Updates,
    pub(super) now: Option<Version>,
    pub(super) owner: Owner,
}

/// An agent's newest version (none: not known); Err: it couldn't be asked for.
pub(super) type Latest = Result<Option<Version>, ()>;

/// The program of `updates` on `path` (the login PATH) and its version; None when it isn't installed. No network.
pub(super) fn here(updates: &'static Updates, path: Option<&str>) -> Option<Here> {
    let program = program_path(updates.program, path)?;
    Some(Here {
        updates,
        now: version(&program, path),
        owner: owner_of(&program, updates),
    })
}

/// The newest version npm has.
pub(super) fn latest(updates: &Updates, net: &dyn Net) -> Latest {
    let Some(package) = updates.package else {
        return Ok(None);
    };
    let body = net.get(&latest_url(package)).map_err(|_| ())?;
    Ok(latest_in(&body))
}

/// Who owns `program`; a folder you can't write to is someone else's to update.
pub(super) fn owner_of(program: &Path, updates: &Updates) -> Owner {
    let real = program.canonicalize().unwrap_or_else(|_| program.into());
    let owner = owner(&real, updates);
    let folder = match &owner {
        Owner::Npm { prefix } => Some(prefix.join("lib/node_modules")),
        Owner::Itself => real.parent().map(Path::to_path_buf),
        Owner::Elsewhere => None,
    };
    match folder {
        Some(folder) if writable(&folder) => owner,
        _ => Owner::Elsewhere,
    }
}

fn writable(folder: &Path) -> bool {
    let mut test = Command::new("/bin/test");
    test.arg("-w").arg(folder);
    proc::run_ok(test, VERSION_CAP)
}

/// What `program --version` says.
pub(super) fn version(program: &Path, path: Option<&str>) -> Option<Version> {
    let mut command = Command::new(program);
    command
        .arg("--version")
        .env("PATH", path_beside(program, path));
    match proc::run(command, None, &RunOptions::plain(VERSION_CAP)) {
        Ran::Exited(Some(0), (out, _)) => version_in(&String::from_utf8_lossy(&out)),
        _ => None,
    }
}

/// The login PATH with `program`'s own folder first: npm's programs are scripts that find `node` there.
pub(super) fn path_beside(program: &Path, path: Option<&str>) -> OsString {
    let rest = path
        .map(OsString::from)
        .or_else(|| std::env::var_os("PATH"));
    let mut all: Vec<PathBuf> = program
        .parent()
        .map(Path::to_path_buf)
        .into_iter()
        .collect();
    all.extend(std::env::split_paths(&rest.unwrap_or_default()));
    std::env::join_paths(all).unwrap_or_default()
}

/// How long an update may take before it is ended.
const UPDATE_CAP: Duration = Duration::from_secs(5 * 60);

/// The real programs: what `carry_out` updates, looks at and asks.
pub(super) struct Real {
    provider: &'static dyn Provider,
    updates: &'static Updates,
    owner: Owner,
    /// The login PATH.
    path: Option<String>,
    cap: Duration,
}

impl Real {
    #[cfg(test)]
    fn within(self, cap: Duration) -> Self {
        Self { cap, ..self }
    }

    pub(super) fn new(agent: &str, updates: &'static Updates, owner: Owner) -> Option<Self> {
        let all = fuxx_agent::providers::acp::updatable();
        let (_, provider) = all.into_iter().find(|(a, _)| *a == agent)?;
        Some(Self {
            provider,
            updates,
            owner,
            path: None,
            cap: UPDATE_CAP,
        })
    }

    /// With the login `path` its programs are found on.
    pub(super) fn found(self, path: Option<String>) -> Self {
        Self { path, ..self }
    }

    /// The version there now.
    pub(super) fn now(&self) -> Option<Version> {
        self.version()
    }

    pub(super) fn can_pin(&self) -> bool {
        can_pin(&self.owner, self.updates)
    }

    /// The updater's program: npm's own beside what it installed (another npm on the PATH may be a different Node's).
    fn updater(&self, name: &str) -> Option<PathBuf> {
        if let Owner::Npm { prefix } = &self.owner {
            let own = prefix.join("bin").join(name);
            if own.is_file() {
                return Some(own);
            }
        }
        program_path(name, self.path.as_deref())
    }
}

impl Hands for Real {
    fn version(&self) -> Option<Version> {
        let program = program_path(self.updates.program, self.path.as_deref())?;
        version(&program, self.path.as_deref())
    }

    fn install(&self, to: Option<Version>) -> Result<(), String> {
        let argv = command(&self.owner, self.updates, to).ok_or("it isn't fuxx's to update")?;
        let (name, args) = argv.split_first().ok_or("it has no updater")?;
        let program = self
            .updater(name)
            .ok_or_else(|| format!("{name} isn't found"))?;
        let mut run = Command::new(&program);
        run.args(args)
            .env("PATH", path_beside(&program, self.path.as_deref()))
            .env("NO_COLOR", "1")
            // Not a project's folder: npm would read its settings.
            .current_dir(std::env::temp_dir());
        let opts = RunOptions {
            cap: self.cap,
            capture_stderr: true,
            own_session: true,
            retry_text_busy: true,
            // A helper it left running may keep its output open.
            output_grace: Some(Duration::from_secs(2)),
            so_far: false,
        };
        match proc::run(run, None, &opts) {
            Ran::Exited(Some(0), _) => Ok(()),
            Ran::Exited(_, (out, err)) => Err(why(
                &String::from_utf8_lossy(&out),
                &String::from_utf8_lossy(&err),
                self.updates,
            )),
            Ran::TimedOut => Err("it took over 5 minutes, so fuxx stopped it".into()),
            Ran::Failed => Err("it didn't run to its end".into()),
        }
    }

    fn answers(&self) -> bool {
        let Some(probe) = self.provider.hello_probe() else {
            return true;
        };
        let folder = std::env::temp_dir();
        let said = run_probe(&probe, &folder, self.path.as_deref(), PROBE_DEADLINE);
        let is_answer = probe.until.unwrap_or(|_| true);
        said.is_ok_and(|said| said.lines().any(is_answer))
    }
}

/// Where the state is kept; none without a home folder.
pub(super) fn state_file() -> Option<PathBuf> {
    let home = fuxx_base::paths::home()?;
    Some(home.join("Library/Application Support/fuxx/agent-updates.json"))
}

/// The state in `file`, and where to save it: a file that isn't one starts anew; another fuxx's is left alone.
pub(super) fn load(file: PathBuf) -> (UpdatesState, Option<PathBuf>) {
    let text = match std::fs::read_to_string(&file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return (UpdatesState::default(), Some(file));
        }
        Err(e) => {
            eprintln!("[fuxx] agent updates: {e}; nothing is remembered this time");
            return (UpdatesState::default(), None);
        }
    };
    match UpdatesState::from_json(&text) {
        Ok(state) => (state, Some(file)),
        Err(e) => {
            eprintln!("[fuxx] {e}; starting anew");
            let ours = matches!(e, StateError::Bad(_));
            (UpdatesState::default(), ours.then_some(file))
        }
    }
}

pub(super) fn save(file: &Path, json: &str) {
    if let Err(e) = fuxx_base::config::write_atomic(file, json) {
        eprintln!("[fuxx] agent updates: not saved: {e}");
    }
}

#[cfg(test)]
#[path = "host_tests.rs"]
mod tests;
