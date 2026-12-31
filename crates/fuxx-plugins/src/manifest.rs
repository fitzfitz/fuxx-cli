//! A plugin's `fuxx-plugin.conf`: parse it, then check the files it names. The format is the
//! same `key = value` text as the settings file, so `settings::parse` does the reading.
//!
//! The parse and the file checks are separate on purpose: `parse` is pure text, `check_files`
//! touches the disk. Neither runs anything; `accept` decides whether a plugin that would run a
//! program may be installed at all.

use fuxx_base::config as settings;
use std::path::{Component, Path};

/// The manifest's file name, at the root of a plugin folder.
pub const MANIFEST: &str = "fuxx-plugin.conf";
/// The manifest format this fuxx understands.
pub const FORMAT: u32 = 2;
/// The first format with `engine`.
const ENGINE_FORMAT: u32 = 2;
/// Whether plugins that run a program may be installed.
pub const CODE_ALLOWED: bool = true;

#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub format: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    /// Paths of theme files, relative to the plugin folder, in file order.
    pub themes: Vec<String>,
    /// A folder of programs to put on `PATH`.
    pub bin: Option<String>,
    /// Shell scripts to load.
    pub zsh: Vec<String>,
    /// The program that brings a browser engine (Browser 3): fuxx runs it for a tab, no terminal does.
    pub engine: Option<String>,
    /// Declared settings (`setting.<name> = …`, M11au), in file order; malformed lines are left out.
    pub settings: Vec<crate::settings::Setting>,
}

impl Manifest {
    /// True when the plugin brings a program or shell script, not only data.
    pub fn runs_code(&self) -> bool {
        self.in_terminals() || self.engine.is_some()
    }

    /// True when what it brings runs in terminals.
    pub fn in_terminals(&self) -> bool {
        self.bin.is_some() || !self.zsh.is_empty()
    }

