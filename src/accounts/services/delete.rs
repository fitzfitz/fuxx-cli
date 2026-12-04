//! Deleting an account's folder (M11aw): only a real folder strictly inside the accounts folder, with no link and no
//! `..` anywhere on the way. Must not: delete anything else, or follow a link.

use std::path::Path;

/// Deletes `folder` and all in it: only a real folder (never a link) strictly inside `root`, with no `..` on the way.
/// One that isn't there is already gone.
pub(crate) fn delete_folder(root: &Path, folder: &Path) -> std::io::Result<()> {
    use std::path::Component;
    let refuse = |why: &str| {
        Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            format!("not deleting {}: {why}", folder.display()),
        ))
    };
    let inside = folder
        .strip_prefix(root)
        .ok()
        .filter(|rest| rest.components().count() > 0)
        .is_some_and(|rest| rest.components().all(|c| matches!(c, Component::Normal(_))));
    if !inside {
        return refuse("not inside the accounts folder");
    }
    // The accounts folder and each folder on the way: real folders, never links (one that isn't there: nothing to
    // delete under it).
    let mut on_the_way = vec![root.to_path_buf()];
    on_the_way.extend(
        folder
            .ancestors()
            .filter(|a| a.starts_with(root) && *a != root)
            .map(Path::to_path_buf),
    );
    on_the_way.sort_by_key(|p| p.components().count());
    for (i, at) in on_the_way.iter().enumerate() {
        let last = i + 1 == on_the_way.len();
        match std::fs::symlink_metadata(at) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
            Ok(meta) if meta.file_type().is_symlink() => return refuse("a link on the way"),
            Ok(meta) if !meta.file_type().is_dir() => return refuse("not a folder"),
            Ok(_) if last => return std::fs::remove_dir_all(folder),
            Ok(_) => {}
        }
    }
    Ok(())
}
