use super::*;

#[test]
fn every_icon_loads_from_the_embedded_assets_as_an_outline_svg() {
    for i in Icon::ALL {
        let bytes = Assets.load(i.path()).expect("loads").expect("present");
        let text = std::str::from_utf8(&bytes).expect("text");
        assert!(text.contains("<svg"), "{i:?}: an svg");
        // Drawn in the colour it's given.
        assert!(text.contains("currentColor"), "{i:?}: in the given colour");
        // Lucide's: outline (no fill, stroked in the colour it's drawn in).
        if i.path().starts_with("icons/lucide/") {
            assert!(text.contains(r#"fill="none""#), "{i:?}: no fill");
            assert!(text.contains(r#"stroke="currentColor""#), "{i:?}: stroked");
        }
    }
}

#[test]
fn an_unknown_path_is_none_and_the_list_has_every_icon() {
    assert!(Assets.load("icons/lucide/nope.svg").unwrap().is_none());
    let mut distinct: Vec<&str> = FILES.iter().map(|(p, _)| *p).collect();
    distinct.sort();
    distinct.dedup();
    assert_eq!(Assets.list("icons/").unwrap().len(), distinct.len());
    // Every file is some icon's.
    for (path, _) in FILES {
        assert!(
            Icon::ALL.iter().any(|i| i.path() == *path),
            "{path}: unused"
        );
    }
}
