use super::*;

#[test]
fn theme_choices_merge_sort_and_dedupe() {
    let c = theme_choices(&["Rose Pine".into(), "Nord".into()], &[]);
    assert_eq!(c[0], DEFAULT_CHOICE);
    assert_eq!(c.iter().filter(|n| n.as_str() == "Nord").count(), 1);
    assert!(c.contains(&"Rose Pine".to_string()) && c.contains(&"Dracula".to_string()));
    assert_eq!(c.len(), 1 + 6 + 1);
}

#[test]
fn plugin_themes_join_the_sorted_list() {
    assert_eq!(
        theme_choices(&["mine".into()], &["Sunset".into()])[..3],
        ["Default", "Catppuccin Latte", "Catppuccin Mocha"]
    );
    let c = theme_choices(&[], &["Sunset".into()]);
    assert!(c.contains(&"Sunset".to_string()));
    let sunset = c.iter().position(|n| n == "Sunset").unwrap();
    assert!(c[sunset - 1].to_lowercase().as_str() < "sunset");
}

#[test]
fn font_choices_keep_mono_and_current() {
    let installed: Vec<String> = ["Menlo", "Helvetica", ".SFNS", "MesloLGS NF"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let mono = |n: &str| n == "Menlo" || n == "MesloLGS NF";
    assert_eq!(
        font_choices(&installed, &mono, Some("Helvetica")),
        vec![DEFAULT_CHOICE, "Helvetica", "Menlo", "MesloLGS NF"]
    );
    assert_eq!(
        font_choices(&installed, &mono, None),
        vec![DEFAULT_CHOICE, "Menlo", "MesloLGS NF"]
    );
}

#[test]
fn lists_never_duplicate_default_or_case_variants() {
    let c = theme_choices(&["Default".into(), "nord".into()], &[]);
    assert_eq!(c.iter().filter(|n| n.as_str() == DEFAULT_CHOICE).count(), 1);
    assert_eq!(c[0], DEFAULT_CHOICE);
    let nords: Vec<_> = c.iter().filter(|n| n.to_lowercase() == "nord").collect();
    assert_eq!(nords, vec!["nord"]);
    assert_eq!(c.len(), 1 + 6);

    let installed = vec!["Menlo".to_string()];
    let f = font_choices(&installed, &|_| true, Some("menlo"));
    assert_eq!(f.len(), 2);
    assert_eq!(f[0], DEFAULT_CHOICE);
    assert_eq!(f[1].to_lowercase(), "menlo");
    assert_eq!(
        font_choices(&installed, &|_| true, Some("Default")),
        vec![DEFAULT_CHOICE, "Menlo"]
    );
}

#[test]
fn is_monospace_compares_advances() {
    assert!(is_monospace(8.4, 8.4) && !is_monospace(3.9, 12.0) && !is_monospace(0.0, 0.0));
}

#[test]
fn step_size_clamps_and_rounds() {
    assert_eq!(
        [
            step_size(13.0, 1),
            step_size(13.4, -1),
            step_size(4.0, -1),
            step_size(200.0, 1)
        ],
        [14.0, 12.0, 4.0, 200.0]
    );
}

#[test]
fn feature_lines_toggle_only_calt() {
    let f = vec![("ss01".to_string(), 1), ("calt".to_string(), 0)];
    assert!(!ligatures_on(&f) && ligatures_on(&[]));
    assert_eq!(feature_lines(&f, true), vec!["ss01=1"]);
    assert_eq!(feature_lines(&f, false), vec!["ss01=1", "-calt"]);
}

#[test]
fn swatch_colours_come_from_the_theme() {
    let rgb = |hex: u32| Rgb {
        r: (hex >> 16) as u8,
        g: (hex >> 8) as u8,
        b: hex as u8,
    };
    let read = |name: &str| theme::builtin_theme(name).map(str::to_string);
    // Nord's own file: background, foreground, then palette 1-6; the background is the
    // terminal's as shown: a quiet step below its window since the palette chore (2026-11-21).
    assert_eq!(
        swatch(&choice_theme("Nord", &read)),
        [
            rgb(0x242932),
            rgb(0xd8dee9),
            rgb(0xbf616a),
            rgb(0xa3be8c),
            rgb(0xebcb8b),
            rgb(0x81a1c1),
            rgb(0xb48ead),
            rgb(0x88c0d0),
        ]
    );
    // `Default` is the built-in defaults; a user theme is read like a built-in one.
    let plain = Theme::default().with_dark_panel();
    let mut expected = [
        plain.background,
        plain.foreground,
        plain.palette[1],
        plain.palette[2],
        plain.palette[3],
        plain.palette[4],
        plain.palette[5],
        plain.palette[6],
    ];
    assert_eq!(swatch(&choice_theme(DEFAULT_CHOICE, &read)), expected);
    let mine = |name: &str| {
        (name == "Mine").then(|| "background = #102030\npalette = 3=#405060\n".to_string())
    };
    // Its panel: no canvas of its own, so derived (22 % toward black).
    expected[0] = rgb(0x0c1925);
    expected[4] = rgb(0x405060);
    assert_eq!(swatch(&choice_theme("Mine", &mine)), expected);
}
