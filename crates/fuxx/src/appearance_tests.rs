use super::*;

#[test]
fn theme_lookup_order() {
    let dir = fuxx_base::test_temp::dir("fuxx-theme-lookup");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("user")).unwrap();
    std::fs::create_dir_all(dir.join("plug")).unwrap();
    std::fs::write(dir.join("user/Sunset"), "background = #111111\n").unwrap();
    std::fs::write(dir.join("plug/Sunset"), "background = #222222\n").unwrap();
    std::fs::write(dir.join("plug/Dusk"), "background = #333333\n").unwrap();
    let plugin = |name: &str| PluginTheme {
        name: name.into(),
        plugin: "P".into(),
        plugin_id: "p".into(),
        path: dir.join("plug").join(name.split(' ').next().unwrap()),
    };
    let plugins = [plugin("Sunset"), plugin("Dusk")];
    let user = dir.join("user");
    let read = |name: &str| read_theme_text(name, Some(&user), &plugins);
    // the user's file beats a plugin theme of the same name
    assert_eq!(read("Sunset").unwrap(), "background = #111111\n");
    // a plugin theme is read before any built-in
    assert_eq!(read("Dusk").unwrap(), "background = #333333\n");
    // a built-in still reads, and an unknown name does not
    assert_eq!(read("Nord").as_deref(), theme::builtin_theme("Nord"));
    assert!(read("Nord").is_some());
    assert_eq!(read("Nowhere"), None);
    // no user folder: the plugin theme still reads
    assert!(read_theme_text("Sunset", None, &plugins).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn each_key_s_sound_is_on_unless_switched_off() {
    let e = |key: &str, value: &str| Entry {
        key: key.into(),
        value: value.into(),
    };
    assert_eq!(sound_on_from_entries(&[]), ([true, true, true], vec![]));
    let (on, warnings) =
        sound_on_from_entries(&[e("sound-enter-on", "off"), e("sound-ctrl-c-on", "loud")]);
    assert_eq!(on, [false, true, true]);
    assert_eq!(warnings.len(), 1, "a junk value warns");
    // M11x: the banner's sound, switched off by its own key.
    let (on, _) = sound_on_from_entries(&[e("sound-banner-on", "off")]);
    assert_eq!(on, [true, true, false]);
}

#[test]
fn each_key_s_sound_is_its_last_line_and_a_blank_one_clears_it() {
    let e = |key: &str, value: &str| Entry {
        key: key.into(),
        value: value.into(),
    };
    assert_eq!(
        sound_links_from_entries(&[]),
        [String::new(), String::new(), String::new()]
    );
    assert_eq!(
        sound_links_from_entries(&[
            e("sound-enter", "~/a.wav"),
            e("sound-ctrl-c", "https://x.io/b.mp3"),
            e("sound-enter", "/System/Library/Sounds/Tink.aiff"),
        ]),
        [
            "/System/Library/Sounds/Tink.aiff".to_string(),
            "https://x.io/b.mp3".to_string(),
            String::new()
        ]
    );
    assert_eq!(
        sound_links_from_entries(&[e("sound-enter", "~/a.wav"), e("sound-enter", "")]),
        [String::new(), String::new(), String::new()]
    );
    // M11x: the banner's link is the third.
    assert_eq!(
        sound_links_from_entries(&[e("sound-banner", "~/c.wav")])[2],
        "~/c.wav"
    );
}

fn s(value: &str) -> Entry {
    Entry {
        key: "scripting".into(),
        value: value.into(),
    }
}

#[test]
fn scripting_setting_defaults_on_and_warns_on_junk() {
    assert_eq!(scripting_from_entries(&[]), (true, vec![]));
    assert_eq!(scripting_from_entries(&[s(" OFF ")]), (false, vec![]));
    let (on, warnings) = scripting_from_entries(&[s("off"), s("maybe")]);
    assert!(!on); // the bad value leaves the previous one in place
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("maybe"));
    assert_eq!(scripting_from_entries(&[s("off"), s("")]), (true, vec![]));
}

