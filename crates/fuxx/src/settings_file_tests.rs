use std::collections::HashSet;

use super::*;
use crate::agent_settings::PresetSettings;

/// Each settings key belongs to one feature: two readers would warn twice, and could disagree.
#[test]
fn every_key_is_read_once() {
    let keys = app_settings().keys();
    let mut seen = HashSet::new();
    for key in &keys {
        assert!(seen.insert(*key), "{key} is read twice");
    }
    let mut keys = keys;
    keys.sort_unstable();
    assert_eq!(
        keys.join(" "),
        "agent-preset agent-protocol agent-protocol. agent-sessions-keep agent-suggestions agent-sweep agent-updates \
         animations browser-address-bar browser-keep-data check-updates command-blocks confirm-close cursor-color \
         cursor-fun cursor-glide cursor-glow cursor-style custom-agent festive file-wrap open-links-in \
         persistent-sessions scripting session-restore shell-cards sound-banner sound-banner-on sound-ctrl-c \
         sound-ctrl-c-on sound-enter sound-enter-on status-bar temp-files-keep usage-ping"
    );
}

#[test]
fn a_setting_is_written_to_a_new_file() {
    let dir = fuxx_base::test_temp::dir("fuxx-settings-file");
    let path = dir.join("fuxx").join("config");
    write_setting(&path, "status-bar", &["off".to_string()]).unwrap();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "status-bar = off\n"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A file that can't be read is left alone: writing it would keep only the one setting.
#[test]
fn an_unreadable_file_is_not_replaced() {
    let dir = fuxx_base::test_temp::dir("fuxx-settings-unread");
    let path = dir.join("config");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, [0xff, 0xfe, b'x']).unwrap();
    assert!(write_setting(&path, "status-bar", &[]).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), [0xff, 0xfe, b'x']);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Your added agents are known to the agents' own code once the settings are in use, not when they are only read.
#[test]
fn added_agents_are_told_once_set() {
    let entries = config::parse("custom-agent = settings-mine: my-agent serve\n");
    let known = || fuxx_agent::providers::by_name("settings-mine").is_some();
    let read = SettingsList::new().with::<PresetSettings>().read(&entries);
    assert_eq!(read.warnings(), Vec::<String>::new());
    assert!(!known(), "only read");
    let cx = gpui::TestAppContext::single();
    cx.update(|cx| {
        read.install(cx);
        assert!(known());
        let presets = &cx.global::<PresetSettings>().presets;
        assert!(presets.iter().any(|p| p.name == "settings-mine"));
    });
}
