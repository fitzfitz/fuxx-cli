//! M10b: the private folder for shared ssh connections (`/tmp/fuxx-<uid>`) and the health
//! check of a shared connection before it is reused. No GPUI.

use std::ffi::OsStr;
use std::io;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// `base/fuxx-<uid>`, created 0700. Refuses (Err) anything that isn't a real folder owned by
/// `uid` with mode 0700, such as a symlink or a folder someone else made first.
pub fn control_dir_in(base: &Path, uid: u32) -> io::Result<PathBuf> {
    let dir = base.join(format!("fuxx-{uid}"));
    match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    // Look at the entry itself, not what a symlink points to.
    let meta = std::fs::symlink_metadata(&dir)?;
    let refuse = |why: &str| {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{} {why}", dir.display()),
        ))
    };
    if !meta.is_dir() {
        return refuse("is not a real folder");
    }
    if meta.uid() != uid {
        return refuse("belongs to another user");
    }
    if meta.permissions().mode() & 0o777 != 0o700 {
        return refuse("is not private (mode 0700)");
    }
    Ok(dir)
}

/// The shared-connection folder under `/tmp`. Logs one line and returns `None` if it can't be
/// used; ssh is then run without the reuse options.
pub fn control_dir() -> Option<PathBuf> {
    let uid = crate::private_socket::current_uid();
    match control_dir_in(Path::new("/tmp"), uid) {
        Ok(dir) => Some(dir),
        Err(err) => {
            eprintln!("[fuxx] ssh: not sharing connections: {err}");
            None
        }
    }
}

/// `ensure_healthy_with` using the `ssh` on the PATH.
pub fn ensure_healthy(host: &str, dir: &Path, timeout: Duration) {
    ensure_healthy_with(OsStr::new("ssh"), host, dir, timeout)
}

/// Ask the shared connection for `host` if it is alive (`program -O check`). If not, or it
/// doesn't answer within `timeout`, tell it to exit and remove any socket file in `dir` that
/// refuses connections, so ssh starts a fresh one. One that doesn't answer is hung, and its
/// socket may still accept (into the kernel's queue), so this host's own socket is removed
/// too. Blocks, so call it off the UI thread.
pub fn ensure_healthy_with(program: &OsStr, host: &str, dir: &Path, timeout: Duration) {
    ensure_healthy_capped(program, host, dir, timeout, EXIT_CAP, RESOLVE_CAP)
}

/// `ensure_healthy_with` with the caps of the follow-up `-O exit` and `-G` calls given, so a
/// test can allow them time that a loaded machine needs.
fn ensure_healthy_capped(
    program: &OsStr,
    host: &str,
    dir: &Path,
    timeout: Duration,
    exit_cap: Duration,
    resolve_cap: Duration,
) {
    let mut control_path = dir.as_os_str().to_owned();
    control_path.push("/%C");
    let run = |operation: &str, cap: Duration| {
        let mut command = Command::new(program);
        command
            .arg("-o")
            .arg(format!("ControlPath={}", control_path.to_string_lossy()))
            .args(["-O", operation, "--", host]);
        crate::ssh_hosts::run_capped(&mut command, cap)
    };
    let check = run("check", timeout);
    if check.as_ref().is_some_and(|(status, _)| status.success()) {
        return;
    }
    let _ = run("exit", exit_cap);
    if check.is_none() {
        // Hung: where its socket is, as ssh expands `%C` for this host.
        let mut command = Command::new(program);
        command
            .arg("-G")
            .arg("-o")
            .arg(format!("ControlPath={}", control_path.to_string_lossy()))
            .args(["--", host]);
        let socket = crate::ssh_hosts::run_capped(&mut command, resolve_cap)
            .filter(|(status, _)| status.success())
            .and_then(|(_, text)| host_socket(&text, dir));
        if let Some(socket) = socket
            && std::fs::symlink_metadata(&socket).is_ok_and(|m| m.file_type().is_socket())
        {
            let _ = std::fs::remove_file(&socket);
        }
    }
    remove_dead_sockets(dir);
}

/// The `controlpath` in `ssh -G` output, if it is a file right in `dir` (ours); none for
/// `none` or anywhere else.
fn host_socket(text: &str, dir: &Path) -> Option<PathBuf> {
    let path = text.lines().find_map(|line| {
        let (key, value) = line.split_once(' ')?;
        (key == "controlpath").then(|| PathBuf::from(value.trim()))
    })?;
    // Not `..` (no file name) nor anywhere else.
    path.file_name()?;
    (path.parent() == Some(dir)).then_some(path)
}

/// How long `ssh -G` gets to name a hung connection's socket (it answered quickly before the
/// check: `ssh_program` reads the host's settings first).
const RESOLVE_CAP: Duration = Duration::from_secs(2);

/// How long `-O exit` gets before it is given up on.
const EXIT_CAP: Duration = Duration::from_secs(1);

/// Remove the socket files in `dir` that refuse a connection. Sockets that accept, and files
/// that aren't sockets, stay.
fn remove_dead_sockets(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let is_socket = entry.file_type().is_ok_and(|t| t.is_socket());
        if !is_socket {
            continue;
        }
        let dead = matches!(
            UnixStream::connect(entry.path()),
            Err(e) if matches!(
                e.kind(),
                io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound
            )
        );
        if dead {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
#[path = "ssh_control_tests.rs"]
mod tests;
