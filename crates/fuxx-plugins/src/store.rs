//! Where plugins live on disk, the record of what is installed, and the only code that
//! deletes plugin files. Every delete is built from `Folders` plus a validated id, and
//! never follows a symlink, so a plugin can't point an uninstall at someone else's files.

use crate::manifest::{Manifest, valid_id};
use crate::source::{Installed, Repo};
use std::path::{Path, PathBuf};

/// The two folders fuxx owns for plugins.
#[derive(Clone, Debug, PartialEq)]
pub struct Folders {
    pub plugins: PathBuf,
    pub data: PathBuf,
}

impl Folders {
    pub fn under(home: &Path) -> Folders {
        let base = home.join("Library/Application Support/fuxx");
        Folders {
            plugins: base.join("plugins"),
            data: base.join("plugin-data"),
        }
    }
    /// Where downloads are unpacked. Inside `plugins/` so a rename into place stays on one volume.
    pub fn staging(&self) -> PathBuf {
        self.plugins.join(".staging")
    }
    pub fn plugin(&self, id: &str) -> PathBuf {
        self.plugins.join(id)
    }
    pub fn data_of(&self, id: &str) -> PathBuf {
        self.data.join(id)
    }
    fn records(&self) -> PathBuf {
        self.plugins.join("plugins.json")
    }
}

/// Where an engine's helper keeps what it is downloading, in the plugin's data (`fuxx-chromium get`).
const ENGINE_GETTING: &str = "getting";

/// One installed plugin, as remembered in `plugins.json`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub repo: String,
    pub installed: Installed,
    pub themes: Vec<String>,
    pub installed_at: u64,
    /// Off keeps a helper plugin installed but not loaded. Plugins from before M11z are on.
    #[serde(default = "on")]
    pub enabled: bool,
    /// A folder of programs to put on `PATH`, from the manifest.
    #[serde(default)]
    pub bin: Option<String>,
    /// Shell scripts to load, from the manifest.
    #[serde(default)]
    pub zsh: Vec<String>,
    /// The program that brings a browser engine, from the manifest (Browser 3).
    #[serde(default)]
    pub engine: Option<String>,
    /// Declared settings, from the manifest (M11au). The values live in fuxx's settings file.
    #[serde(default)]
    pub settings: Vec<crate::settings::Setting>,
}

fn on() -> bool {
    true
}

impl Record {
    /// True when the plugin brings a program or shell script, not only data.
    pub fn runs_code(&self) -> bool {
        self.in_terminals() || self.engine.is_some()
    }

    /// True when what it brings runs in terminals.
    pub fn in_terminals(&self) -> bool {
        self.bin.is_some() || !self.zsh.is_empty()
    }
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Table {
    plugins: Vec<Record>,
}

/// `plugins.json` exists but can't be read as a list.
struct Damaged;

const DAMAGED: &str =
    "fuxx couldn't read its list of installed plugins, so it didn't change anything.";

/// Like `load`, but tells a missing file (no plugins yet) from a damaged one. Code that
/// deletes or rewrites must use this, or one bad edit would look like "nothing installed".
fn load_checked(f: &Folders) -> Result<Vec<Record>, Damaged> {
    match std::fs::read_to_string(f.records()) {
        Ok(t) => serde_json::from_str::<Table>(&t)
            .map(|t| t.plugins.into_iter().map(known_settings).collect())
            .map_err(|_| Damaged),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
        Err(_) => Err(Damaged),
    }
}

/// `r` without the settings of a kind this fuxx doesn't know (a newer fuxx wrote the file):
/// they are neither shown nor exported, and the rest of the plugin still works.
fn known_settings(mut r: Record) -> Record {
    r.settings
        .retain(|s| s.kind != crate::settings::Kind::Unknown);
    r
}

/// The installed plugins. A missing or damaged file means none.
pub fn load(f: &Folders) -> Vec<Record> {
    load_checked(f).unwrap_or_default()
}

pub fn save(f: &Folders, records: &[Record]) -> std::io::Result<()> {
    let table = Table {
        plugins: records.to_vec(),
    };
    let text = serde_json::to_string_pretty(&table).map_err(std::io::Error::other)?;
    fuxx_base::config::write_atomic(&f.records(), &text)
}

/// Make every folder under `dir` owner-writable so `remove_dir_all` can empty it. An archive
/// can hold read-only folders. Links are never followed.
pub(crate) fn open_up(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let Ok(meta) = std::fs::symlink_metadata(dir) else {
        return;
    };
    if !meta.is_dir() {
        return;
    }
    let mode = meta.permissions().mode() | 0o700;
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode));
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.filter_map(|e| e.ok()) {
            open_up(&e.path());
        }
    }
}

