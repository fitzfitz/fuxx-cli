use super::*;

#[test]
fn theme_lookup_order() {
    let dir = fuxx_base::test_temp::dir("fuxx-theme-lookup");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("user")).unwrap();
    std::fs::create_dir_all(dir.join("plug")).unwrap();
    std::fs::write(dir.join("user/Sunset"), "background = #111111\n").unwrap();
    std::fs::write(dir.join("plug/Sunset"), "background = #222222\n").unwrap();
    std::fs::write(dir.join("plug/Dusk"), "background = #333333\n").unwrap();
    let plugin = |name: &str| PluginTheme {
        name: name.into(),
        plugin: "P".into(),
        plugin_id: "p".into(),
        path: dir.join("plug").join(name.split(' ').next().unwrap()),
    };
    let plugins = [plugin("Sunset"), plugin("Dusk")];
    let user = dir.join("user");
    let read = |name: &str| read_theme_text(name, Some(&user), &plugins);
    // the user's file beats a plugin theme of the same name
    assert_eq!(read("Sunset").unwrap(), "background = #111111\n");
    // a plugin theme is read before any built-in
    assert_eq!(read("Dusk").unwrap(), "background = #333333\n");
    // a built-in still reads, and an unknown name does not
    assert_eq!(read("Nord").as_deref(), theme::builtin_theme("Nord"));
    assert!(read("Nord").is_some());
    assert_eq!(read("Nowhere"), None);
    // no user folder: the plugin theme still reads
    assert!(read_theme_text("Sunset", None, &plugins).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}
