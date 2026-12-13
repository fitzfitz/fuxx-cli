//! Download a plugin, unpack it and check it. This is the only plugin code that touches the
//! network or runs `curl`, `tar`, `ditto` and `shasum`; everything else is pure. The network is
//! behind `Net` so tests can serve archives from disk.

use crate::manifest::{self as plugin_manifest, MANIFEST, Manifest};
use crate::source::{self as plugin_source, ArchiveKind, Download, Installed, Repo};
use fuxx_base::proc::{self, Ran, RunOptions};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// The most a plugin download may weigh: 100 MB.
pub const MAX_BYTES: u64 = 104_857_600;

/// The most a plugin may unpack to: 500 MB (your call, 2026-11-13). A small archive can expand
/// enormously, and fuxx unpacks before it asks, so the size is read from the archive's own
/// listing first and nothing is written when it's over.
pub const MAX_UNPACKED: u64 = 524_288_000;

/// What a plugin over `MAX_UNPACKED` says.
pub const UNPACKS_TOO_BIG: &str = "This plugin unpacks to over 500 MB, so fuxx won't install it.";

const CANT_UNPACK: &str = "fuxx couldn't unpack this plugin.";
/// What an unpack still running at `UNPACK_CAP` says (it was stopped).
const UNPACK_TOO_SLOW: &str = "Unpacking this plugin took over 2 minutes, so fuxx stopped it.";

#[derive(Clone, Debug, PartialEq)]
pub enum FetchError {
    Offline,
    Status(u16),
    TooBig,
}

/// What fuxx needs from the network. A trait so tests never go online.
pub trait Net {
    fn get(&self, url: &str) -> Result<String, FetchError>;
    fn download(&self, url: &str, to: &Path) -> Result<(), FetchError>;
}

/// The real network: `curl`, which ships with macOS.
pub struct Curl;

/// Reads curl's output (body, a newline, then `%{http_code}`). The code matters here, since a
/// 404 means "no release" and a 403 means "rate limited", so it is kept rather than flattened.
fn answer(succeeded: bool, stdout: &str) -> Result<String, FetchError> {
    let Some((body, code)) = stdout.rsplit_once('\n') else {
        return Err(FetchError::Offline);
    };
    let Ok(code) = code.trim().parse::<u16>() else {
        return Err(FetchError::Offline);
    };
    match code {
        200..=299 if succeeded => Ok(body.to_string()),
        100..=199 | 300..=599 => Err(FetchError::Status(code)),
        _ => Err(FetchError::Offline),
    }
}

/// The cap on a curl call: above curl's own `--max-time 60`, so curl's limit is the one that acts and
/// the cap only catches a curl that hangs past it.
pub(crate) const CURL_CAP: Duration = Duration::from_secs(70);

/// The cap on the local tools (`tar -t`, `zipinfo`, `shasum`, `lipo`), which read one file.
pub(crate) const LOCAL_CAP: Duration = Duration::from_secs(30);
/// How long unpacking a download (up to `MAX_UNPACKED`) may take before it is stopped (your call,
/// 2026-12-14: ample for 500 MB on any Mac's disk; a hung unpack fails in reasonable time).
pub(crate) const UNPACK_CAP: Duration = Duration::from_secs(120);

/// curl's arguments: a GET of `url` printing the body, a newline and the HTTP code (`to` None), or
/// a download into `to` printing the code.
pub(crate) fn curl_args(url: &str, to: Option<&Path>) -> Vec<OsString> {
    let mut args: Vec<OsString> = ["-fsSL", "--max-time", "60"].map(OsString::from).into();
    match to {
        None => args.extend(
            [
                "-H",
                "Accept: application/vnd.github+json",
                "-w",
                "\n%{http_code}",
            ]
            .map(OsString::from),
        ),
        Some(to) => {
            args.extend(
                ["--max-filesize", "104857600", "-w", "%{http_code}", "-o"].map(OsString::from),
            );
            args.push(to.into());
        }
    }
    args.extend(["--url", url].map(OsString::from));
    args
}

/// Runs `program` with `args` under `cap` (the one runner, `fuxx_base::proc`): its exit code and
/// stdout, or None when it couldn't start or ran past the cap.
pub(crate) fn run_capped(
    program: &str,
    args: Vec<OsString>,
    cap: Duration,
) -> Option<(Option<i32>, Vec<u8>)> {
    let mut command = Command::new(program);
    command.args(args);
    match proc::run(command, None, &RunOptions::plain(cap)) {
        Ran::Exited(code, (stdout, _)) => Some((code, stdout)),
        Ran::TimedOut | Ran::Failed => None,
    }
}

impl Net for Curl {
    fn get(&self, url: &str) -> Result<String, FetchError> {
        let (code, stdout) = run_capped("/usr/bin/curl", curl_args(url, None), CURL_CAP)
            .ok_or(FetchError::Offline)?;
        answer(code == Some(0), &String::from_utf8_lossy(&stdout))
    }

