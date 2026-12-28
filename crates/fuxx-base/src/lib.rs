//! fuxx's foundation (Arch 1, design 2026-12-09, layer 0): the small GPUI-free pieces every other part
//! uses. `paths` (your home folder, `~` display), `proc` (the one capped process runner), `config` (the
//! `key = value` settings file), `temp_files` (the rules for tabs' temp folders), `test_temp` (tests' and
//! screenshot scenes' scratch folders), `shell` (a word quoted for a shell), `text` (`plain_text`: text with no control characters; `cut`), `dates` (`civil_date`), `os` (macOS's version, random
//! bytes), `platform` (the run loop a thread without an app pumps), `version` (a release number, and reading one). Must not:
//! depend on GPUI or on any other fuxx crate.

pub mod clock;
pub mod config;
pub mod dates;
pub mod disk;
pub mod ids;
pub mod os;
pub mod paths;
pub mod platform;
pub mod proc;
pub mod shell;
pub mod temp_files;
pub mod test_temp;
pub mod text;
pub mod version;