    /// The theme names a user sees: each theme path's last component.
    pub fn theme_names(&self) -> Vec<String> {
        self.themes
            .iter()
            .map(|t| t.rsplit('/').next().unwrap_or(t).to_string())
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ManifestError {
    Missing(&'static str),
    BadId(String),
    BadFormat(String),
    NewerFormat(u32),
    /// A key that only this format or a newer one has.
    NeedsFormat(&'static str, u32),
    PathOutside(String),
    FileMissing(String),
    RunsCode,
    NoProgramForThisMac,
}

impl ManifestError {
    /// The sentence shown to the user.
    pub fn message(&self) -> String {
        match self {
            Self::Missing(k) => format!("This plugin's fuxx-plugin.conf has no `{k}`."),
            Self::BadId(id) => format!(
                "This plugin's id \"{id}\" isn't valid (use a-z, 0-9 and -, 2 to 40 characters)."
            ),
            Self::BadFormat(s) => format!("This plugin's format \"{s}\" isn't a number."),
            Self::NewerFormat(n) => {
                format!("This plugin needs a newer fuxx (plugin format {n}).")
            }
            Self::NeedsFormat(key, n) => {
                format!("This plugin's fuxx-plugin.conf has `{key}`, which needs `format = {n}`.")
            }
            Self::PathOutside(p) => format!("This plugin names a file outside its folder: {p}"),
            Self::FileMissing(p) => format!("This plugin names a file it doesn't have: {p}"),
            Self::RunsCode => {
                "This plugin runs a program. fuxx can install those from a later version."
                    .to_string()
            }
            Self::NoProgramForThisMac => "This plugin has no program for this Mac.".to_string(),
        }
    }
}

/// An id is 2 to 40 characters of `a-z`, `0-9` and `-`. It becomes a folder name, so nothing
/// that could climb out of the plugins folder is allowed.
pub fn valid_id(id: &str) -> bool {
    (2..=40).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Read a manifest. Unknown keys are ignored; single keys take their last value, `theme` and
/// `zsh` collect every value. Checks run in the order format, id, name, version.
pub fn parse(text: &str) -> Result<Manifest, ManifestError> {
    let entries = settings::parse(text);
    let last = |key: &str| {
        entries
            .iter()
            .rev()
            .find(|e| e.key == key)
            .map(|e| e.value.clone())
    };
    let all = |key: &str| -> Vec<String> {
        entries
            .iter()
            .filter(|e| e.key == key)
            .map(|e| e.value.clone())
            .collect()
    };

    let format_text = last("format").ok_or(ManifestError::Missing("format"))?;
    let format: u32 = format_text
        .parse()
        .map_err(|_| ManifestError::BadFormat(format_text.clone()))?;
    if format > FORMAT {
        return Err(ManifestError::NewerFormat(format));
    }
    let id = last("id").ok_or(ManifestError::Missing("id"))?;
    if !valid_id(&id) {
        return Err(ManifestError::BadId(id));
    }
    let name = last("name")
        .filter(|v| !v.is_empty())
        .ok_or(ManifestError::Missing("name"))?;
    let version = last("version")
        .filter(|v| !v.is_empty())
        .ok_or(ManifestError::Missing("version"))?;
    let engine = last("engine");
    if engine.is_some() && format < ENGINE_FORMAT {
        return Err(ManifestError::NeedsFormat("engine", ENGINE_FORMAT));
    }
    Ok(Manifest {
        format,
        id,
        name,
        version,
        description: last("description"),
        themes: all("theme"),
        bin: last("bin"),
        zsh: all("zsh"),
        engine,
        settings: crate::settings::parse(&entries),
    })
}

/// What a named path must be on disk.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    File,
    Dir,
}

fn check_path(root: &Path, rel: &str, kind: Kind) -> Result<(), ManifestError> {
    let p = Path::new(rel);
    let escapes = p.is_absolute()
        || p.components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir));
    if escapes {
        return Err(ManifestError::PathOutside(rel.to_string()));
    }
    // symlink_metadata on every prefix, so a link is seen as a link and a linked folder in the
    // middle of the path can't lead out of the plugin either
    let mut walked = root.to_path_buf();
    let mut meta = None;
    for c in p.components() {
        if let Component::Normal(part) = c {
            walked.push(part);
            let m = std::fs::symlink_metadata(&walked)
                .map_err(|_| ManifestError::FileMissing(rel.to_string()))?;
            if m.file_type().is_symlink() {
                return Err(ManifestError::PathOutside(rel.to_string()));
            }
            meta = Some(m);
        }
    }
    let meta = meta.ok_or_else(|| ManifestError::FileMissing(rel.to_string()))?;
    let right_kind = match kind {
        Kind::File => meta.is_file(),
        Kind::Dir => meta.is_dir(),
    };
    if right_kind {
        Ok(())
    } else {
        Err(ManifestError::FileMissing(rel.to_string()))
    }
}

/// True when `file` is something this Mac can run: a script with `#!`, or a Mach-O with a
/// slice for this chip. The first bytes say which; `lipo` lists a Mach-O's chips.
fn runs_on_this_mac(file: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 4];
    let read = std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut head));
    if read.is_err() {
        return false;
    }
    if head.starts_with(b"#!") {
        return true;
    }
    // Thin 64-bit Mach-O and fat (universal) headers, in either byte order.
    let mach_o = matches!(
        u32::from_be_bytes(head),
        0xfeedfacf | 0xcffaedfe | 0xcafebabe | 0xbebafeca
    );
    if !mach_o {
        return false;
    }
    let lipo = crate::fetch::run_capped(
        "/usr/bin/lipo",
        vec!["-archs".into(), file.into()],
        crate::fetch::LOCAL_CAP,
    );
    lipo.is_some_and(|(code, stdout)| {
        code == Some(0)
            && String::from_utf8_lossy(&stdout)
                .split_whitespace()
                .any(|a| a == crate::source::chip())
    })
}

/// At least one file directly in `bin/` must be executable on this Mac. Links and folders
/// are skipped, so a link can't borrow a program from outside the plugin.
fn has_program_for_this_mac(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries
        .flatten()
        .any(|e| is_program_for_this_mac(&e.path()))
}

fn is_program_for_this_mac(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let Ok(meta) = std::fs::symlink_metadata(file) else {
        return false;
    };
    meta.is_file() && meta.permissions().mode() & 0o111 != 0 && runs_on_this_mac(file)
}

/// Check that every file the manifest names exists inside `root` as a plain file (`bin` as a
/// folder), and that a `bin` holds a program this Mac can run, or an `engine` is one.
pub fn check_files(root: &Path, m: &Manifest) -> Result<(), ManifestError> {
    for t in &m.themes {
        check_path(root, t, Kind::File)?;
    }
    if let Some(b) = &m.bin {
        check_path(root, b, Kind::Dir)?;
        if !has_program_for_this_mac(&root.join(b)) {
            return Err(ManifestError::NoProgramForThisMac);
        }
    }
    for z in &m.zsh {
        check_path(root, z, Kind::File)?;
    }
    if let Some(engine) = &m.engine {
        check_path(root, engine, Kind::File)?;
        if !is_program_for_this_mac(&root.join(engine)) {
            return Err(ManifestError::NoProgramForThisMac);
        }
    }
    Ok(())
}

/// Refuse a plugin that runs code unless code is allowed.
pub fn accept(m: &Manifest, code_allowed: bool) -> Result<(), ManifestError> {
    if m.runs_code() && !code_allowed {
        Err(ManifestError::RunsCode)
    } else {
        Ok(())
    }
}

#[cfg(test)]
#[path = "manifest_tests.rs"]
mod tests;
