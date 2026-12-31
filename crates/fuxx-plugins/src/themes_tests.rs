use super::*;
use crate::source::Installed;

fn record(id: &str, name: &str, themes: &[&str]) -> Record {
    Record {
        id: id.into(),
        name: name.into(),
        version: "1.0.0".into(),
        description: None,
        repo: "o/r".into(),
        installed: Installed::Tag("v1".into()),
        themes: themes.iter().map(|s| s.to_string()).collect(),
        installed_at: 0,
        enabled: true,
        bin: None,
        engine: None,
        zsh: vec![],
        settings: vec![],
    }
}

fn folders() -> Folders {
    Folders::under(std::path::Path::new("/home/x"))
}

#[test]
fn a_taken_name_gets_its_plugin_name() {
    let f = folders();
    let records = [record(
        "sunset",
        "Sunset Themes",
        &["themes/Sunset", "themes/Dracula"],
    )];
    let taken = ["Dracula".to_string(), "Mine".to_string()];
    let got = list(&f, &records, &taken);
    let names: Vec<&str> = got.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Sunset", "Dracula (Sunset Themes)"]);
    assert_eq!(got[0].plugin, "Sunset Themes");
    assert_eq!(got[0].plugin_id, "sunset");
    assert_eq!(got[0].path, f.plugin("sunset").join("themes/Sunset"));
    assert_eq!(got[1].path, f.plugin("sunset").join("themes/Dracula"));
}

#[test]
fn a_name_an_earlier_plugin_took_is_told_apart_too() {
    let f = folders();
    let records = [
        record("a", "Alpha", &["themes/Dusk"]),
        record("b", "Beta", &["themes/dusk"]),
    ];
    let got = list(&f, &records, &[]);
    assert_eq!(got[0].name, "Dusk");
    assert_eq!(got[1].name, "dusk (Beta)");
}

#[test]
fn a_plugin_theme_named_default_is_told_apart() {
    let got = list(
        &folders(),
        &[record("a", "Alpha", &["themes/Default"])],
        &[],
    );
    assert_eq!(got[0].name, "Default (Alpha)");
}

#[test]
fn the_theme_line_goes_when_it_names_a_removed_theme() {
    let removed = ["Sunset".to_string()];
    assert_eq!(
        config_without_theme("font-size = 13\ntheme = sunset\n", &removed).as_deref(),
        Some("font-size = 13\n")
    );
    assert_eq!(
        config_without_theme("theme = light:Nord,dark:Sunset\n", &removed).as_deref(),
        Some("")
    );
    assert_eq!(config_without_theme("theme = Nord\n", &removed), None);
    assert_eq!(config_without_theme("config-file = more\n", &removed), None);
}

#[test]
fn only_the_last_theme_entry_counts() {
    let removed = ["Sunset".to_string()];
    assert_eq!(
        config_without_theme("theme = Sunset\ntheme = Nord\n", &removed),
        None
    );
}
