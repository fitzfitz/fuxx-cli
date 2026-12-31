//! Installing the engine plugin fuxx itself offers (Browser 3), by a button that says what it is for. Every check of an
//! install from Settings applies. Must not: ask a second time, or install one another plugin's repo has.

use gpui::App;

use super::{Busy, Done, begin, commit_then, discard, download, fail, idle};
use fuxx_plugins::fetch::Net;
use fuxx_plugins::manifest::{self as plugin_manifest, CODE_ALLOWED};
use fuxx_plugins::source::Repo;

/// The engine plugin `id`, which fuxx itself offers.
pub struct EnginePlugin {
    pub id: &'static str,
    pub repo: Repo,
}

/// Install `plugin` without a sheet: the button that asked for it is the yes. It is dropped if it isn't `wanted` any more
/// once it is here. `then` hears how it went; not at all for one that was dropped, or while something else runs.
pub fn install_engine(
    net: impl Net + Send + 'static,
    plugin: EnginePlugin,
    wanted: impl Fn(&App) -> bool + 'static,
    then: impl FnOnce(Result<(), String>, &mut App) + 'static,
    cx: &mut App,
) {
    let Some(f) = begin(cx, Busy::Downloading) else {
        return;
    };
    let EnginePlugin { id, repo } = plugin;
    download(net, repo.clone(), f.staging(), cx, move |staged, cx| {
        let staged = match staged {
            Ok(staged) => staged,
            Err(e) => {
                fail(cx, None, e.clone());
                return then(Err(e), cx);
            }
        };
        if !wanted(cx) {
            discard(staged.work.clone(), cx);
            return idle(cx);
        }
        let m = &staged.manifest;
        let refused = match plugin_manifest::accept(m, CODE_ALLOWED) {
            Err(e) => Some(e.message()),
            Ok(()) if m.id != id || m.engine.is_none() => {
                Some(format!("this isn't the plugin fuxx knows ({}).", m.id))
            }
            Ok(()) => None,
        };
        if let Some(why) = refused {
            discard(staged.work.clone(), cx);
            fail(cx, None, why.clone());
            return then(Err(why), cx);
        }
        commit_then(f, repo, staged, Done::Installed, then, cx);
    });
}