fn p(value: &str) -> Entry {
    Entry {
        key: "persistent-sessions".into(),
        value: value.into(),
    }
}

#[test]
fn persistent_setting_defaults_off_and_warns_on_junk() {
    assert_eq!(persistent_from_entries(&[]), (false, vec![]));
    assert_eq!(persistent_from_entries(&[p(" ON ")]), (true, vec![]));
    assert_eq!(
        persistent_from_entries(&[p("on"), p("off")]),
        (false, vec![])
    );
    let (on, warnings) = persistent_from_entries(&[p("on"), p("yes")]);
    assert!(on); // the bad value leaves the previous one in place
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("yes") && warnings[0].contains("persistent-sessions"));
    assert_eq!(persistent_from_entries(&[p("on"), p("")]), (false, vec![]));
    // Other keys are ignored.
    assert_eq!(persistent_from_entries(&[s("on")]), (false, vec![]));
}

fn a(value: &str) -> Entry {
    Entry {
        key: "animations".into(),
        value: value.into(),
    }
}

#[test]
fn animations_setting_parses() {
    assert_eq!(animations_from_entries(&[]), (true, vec![]));
    assert_eq!(animations_from_entries(&[a(" OFF ")]), (false, vec![]));
    assert_eq!(
        animations_from_entries(&[a("off"), a("On")]),
        (true, vec![])
    );
    let (on, warnings) = animations_from_entries(&[a("off"), a("sometimes")]);
    assert!(!on); // the bad value leaves the previous one in place
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("sometimes") && warnings[0].contains("animations"));
    // An empty value resets to the default (on).
    assert_eq!(animations_from_entries(&[a("off"), a("")]), (true, vec![]));
    // Other keys are ignored.
    assert_eq!(animations_from_entries(&[s("off")]), (true, vec![]));
}

fn entry(key: &str, value: &str) -> Entry {
    Entry {
        key: key.into(),
        value: value.into(),
    }
}

/// Festive snow (a chore after M11ba): on unless turned off.
#[test]
fn festive_reads() {
    let festive = |v: &str| festive_from_entries(&[entry("festive", v)]);
    assert_eq!(festive_from_entries(&[]), (true, vec![]));
    assert_eq!(festive("off"), (false, vec![]));
    assert_eq!(festive("on"), (true, vec![]));
    let (on, warnings) = festive("maybe");
    assert!(on);
    assert_eq!(
        warnings,
        vec!["festive \"maybe\": expected on or off".to_string()]
    );
}

/// M11v part 3.
#[test]
fn status_bar_setting_defaults_on_and_warns_on_junk() {
    let bar = |v: &str| entry("status-bar", v);
    assert_eq!(status_bar_from_entries(&[]), (true, vec![]));
    assert_eq!(status_bar_from_entries(&[bar("off")]), (false, vec![]));
    let (on, warnings) = status_bar_from_entries(&[bar("hide")]);
    assert!(on);
    assert_eq!(
        warnings,
        vec!["status-bar \"hide\": expected on or off".to_string()]
    );
}

/// Prompt suggestions (a chore after M11ar): on unless turned off.
/// The temp-files chore: closed tabs' temp files go after 7 days unless set otherwise.
#[test]
fn agent_sessions_keep_reads_and_defaults() {
    use crate::agent_sessions::Keep;
    let keep = |v: &str| sessions_keep_from_entries(&[entry("agent-sessions-keep", v)]);
    assert_eq!(sessions_keep_from_entries(&[]), (Keep::Off, vec![]));
    assert_eq!(keep("30d").0, Keep::Day30);
    assert_eq!(keep("90d").0, Keep::Day90);
    assert_eq!(
        keep("7d"),
        (
            Keep::Off,
            vec!["agent-sessions-keep \"7d\": expected off, 30d or 90d".to_string()]
        )
    );
}

