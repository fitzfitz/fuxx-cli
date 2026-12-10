//! Test builders shared by the plugin modules' tests and the app's end-to-end plugin tests (Arch 2a):
//! a fake network, a scratch folder, a plugin record, settings values. Tests only.

use crate::plugin_fetch::{FetchError, MAX_BYTES, Net};
use crate::plugin_source::Installed;
use crate::plugin_store::Record;
use fuxx_base::config::Entry;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct FakeNet {
    pub gets: HashMap<String, Result<String, FetchError>>,
    pub files: HashMap<String, PathBuf>,
    pub sparse: bool,
}

impl Net for FakeNet {
    fn get(&self, url: &str) -> Result<String, FetchError> {
        self.gets
            .get(url)
            .cloned()
            .unwrap_or(Err(FetchError::Offline))
    }
    fn download(&self, url: &str, to: &Path) -> Result<(), FetchError> {
        if self.sparse {
            let f = std::fs::File::create(to).unwrap();
            f.set_len(MAX_BYTES + 1).unwrap();
            return Ok(());
        }
        let src = self.files.get(url).ok_or(FetchError::Offline)?;
        std::fs::copy(src, to)
            .map(|_| ())
            .map_err(|_| FetchError::Offline)
    }
}

pub fn tmp(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let p = fuxx_base::test_temp::dir(&format!("fuxx-fetch-{tag}-{nanos}"));
    std::fs::create_dir_all(&p).unwrap();
    p
}

pub fn rec(id: &str, enabled: bool, bin: Option<&str>, zsh: &[&str]) -> Record {
    Record {
        id: id.into(),
        name: id.into(),
        version: "1".into(),
        description: None,
        repo: "o/r".into(),
        installed: Installed::Tag("v1".into()),
        themes: Vec::new(),
        installed_at: 0,
        enabled,
        bin: bin.map(String::from),
        zsh: zsh.iter().map(|s| s.to_string()).collect(),
        settings: vec![],
    }
}

pub fn with_settings(mut r: Record) -> Record {
    use crate::plugin_settings::{Kind, Setting};
    let s = |name: &str, kind, default: &str| Setting {
        name: name.into(),
        kind,
        default: default.into(),
        label: name.into(),
    };
    r.settings = vec![
        s("list", Kind::Bool, "on"),
        s("list_empty", Kind::Bool, "on"),
        s("list_delay", Kind::Number, "3"),
        s("list_size", Kind::Number, "5"),
    ];
    r
}

pub fn value(key: &str, value: &str) -> Entry {
    Entry {
        key: key.into(),
        value: value.into(),
    }
}