/// Delete one path we built ourselves. A symlink is unlinked, never followed.
fn remove_path(path: &Path) {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.is_dir() => {
            open_up(path);
            let _ = std::fs::remove_dir_all(path);
        }
        Ok(_) => {
            let _ = std::fs::remove_file(path);
        }
        Err(_) => {}
    }
}

fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// A trash name in `plugins/` that nothing is using yet.
fn trash_name(f: &Folders, id: &str, tag: u64) -> PathBuf {
    let mut n = 0u32;
    loop {
        let p = f.plugins.join(format!(".trash-{id}-{tag}-{n}"));
        if !exists(&p) {
            return p;
        }
        n += 1;
    }
}

/// Move a downloaded, checked folder into place and remember it. A second install of the
/// same id from the same repo replaces the first; from another repo it is refused.
pub fn commit(
    f: &Folders,
    plugin_dir: &Path,
    m: &Manifest,
    repo: &Repo,
    installed: &Installed,
    now: u64,
) -> Result<Record, String> {
    if !valid_id(&m.id) {
        return Err(format!("{} is not a valid plugin id.", m.id));
    }
    let mut records = load_checked(f).map_err(|_| DAMAGED.to_string())?;
    if let Some(old) = records
        .iter()
        .find(|r| r.id == m.id && r.repo != repo.slug())
    {
        return Err(format!(
            "A plugin called {} is already installed from github.com/{}.",
            m.id, old.repo
        ));
    }
    std::fs::create_dir_all(&f.plugins)
        .map_err(|e| format!("Couldn't make the plugins folder: {e}"))?;
    let dest = f.plugin(&m.id);
    let trash = if exists(&dest) {
        let t = trash_name(f, &m.id, now);
        std::fs::rename(&dest, &t).map_err(|e| format!("Couldn't replace {}: {e}", m.id))?;
        Some(t)
    } else {
        None
    };
    if let Err(e) = std::fs::rename(plugin_dir, &dest) {
        // Put the old copy back so a failed update leaves what was there.
        if let Some(t) = &trash {
            let _ = std::fs::rename(t, &dest);
        }
        return Err(format!("Couldn't install {}: {e}", m.id));
    }
    // An update keeps On/Off: turning a helper off must survive getting a new version.
    let enabled = records
        .iter()
        .find(|r| r.id == m.id)
        .map(|r| r.enabled)
        .unwrap_or(true);
    let record = Record {
        id: m.id.clone(),
        name: m.name.clone(),
        version: m.version.clone(),
        description: m.description.clone(),
        repo: repo.slug(),
        installed: installed.clone(),
        themes: m.themes.clone(),
        installed_at: now,
        enabled,
        bin: m.bin.clone(),
        zsh: m.zsh.clone(),
        engine: m.engine.clone(),
        settings: m.settings.clone(),
    };
    // An update keeps its place: theme names are suffixed in record order.
    match records.iter().position(|r| r.id == m.id) {
        Some(i) => records[i] = record.clone(),
        None => records.push(record.clone()),
    }
    if let Err(e) = save(f, &records) {
        // Undo both moves so a failed save leaves what was there.
        let _ = std::fs::rename(&dest, plugin_dir);
        if let Some(t) = &trash {
            let _ = std::fs::rename(t, &dest);
        }
        return Err(format!("Couldn't save the plugin list: {e}"));
    }
    if let Some(t) = trash {
        remove_path(&t);
    }
    // A helper keeps its files here. Failing to make it is not worth undoing the install.
    if record.runs_code() {
        let _ = std::fs::create_dir_all(f.data_of(&m.id));
    }
    Ok(record)
}

/// Turn a plugin On or Off. Only the record changes; its files stay.
pub fn set_enabled(f: &Folders, id: &str, on: bool) -> Result<Record, String> {
    let mut records = load_checked(f).map_err(|_| DAMAGED.to_string())?;
    let Some(r) = records.iter_mut().find(|r| r.id == id) else {
        return Err(format!("No plugin called {id} is installed."));
    };
    r.enabled = on;
    let record = r.clone();
    save(f, &records).map_err(|e| format!("Couldn't save the plugin list: {e}"))?;
    Ok(record)
}

