use super::*;
use fuxx_base::test_temp;
use serde_json::json;

/// What Vite 8 serves for `Card.tsx` maps to (`map_tests`): its line 8 is at 5:25 of the script.
const VITE: &str = include_str!("fixtures/vite-card.js.map");

/// A folder with `files` in it.
fn folder(name: &str, files: &[&str]) -> PathBuf {
    let root = test_temp::dir(name);
    for file in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
    }
    root
}

fn frame(url: &str, line: u32, column: u32) -> Frame {
    Frame {
        url: url.into(),
        line,
        column,
    }
}

fn served(file: Option<&str>, map: Option<&str>) -> Script {
    Script {
        served: true,
        file: file.map(String::from),
        map: map.map(String::from),
    }
}

fn found(file: &str, line: Option<u32>) -> Option<(PathBuf, Option<u32>)> {
    Some((file.into(), line))
}

#[test]
fn a_mapped_script_gives_the_file_and_the_line() {
    let root = folder("place-mapped", &["src/ui/Card.tsx"]);
    let card = frame("http://localhost:5173/src/ui/Card.tsx?t=1", 5, 25);
    assert_eq!(
        place(&card, &served(None, Some(VITE)), &root),
        found("src/ui/Card.tsx", Some(8))
    );
    // A map that is none, or doesn't know the place: nothing is guessed.
    assert_eq!(place(&card, &served(None, Some("{}")), &root), None);
    let nowhere = frame(&card.url, 9999, 1);
    assert_eq!(place(&nowhere, &served(None, Some(VITE)), &root), None);
}

/// The dev server runs in a folder of a bigger workspace: its addresses start there, but the script names its file.
#[test]
fn a_page_of_one_package_is_found_in_the_whole_repository() {
    let root = folder("place-monorepo", &["apps/web/src/ui/Card.tsx"]);
    let card = frame("http://localhost:5173/src/ui/Card.tsx", 5, 25);
    let whole = root.join("apps/web/src/ui/Card.tsx").display().to_string();
    assert_eq!(place(&card, &served(None, Some(VITE)), &root), None);
    assert_eq!(
        place(&card, &served(Some(&whole), Some(VITE)), &root),
        found("apps/web/src/ui/Card.tsx", Some(8))
    );
    // Without a map its lines aren't the file's.
    assert_eq!(
        place(&card, &served(Some(&whole), None), &root),
        found("apps/web/src/ui/Card.tsx", None)
    );
    assert_eq!(
        place(&card, &served(Some("/etc/hosts"), Some(VITE)), &root),
        None,
        "never outside the folder"
    );
}

#[test]
fn a_script_served_as_written_is_the_file() {
    let root = folder("place-plain", &["js/app.js"]);
    let app = frame("http://localhost:8000/js/app.js", 12, 3);
    let plain = served(None, None);
    assert_eq!(place(&app, &plain, &root), found("js/app.js", Some(12)));
    let other = frame("http://localhost:8000/js/other.js", 12, 3);
    assert_eq!(place(&other, &plain, &root), None);
}

#[test]
fn a_bundlers_own_address_gives_the_file_alone() {
    let root = folder("place-webpack", &["src/app/page.tsx"]);
    let page = "webpack-internal:///(app-pages-browser)/./src/app/page.tsx";
    assert_eq!(
        place(&frame(page, 30, 5), &Script::default(), &root),
        found("src/app/page.tsx", None)
    );
}

#[test]
fn what_the_page_answers_is_read_or_nothing() {
    let answer = json!([[{ "component": "Card", "stack": "f@http://a.test/a.js:1:1" }], []]);
    let read = levels(answer);
    assert_eq!(read.len(), 2);
    assert_eq!(read[0][0].component, "Card");
    assert_eq!((read[0][0].line, read[0][0].file.as_str()), (0, ""));
    for broken in [
        json!(null),
        json!([{ "component": 3 }]),
        json!([[{ "line": -1 }]]),
    ] {
        assert!(levels(broken).is_empty());
    }
}
