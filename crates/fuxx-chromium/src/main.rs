//! The Chromium plugin's helper (Browser 3, design 2026-12-10 §6), a program fuxx runs: `find` says which Chromes this Mac
//! has, `get` downloads one, `newest` says which that would be, `run` keeps one without a window and passes its DevTools messages on.
//! Must not: speak the DevTools protocol itself (fuxx does), or touch the person's own Chrome profile.

mod find;
mod get;
mod run;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use fuxx_browser::getting::{Finds, Newest};

const USAGE: &str = "usage: fuxx-chromium find [--own DIR]
       fuxx-chromium get --to DIR     (stops when its stdin closes)
       fuxx-chromium newest
       fuxx-chromium run --chrome PATH --profile DIR [--scale N]";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match words[..] {
        ["find"] => finds(None),
        ["find", "--own", own] => finds(Some(Path::new(own))),
        ["get", "--to", to] => gets(Path::new(to)),
        ["newest"] => get::newest().and_then(|version| say(&Newest { version })),
        ["run", ..] => run::Options::read(&args[1..]).and_then(run::run),
        _ => Err(USAGE.to_string()),
    };
    if let Err(why) = done {
        eprintln!("fuxx-chromium: {why}");
        std::process::exit(1);
    }
}

fn finds(own: Option<&Path>) -> Result<(), String> {
    let homes = [Some(PathBuf::from("/")), fuxx_base::paths::home()];
    let folders = homes.into_iter().flatten().map(|h| h.join("Applications"));
    let folders: Vec<PathBuf> = folders.collect();
    let found = find::find(&folders, own);
    say(&Finds { found })
}

fn gets(to: &Path) -> Result<(), String> {
    // Whoever asked for it is gone, or wants it no more.
    std::thread::spawn(|| {
        let _ = std::io::stdin().read_to_end(&mut Vec::new());
        get::stop();
        std::process::exit(1);
    });
    get::get(to, &mut |line| {
        let _ = say(&line);
    });
    Ok(())
}

/// One JSON object, on a line of its own.
fn say(what: &impl serde::Serialize) -> Result<(), String> {
    let line = serde_json::to_string(what).map_err(|e| e.to_string())?;
    let mut out = std::io::stdout().lock();
    writeln!(out, "{line}")
        .and_then(|()| out.flush())
        .map_err(|e| e.to_string())
}
