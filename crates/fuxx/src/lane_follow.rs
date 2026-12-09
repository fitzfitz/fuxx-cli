//! Following a file as it grows (M11ar: agy writes each subagent's steps to its own transcript):
//! the bytes added since the last read, cut into whole lines. Pure; the agent tab polls.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// The most read at once (a big burst is read over several polls).
pub const MAX_READ: usize = 1024 * 1024;

/// Where a followed file was read to, and a line not yet ended.
#[derive(Default)]
pub struct Tail {
    pub offset: u64,
    partial: Vec<u8>,
}

impl Tail {
    /// `bytes` read at `offset`: the whole lines they end (without their newline); a line still
    /// being written waits for the rest.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<String> {
        self.offset += bytes.len() as u64;
        self.partial.extend_from_slice(bytes);
        let mut lines = Vec::new();
        while let Some(at) = self.partial.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.partial.drain(..=at).collect();
            let line = String::from_utf8_lossy(&line[..line.len() - 1]);
            let line = line.trim_end_matches('\r');
            if !line.is_empty() {
                lines.push(line.to_string());
            }
        }
        lines
    }
}

/// At most `max` bytes of `path` from `from` on. A file not there yet reads nothing; a file
/// shorter than `from` (rewritten) is an error: its tail stops.
pub fn read_new(path: &Path, from: u64, max: usize) -> std::io::Result<Vec<u8>> {
    let mut file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let len = file.metadata()?.len();
    if len < from {
        return Err(std::io::Error::other("the file got shorter"));
    }
    file.seek(SeekFrom::Start(from))?;
    let mut out = Vec::new();
    file.take(max as u64).read_to_end(&mut out)?;
    Ok(out)
}

#[cfg(test)]
#[path = "lane_follow_tests.rs"]
mod tests;
