use super::*;

/// What React 19.3 keeps on a `<button>` in a Vite 8 page, as WebKit words it (recorded 2026-12-28).
const REACT_19: &str =
    "@http://localhost:5199/node_modules/.vite/deps/react_jsx-dev-runtime.js:196:30
App@http://localhost:5199/src/App.tsx:80:28
react_stack_bottom_frame@http://localhost:5199/node_modules/.vite/deps/react-dom_client.js:14132:21
renderWithHooksAgain@http://localhost:5199/node_modules/.vite/deps/react-dom_client.js:4454:34
renderWithHooks@http://localhost:5199/node_modules/.vite/deps/react-dom_client.js:4403:37";

fn at(url: &str, line: u32, column: u32) -> Frame {
    Frame {
        url: url.into(),
        line,
        column,
    }
}

#[test]
fn the_frame_that_wrote_the_element_is_found() {
    assert_eq!(
        own_frames(REACT_19),
        [at("http://localhost:5199/src/App.tsx", 80, 28)]
    );
}

#[test]
fn a_stack_of_libraries_has_no_frame() {
    let libraries: Vec<&str> = REACT_19
        .lines()
        .filter(|l| !l.starts_with("App@"))
        .collect();
    assert!(own_frames(&libraries.join("\n")).is_empty());
    assert!(own_frames("").is_empty());
    let plain =
        "jsx@http://a.test/node_modules/react/jsx-runtime.js:3:1\nf@http://a.test/@vite/client:9:1";
    assert!(own_frames(plain).is_empty());
}

#[test]
fn every_way_a_frame_is_written() {
    for (line, frame) in [
        // An address with a query, a port and an `@` of its own.
        (
            "Card@http://localhost:5173/@fs/Users/me/ui/Card.tsx?t=17:3:9",
            at("http://localhost:5173/@fs/Users/me/ui/Card.tsx?t=17", 3, 9),
        ),
        // No name before the `@`, or no `@` at all (the top of a module).
        ("@http://a.test/x.js:1:2", at("http://a.test/x.js", 1, 2)),
        ("http://a.test/x.js:1:2", at("http://a.test/x.js", 1, 2)),
        (
            "module code@webpack-internal:///(app-pages-browser)/./app/page.tsx:12:5",
            at(
                "webpack-internal:///(app-pages-browser)/./app/page.tsx",
                12,
                5,
            ),
        ),
    ] {
        assert_eq!(own_frames(line), [frame], "{line}");
    }
    // Nothing to look up: native code, no line, a line that isn't a number, line 0.
    for line in [
        "[native code]",
        "forEach@[native code]",
        "App@http://a.test/x.js",
        "App@http://a.test/x.js:one:2",
        "App@http://a.test/x.js:0:2",
        "App@http://a.test/x.js:99999999999:2",
    ] {
        assert!(own_frames(line).is_empty(), "{line}");
    }
}

#[test]
fn only_the_first_few_are_kept() {
    let deep: Vec<String> = (1..50)
        .map(|i| format!("f@http://a.test/x.js:{i}:1"))
        .collect();
    assert_eq!(own_frames(&deep.join("\n")).len(), MAX_FRAMES);
}