    fn download(&self, url: &str, to: &Path) -> Result<(), FetchError> {
        let (code, stdout) = run_capped("/usr/bin/curl", curl_args(url, Some(to)), CURL_CAP)
            .ok_or(FetchError::Offline)?;
        if code == Some(0) {
            return Ok(());
        }
        // Exit 63 is curl's "maximum file size exceeded".
        if code == Some(63) {
            return Err(FetchError::TooBig);
        }
        match String::from_utf8_lossy(&stdout).trim().parse::<u16>() {
            Ok(code @ 400..=599) => Err(FetchError::Status(code)),
            _ => Err(FetchError::Offline),
        }
    }
}

/// The sentence shown for a network failure.
pub fn error_text(e: &FetchError) -> String {
    match e {
        FetchError::Offline => {
            "fuxx couldn't reach GitHub. Check your connection and try again.".to_string()
        }
        FetchError::Status(403) | FetchError::Status(429) => {
            "GitHub is limiting requests from this Mac for now. Try again in an hour.".to_string()
        }
        FetchError::Status(code) => format!("GitHub answered {code}. Try again later."),
        FetchError::TooBig => "This plugin is over 100 MB, so fuxx won't download it.".to_string(),
    }
}

/// Finds what to download for a repo: its latest release, else (no release) its newest commit.
pub fn latest(net: &dyn Net, repo: &Repo, chip: &str) -> Result<Download, String> {
    match net.get(&repo.release_api()) {
        Ok(body) => {
            return plugin_source::parse_release(&body)
                .map(|r| plugin_source::from_release(&r, chip));
        }
        Err(FetchError::Status(404)) => {}
        Err(e) => return Err(error_text(&e)),
    }
    match net.get(&repo.head_api()) {
        Ok(body) => {
            let sha = plugin_source::parse_head(&body)?;
            Ok(plugin_source::from_head(repo, &sha))
        }
        Err(FetchError::Status(404)) => Err(format!(
            "There's no public repo at github.com/{}.",
            repo.slug()
        )),
        Err(e) => Err(error_text(&e)),
    }
}

/// A downloaded, unpacked and checked plugin, waiting to be installed.
#[derive(Debug)]
pub struct Staged {
    /// The folder that holds `fuxx-plugin.conf`.
    pub plugin_dir: PathBuf,
    /// The scratch folder holding everything; the caller removes it when done.
    pub work: PathBuf,
    pub manifest: Manifest,
    pub installed: Installed,
}

/// The plugin's root: the folder itself if it holds the manifest, else its only visible
/// subfolder if that does (GitHub tarballs wrap everything in one folder).
pub fn find_plugin_root(dir: &Path) -> Option<PathBuf> {
    if has_manifest(dir) {
        return Some(dir.to_path_buf());
    }
    // Never follow links: an archive could point one at a folder outside itself.
    let mut subs = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|e| e.path());
    let only = subs.next()?;
    if subs.next().is_some() {
        return None;
    }
    has_manifest(&only).then_some(only)
}

/// True when the folder holds a manifest that is a regular file, not a link to somewhere else.
fn has_manifest(dir: &Path) -> bool {
    std::fs::symlink_metadata(dir.join(MANIFEST))
        .map(|m| m.is_file())
        .unwrap_or(false)
}

/// Deletes a scratch folder. An archive can hold read-only folders, which `remove_dir_all`
/// cannot empty, so every folder is made owner-writable first (links are never followed).
pub fn remove_work(work: &Path) {
    crate::store::open_up(work);
    let _ = std::fs::remove_dir_all(work);
}

/// Downloads into a fresh folder under `staging`, checks size and checksum, unpacks and reads
/// the manifest. On any error the scratch folder is removed before returning.
pub fn stage(net: &dyn Net, d: &Download, staging: &Path) -> Result<Staged, String> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|t| t.as_nanos())
        .unwrap_or(0);
    let work = staging.join(format!("{}-{nanos}", std::process::id()));
    let unpacked = work.join("unpacked");
    std::fs::create_dir_all(&unpacked)
        .map_err(|_| "fuxx couldn't unpack this plugin.".to_string())?;
    match stage_in(net, d, &work, &unpacked) {
        Ok((plugin_dir, manifest)) => Ok(Staged {
            plugin_dir,
            work,
            manifest,
            installed: d.installed.clone(),
        }),
        Err(e) => {
            remove_work(&work);
            Err(e)
        }
    }
}