#[test]
fn temp_files_keep_reads_and_defaults() {
    use crate::temp_files::Keep;
    let keep = |v: &str| temp_keep_from_entries(&[entry("temp-files-keep", v)]);
    assert_eq!(temp_keep_from_entries(&[]), (Keep::Day7, vec![]));
    assert_eq!(keep("off").0, Keep::Off);
    assert_eq!(keep("1d").0, Keep::Day1);
    assert_eq!(keep("30d").0, Keep::Day30);
    assert_eq!(
        keep("2d"),
        (
            Keep::Day7,
            vec!["temp-files-keep \"2d\": expected off, 1d, 7d or 30d".to_string()]
        )
    );
}

#[test]
fn open_links_in_defaults_to_a_split_and_reads_its_three_values() {
    let links = |v: &str| open_links_from_entries(&[entry("open-links-in", v)]);
    assert_eq!(open_links_from_entries(&[]), (OpenLinksIn::Split, vec![]));
    assert_eq!(links("split").0, OpenLinksIn::Split);
    assert_eq!(links("Tab").0, OpenLinksIn::ThisPane);
    assert_eq!(links("browser").0, OpenLinksIn::Browser);
    assert_eq!(
        links("window"),
        (
            OpenLinksIn::Split,
            vec!["open-links-in \"window\": expected split, tab or browser".to_string()]
        )
    );
    assert_eq!(
        OpenLinksIn::ALL.map(OpenLinksIn::label),
        ["Split on the right", "Tab in this pane", "Default browser"]
    );
}

#[test]
fn agent_suggestions_setting_defaults_on() {
    let sug = |v: &str| entry("agent-suggestions", v);
    assert_eq!(agent_suggestions_from_entries(&[]), (true, vec![]));
    assert_eq!(
        agent_suggestions_from_entries(&[sug("off")]),
        (false, vec![])
    );
    assert_eq!(agent_suggestions_from_entries(&[sug("on")]), (true, vec![]));
}

#[test]
fn browser_address_bar_setting_defaults_on_and_warns_on_junk() {
    let bar = |v: &str| entry("browser-address-bar", v);
    assert_eq!(browser_address_bar_from_entries(&[]), (true, vec![]));
    assert_eq!(
        browser_address_bar_from_entries(&[bar(" OFF ")]),
        (false, vec![])
    );
    assert_eq!(
        browser_address_bar_from_entries(&[bar("off"), bar("On")]),
        (true, vec![])
    );
    let (on, warnings) = browser_address_bar_from_entries(&[bar("off"), bar("hidden")]);
    assert!(!on); // the bad value leaves the previous one in place
    assert_eq!(
        warnings,
        vec!["browser-address-bar \"hidden\": expected on or off".to_string()]
    );
    // An empty value resets to the default (on).
    assert_eq!(
        browser_address_bar_from_entries(&[bar("off"), bar("")]),
        (true, vec![])
    );
    // Other keys are ignored.
    assert_eq!(
        browser_address_bar_from_entries(&[entry("browser-keep-data", "off")]),
        (true, vec![])
    );
}

#[test]
fn browser_keep_data_setting_defaults_off_and_warns_on_junk() {
    let keep = |v: &str| entry("browser-keep-data", v);
    assert_eq!(browser_keep_data_from_entries(&[]), (false, vec![]));
    assert_eq!(
        browser_keep_data_from_entries(&[keep(" ON ")]),
        (true, vec![])
    );
    assert_eq!(
        browser_keep_data_from_entries(&[keep("on"), keep("Off")]),
        (false, vec![])
    );
    let (on, warnings) = browser_keep_data_from_entries(&[keep("on"), keep("forever")]);
    assert!(on); // the bad value leaves the previous one in place
    assert_eq!(
        warnings,
        vec!["browser-keep-data \"forever\": expected on or off".to_string()]
    );
    // An empty value resets to the default (off).
    assert_eq!(
        browser_keep_data_from_entries(&[keep("on"), keep("")]),
        (false, vec![])
    );
    // Other keys are ignored.
    assert_eq!(
        browser_keep_data_from_entries(&[entry("browser-address-bar", "on")]),
        (false, vec![])
    );
}

