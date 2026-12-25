//! The file logos' tests: the name → icon table, the light variants, every icon embedded.

use super::assets;
use super::*;

fn file(name: &str) -> &'static str {
    logo_for(name, Entry::File).0
}

fn folder(name: &str, open: bool) -> &'static str {
    logo_for(name, Entry::Folder { open }).0
}

#[test]
fn exact_names_beat_extensions() {
    assert_eq!(file("Cargo.toml"), "toml");
    assert_eq!(file("Cargo.lock"), "lock");
    assert_eq!(file("README.md"), "readme");
    assert_eq!(file("package.json"), "nodejs");
    assert_eq!(file("Makefile"), "makefile");
    assert_eq!(file("makefile.bak"), "file");
    assert_eq!(file(".env.local"), "tune");
    assert_eq!(file(".gitignore"), "git");
    assert_eq!(file("LICENSE"), "license");
}

#[test]
fn the_longest_extension_wins() {
    assert_eq!(file("x.d.ts"), "typescript-def");
    assert_eq!(file("x.ts"), "typescript");
    assert_eq!(file("App.TSX"), "react_ts");
    assert_eq!(file("main.rs"), "rust");
    assert_eq!(file("logo.svg"), "svg");
    assert_eq!(file("photo.JPEG"), "image");
}

#[test]
fn unknown_and_dotless_names_get_the_default() {
    for name in [".prettierrc", "notes", "ARCHIVE.TAR.GZ", "", "x."] {
        assert_eq!(file(name), "file", "{name:?}");
    }
}

#[test]
fn folders_by_name_open_and_closed() {
    assert_eq!(folder("src", false), "folder-src");
    assert_eq!(folder("src", true), "folder-src-open");
    assert_eq!(folder("Tests", false), "folder-test");
    assert_eq!(folder(".github", true), "folder-github-open");
    assert_eq!(folder("whatever", false), "folder-base");
    assert_eq!(folder("whatever", true), "folder-base-open");
    // Folders never go by extension.
    assert_eq!(folder("src.rs", false), "folder-base");
}

#[test]
fn light_variant_only_where_one_exists() {
    assert_eq!(svg_name(FileLogo("toml"), false), "toml_light");
    assert_eq!(svg_name(FileLogo("toml"), true), "toml");
    assert_eq!(svg_name(FileLogo("rust"), false), "rust");
    assert_eq!(svg_name(FileLogo("rust"), true), "rust");
}

#[test]
fn every_name_the_table_gives_is_embedded() {
    let mut used: Vec<&str> = vec!["file", "folder-base", "folder-base-open"];
    for (_, icon) in table::FILE_NAMES.iter().chain(table::EXTENSIONS) {
        used.push(icon);
    }
    for (name, _) in table::FOLDERS {
        used.push(folder(name, false));
        used.push(folder(name, true));
    }
    for name in &used {
        assert!(assets::svg(name).is_some(), "{name}: not embedded");
        assert!(assets::svg(name).unwrap().contains("<svg"), "{name}");
    }
    // No strays: every embedded file is some name's (or a light variant of one).
    for (name, _) in assets::SVGS {
        let base = name.strip_suffix("_light").unwrap_or(name);
        assert!(used.contains(&base), "{name}: embedded but never used");
    }
}
