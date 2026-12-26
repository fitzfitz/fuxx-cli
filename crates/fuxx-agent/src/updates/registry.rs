//! npm's registry: where a package's newest version is asked for, and reading the answer. The address holds the
//! package's name and nothing else.

use fuxx_base::version::{Version, parse_version};
use serde::Deserialize;

/// The address that answers with `package`'s newest version.
pub fn latest_url(package: &str) -> String {
    format!("https://registry.npmjs.org/{package}/latest")
}

#[derive(Deserialize)]
struct Latest {
    version: String,
}

/// The version in the registry's answer; None for a preview or anything else.
pub fn latest_in(body: &str) -> Option<Version> {
    let latest: Latest = serde_json::from_str(body).ok()?;
    parse_version(&latest.version)
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
