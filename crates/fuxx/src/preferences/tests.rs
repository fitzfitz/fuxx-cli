use super::choices::FontStep;
use super::own_rows::write_font_step;
use super::pages::{ANIMATIONS_NOTE, KEEP_NOTE, OnOff};
use super::preview::{preview_text, preview_text_for};
use super::rows::switch_enabled;
use super::*;
use crate::settings_file::write_setting;
use fuxx_term::grid;
use fuxx_term::term_dims::TermDims;

/// The icons chore (2026-12-04): an outline icon before each section's name.
#[test]
fn each_section_has_its_icon() {
    use fuxx_ui::icons::Icon;
    let icons = Section::ALL.map(Section::icon);
    assert_eq!(
        icons,
        [
            Icon::Gear,
            Icon::Bot,
            Icon::Palette,
            Icon::Layers,
            Icon::HardDrive,
            Icon::Globe,
            Icon::Volume,
            Icon::Link,
            Icon::Puzzle
        ]
    );
}

/// Review fix: closing the panel keeps what was typed in a sound field (not yet saved):
/// the fields whose text, trimmed, differs from the saved link.
#[test]
fn closing_keeps_typed_links() {
    let texts = [
        "~/a.wav ".to_string(),
        String::new(),
        "https://x.io/c.wav".into(),
    ];
    let saved = ["~/a.wav".to_string(), String::new(), String::new()];
    assert_eq!(unsaved_fields(&texts, &saved), [2]);
    assert!(unsaved_fields(&saved, &saved).is_empty());
}

/// M11x: 880 × 580 pt, or the window less 24 pt each side; never below nothing.
#[test]
fn the_panel_fits_the_window() {
    assert_eq!(panel_size(1400.0, 900.0), (880.0, 580.0));
    assert_eq!(panel_size(700.0, 500.0), (652.0, 452.0));
    assert_eq!(panel_size(30.0, 20.0), (0.0, 0.0));
}

/// M11x: Esc in a text field is the field's (it puts back what was saved); elsewhere it
/// closes the panel.
#[test]
fn escape_in_a_field_keeps_the_panel() {
    assert!(!dismiss_on_escape(true));
    assert!(dismiss_on_escape(false));
}

#[test]
fn palette_settings_cover_every_control() {
    let all = palette_settings();
    // 29 since the one Agents choice replaced M11av's two "over ACP" switches (28 since "Ask before closing a tab", the
    // 2026-11-24 chores; 27 since "Open links in", 26 since prompt suggestions, 25 since the
    // agent box sweep, 24 since M11ab's "Commands as cards").
    // 32 since the temp-files chore's two rows; 34 since M11az's sessions and their days; 35 since Festive; 37 since M11bg's usage ping and "What's sent"; 38 since M11bh's Remote; 39 since M11be's Storage; 41 since M11bk's agent updates.
    assert_eq!(all.len(), 41);
    let mut names: Vec<&str> = all.iter().map(|s| s.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 41, "names unique");
    let order = |s: Section| Section::ALL.iter().position(|&x| x == s);
    assert!(
        all.windows(2)
            .all(|w| order(w[0].section) <= order(w[1].section))
    );
    let glow = all
        .iter()
        .find(|s| s.name == "Cursor breathing glow")
        .expect("glow listed");
    assert_eq!(glow.section, Section::Appearance);
    assert!(glow.keywords.contains(&"cursor-glow"));
    assert!(all.iter().all(|s| s.name != "Cursor"));
    assert_eq!(all[0].name, "Animations");
    assert_eq!(all[1].name, "Ask before closing a tab");
    assert_eq!(all[2].name, "Status Bar");
    assert_eq!(all[3].name, "Tips card");
    assert_eq!(all[4].name, "Check for updates");
    // The agent rows are the Agents section's since 2026-12-05 (the agent settings chore).
    let agents = [
        "Agents",
        "Prompt suggestions",
        "Agent box sweep",
        "Update agents automatically",
        "Agent versions",
        "Agent accounts",
        "Sessions fuxx started",
        "Delete fuxx's sessions after",
    ];
    assert_eq!(all[5].name, "Send a daily usage ping");
    assert_eq!(all[6].name, "What the usage ping sends");
    // The temp files' two rows are Storage's now (M11be), after Sessions.
    let temp = all
        .iter()
        .position(|s| s.name == "Temp files")
        .expect("listed");
    assert_eq!(all[temp].section, Section::Storage);
    assert_eq!(all[temp + 1].name, "Delete closed tabs' files after");
    assert_eq!(all[temp + 2].name, "On this Mac");
    for (i, name) in agents.iter().enumerate() {
        assert_eq!(
            (all[7 + i].name, all[7 + i].section),
            (*name, Section::Agents)
        );
    }
    // Their settings-file keys stay, so saved values carry over.
    assert_eq!(OnOff::AgentSweep.key(), "agent-sweep");
    assert_eq!(OnOff::AgentSuggestions.key(), "agent-suggestions");
    assert_eq!(OnOff::Festive.key(), "festive");
    let festive = all
        .iter()
        .find(|s| s.name == "Festive")
        .expect("Festive listed");
    assert_eq!(festive.section, Section::Appearance);
    assert!(festive.keywords.contains(&"snow"));
    // (Six later than before M11ab: "Commands as cards", the sweep, the suggestions, "Open
    // links in", "Ask before closing a tab" and the Agents choice come before it; two more
    // since the temp-files chore; one more since Festive; two more since M11bg's usage ping; one
    // more since M11be's Storage; two more since M11bk's agent updates.)
    assert_eq!(all[34].name, "Keep history and data");
    for section in Section::ALL {
        for control in section.controls() {
            if let Control::Switch(switch) = control {
                assert!(
                    all.iter()
                        .any(|s| s.keywords.first() == Some(&switch.key())),
                    "{switch:?}"
                );
            }
        }
    }
}

