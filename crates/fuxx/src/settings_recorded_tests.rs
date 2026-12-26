//! What every settings key reads as and warns about, recorded before Arch 3d split the settings by feature
//! (`tests/recorded/settings.txt`): no line, a good one, an empty one, a wrong one, and a wrong or empty one after a
//! good one. The file never changes with the code; a new setting adds its lines.

use fuxx_base::config::{Entry, parse};

/// Each key with a good value and a wrong one (or what stands in for one).
const KEYS: &[(&str, &str, &str)] = &[
    ("agent-preset", "aider: aider --model x", "nonsense"),
    ("custom-agent", "mine: my-agent serve", "nonsense"),
    ("session-restore", "layout", "sometimes"),
    ("scripting", "off", "maybe"),
    ("persistent-sessions", "on", "maybe"),
    ("browser-address-bar", "off", "maybe"),
    ("status-bar", "off", "maybe"),
    ("agent-sweep", "off", "maybe"),
    ("agent-suggestions", "off", "maybe"),
    ("agent-protocol", "native", "smoke"),
    ("agent-protocol.claude", "acp", "smoke"),
    ("browser-keep-data", "on", "maybe"),
    ("agent-updates", "off", "maybe"),
    ("check-updates", "off", "maybe"),
    ("usage-ping", "off", "maybe"),
    ("cursor-glide", "off", "maybe"),
    ("confirm-close", "off", "maybe"),
    ("cursor-color", "theme", "red"),
    ("cursor-fun", "trail", "confetti"),
    ("open-links-in", "tab", "window"),
    ("temp-files-keep", "1d", "2d"),
    ("agent-sessions-keep", "30d", "7d"),
    ("command-blocks", "off", "maybe"),
    ("shell-cards", "off", "maybe"),
    ("file-wrap", "on", "maybe"),
    ("plugin.sunset.warmth", "3", "x"),
    ("animations", "off", "maybe"),
    ("festive", "off", "maybe"),
    ("cursor-style", "block", "beam"),
    ("cursor-glow", "off", "maybe"),
    ("sound-enter", "~/a.wav", "x"),
    ("sound-ctrl-c", "~/a.wav", "x"),
    ("sound-banner", "~/a.wav", "x"),
    ("sound-enter-on", "off", "maybe"),
    ("sound-ctrl-c-on", "off", "maybe"),
    ("sound-banner-on", "off", "maybe"),
];

/// Every setting's name and value, and the warnings, as `entries` read.
fn read(entries: &[Entry]) -> (Vec<(&'static str, String)>, Vec<String>) {
    use super::*;
    use fuxx_ui::components::cursor_prefs::CursorPrefs;
    use fuxx_ui::components::festive::Festive;
    use fuxx_ui::platform::{reduce_motion::Motion, sounds::SoundPrefs};
    use fuxx_ui::settings::Setting;
    let mut values = Vec::new();
    let mut warnings = Vec::new();
    macro_rules! read {
        ($name:literal, $read:expr) => {{
            let (value, warned) = $read;
            warnings.extend(warned);
            values.push(($name, format!("{value:?}")));
        }};
    }
    let (cursor, warned) = CursorPrefs::from_entries(entries);
    warnings.extend(warned);
    read!("presets", presets::from_entries(entries));
    values.push(("added", format!("{:?}", presets::custom_agents(entries).0)));
    read!("restore", RestoreMode::from_entries(entries));
    read!("scripting", scripting_from_entries(entries));
    read!("persistent", persistent_from_entries(entries));
    read!("address_bar", browser_address_bar_from_entries(entries));
    read!("status_bar", status_bar_from_entries(entries));
    read!("sweep", agent_sweep_from_entries(entries));
    read!("suggestions", agent_suggestions_from_entries(entries));
    read!(
        "protocol",
        fuxx_agent::providers::protocol::from_entries(entries)
    );
    read!("keep_data", browser_keep_data_from_entries(entries));
    read!("agent_updates", agent_updates_from_entries(entries));
    read!("check_updates", check_updates_from_entries(entries));
    read!("usage_ping", usage_ping_from_entries(entries));
    values.push(("glide", format!("{:?}", cursor.glide)));
    read!("confirm_close", confirm_close_from_entries(entries));
    values.push(("follows_status", format!("{:?}", cursor.follows_status)));
    values.push(("fun", format!("{:?}", cursor.fun)));
    read!("open_links_in", open_links_from_entries(entries));
    read!("temp_keep", temp_keep_from_entries(entries));
    read!("sessions_keep", sessions_keep_from_entries(entries));
    read!("command_blocks", command_blocks_from_entries(entries));
    read!("shell_cards", shell_cards_from_entries(entries));
    read!("wrap", file_wrap_from_entries(entries));
    values.push((
        "plugin_values",
        format!("{:?}", fuxx_plugins::settings::plugin_values(entries)),
    ));
    read!("festive", {
        let (f, w) = Festive::from_entries(entries);
        (f.0, w)
    });
    values.push(("shape", format!("{:?}", cursor.shape)));
    values.push(("glow", format!("{:?}", cursor.glow)));
    read!("animations", {
        let (m, w) = Motion::from_entries(entries);
        (m.animations, w)
    });
    let (sounds, warned) = SoundPrefs::from_entries(entries);
    warnings.extend(warned);
    values.push(("sounds_on", format!("{:?}", sounds.on)));
    values.push(("sounds", format!("{:?}", sounds.links)));
    warnings.sort();
    (values, warnings)
}

fn recording() -> String {
    let (defaults, none) = read(&[]);
    let mut out = String::from("no line\n");
    for (name, value) in &defaults {
        out += &format!("  {name} = {value}\n");
    }
    out += &format!("  warnings {none:?}\n");
    for &(key, good, bad) in KEYS {
        for values in [
            vec![good],
            vec![""],
            vec![bad],
            vec![good, bad],
            vec![good, ""],
        ] {
            let text: String = values.iter().map(|v| format!("{key} = {v}\n")).collect();
            out += &format!("{}\n", text.trim_end().replace('\n', "; "));
            let (got, warnings) = read(&parse(&text));
            for ((name, value), (_, default)) in got.iter().zip(&defaults) {
                if value != default {
                    out += &format!("  {name} = {value}\n");
                }
            }
            for warning in warnings {
                out += &format!("  ! {warning}\n");
            }
        }
    }
    out
}

#[test]
fn settings_read_as_recorded() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/recorded/settings.txt"
    );
    let now = recording();
    if std::env::var_os("RECORD_SETTINGS").is_some() {
        std::fs::write(path, &now).unwrap();
    }
    let recorded = std::fs::read_to_string(path).unwrap();
    for (now, recorded) in now.lines().zip(recorded.lines()) {
        assert_eq!(now, recorded);
    }
    assert_eq!(now.lines().count(), recorded.lines().count());
}