#[test]
fn check_updates_setting_defaults_on_and_warns_on_junk() {
    let check = |v: &str| entry("check-updates", v);
    assert_eq!(check_updates_from_entries(&[]), (true, vec![]));
    assert_eq!(check_updates_from_entries(&[check("off")]), (false, vec![]));
    let (on, warnings) = check_updates_from_entries(&[check("daily")]);
    assert!(on); // the bad value leaves the default in place
    assert_eq!(
        warnings,
        vec!["check-updates \"daily\": expected on or off".to_string()]
    );
    // An empty value resets to the default (on).
    assert_eq!(
        check_updates_from_entries(&[check("off"), check("")]),
        (true, vec![])
    );
    // Other keys are ignored.
    assert_eq!(
        check_updates_from_entries(&[entry("animations", "off")]),
        (true, vec![])
    );
}

#[test]
fn cursor_settings_default_to_a_breathing_gliding_bar_in_the_status_colour() {
    assert_eq!(
        cursor_style_from_entries(&[]),
        (CursorShapeSetting::Bar, vec![])
    );
    assert_eq!(cursor_glide_from_entries(&[]), (true, vec![]));
    assert_eq!(cursor_glow_from_entries(&[]), (true, vec![]));
    assert_eq!(cursor_color_from_entries(&[]), (true, vec![]));
    assert_eq!(cursor_fun_from_entries(&[]), (CursorFun::Off, vec![]));
}

#[test]
fn cursor_settings_read_each_value() {
    let style = |v: &str| cursor_style_from_entries(&[entry("cursor-style", v)]).0;
    assert_eq!(style("bar"), CursorShapeSetting::Bar);
    assert_eq!(style("underline"), CursorShapeSetting::Underline);
    assert_eq!(style(" Hollow "), CursorShapeSetting::Hollow);
    assert_eq!(style("BLOCK"), CursorShapeSetting::Block);
    assert_eq!(
        cursor_glide_from_entries(&[entry("cursor-glide", "off")]),
        (false, vec![])
    );
    assert_eq!(
        cursor_glow_from_entries(&[entry("cursor-glow", "off")]),
        (false, vec![])
    );
    assert_eq!(
        cursor_color_from_entries(&[entry("cursor-color", "theme")]),
        (false, vec![])
    );
    assert_eq!(
        cursor_color_from_entries(&[
            entry("cursor-color", "theme"),
            entry("cursor-color", "status")
        ]),
        (true, vec![])
    );
    let fun = |v: &str| cursor_fun_from_entries(&[entry("cursor-fun", v)]).0;
    assert_eq!(fun("off"), CursorFun::Off);
    assert_eq!(fun("trail"), CursorFun::Trail);
    assert_eq!(fun("Sparks"), CursorFun::Sparks);
    // An empty value resets to the default; the last valid line wins.
    assert_eq!(
        cursor_style_from_entries(&[entry("cursor-style", "block"), entry("cursor-style", "")]),
        (CursorShapeSetting::Bar, vec![])
    );
    // Other keys are ignored.
    assert_eq!(
        cursor_fun_from_entries(&[entry("cursor-style", "trail")]),
        (CursorFun::Off, vec![])
    );
}

#[test]
fn cursor_settings_warn_on_junk_and_keep_the_previous_value() {
    assert_eq!(
        cursor_style_from_entries(&[entry("cursor-style", "beam")]),
        (
            CursorShapeSetting::Bar,
            vec!["cursor-style \"beam\": expected bar, underline, hollow or block".to_string()]
        )
    );
    assert_eq!(
        cursor_style_from_entries(&[entry("cursor-style", "block"), entry("cursor-style", "x")]).0,
        CursorShapeSetting::Block
    );
    assert_eq!(
        cursor_glide_from_entries(&[entry("cursor-glide", "fast")]),
        (
            true,
            vec!["cursor-glide \"fast\": expected on or off".to_string()]
        )
    );
    assert_eq!(
        cursor_glow_from_entries(&[entry("cursor-glow", "dim")]),
        (
            true,
            vec!["cursor-glow \"dim\": expected on or off".to_string()]
        )
    );
    assert_eq!(
        cursor_color_from_entries(&[entry("cursor-color", "red")]),
        (
            true,
            vec!["cursor-color \"red\": expected status or theme".to_string()]
        )
    );
    assert_eq!(
        cursor_fun_from_entries(&[entry("cursor-fun", "confetti")]),
        (
            CursorFun::Off,
            vec!["cursor-fun \"confetti\": expected off, trail or sparks".to_string()]
        )
    );
}

