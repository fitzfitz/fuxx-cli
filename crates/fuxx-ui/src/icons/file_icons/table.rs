//! Which logo a name gets (pure): the Material set's own names for a chosen subset — exact file
//! names, extensions (the longest first) and folder names. All lowercase.

/// Whole file names.
pub(super) const FILE_NAMES: &[(&str, &str)] = &[
    ("cargo.toml", "toml"),
    ("cargo.lock", "lock"),
    ("package.json", "nodejs"),
    ("package-lock.json", "nodejs"),
    ("readme", "readme"),
    ("readme.md", "readme"),
    ("license", "license"),
    ("license.md", "license"),
    ("license.txt", "license"),
    ("licence", "license"),
    ("dockerfile", "docker"),
    ("docker-compose.yml", "docker"),
    ("compose.yaml", "docker"),
    ("makefile", "makefile"),
    (".gitignore", "git"),
    (".gitattributes", "git"),
    (".gitmodules", "git"),
    (".env", "tune"),
    (".env.local", "tune"),
    (".env.example", "tune"),
    ("go.mod", "go-mod"),
    ("go.sum", "go-mod"),
];

/// Extensions (what follows a dot).
pub(super) const EXTENSIONS: &[(&str, &str)] = &[
    ("d.ts", "typescript-def"),
    ("rs", "rust"),
    ("ts", "typescript"),
    ("mts", "typescript"),
    ("cts", "typescript"),
    ("tsx", "react_ts"),
    ("js", "javascript"),
    ("mjs", "javascript"),
    ("cjs", "javascript"),
    ("jsx", "react"),
    ("py", "python"),
    ("pyi", "python"),
    ("go", "go"),
    ("rb", "ruby"),
    ("swift", "swift"),
    ("kt", "kotlin"),
    ("kts", "kotlin"),
    ("java", "java"),
    ("c", "c"),
    ("h", "h"),
    ("cpp", "cpp"),
    ("cc", "cpp"),
    ("cxx", "cpp"),
    ("hpp", "hpp"),
    ("hh", "hpp"),
    ("hxx", "hpp"),
    ("cs", "csharp"),
    ("php", "php"),
    ("lua", "lua"),
    ("sh", "console"),
    ("bash", "console"),
    ("zsh", "console"),
    ("fish", "console"),
    ("html", "html"),
    ("htm", "html"),
    ("css", "css"),
    ("scss", "sass"),
    ("sass", "sass"),
    ("vue", "vue"),
    ("svelte", "svelte"),
    ("sql", "database"),
    ("json", "json"),
    ("jsonc", "json"),
    ("yaml", "yaml"),
    ("yml", "yaml"),
    ("toml", "toml"),
    ("xml", "xml"),
    ("lock", "lock"),
    ("md", "markdown"),
    ("markdown", "markdown"),
    ("txt", "document"),
    ("pdf", "pdf"),
    ("png", "image"),
    ("jpg", "image"),
    ("jpeg", "image"),
    ("gif", "image"),
    ("webp", "image"),
    ("ico", "image"),
    ("bmp", "image"),
    ("svg", "svg"),
    ("env", "tune"),
];

/// Folder names (closed; the open logo is the same name + "-open").
pub(super) const FOLDERS: &[(&str, &str)] = &[
    ("src", "folder-src"),
    ("test", "folder-test"),
    ("tests", "folder-test"),
    ("__tests__", "folder-test"),
    ("spec", "folder-test"),
    ("assets", "folder-images"),
    ("images", "folder-images"),
    ("img", "folder-images"),
    ("icons", "folder-images"),
    ("docs", "folder-docs"),
    ("doc", "folder-docs"),
    ("scripts", "folder-scripts"),
    (".github", "folder-github"),
    ("node_modules", "folder-node"),
    ("target", "folder-target"),
    ("dist", "folder-dist"),
    ("build", "folder-dist"),
    ("out", "folder-dist"),
    ("config", "folder-config"),
    (".config", "folder-config"),
    ("lib", "folder-lib"),
    ("components", "folder-components"),
];

/// `table`'s logo for `key`.
fn find(table: &[(&str, &'static str)], key: &str) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// A file's logo name: its whole name, else its longest known extension, else none.
pub(super) fn file(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    find(FILE_NAMES, &lower).or_else(|| {
        lower
            .char_indices()
            .filter(|&(i, c)| c == '.' && i > 0)
            .find_map(|(i, _)| find(EXTENSIONS, &lower[i + 1..]))
    })
}

/// A folder's closed logo name, if its name is known.
pub(super) fn folder(name: &str) -> Option<&'static str> {
    find(FOLDERS, &name.to_lowercase())
}
