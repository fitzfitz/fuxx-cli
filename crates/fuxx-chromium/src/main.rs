//! The Chromium plugin's helper (Browser 3, design 2026-12-10 §6), a program fuxx runs: `run` keeps a Chrome without a
//! window and passes its DevTools messages on.
//! Must not: speak the DevTools protocol itself (fuxx does), or touch the person's own Chrome profile.

mod run;

const USAGE: &str = "usage: fuxx-chromium run --chrome PATH --profile DIR [--scale N]";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let done = match args.split_first() {
        Some((first, rest)) if first == "run" => run::Options::read(rest).and_then(run::run),
        _ => Err(USAGE.to_string()),
    };
    if let Err(why) = done {
        eprintln!("fuxx-chromium: {why}");
        std::process::exit(1);
    }
}