#[test]
fn cursor_choices_name_their_settings_values() {
    assert_eq!(
        CursorShapeSetting::ALL.map(CursorShapeSetting::value),
        ["bar", "underline", "hollow", "block"]
    );
    assert_eq!(
        CursorShapeSetting::ALL.map(CursorShapeSetting::label),
        ["Bar", "Underline", "Hollow", "Block"]
    );
    assert_eq!(
        CursorFun::ALL.map(CursorFun::value),
        ["off", "trail", "sparks"]
    );
    assert_eq!(
        CursorFun::ALL.map(CursorFun::label),
        ["Off", "Trail", "Sparks"]
    );
    assert_eq!(CursorShapeSetting::default(), CursorShapeSetting::Bar);
    assert_eq!(CursorFun::default(), CursorFun::Off);
}

/// M11x part 2: `file-wrap`, off by default.
#[test]
fn file_wrap_setting() {
    assert_eq!(file_wrap_from_entries(&[]), (false, vec![]));
    assert_eq!(
        file_wrap_from_entries(&[entry("file-wrap", "on")]),
        (true, vec![])
    );
    assert_eq!(
        file_wrap_from_entries(&[entry("file-wrap", "on"), entry("file-wrap", "off")]),
        (false, vec![])
    );
}

/// M11ab: `shell-cards = on | off`, on by default.
#[test]
fn shell_cards_setting() {
    assert_eq!(shell_cards_from_entries(&[]), (true, vec![]));
    assert_eq!(
        shell_cards_from_entries(&[entry("shell-cards", "off")]),
        (false, vec![])
    );
    assert_eq!(
        shell_cards_from_entries(&[entry("shell-cards", "maybe")]),
        (
            true,
            vec!["shell-cards \"maybe\": expected on or off".to_string()]
        )
    );
}

#[test]
fn command_blocks_setting() {
    assert_eq!(command_blocks_from_entries(&[]), (true, vec![]));
    assert_eq!(
        command_blocks_from_entries(&[entry("command-blocks", "off")]),
        (false, vec![])
    );
    assert_eq!(
        command_blocks_from_entries(&[entry("command-blocks", "maybe")]),
        (
            true,
            vec!["command-blocks \"maybe\": expected on or off".to_string()]
        )
    );
}

/// M11bg: `usage-ping`, on by default; only `off` turns it off.
#[test]
fn usage_ping_is_on_by_default() {
    let ping = |v: &str| entry("usage-ping", v);
    assert_eq!(usage_ping_from_entries(&[]), (true, vec![]));
    assert_eq!(usage_ping_from_entries(&[ping("off")]), (false, vec![]));
    let (on, warnings) = usage_ping_from_entries(&[ping("sometimes")]);
    assert!(on);
    assert_eq!(
        warnings,
        vec!["usage-ping \"sometimes\": expected on or off".to_string()]
    );
}

/// With no settings, the kit's settings are the kit's defaults (a kit default and the file's must
/// not drift apart).
#[test]
fn no_settings_give_the_kits_defaults() {
    let kit = fuxx_ui::KitPrefs::default();
    assert_eq!(festive_from_entries(&[]).0, kit.festive.0);
    assert_eq!(cursor_style_from_entries(&[]).0, kit.cursor.shape);
    assert_eq!(cursor_glow_from_entries(&[]).0, kit.cursor.glow);
}
