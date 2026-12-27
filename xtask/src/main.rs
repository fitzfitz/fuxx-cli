//! fuxx's repo tasks, run as `cargo xtask <task>` (the alias lives in `.cargo/config.toml`):
//! `size [BASE]` checks the file-size budget against BASE's merge base (default `master`);
//! `tidy [--strict]` reports what the architecture rules still flag; `cycle` counts the app crate's largest
//! circle of modules. Owns argument parsing only.

mod cycle;
mod size;
mod tidy;

use std::path::{Path, PathBuf};

/// The repo's root: the folder above this crate's.
pub(crate) fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask sits inside the repo")
        .to_path_buf()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("size") => size::run(args.get(1).map_or("master", String::as_str)),
        Some("tidy") => tidy::run(args.iter().any(|a| a == "--strict")),
        Some("cycle") => cycle::run(),
        _ => {
            eprintln!("usage: cargo xtask size [BASE] | tidy [--strict] | cycle");
            2
        }
    };
    std::process::exit(code);
}
