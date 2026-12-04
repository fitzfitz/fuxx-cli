//! The embedded Material subset (`assets/icons/material/`, 5.41.0), by icon name.

/// Every embedded logo: its name and its SVG text.
pub(super) const SVGS: &[(&str, &str)] = &[
    ("c", include_str!("../../assets/icons/material/c.svg")),
    (
        "console",
        include_str!("../../assets/icons/material/console.svg"),
    ),
    ("cpp", include_str!("../../assets/icons/material/cpp.svg")),
    (
        "csharp",
        include_str!("../../assets/icons/material/csharp.svg"),
    ),
    ("css", include_str!("../../assets/icons/material/css.svg")),
    (
        "database",
        include_str!("../../assets/icons/material/database.svg"),
    ),
    (
        "docker",
        include_str!("../../assets/icons/material/docker.svg"),
    ),
    (
        "document",
        include_str!("../../assets/icons/material/document.svg"),
    ),
    ("file", include_str!("../../assets/icons/material/file.svg")),
    (
        "folder-base",
        include_str!("../../assets/icons/material/folder-base.svg"),
    ),
    (
        "folder-base-open",
        include_str!("../../assets/icons/material/folder-base-open.svg"),
    ),
    (
        "folder-components",
        include_str!("../../assets/icons/material/folder-components.svg"),
    ),
    (
        "folder-components-open",
        include_str!("../../assets/icons/material/folder-components-open.svg"),
    ),
    (
        "folder-config",
        include_str!("../../assets/icons/material/folder-config.svg"),
    ),
    (
        "folder-config-open",
        include_str!("../../assets/icons/material/folder-config-open.svg"),
    ),
    (
        "folder-dist",
        include_str!("../../assets/icons/material/folder-dist.svg"),
    ),
    (
        "folder-dist-open",
        include_str!("../../assets/icons/material/folder-dist-open.svg"),
    ),
    (
        "folder-docs",
        include_str!("../../assets/icons/material/folder-docs.svg"),
    ),
    (
        "folder-docs-open",
        include_str!("../../assets/icons/material/folder-docs-open.svg"),
    ),
    (
        "folder-github",
        include_str!("../../assets/icons/material/folder-github.svg"),
    ),
    (
        "folder-github-open",
        include_str!("../../assets/icons/material/folder-github-open.svg"),
    ),
    (
        "folder-images",
        include_str!("../../assets/icons/material/folder-images.svg"),
    ),
    (
        "folder-images-open",
        include_str!("../../assets/icons/material/folder-images-open.svg"),
    ),
    (
        "folder-lib",
        include_str!("../../assets/icons/material/folder-lib.svg"),
    ),
    (
        "folder-lib-open",
        include_str!("../../assets/icons/material/folder-lib-open.svg"),
    ),
    (
        "folder-node",
        include_str!("../../assets/icons/material/folder-node.svg"),
    ),
    (
        "folder-node-open",
        include_str!("../../assets/icons/material/folder-node-open.svg"),
    ),
    (
        "folder-scripts",
        include_str!("../../assets/icons/material/folder-scripts.svg"),
    ),
    (
        "folder-scripts-open",
        include_str!("../../assets/icons/material/folder-scripts-open.svg"),
    ),
    (
        "folder-src",
        include_str!("../../assets/icons/material/folder-src.svg"),
    ),
    (
        "folder-src-open",
        include_str!("../../assets/icons/material/folder-src-open.svg"),
    ),
    (
        "folder-target",
        include_str!("../../assets/icons/material/folder-target.svg"),
    ),
    (
        "folder-target-open",
        include_str!("../../assets/icons/material/folder-target-open.svg"),
    ),
    (
        "folder-test",
        include_str!("../../assets/icons/material/folder-test.svg"),
    ),
    (
        "folder-test-open",
        include_str!("../../assets/icons/material/folder-test-open.svg"),
    ),
    ("git", include_str!("../../assets/icons/material/git.svg")),
    ("go", include_str!("../../assets/icons/material/go.svg")),
    (
        "go-mod",
        include_str!("../../assets/icons/material/go-mod.svg"),
    ),
    ("h", include_str!("../../assets/icons/material/h.svg")),
    ("hpp", include_str!("../../assets/icons/material/hpp.svg")),
    ("html", include_str!("../../assets/icons/material/html.svg")),
    (
        "image",
        include_str!("../../assets/icons/material/image.svg"),
    ),
    ("java", include_str!("../../assets/icons/material/java.svg")),
    (
        "javascript",
        include_str!("../../assets/icons/material/javascript.svg"),
    ),
    ("json", include_str!("../../assets/icons/material/json.svg")),
    (
        "kotlin",
        include_str!("../../assets/icons/material/kotlin.svg"),
    ),
    (
        "license",
        include_str!("../../assets/icons/material/license.svg"),
    ),
    ("lock", include_str!("../../assets/icons/material/lock.svg")),
    ("lua", include_str!("../../assets/icons/material/lua.svg")),
    (
        "makefile",
        include_str!("../../assets/icons/material/makefile.svg"),
    ),
    (
        "markdown",
        include_str!("../../assets/icons/material/markdown.svg"),
    ),
    (
        "nodejs",
        include_str!("../../assets/icons/material/nodejs.svg"),
    ),
    ("pdf", include_str!("../../assets/icons/material/pdf.svg")),
    ("php", include_str!("../../assets/icons/material/php.svg")),
    (
        "python",
        include_str!("../../assets/icons/material/python.svg"),
    ),
    (
        "react",
        include_str!("../../assets/icons/material/react.svg"),
    ),
    (
        "react_ts",
        include_str!("../../assets/icons/material/react_ts.svg"),
    ),
    (
        "readme",
        include_str!("../../assets/icons/material/readme.svg"),
    ),
    ("ruby", include_str!("../../assets/icons/material/ruby.svg")),
    ("rust", include_str!("../../assets/icons/material/rust.svg")),
    ("sass", include_str!("../../assets/icons/material/sass.svg")),
    (
        "svelte",
        include_str!("../../assets/icons/material/svelte.svg"),
    ),
    ("svg", include_str!("../../assets/icons/material/svg.svg")),
    (
        "swift",
        include_str!("../../assets/icons/material/swift.svg"),
    ),
    ("toml", include_str!("../../assets/icons/material/toml.svg")),
    (
        "toml_light",
        include_str!("../../assets/icons/material/toml_light.svg"),
    ),
    ("tune", include_str!("../../assets/icons/material/tune.svg")),
    (
        "typescript",
        include_str!("../../assets/icons/material/typescript.svg"),
    ),
    (
        "typescript-def",
        include_str!("../../assets/icons/material/typescript-def.svg"),
    ),
    ("vue", include_str!("../../assets/icons/material/vue.svg")),
    ("xml", include_str!("../../assets/icons/material/xml.svg")),
    ("yaml", include_str!("../../assets/icons/material/yaml.svg")),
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
