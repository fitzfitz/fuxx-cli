//! What fuxx asks of macOS itself: its version (`sw_vers`) and random bytes (`/dev/urandom`). Must not: be called
//! on the UI thread (`macos_version` runs a process).

use std::io::Read;
use std::process::Command;
use std::time::Duration;

/// `sw_vers -productVersion`, trimmed; `None` if it fails or says nothing. Blocks: call it off the UI thread.
pub fn macos_version() -> Option<String> {
    let mut sw_vers = Command::new("sw_vers");
    sw_vers.arg("-productVersion");
    let (ok, out) = crate::proc::run_plain(&mut sw_vers, Duration::from_secs(5))?;
    let version = out.trim().to_string();
    if !ok {
        return None;
    }
    (!version.is_empty()).then_some(version)
}

/// `N` bytes from the system's random source; `None` if it can't be read.
pub fn random_bytes<const N: usize>() -> Option<[u8; N]> {
    let mut bytes = [0u8; N];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .ok()?;
    Some(bytes)
}

#[cfg(test)]
#[path = "os_tests.rs"]
mod tests;
