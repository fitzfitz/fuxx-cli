//! The accounts as the app holds them (a GPUI global): the accounts file, read once at startup and saved on every
//! change, and the folder accounts live under. A file that can't be read is never written over. Must not: draw.

use crate::accounts::{AccountId, Accounts, AccountsError, Shown, Status, Statuses};
use gpui::{App, Global, Task};
use std::path::{Path, PathBuf};

pub(crate) struct Store {
    pub(super) accounts: Accounts,
    /// `~/.config/fuxx/accounts`: each account's folder is `<root>/<agent>/<id>`.
    pub(super) root: PathBuf,
    /// `~/.config/fuxx/accounts.json`.
    file: PathBuf,
    /// Why the file couldn't be read: then nothing is saved over it.
    pub(super) broken: Option<String>,
    /// Each account's login status, as its rows show it (Task 3).
    statuses: Statuses,
    /// What last went wrong, for the Agents page to say (the review's minors): cleared by the next change that works.
    problem: Option<String>,
    /// Accounts whose sign-out failed on a Remove: the next Remove deletes the folder anyway.
    sign_outs_failed: Vec<(String, AccountId)>,
    /// A scene's: its statuses are the scene's, and no probe runs (one would read your real login).
    #[cfg(feature = "ui-shots")]
    shots: bool,
}

impl Global for Store {}

impl Store {
    /// The accounts kept in fuxx's config folder `config` (`~/.config/fuxx`).
    pub(crate) fn at(config: &Path) -> Self {
        let file = config.join("accounts.json");
        let (accounts, broken) = match Accounts::load(&file) {
            Ok(accounts) => (accounts, None),
            Err(e) => {
                eprintln!("fuxx: accounts: {e}; not saving over it");
                (Accounts::default(), Some(e.to_string()))
            }
        };
        let problem = broken
            .as_ref()
            .map(|e| format!("{e}. fuxx won't change your accounts until the file is fixed."));
        Store {
            accounts,
            root: config.join("accounts"),
            file,
            broken,
            statuses: Statuses::default(),
            problem,
            sign_outs_failed: Vec::new(),
            #[cfg(feature = "ui-shots")]
            shots: false,
        }
    }

    /// Whether a Remove of `agent`'s account `id` failed to sign it out before.
    pub(crate) fn sign_out_failed(&self, agent: &str, id: &AccountId) -> bool {
        self.sign_outs_failed
            .iter()
            .any(|(a, i)| a == agent && i == id)
    }

    pub(crate) fn note_sign_out_failed(&mut self, agent: &str, id: &AccountId) {
        if !self.sign_out_failed(agent, id) {
            self.sign_outs_failed.push((agent.to_string(), id.clone()));
        }
    }

    /// What last went wrong (the Agents page says it).
    pub(crate) fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Something about the accounts went wrong: the Agents page says `what` (and the log has it).
    pub(crate) fn report(&mut self, what: String) {
        eprintln!("fuxx: accounts: {what}");
        self.problem = Some(what);
    }

    pub(crate) fn accounts(&self) -> &Accounts {
        &self.accounts
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// Account `id` of `agent`'s status as its row shows it.
    pub(crate) fn shown(&self, agent: &str, id: &AccountId) -> Shown {
        self.statuses.shown(agent, id)
    }

    /// For the UI screenshots: account `id` of `agent` reads `status` (no probe runs).
    #[cfg(feature = "ui-shots")]
    pub(crate) fn shot_status(&mut self, agent: &str, id: &AccountId, status: Status) {
        self.shots = true;
        self.statuses.finish(agent, id, status);
    }

    /// Changes the accounts with `change` and saves them; refused (nothing changed) while the file can't be read.
    pub(crate) fn change<T>(
        &mut self,
        change: impl FnOnce(&mut Accounts) -> T,
    ) -> Result<T, AccountsError> {
        if let Some(reason) = &self.broken {
            return Err(AccountsError::Read {
                path: self.file.clone(),
                reason: reason.clone(),
            });
        }
        let mut next = self.accounts.clone();
        let out = change(&mut next);
        if let Err(e) = next.save(&self.file) {
            self.problem = Some(e.to_string());
            return Err(e);
        }
        self.accounts = next;
        self.problem = None;
        Ok(out)
    }
}

/// Reads the accounts file from fuxx's config folder (`$XDG_CONFIG_HOME/fuxx` or `~/.config/fuxx`), before any tab.
pub(crate) fn init(cx: &mut App) {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let xdg = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    let settings = fuxx_base::config::settings_path(&home, xdg.as_deref());
    let config = settings.parent().map(Path::to_path_buf).unwrap_or_default();
    cx.set_global(Store::at(&config));
}

/// Reads account `id` of `agent`'s status again, off the UI thread (at most one probe per account at a time); views
/// that observe the `Store` redraw when it lands.
pub(crate) fn refresh(agent: &str, id: &AccountId, cx: &mut App) {
    let begun = cx
        .try_global::<Store>()
        .is_some()
        .then(|| cx.global_mut::<Store>().statuses.begin(agent, id));
    if begun == Some(true) {
        probe(agent, id, cx).detach();
    }
}

/// Reads account `id` of `agent`'s status now (a sign-in just ended), off the UI thread; the rows show it when it
/// lands, and so does the task. No accounts global (a scene): Unknown.
pub(crate) fn probe(agent: &str, id: &AccountId, cx: &mut App) -> Task<Status> {
    let Some(store) = cx.try_global::<Store>() else {
        return Task::ready(Status::Unknown);
    };
    #[cfg(feature = "ui-shots")]
    if store.shots {
        return Task::ready(match store.shown(agent, id) {
            Shown::Known(status) => status,
            _ => Status::Unknown,
        });
    }
    let folder = Accounts::folder(&store.root, agent, id);
    let (agent, id) = (agent.to_string(), id.clone());
    cx.global_mut::<Store>().statuses.begin(&agent, &id);
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    cx.spawn(async move |cx| {
        let probe = (agent.clone(), folder);
        let status = cx
            .background_executor()
            .spawn(async move {
                let (agent, folder) = probe;
                super::read_status(&agent, folder.as_deref(), &home, &super::probe::run_command)
            })
            .await;
        cx.update_global::<Store, _>(|store, _| store.statuses.finish(&agent, &id, status.clone()));
        status
    })
}

/// Makes account `id` `agent`'s active one (the usage popover's switch, the Agents page): new tabs start on it and
/// the usage figures are read from it. Running tabs keep theirs.
pub(crate) fn switch(agent: &str, id: &AccountId, cx: &mut App) {
    if cx.try_global::<Store>().is_none() {
        return;
    }
    let changed = cx.global_mut::<Store>().change(|a| a.set_active(agent, id));
    match changed {
        Ok(true) => crate::agent_catalog::forget_usage(agent, cx),
        Ok(false) => {}
        Err(e) => eprintln!("fuxx: accounts: {e}"),
    }
}

/// The environment that points `agent` at its active account (none for System): what its usage is read with.
pub(crate) fn active_env(agent: &str, cx: &App) -> Vec<(String, String)> {
    cx.try_global::<Store>()
        .map(|store| {
            let id = store.accounts.active_for(agent);
            super::start_env(&store.accounts, &store.root, agent, &id)
        })
        .unwrap_or_default()
}
