//! The bundled fonts and telling CoreText about them. Must not: choose the font in use.

use std::sync::OnceLock;

const JETBRAINS_FAMILY: &str = "JetBrains Mono";

/// The fonts shipped inside the binary: (file name in the cache folder, contents).
const BUNDLED: [(&str, &[u8]); 5] = [
    (
        "SymbolsNerdFontMono-Regular.ttf",
        include_bytes!("../../../../assets/fonts/SymbolsNerdFontMono-Regular.ttf"),
    ),
    (
        "JetBrainsMono-Regular.ttf",
        include_bytes!("../../../../assets/fonts/JetBrainsMono-Regular.ttf"),
    ),
    (
        "JetBrainsMono-Bold.ttf",
        include_bytes!("../../../../assets/fonts/JetBrainsMono-Bold.ttf"),
    ),
    (
        "JetBrainsMono-Italic.ttf",
        include_bytes!("../../../../assets/fonts/JetBrainsMono-Italic.ttf"),
    ),
    (
        "JetBrainsMono-BoldItalic.ttf",
        include_bytes!("../../../../assets/fonts/JetBrainsMono-BoldItalic.ttf"),
    ),
];

/// Write the bundled fonts to `~/Library/Caches/fuxx/` and register them with CoreText for this
/// process. CoreText ignores fonts that only live in GPUI's memory when it picks a fallback for
/// missing glyphs, so they have to be registered files. `installed` is the font list from before
/// registering: when it already has "JetBrains Mono" the user's own copy wins and the bundled
/// JetBrains Mono files are skipped (CoreText would report a duplicate). Returns whether every
/// file it tried is registered.
pub fn register_bundled_fonts(installed: &[String]) -> bool {
    // CoreText reports a second registration of the same file as a failure (error 105, "already
    // registered"). Caching the first result makes later calls return it without re-registering,
    // and without having to decode the CFError. The first call's `installed` decides.
    static RESULT: OnceLock<bool> = OnceLock::new();
    *RESULT.get_or_init(|| {
        // An empty or relative $HOME (which `home` refuses) would write the cache into the current folder.
        let home = fuxx_base::paths::home();
        let Some(home) = home else {
            eprintln!(
                "[fuxx] font: $HOME is unset or not absolute; the bundled fonts are not registered"
            );
            return false;
        };
        let dir = home.join("Library/Caches/fuxx");
        let have_jetbrains = installed.iter().any(|f| f == JETBRAINS_FAMILY);
        let mut all_ok = true;
        for (file, bytes) in BUNDLED {
            if have_jetbrains && file.starts_with("JetBrainsMono-") {
                continue;
            }
            all_ok &= install_and_register(&dir, file, bytes);
        }
        all_ok
    })
}

/// Write `bytes` to `dir/file` (unless a file of the same size is already there) and register it
/// for this process. Logs one `[fuxx] font: …` line on failure.
fn install_and_register(dir: &std::path::Path, file: &str, bytes: &[u8]) -> bool {
    let path = dir.join(file);
    let current = std::fs::metadata(&path).map(|m| m.len()).ok();
    if current != Some(bytes.len() as u64) {
        // Write a temp file and rename it over the target. Rename gives the path a new inode,
        // so another fuxx that has the old file registered or mapped keeps its copy intact,
        // and two instances starting together never see a half-written font.
        let tmp = dir.join(format!("{file}.{}.tmp", std::process::id()));
        let written = std::fs::create_dir_all(dir)
            .and_then(|_| std::fs::write(&tmp, bytes))
            .and_then(|_| std::fs::rename(&tmp, &path));
        if let Err(err) = written {
            let _ = std::fs::remove_file(&tmp);
            eprintln!("[fuxx] font: could not write {}: {err}", path.display());
            return false;
        }
    }
    let ok = register_file(path.as_os_str().as_encoded_bytes());
    if !ok {
        eprintln!("[fuxx] font: CoreText refused {}", path.display());
    }
    ok
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFURLCreateFromFileSystemRepresentation(
        alloc: *const std::ffi::c_void,
        buf: *const u8,
        len: isize,
        is_dir: u8,
    ) -> *const std::ffi::c_void;
    fn CFRelease(cf: *const std::ffi::c_void);
}

#[link(name = "CoreText", kind = "framework")]
unsafe extern "C" {
    fn CTFontManagerRegisterFontsForURL(
        url: *const std::ffi::c_void,
        scope: u32,
        error: *mut *const std::ffi::c_void,
    ) -> u8;
}

/// Register the font file at `path` for this process only (`kCTFontManagerScopeProcess` = 1).
fn register_file(path: &[u8]) -> bool {
    // SAFETY: `path` outlives the call and its length is passed explicitly. The URL is checked
    // for null before use, the error out-pointer may be null, and the URL we created (Create
    // rule) is released exactly once.
    unsafe {
        let url = CFURLCreateFromFileSystemRepresentation(
            std::ptr::null(),
            path.as_ptr(),
            path.len() as isize,
            0,
        );
        if url.is_null() {
            return false;
        }
        let ok = CTFontManagerRegisterFontsForURL(url, 1, std::ptr::null_mut()) != 0;
        CFRelease(url);
        ok
    }
}