fn stage_in(
    net: &dyn Net,
    d: &Download,
    work: &Path,
    unpacked: &Path,
) -> Result<(PathBuf, Manifest), String> {
    let archive = work.join("archive");
    net.download(&d.url, &archive).map_err(|e| error_text(&e))?;
    // A chunked download has no size header, so the size on disk is what counts.
    let len = std::fs::metadata(&archive)
        .map_err(|_| error_text(&FetchError::Offline))?
        .len();
    if len > MAX_BYTES {
        return Err(error_text(&FetchError::TooBig));
    }
    if let Some(want) = &d.sha256 {
        let got = sha256_of(&archive).unwrap_or_default();
        if !got.eq_ignore_ascii_case(want.trim()) {
            return Err(
                "The download didn't match its checksum, so fuxx didn't install it.".into(),
            );
        }
    }
    too_big_unpacked(&archive, d.kind, MAX_UNPACKED)?;
    let (program, args) = unpack_command(d.kind, &archive, unpacked);
    run_unpack(program, args, UNPACK_CAP)?;
    let root = find_plugin_root(unpacked)
        .ok_or_else(|| format!("This repo isn't a fuxx plugin (it has no {MANIFEST})."))?;
    let text = std::fs::read_to_string(root.join(MANIFEST))
        .map_err(|_| format!("This repo isn't a fuxx plugin (it has no {MANIFEST})."))?;
    let manifest = plugin_manifest::parse(&text).map_err(|e| e.message())?;
    plugin_manifest::check_files(&root, &manifest).map_err(|e| e.message())?;
    Ok((root, manifest))
}

/// The program and arguments that unpack `archive` (of `kind`) into `to`.
fn unpack_command(kind: ArchiveKind, archive: &Path, to: &Path) -> (&'static str, Vec<OsString>) {
    match kind {
        ArchiveKind::Tarball => (
            "/usr/bin/tar",
            vec!["-xzf".into(), archive.into(), "-C".into(), to.into()],
        ),
        ArchiveKind::Zip => (
            "/usr/bin/ditto",
            vec!["-x".into(), "-k".into(), archive.into(), to.into()],
        ),
    }
}

/// Runs an unpack under `cap` (the one runner): Ok when it exits 0; `UNPACK_TOO_SLOW` when it was
/// still running at the cap (and was stopped); `CANT_UNPACK` otherwise.
fn run_unpack(program: &str, args: Vec<OsString>, cap: Duration) -> Result<(), String> {
    let mut command = Command::new(program);
    command.args(args);
    match proc::run(command, None, &RunOptions::plain(cap)) {
        Ran::Exited(Some(0), _) => Ok(()),
        Ran::TimedOut => Err(UNPACK_TOO_SLOW.into()),
        Ran::Exited(..) | Ran::Failed => Err(CANT_UNPACK.into()),
    }
}

/// Refuse an archive whose listed contents add up to more than `cap` bytes; one that can't be
/// listed can't be unpacked either.
fn too_big_unpacked(archive: &Path, kind: ArchiveKind, cap: u64) -> Result<(), String> {
    match unpacked_size(archive, kind) {
        Some(size) if size <= cap => Ok(()),
        Some(_) => Err(UNPACKS_TOO_BIG.into()),
        None => Err(CANT_UNPACK.into()),
    }
}

/// What `archive` would unpack to, from its listing (`tar -tvzf`, `zipinfo -t`), without
/// unpacking it.
fn unpacked_size(archive: &Path, kind: ArchiveKind) -> Option<u64> {
    let (program, flag) = match kind {
        ArchiveKind::Tarball => ("/usr/bin/tar", "-tvzf"),
        ArchiveKind::Zip => ("/usr/bin/zipinfo", "-t"),
    };
    let (code, stdout) = run_capped(program, vec![flag.into(), archive.into()], LOCAL_CAP)?;
    if code != Some(0) {
        return None;
    }
    let text = String::from_utf8_lossy(&stdout);
    match kind {
        ArchiveKind::Tarball => tar_listing_size(&text),
        ArchiveKind::Zip => zipinfo_total(&text),
    }
}

/// The sum of the sizes in a `tar -tv` listing (the fifth column); None if a line isn't one.
fn tar_listing_size(listing: &str) -> Option<u64> {
    listing
        .lines()
        .filter(|l| !l.trim().is_empty())
        .try_fold(0u64, |sum, line| {
            let size: u64 = line.split_whitespace().nth(4)?.parse().ok()?;
            sum.checked_add(size)
        })
}

/// The "N bytes uncompressed" total from `zipinfo -t`.
fn zipinfo_total(out: &str) -> Option<u64> {
    out.split(',')
        .find(|part| part.trim_end().ends_with("bytes uncompressed"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

fn sha256_of(file: &Path) -> Option<String> {
    let (_, stdout) = run_capped(
        "/usr/bin/shasum",
        vec!["-a".into(), "256".into(), file.into()],
        LOCAL_CAP,
    )?;
    let text = String::from_utf8_lossy(&stdout).to_string();
    text.split_whitespace().next().map(str::to_string)
}

#[cfg(test)]
#[path = "fetch_tests.rs"]
mod tests;
