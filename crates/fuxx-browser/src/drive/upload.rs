//! A file for a page's file field: read whole, named and typed as the page will see it. Off the UI thread.
//! Must not: read more than a page may get.

use std::fmt;
use std::path::Path;

use fuxx_base::text::base64;

/// The biggest file a page gets.
const MAX_BYTES: u64 = 10 * 1024 * 1024;

/// Types by a file's extension; any other is `application/octet-stream`.
const TYPES: [(&str, &str); 16] = [
    ("css", "text/css"),
    ("csv", "text/csv"),
    ("gif", "image/gif"),
    ("htm", "text/html"),
    ("html", "text/html"),
    ("jpeg", "image/jpeg"),
    ("jpg", "image/jpeg"),
    ("json", "application/json"),
    ("md", "text/markdown"),
    ("mp4", "video/mp4"),
    ("pdf", "application/pdf"),
    ("png", "image/png"),
    ("svg", "image/svg+xml"),
    ("txt", "text/plain"),
    ("webp", "image/webp"),
    ("zip", "application/zip"),
];

#[derive(Clone, PartialEq)]
pub struct Upload {
    pub name: String,
    pub mime: String,
    pub base64: String,
}

impl fmt::Debug for Upload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Upload({:?}, {:?}, …)", self.name, self.mime)
    }
}

impl Upload {
    pub fn read(path: &Path) -> Result<Self, String> {
        let shown = path.display();
        let about = std::fs::metadata(path).map_err(|e| format!("couldn't read {shown}: {e}"))?;
        if !about.is_file() {
            return Err(format!("{shown} is not a file"));
        }
        if about.len() > MAX_BYTES {
            let mb = about.len().div_ceil(1024 * 1024);
            return Err(format!("{shown} is {mb} MB: a page gets files up to 10 MB"));
        }
        let bytes = std::fs::read(path).map_err(|e| format!("couldn't read {shown}: {e}"))?;
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let extension = path.extension().unwrap_or_default().to_string_lossy();
        let mime = TYPES
            .iter()
            .find(|(ending, _)| extension.eq_ignore_ascii_case(ending))
            .map_or("application/octet-stream", |(_, mime)| mime);
        Ok(Self {
            name: name.into_owned(),
            mime: mime.to_string(),
            base64: base64(&bytes),
        })
    }
}

#[cfg(test)]
#[path = "upload_tests.rs"]
mod tests;