/// `text` without its escape sequences (CSI `ESC [ ... letter`), as it shows on screen.
fn visible(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            // Skip '[' and the parameters, up to and including the final letter.
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// M11x: the preview is wide and short across the page: the agent's box beside the text,
/// so nothing scrolls away; tall enough, or too narrow, it stays under the text.
#[test]
fn a_wide_short_preview_puts_the_box_beside_the_text() {
    let lines: Vec<String> = preview_text_for(100, 10)
        .split("\r\n")
        .map(visible)
        .collect();
    assert_eq!(lines.len(), 8, "{lines:?}");
    assert!(lines[0].starts_with("~/api $ ls"), "{lines:?}");
    assert!(
        lines[0].contains('\u{256d}'),
        "the box's top beside the first line"
    );
    assert!(lines.iter().any(|l| l.contains("git diff")));
    assert!(lines.iter().any(|l| l.contains("Do you want")));
    assert!(lines.iter().all(|l| l.chars().count() <= 100));
    assert_eq!(preview_text_for(100, 16), preview_text(100));
    assert_eq!(preview_text_for(40, 10), preview_text(40));
}

#[test]
fn preview_text_fits_its_width() {
    for cols in [80, 40, 30, 28, 24, 20, 16, 15] {
        let text = visible(&preview_text(cols));
        let lines: Vec<&str> = text.split("\r\n").collect();
        for line in &lines {
            assert!(
                line.chars().count() <= cols,
                "{cols} columns: {line:?} is too wide"
            );
        }
        // The agent's box is whole: one top and one bottom edge, every line between them
        // closed on both sides, all as wide as each other.
        let top = lines.iter().position(|l| l.starts_with('╭'));
        let bottom = lines.iter().position(|l| l.starts_with('╰'));
        let (Some(top), Some(bottom)) = (top, bottom) else {
            panic!("{cols} columns: no box in {lines:#?}");
        };
        let width = lines[top].chars().count();
        assert!(
            lines[top].ends_with('╮') && lines[bottom].ends_with('╯'),
            "{cols}"
        );
        for line in &lines[top + 1..bottom] {
            assert!(
                line.starts_with('│') && line.ends_with('│'),
                "{cols}: {line:?}"
            );
            assert_eq!(line.chars().count(), width, "{cols}: {line:?}");
        }
        // The question is all there, however it wraps.
        let inside: Vec<&str> = lines[top + 1..bottom]
            .iter()
            .map(|l| l.trim_matches('│').trim())
            .collect();
        assert!(
            inside
                .join(" ")
                .contains("Do you want to make this edit to auth.rs?"),
            "{cols}: {inside:?}"
        );
        // The ligature samples are never cut.
        for sample in ["a == b", "a != b", "&& n >= 8"] {
            assert!(text.contains(sample), "{cols}: {sample:?} is missing");
        }
    }
    // Too narrow for the box: no box, still a prompt.
    for cols in [14, 8, 2] {
        let text = visible(&preview_text(cols));
        assert!(
            !text.contains('╭') && !text.contains('│'),
            "{cols}: {text:?}"
        );
        assert!(text.contains("$ claude"), "{cols}");
    }
    // Wide enough, the box is as wide as before (26 inside), not the whole screen.
    let wide = visible(&preview_text(80));
    let top = wide.split("\r\n").find(|l| l.starts_with('╭')).unwrap();
    assert_eq!(top.chars().count(), 28);
}

#[test]
fn preview_screen_is_built_once_per_theme_and_size() {
    let cache = PreviewScreen::default();
    let builds = std::cell::Cell::new(0);
    let dims = TermDims { cols: 30, rows: 16 };
    let theme = Theme::default();
    let get = |theme: &Theme, dims: TermDims| {
        cache.get(theme, dims, || {
            builds.set(builds.get() + 1);
            grid::fixed_screen(&preview_text(dims.cols), dims, &theme.term_colors())
        })
    };
    let first = get(&theme, dims);
    let again = get(&theme, dims);
    assert_eq!(
        builds.get(),
        1,
        "a redraw with nothing changed rebuilt the screen"
    );
    assert_eq!(first.lines, again.lines);
    // A new size (font, size or window) or a new theme builds it again.
    get(&theme, TermDims { cols: 24, rows: 13 });
    assert_eq!(builds.get(), 2);
    let mut other = theme;
    other.background = other.foreground;
    get(&other, TermDims { cols: 24, rows: 13 });
    assert_eq!(builds.get(), 3);
}

/// M11x: each page's words, groups and rows, word for word from note 75.
#[test]
fn pages_follow_note_75() {
    use Control::*;
    let page = |section: Section| {
        (
            section.lede(),
            section
                .groups()
                .iter()
                .map(|g| {
                    (
                        g.title,
                        g.rows
                            .iter()
                            .map(|&c| (c.label(), c.explanation()))
                            .collect::<Vec<_>>(),
                    )
                })
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(
        page(Section::General),
        (
            "How fuxx looks around your terminals and keeps itself up to date.",
            vec![
                (
                    "Interface",
                    vec![
                        ("Animations", "Also off when macOS Reduce motion is on."),
                        (
                            "Ask before closing a tab",
                            "An agent or terminal tab asks before it closes."
                        ),
                        ("Status Bar", "The line along the window's foot."),
                        ("Tips card", "The welcome tips in the sidebar."),
                    ]
                ),
                (
                    "Updates",
                    vec![(
                        "Check for updates",
                        "Asks GitHub once a day whether a newer fuxx is out."
                    )]
                ),
                (
                    "Usage ping",
                    vec![
                        (
                            "Send a daily usage ping",
                            "One anonymous ping a day so fuxx knows how many people use it."
                        ),
                        ("What's sent", "The exact data of the next ping."),
                    ]
                ),
            ]
        )
    );
    // The temp files' group moved to Storage (M11be), above the measure.
    assert_eq!(
        page(Section::Storage),
        (
            "What fuxx and your agents keep on this Mac.",
            vec![
                (
                    "Temp files",
                    vec![
                        (
                            "Temp files",
                            "Scratch files from your terminals and agents, a folder per tab. Clean removes the folders of tabs you've closed."
                        ),
                        (
                            "Delete closed tabs' files after",
                            "Off keeps them until you press Clean."
                        ),
                    ]
                ),
                ("On this Mac", vec![("On this Mac", "")]),
            ]
        )
    );
    assert_eq!(
        page(Section::Agents),
        (
            "How agent tabs work, and your logins for each agent. fuxx keeps no passwords or keys.",
            vec![
                (
                    "Agent tabs",
                    vec![
                        ("Agents", "How new agent tabs talk to their agent."),
                        (
                            "Prompt suggestions",
                            "Claude guesses your next message; Tab takes it."
                        ),
                        (
                            "Agent box sweep",
                            "A light runs once round the agent box when you open its tab."
                        ),
                    ]
                ),
                (
                    "Updates",
                    vec![
                        (
                            "Update agents automatically",
                            "When none of an agent's tabs is working."
                        ),
                        ("Agent versions", ""),
                    ]
                ),
                ("Accounts", vec![("Agent accounts", "")]),
                (
                    "Sessions fuxx started",
                    vec![
                        ("Sessions fuxx started", ""),
                        (
                            "Delete fuxx's sessions after",
                            "Off keeps them until you press Clean. A deleted session can't be resumed."
                        ),
                    ]
                ),
            ]
        )
    );
    assert_eq!(
        page(Section::Appearance),
        (
            "Colours, type and the cursor in every terminal.",
            vec![
                ("Theme", vec![("Theme", "")]),
                (
                    "Text",
                    vec![
                        ("Font", "Monospaced fonts installed on this Mac."),
                        ("Size", "⌘+ and ⌘− change it too."),
                        ("Ligatures", "Joins pairs like != and => into one sign."),
                    ]
                ),
                (
                    "Cursor",
                    vec![
                        (
                            "Style",
                            "Programs that set their own cursor (vim, for example) still choose their shape."
                        ),
                        ("Glide", "Slides to where you type instead of jumping."),
                        ("Breathing glow", "A soft pulse while the terminal waits."),
                        (
                            "Colour follows the agent",
                            "Tinted by what the agent is doing."
                        ),
                        ("Fun", "A little extra as you type."),
                    ]
                ),
                (
                    "Festive",
                    vec![(
                        "Festive",
                        "Snow falls behind agent chats from Dec 1 to Jan 6."
                    )]
                ),
            ]
        )
    );
    assert_eq!(
        page(Section::Sessions),
        (
            "What fuxx keeps when you quit and opens when you come back.",
            vec![
                (
                    "Quitting and reopening",
                    vec![
                        (
                            "Restore sessions",
                            "Reopen your workspaces, and the agents in them, next time."
                        ),
                        (
                            "Keep running after quit",
                            "Takes effect the next time fuxx starts."
                        ),
                    ]
                ),
                (
                    "Terminal",
                    vec![
                        (
                            "Command blocks",
                            "Marks each command in zsh. New terminals only."
                        ),
                        (
                            "Commands as cards",
                            "Shows each finished command as a card. Needs Command blocks."
                        )
                    ]
                ),
            ]
        )
    );
    assert_eq!(
        page(Section::Browser),
        (
            "The browser tabs inside your panes.",
            vec![(
                "Browsing",
                vec![
                    (
                        "Open links in",
                        "Links you click in terminals, files and the agent chat."
                    ),
                    (
                        "Show address bar",
                        "The bar with the address, back and reload above each page."
                    ),
                    (
                        "Keep history and data",
                        "Turning this off deletes saved browser data. Applies to browser windows opened after the change."
                    ),
                ]
            )]
        )
    );
    assert_eq!(
        page(Section::Sound),
        (
            "A sound file or web link for each moment; leave it empty for silence.",
            vec![
                (
                    "Keys",
                    vec![
                        ("Enter", "When you press Enter in a terminal."),
                        ("Ctrl + C", "When you press Ctrl + C in a terminal."),
                    ]
                ),
                (
                    "Notifications",
                    vec![(
                        "Banner sound",
                        "Plays when fuxx shows a banner; never for what only goes to the 🔔 list."
                    )]
                ),
            ]
        )
    );
    // The Banner sound is found in ⌘K and opens Sound.
    let banner = palette_settings()
        .into_iter()
        .find(|p| p.name == "Banner sound")
        .expect("listed");
    assert_eq!(banner.section, Section::Sound);
    for word in ["sound-banner", "notification", "banner"] {
        assert!(banner.keywords.contains(&word), "{word}");
    }
    let _ = Sound(SoundKey::Banner);
}

#[test]
fn plugins_page_follows_note_76() {
    let titles: Vec<&str> = Section::Plugins.groups().iter().map(|g| g.title).collect();
    assert_eq!(titles, ["Install", "Installed"]);
    assert_eq!(Section::ALL.last(), Some(&Section::Plugins));
    assert_eq!(
        Section::Plugins.lede(),
        "Add themes and helper programs from a GitHub link. Uninstalling removes everything a plugin added."
    );
    // Found in ⌘K, opening Plugins.
    let found = palette_settings()
        .into_iter()
        .find(|p| p.name == "Install a plugin")
        .expect("listed");
    assert_eq!(found.section, Section::Plugins);
    assert!(found.keywords.contains(&"github"));
    // A plugin that runs code says so on its card; one with no themes doesn't count "0 themes".
    assert_eq!(crate::preferences_plugins::RUNS_A_PROGRAM, "Runs a program");
    assert_eq!(crate::preferences_plugins::themes_part(0), None);
    assert_eq!(
        crate::preferences_plugins::themes_part(2).as_deref(),
        Some("2 themes")
    );
}

#[test]
fn sections_list_every_control_once() {
    use Control::*;
    // The sections, in order, and what each holds (the 2026-11-06 amendment to note 53).
    let titles: Vec<&str> = Section::ALL.iter().map(|s| s.title()).collect();
    assert_eq!(
        titles,
        [
            "General",
            "Agents",
            "Appearance",
            "Sessions",
            "Storage",
            "Browser",
            "Sound",
            "Remote",
            "Plugins"
        ]
    );
    assert_eq!(
        Section::General.controls(),
        [
            Switch(OnOff::Animations),
            Switch(OnOff::ConfirmClose),
            Switch(OnOff::StatusBar),
            TipsCard,
            Switch(OnOff::CheckUpdates),
            Switch(OnOff::UsagePing),
            UsagePingShow
        ]
    );
    assert_eq!(Section::Storage.controls(), [TempFiles, TempKeep, Storage]);
    assert_eq!(
        Section::Appearance.controls(),
        [
            Theme,
            Font,
            Size,
            Ligatures,
            CursorStyle,
            Switch(OnOff::CursorGlide),
            Switch(OnOff::CursorGlow),
            Switch(OnOff::CursorColor),
            CursorFun,
            Switch(OnOff::Festive),
        ]
    );
    assert_eq!(
        Section::Sessions.controls(),
        [
            Restore,
            Switch(OnOff::KeepRunning),
            Switch(OnOff::CommandBlocks),
            Switch(OnOff::ShellCards)
        ]
    );
    assert_eq!(
        Section::Browser.controls(),
        [
            OpenLinks,
            Switch(OnOff::AddressBar),
            Switch(OnOff::KeepData)
        ]
    );
    // Key sounds (M11s): Enter, then Ctrl + C.
    assert_eq!(
        Section::Sound.controls(),
        [
            Sound(SoundKey::Enter),
            Sound(SoundKey::CtrlC),
            Sound(SoundKey::Banner)
        ]
    );
    assert_eq!(Section::Plugins.controls(), [PluginInstall, PluginList]);
    assert_eq!(Section::Remote.controls(), [RemoteChat]);
    assert_eq!(
        Section::Agents.controls(),
        [
            Agents,
            Switch(OnOff::AgentSuggestions),
            Switch(OnOff::AgentSweep),
            Switch(OnOff::AgentUpdates),
            AgentUpdates,
            AgentAccounts,
            AgentSessions,
            AgentSessionsKeep
        ]
    );
    // Every control, in exactly one section, under its own label.
    let every = [
        Theme,
        Font,
        Size,
        Ligatures,
        Restore,
        TipsCard,
        CursorStyle,
        CursorFun,
        Switch(OnOff::Animations),
        Switch(OnOff::AgentSweep),
        Switch(OnOff::AgentSuggestions),
        Agents,
        Switch(OnOff::ConfirmClose),
        Switch(OnOff::StatusBar),
        Switch(OnOff::AgentUpdates),
        AgentUpdates,
        Switch(OnOff::CheckUpdates),
        Switch(OnOff::UsagePing),
        UsagePingShow,
        Switch(OnOff::KeepRunning),
        Switch(OnOff::CommandBlocks),
        Switch(OnOff::ShellCards),
        Switch(OnOff::AddressBar),
        Switch(OnOff::KeepData),
        Switch(OnOff::CursorGlide),
        Switch(OnOff::CursorGlow),
        Switch(OnOff::CursorColor),
        Switch(OnOff::Festive),
        Sound(SoundKey::Enter),
        Sound(SoundKey::CtrlC),
        Sound(SoundKey::Banner),
        PluginInstall,
        PluginList,
        OpenLinks,
        AgentAccounts,
        TempFiles,
        TempKeep,
        AgentSessions,
        AgentSessionsKeep,
        RemoteChat,
        Storage,
    ];
    let listed: Vec<Control> = Section::ALL.iter().flat_map(|s| s.controls()).collect();
    for control in every {
        let times = listed.iter().filter(|&&c| c == control).count();
        assert_eq!(times, 1, "{control:?} is listed {times} times");
    }
    assert_eq!(listed.len(), every.len());
    let mut labels: Vec<&str> = every.iter().map(|c| c.label()).collect();
    assert!(labels.iter().all(|l| !l.is_empty()));
    labels.sort();
    labels.dedup();
    assert_eq!(labels.len(), every.len(), "two controls share a label");
    // The arrow keys move through the list and stop at its ends.
    assert_eq!(Section::General.step(true), Section::Agents);
    assert_eq!(Section::Sessions.step(false), Section::Appearance);
    assert_eq!(Section::Browser.step(true), Section::Sound);
    assert_eq!(Section::Sound.step(true), Section::Remote);
    assert_eq!(Section::Remote.step(true), Section::Plugins);
    assert_eq!(Section::Plugins.step(true), Section::Plugins);
    assert_eq!(Section::General.step(false), Section::General);
    // A fresh run opens on General.
    assert_eq!(Section::default(), Section::General);
}

#[test]
fn on_off_switches_write_as_before() {
    // Moved into their sections, the switches write the same lines as the one-page window.
    assert_eq!(OnOff::Animations.key(), "animations");
    assert_eq!(OnOff::KeepRunning.key(), "persistent-sessions");
    for on in [true, false] {
        assert_eq!(OnOff::Animations.values(on), choices::animations_values(on));
        assert_eq!(
            OnOff::KeepRunning.values(on),
            choices::persistence_values(on)
        );
    }
    assert_eq!(
        Control::Switch(OnOff::Animations).explanation(),
        ANIMATIONS_NOTE
    );
    assert_eq!(Control::Switch(OnOff::KeepRunning).explanation(), KEEP_NOTE);
}

/// M11ab: "Commands as cards", right after Command blocks, word for word; it needs Command
/// blocks, so it's disabled while that is off.
#[test]
fn shell_cards_switch_follows_command_blocks() {
    let controls = Section::Sessions.controls();
    let blocks = controls
        .iter()
        .position(|c| *c == Control::Switch(OnOff::CommandBlocks))
        .expect("command blocks listed");
    assert_eq!(
        controls.get(blocks + 1),
        Some(&Control::Switch(OnOff::ShellCards))
    );
    assert_eq!(OnOff::ShellCards.key(), "shell-cards");
    assert_eq!(
        Control::Switch(OnOff::ShellCards).label(),
        "Commands as cards"
    );
    assert_eq!(
        Control::Switch(OnOff::ShellCards).explanation(),
        "Shows each finished command as a card. Needs Command blocks."
    );
    for on in [true, false] {
        assert_eq!(
            OnOff::ShellCards.values(on),
            choices::shell_cards_values(on)
        );
    }
    assert!(switch_enabled(OnOff::ShellCards, true));
    assert!(!switch_enabled(OnOff::ShellCards, false));
    assert!(switch_enabled(OnOff::CommandBlocks, false), "others always");
}

#[test]
fn command_blocks_switch() {
    // Preferences → Sessions, after Keep running (note 63 §6), word for word; since M11ab
    // "Commands as cards" follows it.
    let controls = Section::Sessions.controls();
    let at = controls
        .iter()
        .position(|c| *c == Control::Switch(OnOff::CommandBlocks))
        .expect("listed");
    assert_eq!(controls[at - 1], Control::Switch(OnOff::KeepRunning));
    assert_eq!(OnOff::CommandBlocks.key(), "command-blocks");
    assert_eq!(
        Control::Switch(OnOff::CommandBlocks).label(),
        "Command blocks"
    );
    assert_eq!(
        Control::Switch(OnOff::CommandBlocks).explanation(),
        "Marks each command in zsh. New terminals only."
    );
    // On by default: only off is written.
    assert!(OnOff::CommandBlocks.values(true).is_empty());
    assert_eq!(OnOff::CommandBlocks.values(false), ["off"]);
    let dir = fuxx_base::test_temp::dir("fuxx-blocks-values");
    let path = dir.join("config");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, "theme = Nord\n").unwrap();
    let read = || std::fs::read_to_string(&path).unwrap();
    let set = |on: bool| {
        let s = OnOff::CommandBlocks;
        write_setting(&path, s.key(), &s.values(on)).unwrap()
    };
    set(false);
    assert_eq!(read(), "theme = Nord\ncommand-blocks = off\n");
    set(true);
    assert_eq!(read(), "theme = Nord\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn appearance_lists_the_cursor_rows_in_order() {
    use fuxx_ui::components::cursor_prefs::{CursorFun, CursorShapeSetting};
    // The "Cursor" group (note 58; a group of its own since M11x): Style, Glide, Breathing
    // glow, Colour follows the agent and Fun, under the theme, font, size and ligatures.
    let labels: Vec<&str> = Section::Appearance
        .controls()
        .iter()
        .map(|c| c.label())
        .collect();
    assert_eq!(
        labels,
        [
            "Theme",
            "Font",
            "Size",
            "Ligatures",
            "Style",
            "Glide",
            "Breathing glow",
            "Colour follows the agent",
            "Fun",
            "Festive",
        ]
    );
    // The choices, in order, under their own names.
    assert_eq!(
        CursorShapeSetting::ALL.map(CursorShapeSetting::label),
        ["Bar", "Underline", "Hollow", "Block"]
    );
    assert_eq!(
        CursorFun::ALL.map(CursorFun::label),
        ["Off", "Trail", "Sparks"]
    );
    // The note, word for word, under Style.
    assert_eq!(
        Control::CursorStyle.explanation(),
        "Programs that set their own cursor (vim, for example) still choose their shape."
    );
    // The switches write their lines, only when not the default.
    assert_eq!(OnOff::CursorGlide.key(), "cursor-glide");
    assert_eq!(OnOff::CursorGlow.key(), "cursor-glow");
    assert_eq!(OnOff::CursorColor.key(), "cursor-color");
    for s in [OnOff::CursorGlide, OnOff::CursorGlow, OnOff::CursorColor] {
        assert!(s.values(true).is_empty(), "{s:?}");
    }
    assert_eq!(OnOff::CursorGlide.values(false), ["off"]);
    assert_eq!(OnOff::CursorGlow.values(false), ["off"]);
    assert_eq!(OnOff::CursorColor.values(false), ["theme"]);
    // Through the file: only that key's line changes, and the default removes it.
    let dir = fuxx_base::test_temp::dir("fuxx-cursor-values");
    let path = dir.join("config");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, "theme = Nord\n").unwrap();
    let read = || std::fs::read_to_string(&path).unwrap();
    write_setting(
        &path,
        "cursor-style",
        &choices::cursor_style_values(CursorShapeSetting::Hollow),
    )
    .unwrap();
    write_setting(
        &path,
        "cursor-fun",
        &choices::cursor_fun_values(CursorFun::Sparks),
    )
    .unwrap();
    write_setting(
        &path,
        OnOff::CursorColor.key(),
        &OnOff::CursorColor.values(false),
    )
    .unwrap();
    assert_eq!(
        read(),
        "theme = Nord\ncursor-style = hollow\ncursor-fun = sparks\ncursor-color = theme\n"
    );
    write_setting(
        &path,
        "cursor-style",
        &choices::cursor_style_values(CursorShapeSetting::Bar),
    )
    .unwrap();
    write_setting(
        &path,
        "cursor-fun",
        &choices::cursor_fun_values(CursorFun::Off),
    )
    .unwrap();
    write_setting(
        &path,
        OnOff::CursorColor.key(),
        &OnOff::CursorColor.values(true),
    )
    .unwrap();
    assert_eq!(read(), "theme = Nord\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn check_updates_switch() {
    use Control::Switch;
    assert_eq!(Switch(OnOff::CheckUpdates).label(), "Check for updates");
    assert_eq!(OnOff::CheckUpdates.key(), "check-updates");
    // On by default: only off is written.
    assert!(OnOff::CheckUpdates.values(true).is_empty());
    assert_eq!(OnOff::CheckUpdates.values(false), ["off"]);
    assert_eq!(
        Control::Switch(OnOff::CheckUpdates).explanation(),
        "Asks GitHub once a day whether a newer fuxx is out."
    );
}

/// M11v part 3: Settings → General → Status Bar, on by default (only off is written).
#[test]
fn status_bar_values() {
    use Control::Switch;
    assert_eq!(Switch(OnOff::StatusBar).label(), "Status Bar");
    assert_eq!(OnOff::StatusBar.key(), "status-bar");
    assert!(OnOff::StatusBar.values(true).is_empty());
    assert_eq!(OnOff::StatusBar.values(false), ["off"]);
}

#[test]
fn browser_values() {
    use Control::Switch;
    assert_eq!(Switch(OnOff::AddressBar).label(), "Show address bar");
    assert_eq!(Switch(OnOff::KeepData).label(), "Keep history and data");
    // The address bar is on by default: only off is written.
    assert_eq!(OnOff::AddressBar.key(), "browser-address-bar");
    assert!(OnOff::AddressBar.values(true).is_empty());
    assert_eq!(OnOff::AddressBar.values(false), ["off"]);
    // Keeping data is off by default: only on is written.
    assert_eq!(OnOff::KeepData.key(), "browser-keep-data");
    assert_eq!(OnOff::KeepData.values(true), ["on"]);
    assert!(OnOff::KeepData.values(false).is_empty());
    // The note under Keep history and data, word for word.
    assert_eq!(
        Control::Switch(OnOff::KeepData).explanation(),
        "Turning this off deletes saved browser data. Applies to browser windows opened \
             after the change."
    );
    // Through the file: only that key's line changes.
    let dir = fuxx_base::test_temp::dir("fuxx-browser-values");
    let path = dir.join("config");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, "theme = Nord\n").unwrap();
    let read = || std::fs::read_to_string(&path).unwrap();
    let set = |s: OnOff, on: bool| write_setting(&path, s.key(), &s.values(on)).unwrap();
    set(OnOff::KeepData, true);
    set(OnOff::AddressBar, false);
    assert_eq!(
        read(),
        "theme = Nord\nbrowser-keep-data = on\nbrowser-address-bar = off\n"
    );
    set(OnOff::KeepData, false);
    set(OnOff::AddressBar, true);
    assert_eq!(read(), "theme = Nord\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn font_size_steps_write_the_setting() {
    let dir = fuxx_base::test_temp::dir("fuxx-font-step");
    let path = dir.join("config");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(&path, "# mine\ntheme = Nord\nfont-size = 14\n").unwrap();
    let read = || std::fs::read_to_string(&path).unwrap();

    write_font_step(&path, 14.0, FontStep::Bigger).unwrap();
    assert_eq!(read(), "# mine\ntheme = Nord\nfont-size = 15\n");
    write_font_step(&path, 15.0, FontStep::Smaller).unwrap();
    assert_eq!(read(), "# mine\ntheme = Nord\nfont-size = 14\n");
    // Actual Size: the default size (13), written out.
    write_font_step(&path, 14.0, FontStep::ActualSize).unwrap();
    assert_eq!(read(), "# mine\ntheme = Nord\nfont-size = 13\n");
    // A fractional size steps from its rounded value, and is written without ".0".
    write_font_step(&path, 13.4, FontStep::Bigger).unwrap();
    assert_eq!(read(), "# mine\ntheme = Nord\nfont-size = 14\n");

    // No file yet: it is created with only that line.
    let fresh = dir.join("fresh/config");
    write_font_step(&fresh, 13.0, FontStep::Smaller).unwrap();
    assert_eq!(std::fs::read_to_string(&fresh).unwrap(), "font-size = 12\n");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// M11bg: General → Usage ping: the switch, then "Show what's sent".
#[test]
fn usage_ping_rows() {
    use Control::{Switch, UsagePingShow};
    assert_eq!(OnOff::UsagePing.key(), "usage-ping");
    assert!(OnOff::UsagePing.values(true).is_empty());
    assert_eq!(OnOff::UsagePing.values(false), ["off"]);
    assert_eq!(Switch(OnOff::UsagePing).label(), "Send a daily usage ping");
    assert_eq!(
        Switch(OnOff::UsagePing).explanation(),
        "One anonymous ping a day so fuxx knows how many people use it."
    );
    assert_eq!(
        UsagePingShow.explanation(),
        "The exact data of the next ping."
    );
    let group = Section::General
        .groups()
        .iter()
        .find(|g| g.title == "Usage ping")
        .expect("a Usage ping group");
    assert_eq!(group.rows, [Switch(OnOff::UsagePing), UsagePingShow]);
}

/// Storage (M11be) comes after Sessions, with its title and lede.
#[test]
fn storage_section_after_sessions() {
    let at = |s| Section::ALL.iter().position(|x| *x == s).expect("listed");
    assert_eq!(at(Section::Storage), at(Section::Sessions) + 1);
    assert_eq!(Section::Storage.title(), "Storage");
    assert_eq!(
        Section::Storage.lede(),
        "What fuxx and your agents keep on this Mac."
    );
}

/// The temp files' group left General for Storage (its own test: `temp_files::tests::settings`);
/// the measure follows it there.
#[test]
fn temp_files_group_lives_in_storage() {
    let has = |s: Section, c| s.groups().iter().any(|g| g.rows.contains(&c));
    assert!(!has(Section::General, Control::TempFiles));
    let last = Section::Storage.groups().last().expect("groups");
    assert_eq!(last.rows, [Control::Storage]);
}

#[test]
fn an_agents_updates_are_found_by_its_name() {
    let words = Control::AgentUpdates.keywords();
    for (agent, _) in fuxx_agent::providers::acp::updatable() {
        assert!(words.contains(&agent), "{agent}: {words:?}");
    }
}
