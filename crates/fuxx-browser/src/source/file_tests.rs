use super::*;
use fuxx_base::test_temp;

/// A folder with your files, a library's, and a file outside it that a link inside it leads to.
fn folder(name: &str) -> (PathBuf, PathBuf) {
    let top = test_temp::dir(name);
    let root = top.join("my-app");
    for file in [
        "my-app/src/App.tsx",
        "my-app/src/ui/My Card.tsx",
        "my-app/app/page.tsx",
        "my-app/node_modules/lib/index.js",
        "outside/secret.ts",
    ] {
        let path = top.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
    }
    std::os::unix::fs::symlink(top.join("outside"), root.join("src/linked")).unwrap();
    let outside = top.join("outside/secret.ts");
    (root, outside)
}

const SCRIPT: &str = "http://localhost:5173/src/App.tsx?t=1";

#[test]
fn each_bundlers_name_leads_to_the_file() {
    let (root, _) = folder("source-file-names");
    let whole = root.join("src/App.tsx").display().to_string();
    for (source, file) in [
        // Vite: beside its script; a script's own address; a file on the disk.
        ("App.tsx", "src/App.tsx"),
        ("ui/My%20Card.tsx", "src/ui/My Card.tsx"),
        ("http://localhost:5173/src/App.tsx?t=9", "src/App.tsx"),
        ("/src/App.tsx", "src/App.tsx"),
        (&format!("http://localhost:5173/@fs{whole}"), "src/App.tsx"),
        // webpack and Turbopack.
        ("webpack://_N_E/./app/page.tsx", "app/page.tsx"),
        ("webpack:///src/App.tsx", "src/App.tsx"),
        (
            "webpack-internal:///(app-pages-browser)/./app/page.tsx",
            "app/page.tsx",
        ),
        ("turbopack:///[project]/app/page.tsx", "app/page.tsx"),
        ("turbopack://[project]/app/page.tsx", "app/page.tsx"),
        // A whole path, as Turbopack's `file://` or a framework's own note has it.
        (&format!("file://{whole}"), "src/App.tsx"),
        (&whole, "src/App.tsx"),
        // From the folder's top, for a script served from elsewhere.
        ("src/App.tsx", "src/App.tsx"),
    ] {
        let found = workspace_file(source, SCRIPT, &root);
        assert_eq!(found.as_deref(), Some(Path::new(file)), "{source}");
    }
}

#[test]
fn nothing_outside_the_folder_is_named() {
    let (root, outside) = folder("source-file-outside");
    for source in [
        "../../outside/secret.ts",
        "../../../../../../../../etc/hosts",
        "file:///etc/hosts",
        "/etc/hosts",
        "webpack://_N_E/../outside/secret.ts",
        &outside.display().to_string(),
        // Through a link that leads out.
        "/src/linked/secret.ts",
        // A library's, a folder, a file that isn't there, nothing at all.
        "/node_modules/lib/index.js",
        "/src",
        "/src/Gone.tsx",
        "",
    ] {
        assert_eq!(workspace_file(source, SCRIPT, &root), None, "{source}");
    }
    // A folder that isn't there any more.
    assert_eq!(workspace_file("App.tsx", SCRIPT, &root.join("gone")), None);
}

#[test]
fn a_broken_percent_sign_is_left_alone() {
    for text in ["100%", "%zz", "%4", "%ff"] {
        assert_eq!(percent_decoded(text), text);
    }
    assert_eq!(percent_decoded("a%20b%C3%A9"), "a bé");
}
