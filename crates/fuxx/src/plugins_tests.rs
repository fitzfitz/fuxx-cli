use super::*;

fn sunset_manifest() -> Manifest {
    plugin_manifest::parse(
        "format = 1\nid = sunset-themes\nname = Sunset Themes\nversion = 1.0.0\n\
             description = Warm themes.\ntheme = themes/Sunset\ntheme = themes/Sunset Light\n",
    )
    .unwrap()
}

#[test]
fn the_install_prompt() {
    let (title, detail, level) = install_prompt(
        &sunset_manifest(),
        &Repo {
            owner: "o".into(),
            name: "sunset".into(),
        },
    );
    assert_eq!(title, "Install Sunset Themes 1.0.0?");
    assert_eq!(
        detail,
        "From github.com/o/sunset\nWarm themes.\nAdds 2 themes: Sunset, Sunset Light"
    );
    assert_eq!(level, PromptLevel::Info);
}

#[test]
fn the_prompt_warns_about_code() {
    let repo = Repo {
        owner: "o".into(),
        name: "helper".into(),
    };
    let m = plugin_manifest::parse(
            "format = 1\nid = helper\nname = Helper\nversion = 1\ndescription = Does things.\nzsh = a.zsh\n",
        )
        .unwrap();
    let (title, detail, level) = install_prompt(&m, &repo);
    assert_eq!(title, "Install Helper 1?");
    assert_eq!(level, PromptLevel::Warning);
    assert_eq!(
        detail,
        "From github.com/o/helper\nDoes things.\nRuns a program on your Mac in every new terminal. fuxx can't limit what it does, so only install plugins from people you trust."
    );
    let t = plugin_manifest::parse(
        "format = 1\nid = sunset\nname = Sunset\nversion = 2\ntheme = themes/Sunset\n",
    )
    .unwrap();
    let (_, detail, level) = install_prompt(&t, &repo);
    assert_eq!(level, PromptLevel::Info);
    assert_eq!(detail, "From github.com/o/helper\nAdds 1 theme: Sunset");
}

#[test]
fn an_engine_s_prompt_says_when_it_runs() {
    let m = plugin_manifest::parse(
        "format = 2\nid = chromium\nname = Chromium\nversion = 1\nengine = bin/fuxx-chromium\n",
    )
    .unwrap();
    let repo = Repo {
        owner: "o".into(),
        name: "c".into(),
    };
    let (_, detail, level) = install_prompt(&m, &repo);
    assert_eq!(level, PromptLevel::Warning);
    assert_eq!(
        detail,
        "From github.com/o/c\nRuns a program on your Mac while a browser tab uses it. fuxx can't limit what it does, so only install plugins from people you trust."
    );
}

#[test]
fn one_theme_is_singular() {
    let m = plugin_manifest::parse(
        "format = 1\nid = sunset\nname = Sunset\nversion = 1\ntheme = themes/Sunset\n",
    )
    .unwrap();
    assert_eq!(adds_text(&m), "Adds 1 theme: Sunset");
}

#[test]
fn one_operation_at_a_time() {
    let mut p = Plugins::default();
    assert!(can_start(&p));
    p.busy = Some(Busy::Downloading);
    assert!(!can_start(&p));
    p.busy = None;
    p.cleaning = true;
    assert!(!can_start(&p));
    p.cleaning = false;
    assert!(can_start(&p));
}

fn record(zsh: &[&str]) -> Record {
    Record {
        id: "helper".into(),
        name: "Helper".into(),
        version: "1".into(),
        description: None,
        repo: "o/helper".into(),
        installed: plugin_source::Installed::Tag("v1".into()),
        themes: Vec::new(),
        installed_at: 0,
        enabled: true,
        bin: None,
        engine: None,
        zsh: zsh.iter().map(|s| s.to_string()).collect(),
        settings: vec![],
    }
}

#[test]
fn an_update_asks_when_code_appears() {
    let code = plugin_manifest::parse(
        "format = 1\nid = helper\nname = Helper\nversion = 2\nzsh = a.zsh\n",
    )
    .unwrap();
    assert!(update_needs_a_prompt(&record(&[]), &code));
    assert!(!update_needs_a_prompt(&record(&["a.zsh"]), &code));
    assert!(!update_needs_a_prompt(&record(&[]), &sunset_manifest()));
    assert!(!update_needs_a_prompt(
        &record(&["a.zsh"]),
        &sunset_manifest()
    ));
}

#[test]
fn success_lines() {
    let more =
        " New terminals get the change; terminals already open keep it until you close them.";
    let updated = Done::Updated("v2".into());
    assert_eq!(
        success_text("Sunset", &Done::Installed, false, true),
        "Installed Sunset. Its themes are in Appearance."
    );
    assert_eq!(
        success_text("Sunset", &updated, false, true),
        "Updated Sunset to v2."
    );
    assert_eq!(
        success_text("Sunset", &Done::Uninstalled, false, true),
        "Uninstalled Sunset."
    );
    assert_eq!(
        success_text("Helper", &Done::Installed, true, true),
        format!("Installed Helper. Its themes are in Appearance.{more}")
    );
    assert_eq!(
        success_text("Helper", &Done::Installed, true, false),
        format!("Installed Helper.{more}")
    );
    assert_eq!(
        success_text("Plain", &Done::Installed, false, false),
        "Installed Plain."
    );
    assert_eq!(
        success_text("Helper", &updated, true, true),
        format!("Updated Helper to v2.{more}")
    );
    assert_eq!(
        success_text("Helper", &Done::Uninstalled, true, true),
        format!("Uninstalled Helper.{more}")
    );
    assert_eq!(
        success_text("Helper", &Done::On, true, true),
        format!("Helper is on.{more}")
    );
    assert_eq!(
        success_text("Helper", &Done::Off, true, true),
        format!("Helper is off.{more}")
    );
}

#[test]
fn uninstall_drops_the_theme_line_and_the_plugins_values() {
    let themes = ["Sunset".to_string()];
    let config = "theme = Sunset\nplugin.fc.list = off\nplugin.other.list = off\n";
    assert_eq!(
        config_after_uninstall(config, &themes, "fc").as_deref(),
        Some("plugin.other.list = off\n")
    );
    // Only values: the theme line stays.
    assert_eq!(
        config_after_uninstall("theme = Mine\nplugin.fc.a = 1\n", &themes, "fc").as_deref(),
        Some("theme = Mine\n")
    );
    // Only the theme.
    assert_eq!(
        config_after_uninstall("theme = Sunset\nfont-size = 14\n", &themes, "fc").as_deref(),
        Some("font-size = 14\n")
    );
    // Nothing of it: no write.
    assert_eq!(
        config_after_uninstall("theme = Mine\n", &themes, "fc"),
        None
    );
}
