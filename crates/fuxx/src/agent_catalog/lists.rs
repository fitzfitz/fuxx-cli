//! Reading the agents' lists (`Catalogs`' catalogs): a tab's own answer, or short probes; and telling who listens
//! (`tell_lists`) of every list that came.

use super::{Catalogs, Lookup, PROBE_DEADLINE, login_path, run_probe, with_catalogs};
use fuxx_agent::providers::{Catalog, Provider};
use gpui::App;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Told of a list read: whose it is, what its process was started with besides the login environment (the account), and
/// the list.
pub(crate) type OnList = fn(&'static dyn Provider, &[(String, String)], &Catalog, &mut App);

/// Whether a program is being replaced, so nothing may start it.
pub(crate) type Held = fn(&str, &App) -> bool;

/// From now on `on_list` is told of every list read, and no program `held` says is held is asked anything.
pub(crate) fn tell_lists(on_list: OnList, held: Held, cx: &mut App) {
    with_catalogs(cx, |c| (c.on_list, c.held) = (Some(on_list), Some(held)));
}

/// Whether `provider`'s program may be started for a short question now.
pub(super) fn may_ask(provider: &dyn Provider, cx: &App) -> bool {
    let held = cx.try_global::<Catalogs>().and_then(|c| c.held);
    !held.is_some_and(|held| held(provider.program(), cx))
}

fn tell(provider: &'static dyn Provider, env: &[(String, String)], list: &Catalog, cx: &mut App) {
    let on_list = cx.try_global::<Catalogs>().and_then(|c| c.on_list);
    if let Some(on_list) = on_list {
        on_list(provider, env, list, cx);
    }
}

/// Put what `provider`, started with `env`, `found` in `folder` into the cache (a tab's own process answered, or a probe).
pub fn store_catalog(
    provider: &'static dyn Provider,
    env: &[(String, String)],
    folder: &Path,
    found: Lookup<Catalog>,
    cx: &mut App,
) {
    if let Lookup::Ready(list) = &found {
        tell(provider, env, list, cx);
    }
    with_catalogs(cx, |c| {
        c.set_catalog(&provider.catalog_key(), folder, found)
    });
}

/// Reads `provider`'s models again with one short process on the account `env` names, for the lists of `folders` (none
/// given: every folder it has one for; nothing is asked when it has none). The old lists stay until then, and when it
/// can't be read.
pub(crate) fn read_again(
    provider: &'static dyn Provider,
    env: Vec<(String, String)>,
    folders: Option<Vec<PathBuf>>,
    cx: &mut App,
) {
    let agent = provider.catalog_key();
    let kept = with_catalogs(cx, |c| c.folders(&agent));
    if (folders.is_none() && kept.is_empty()) || !may_ask(provider, cx) {
        return;
    }
    let folders = folders.unwrap_or(kept);
    let read_env = env.clone();
    cx.spawn(async move |cx| {
        let read = async move {
            let home = fuxx_base::paths::home().unwrap_or_default();
            read_catalog_of(provider, &read_env, &home, login_path().as_deref())
        };
        let found = cx.background_executor().spawn(read).await;
        cx.update(|cx| match found {
            Ok(list) => {
                tell(provider, &env, &list, cx);
                with_catalogs(cx, |c| {
                    for folder in &folders {
                        c.set_models(&agent, folder, &list);
                    }
                });
            }
            Err(why) => eprintln!("[fuxx] {agent}: its models weren't read again: {why}"),
        });
    })
    .detach();
}

/// Every probe of `provider`'s catalog, in `folder`, sharing one deadline. A probe that fails
/// leaves its output empty (agy's models stand without its commands); all failing is the
/// first one's reason.
fn read_catalog_of(
    provider: &dyn Provider,
    env: &[(String, String)],
    folder: &Path,
    path: Option<&str>,
) -> Result<Catalog, String> {
    let mut probes = provider.catalog_probes();
    for probe in &mut probes {
        probe.env.extend(env.iter().cloned());
    }
    if probes.is_empty() {
        return Err("no list".into());
    }
    let started = Instant::now();
    let mut outputs = Vec::new();
    let mut first_error = None;
    for probe in &probes {
        let left = PROBE_DEADLINE.saturating_sub(started.elapsed());
        match run_probe(probe, folder, path, left) {
            Ok(out) => outputs.push(out),
            Err(why) => {
                first_error.get_or_insert(why);
                outputs.push(String::new());
            }
        }
    }
    match first_error {
        Some(why) if outputs.iter().all(String::is_empty) => Err(why),
        _ => provider.read_catalog(&outputs),
    }
}

/// Read `provider`'s catalog for `folder`, on the account `env` names, in the background (unless it is loading or read, or
/// its program is being updated: asked again, it reads it then). A tab's own answer that comes first stays: it says more.
pub fn load_catalog(
    provider: &'static dyn Provider,
    env: &[(String, String)],
    folder: PathBuf,
    cx: &mut App,
) {
    let agent = provider.catalog_key();
    if !may_ask(provider, cx) || !with_catalogs(cx, |c| c.begin_catalog(&agent, &folder)) {
        return;
    }
    let env = env.to_vec();
    cx.spawn(async move |cx| {
        let (probe_env, probe_folder) = (env.clone(), folder.clone());
        let read = async move {
            read_catalog_of(provider, &probe_env, &probe_folder, login_path().as_deref())
        };
        let found = cx.background_executor().spawn(read).await;
        cx.update(|cx| {
            if let Ok(list) = &found {
                tell(provider, &env, list, cx);
            }
            with_catalogs(cx, |c| c.probed(&agent, &folder, found));
        });
    })
    .detach();
}