/// Remove a plugin and its data. Deletes only `plugins/<id>/` and `plugin-data/<id>/`.
pub fn uninstall(f: &Folders, id: &str) -> Result<Record, String> {
    let unknown = || format!("No plugin called {id} is installed.");
    if !valid_id(id) {
        return Err(unknown());
    }
    let mut records = load_checked(f).map_err(|_| DAMAGED.to_string())?;
    let Some(pos) = records.iter().position(|r| r.id == id) else {
        return Err(unknown());
    };
    let dir = f.plugin(id);
    let trash = if exists(&dir) {
        let t = trash_name(f, id, 0);
        std::fs::rename(&dir, &t).map_err(|e| format!("Couldn't remove {id}: {e}"))?;
        Some(t)
    } else {
        None
    };
    let record = records.remove(pos);
    if let Err(e) = save(f, &records) {
        if let Some(t) = &trash {
            let _ = std::fs::rename(t, &dir);
        }
        return Err(format!("Couldn't save the plugin list: {e}"));
    }
    if let Some(t) = trash {
        remove_path(&t);
    }
    remove_path(&f.data_of(id));
    Ok(record)
}

/// The id in a `.trash-<id>-<tag>-<n>` name. Ids can hold `-`, so only the last two parts go.
fn trash_id(name: &str) -> Option<&str> {
    let rest = name.strip_prefix(".trash-")?;
    let (rest, n) = rest.rsplit_once('-')?;
    let (id, tag) = rest.rsplit_once('-')?;
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    (digits(n) && digits(tag) && valid_id(id)).then_some(id)
}

/// A crash between "old folder to trash" and "new folder into place" leaves a record with no
/// folder. Put the newest trash for it back, so the plugin and its data survive.
fn restore_trashed(f: &Folders) {
    let Ok(records) = load_checked(f) else { return };
    let Ok(entries) = std::fs::read_dir(&f.plugins) else {
        return;
    };
    let trashed: Vec<(String, std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let id = trash_id(&name)?.to_string();
            let m = std::fs::symlink_metadata(e.path()).ok()?;
            Some((id, m.modified().ok()?, e.path()))
        })
        .collect();
    for r in records.iter().filter(|r| !exists(&f.plugin(&r.id))) {
        let newest = trashed
            .iter()
            .filter(|(id, _, _)| *id == r.id)
            .max_by_key(|(_, t, _)| *t);
        if let Some((_, _, path)) = newest {
            let _ = std::fs::rename(path, f.plugin(&r.id));
        }
    }
}

/// Mend what a crash can leave behind: half-unpacked downloads, trash, records without a
/// folder, and folders without a record. Anything not named like a plugin id is left alone.
pub fn launch_cleanup(f: &Folders) {
    let staging = f.staging();
    match std::fs::symlink_metadata(&staging) {
        Ok(m) if m.is_dir() => {
            if let Ok(entries) = std::fs::read_dir(&staging) {
                for e in entries.flatten() {
                    remove_path(&e.path());
                }
            }
        }
        // A link here is not ours: unlink it, never touch what it points at.
        Ok(_) => remove_path(&staging),
        Err(_) => {}
    }
    restore_trashed(f);
    if let Ok(entries) = std::fs::read_dir(&f.plugins) {
        for e in entries.flatten() {
            if e.file_name().to_string_lossy().starts_with(".trash-") {
                remove_path(&e.path());
            }
        }
    }
    // With a damaged record list we can't tell what is an orphan, so delete nothing more.
    let Ok(records) = load_checked(f) else { return };
    let kept: Vec<Record> = records
        .iter()
        .filter(|r| exists(&f.plugin(&r.id)))
        .cloned()
        .collect();
    if kept.len() != records.len() {
        let _ = save(f, &kept);
    }
    // A download never goes on by itself at the next launch: you may be on a phone's connection.
    for r in kept.iter().filter(|r| r.engine.is_some()) {
        forget_engine_part(&f.data_of(&r.id));
    }
    let has = |name: &str| kept.iter().any(|r| r.id == name);
    for dir in [&f.plugins, &f.data] {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if valid_id(&name) && !has(&name) {
                remove_path(&e.path());
            }
        }
    }
}

/// Remove what an engine's helper has of a download so far, `data` being the plugin's.
pub fn forget_engine_part(data: &Path) {
    remove_path(&data.join(ENGINE_GETTING));
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
