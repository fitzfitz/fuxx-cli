//! What every settings key reads as and warns about, recorded before Arch 3d split the settings by feature
//! (`tests/recorded/settings.txt`): no line, a good one, an empty one, a wrong one, and a wrong or empty one after a
//! good one. The file never changes with the code; a new setting adds its lines.

use fuxx_base::config::{Entry, parse};
use fuxx_ui::components::cursor_prefs::CursorPrefs;
use fuxx_ui::components::festive::Festive;
use fuxx_ui::platform::reduce_motion::Motion;
use fuxx_ui::platform::sounds::SoundPrefs;
use fuxx_ui::settings::Setting;

use super::app_settings;
use crate::agent_settings::{AgentSettings, PresetSettings};
use crate::file_tab::FileSettings;
use crate::plugins::PluginSettings;
use crate::scripting_state::ScriptingSettings;
use crate::session_settings::SessionSettings;
use crate::temp_files::TempFilesSettings;
use crate::update_settings::UpdateSettings;
use crate::usage_ping::UsagePingSettings;
use crate::window_settings::WindowSettings;
use fuxx_browser_ui::settings::BrowserSettings;
use fuxx_terminal_ui::settings::TerminalSettings;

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

/// Every setting's name and value, and the warnings, as `entries` read through the app's list.
fn read(entries: &[Entry]) -> (Vec<(&'static str, String)>, Vec<String>) {
    fn of<S: Setting>(entries: &[Entry]) -> S {
        S::from_entries(entries).0
    }
    let presets: PresetSettings = of(entries);
    let session: SessionSettings = of(entries);
    let browser: BrowserSettings = of(entries);
    let window: WindowSettings = of(entries);
    let agent: AgentSettings = of(entries);
    let cursor: CursorPrefs = of(entries);
    let terminal: TerminalSettings = of(entries);
    let sounds: SoundPrefs = of(entries);
    let mut values: Vec<(&'static str, String)> = vec![];
    macro_rules! says {
        ($($name:literal: $value:expr),* $(,)?) => {
            $(values.push(($name, format!("{:?}", $value)));)*
        };
    }
    says! {
        "presets": presets.presets,
        "added": fuxx_agent::presets::custom_agents(entries).0,
        "restore": session.restore,
        "scripting": of::<ScriptingSettings>(entries).on,
        "persistent": session.persistent,
        "address_bar": browser.address_bar,
        "status_bar": window.status_bar,
        "sweep": agent.sweep,
        "suggestions": agent.suggestions,
        "protocol": agent.protocol,
        "keep_data": browser.keep_data,
        "agent_updates": agent.updates,
        "check_updates": of::<UpdateSettings>(entries).check,
        "usage_ping": of::<UsagePingSettings>(entries).on,
        "glide": cursor.glide,
        "confirm_close": window.confirm_close,
        "follows_status": cursor.follows_status,
        "fun": cursor.fun,
        "open_links_in": browser.open_links_in,
        "temp_keep": of::<TempFilesSettings>(entries).keep,
        "sessions_keep": agent.sessions_keep,
        "command_blocks": terminal.command_blocks,
        "shell_cards": terminal.shell_cards,
        "wrap": of::<FileSettings>(entries).wrap,
        "plugin_values": of::<PluginSettings>(entries).values,
        "festive": of::<Festive>(entries).0,
        "shape": cursor.shape,
        "glow": cursor.glow,
        "animations": of::<Motion>(entries).animations,
        "sounds_on": sounds.on,
        "sounds": sounds.links,
    }
    let mut warnings = app_settings().read(entries).warnings().to_vec();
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
    let recorded = std::fs::read_to_string(path).unwrap();
    for (now, recorded) in now.lines().zip(recorded.lines()) {
        assert_eq!(now, recorded);
    }
    assert_eq!(now.lines().count(), recorded.lines().count());
}
