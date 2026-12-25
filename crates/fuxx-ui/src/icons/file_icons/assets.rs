//! The embedded Material subset (`assets/icons/material/`, 5.41.0), by icon name.

/// `include_str!` of a file in `assets/icons/material/`.
macro_rules! material {
    ($file:literal) => {
        include_str!(concat!("../../../../../assets/icons/material/", $file))
    };
}

/// Every embedded logo: its name and its SVG text.
pub(super) const SVGS: &[(&str, &str)] = &[
    ("c", material!("c.svg")),
    ("console", material!("console.svg")),
    ("cpp", material!("cpp.svg")),
    ("csharp", material!("csharp.svg")),
    ("css", material!("css.svg")),
    ("database", material!("database.svg")),
    ("docker", material!("docker.svg")),
    ("document", material!("document.svg")),
    ("file", material!("file.svg")),
    ("folder-base", material!("folder-base.svg")),
    ("folder-base-open", material!("folder-base-open.svg")),
    ("folder-components", material!("folder-components.svg")),
    (
        "folder-components-open",
        material!("folder-components-open.svg"),
    ),
    ("folder-config", material!("folder-config.svg")),
    ("folder-config-open", material!("folder-config-open.svg")),
    ("folder-dist", material!("folder-dist.svg")),
    ("folder-dist-open", material!("folder-dist-open.svg")),
    ("folder-docs", material!("folder-docs.svg")),
    ("folder-docs-open", material!("folder-docs-open.svg")),
    ("folder-github", material!("folder-github.svg")),
    ("folder-github-open", material!("folder-github-open.svg")),
    ("folder-images", material!("folder-images.svg")),
    ("folder-images-open", material!("folder-images-open.svg")),
    ("folder-lib", material!("folder-lib.svg")),
    ("folder-lib-open", material!("folder-lib-open.svg")),
    ("folder-node", material!("folder-node.svg")),
    ("folder-node-open", material!("folder-node-open.svg")),
    ("folder-scripts", material!("folder-scripts.svg")),
    ("folder-scripts-open", material!("folder-scripts-open.svg")),
    ("folder-src", material!("folder-src.svg")),
    ("folder-src-open", material!("folder-src-open.svg")),
    ("folder-target", material!("folder-target.svg")),
    ("folder-target-open", material!("folder-target-open.svg")),
    ("folder-test", material!("folder-test.svg")),
    ("folder-test-open", material!("folder-test-open.svg")),
    ("git", material!("git.svg")),
    ("go", material!("go.svg")),
    ("go-mod", material!("go-mod.svg")),
    ("h", material!("h.svg")),
    ("hpp", material!("hpp.svg")),
    ("html", material!("html.svg")),
    ("image", material!("image.svg")),
    ("java", material!("java.svg")),
    ("javascript", material!("javascript.svg")),
    ("json", material!("json.svg")),
    ("kotlin", material!("kotlin.svg")),
    ("license", material!("license.svg")),
    ("lock", material!("lock.svg")),
    ("lua", material!("lua.svg")),
    ("makefile", material!("makefile.svg")),
    ("markdown", material!("markdown.svg")),
    ("nodejs", material!("nodejs.svg")),
    ("pdf", material!("pdf.svg")),
    ("php", material!("php.svg")),
    ("python", material!("python.svg")),
    ("react", material!("react.svg")),
    ("react_ts", material!("react_ts.svg")),
    ("readme", material!("readme.svg")),
    ("ruby", material!("ruby.svg")),
    ("rust", material!("rust.svg")),
    ("sass", material!("sass.svg")),
    ("svelte", material!("svelte.svg")),
    ("svg", material!("svg.svg")),
    ("swift", material!("swift.svg")),
    ("toml", material!("toml.svg")),
    ("toml_light", material!("toml_light.svg")),
    ("tune", material!("tune.svg")),
    ("typescript", material!("typescript.svg")),
    ("typescript-def", material!("typescript-def.svg")),
    ("vue", material!("vue.svg")),
    ("xml", material!("xml.svg")),
    ("yaml", material!("yaml.svg")),
];

/// The SVG named `name`, if it is embedded.
pub(super) fn svg(name: &str) -> Option<&'static str> {
    SVGS.iter().find(|(n, _)| *n == name).map(|(_, s)| *s)
}

/// The embedded name `name` + `suffix` ("-open", "_light"), if there is one.
pub(super) fn with_suffix(name: &str, suffix: &str) -> Option<&'static str> {
    SVGS.iter()
        .map(|(n, _)| *n)
        .find(|n| n.strip_suffix(suffix) == Some(name))
}
