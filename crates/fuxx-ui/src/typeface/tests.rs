use super::*;
use fuxx_base::config::Entry;
use std::sync::OnceLock;

/// One headless text system for every test: creating several macOS platforms at once (tests run
/// in parallel) aborts the process.
fn text_system() -> Arc<dyn gpui::PlatformTextSystem> {
    static TS: OnceLock<Arc<dyn gpui::PlatformTextSystem>> = OnceLock::new();
    TS.get_or_init(|| gpui_platform::current_platform(true).text_system())
        .clone()
}

fn e(k: &str, v: &str) -> Entry {
    Entry {
        key: k.into(),
        value: v.into(),
    }
}

#[test]
fn settings_accumulate_reset_and_default() {
    let s = from_entries(&[
        e("font-family", "A"),
        e("font-family", "B"),
        e("font-size", "x"),
        e("font-size", "14.5"),
        e("font-feature", "-calt, liga=0"),
    ]);
    assert_eq!(
        s,
        FontSettings {
            families: vec!["A".into(), "B".into()],
            size: 14.5,
            features: vec![("calt".into(), 0), ("liga".into(), 0)]
        }
    );
    let r = from_entries(&[
        e("font-family", "A"),
        e("font-family", ""),
        e("font-size", ""),
    ]);
    assert_eq!((r.families.len(), r.size), (0, DEFAULT_SIZE));
}

#[test]
fn font_size_out_of_range_is_skipped() {
    for bad in ["0.3", "0", "100000"] {
        assert_eq!(
            from_entries(&[e("font-size", bad)]).size,
            DEFAULT_SIZE,
            "{bad}"
        );
    }
    assert_eq!(from_entries(&[e("font-size", "4")]).size, 4.0);
    assert_eq!(from_entries(&[e("font-size", "200")]).size, 200.0);
}

#[test]
fn parse_feature_forms() {
    for (s, want) in [
        ("calt", Some(1)),
        ("+calt", Some(1)),
        ("calt on", Some(1)),
        ("calt=1", Some(1)),
        ("-calt", Some(0)),
        ("calt off", Some(0)),
        ("calt=0", Some(0)),
        ("\"ss01\"=2", Some(2)),
        ("toolong", None),
        ("ca", None),
        ("calt=x", None),
    ] {
        assert_eq!(parse_feature(s).map(|(_, v)| v), want, "{s}");
    }
}

#[test]
fn gpui_font_skips_missing_families() {
    let installed = vec!["Menlo".to_string(), "MesloLGS NF".to_string()];
    let f = gpui_font(
        &FontSettings {
            families: vec!["Nope".into(), "MesloLGS NF".into(), "Menlo".into()],
            size: 13.0,
            features: vec![],
        },
        &installed,
    );
    assert_eq!(f.family.as_ref(), "MesloLGS NF");
    assert_eq!(
        f.fallbacks.unwrap().fallback_list(),
        ["Menlo".to_string(), SYMBOLS_FAMILY.to_string()]
    );
    let d = gpui_font(
        &FontSettings {
            families: vec![],
            size: 13.0,
            features: vec![],
        },
        &installed,
    );
    assert_eq!(d.family.as_ref(), "Menlo"); // JetBrains Mono not installed here
}

#[test]
fn bundled_symbols_draw_the_apple_icon() {
    // Headless macOS text system (no window). Proves the icon comes from a real font, not
    // CoreText's last-resort "?" box, once the bundled font is registered.
    use gpui::{FontRun, px};
    let ts = text_system();
    assert!(register_bundled_fonts(&ts.all_font_names()));
    let font = gpui_font(
        &FontSettings {
            families: vec!["Menlo".into()],
            size: 13.0,
            features: vec![],
        },
        &ts.all_font_names(),
    );
    let id = ts.font_id(&font).unwrap();
    let text = "a\u{f179}b";
    let layout = ts.layout_line(
        text,
        px(13.0),
        &[FontRun {
            len: text.len(),
            font_id: id,
        }],
    );
    let icon_run = layout
        .runs
        .iter()
        .find(|r| r.font_id != id)
        .expect("icon drawn by a fallback font");
    let plain = ts.font_id(&gpui::font("Menlo")).unwrap();
    let last_resort = ts.layout_line(
        text,
        px(13.0),
        &[FontRun {
            len: text.len(),
            font_id: plain,
        }],
    );
    let lr = last_resort
        .runs
        .iter()
        .find(|r| r.font_id != plain)
        .map(|r| r.font_id);
    assert_ne!(
        Some(icon_run.font_id),
        lr,
        "icon must not come from the last-resort font"
    );
}

#[test]
fn bundled_jetbrains_mono_is_listed_and_the_default() {
    let ts = text_system();
    assert!(register_bundled_fonts(&ts.all_font_names()));
    let installed = ts.all_font_names();
    assert!(installed.iter().any(|f| f == "JetBrains Mono"));
    let d = gpui_font(
        &FontSettings {
            families: vec![],
            size: 13.0,
            features: vec![],
        },
        &installed,
    );
    assert_eq!(d.family.as_ref(), "JetBrains Mono");
}

#[test]
fn jetbrains_mono_ligatures_follow_calt() {
    // "->" is drawn with different glyphs when contextual alternates are on.
    use gpui::{FontRun, px};
    let ts = text_system();
    assert!(register_bundled_fonts(&ts.all_font_names()));
    let glyphs = |features: Vec<(String, u32)>| {
        let font = gpui_font(
            &FontSettings {
                families: vec!["JetBrains Mono".into()],
                size: 13.0,
                features,
            },
            &ts.all_font_names(),
        );
        let id = ts.font_id(&font).unwrap();
        let layout = ts.layout_line(
            "->",
            px(13.0),
            &[FontRun {
                len: 2,
                font_id: id,
            }],
        );
        layout
            .runs
            .iter()
            .flat_map(|r| r.glyphs.iter().map(|g| g.id))
            .collect::<Vec<_>>()
    };
    assert_ne!(glyphs(vec![]), glyphs(vec![("calt".into(), 0)]));
}
