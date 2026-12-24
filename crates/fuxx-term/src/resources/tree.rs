//! The breakdown: each of fuxx's processes under its owner (fuxx itself, or the tab whose
//! shell or agent it descends from), with its footprint and CPU %; and how they read. Pure.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::time::Instant;

use super::{Breakdown, Cost, Owner, OwnerCost, Roots, Row, Sample};
use crate::procs::{Proc, is_known_agent, program_name};

/// 1 MB and 1 GB, as Activity Monitor counts them.
const MB: u64 = 1024 * 1024;
const GB: u64 = 1024 * MB;

/// Every process under the app and the service, each counted once under its nearest root's
/// owner (`Fuxx` above every tab root). Zombies, and processes out of both trees (one whose
/// parent died is launchd's now), count nothing. Owners and their rows: largest first.
pub fn breakdown<T: Clone + Eq + Hash>(
    now: &Sample,
    before: Option<&Sample>,
    roots: &Roots<T>,
) -> Breakdown<T> {
    let by_pid: HashMap<u32, &Proc> = now.procs.iter().map(|p| (p.pid, p)).collect();
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    for p in &now.procs {
        children.entry(p.ppid).or_default().push(p.pid);
    }
    let tab_of: HashMap<u32, &T> = roots.tabs.iter().map(|(pid, t)| (*pid, t)).collect();
    // In the order found, so that equal owners keep a steady order.
    let mut owners: Vec<(Owner<T>, Vec<Row>)> = Vec::new();
    let mut seen = HashSet::new();
    let mut stack: Vec<(u32, Owner<T>)> = std::iter::once(roots.app)
        .chain(roots.service)
        .rev()
        .map(|pid| (pid, Owner::Fuxx))
        .collect();
    while let Some((pid, inherited)) = stack.pop() {
        if !seen.insert(pid) {
            continue;
        }
        let Some(p) = by_pid.get(&pid).filter(|p| !p.is_zombie()) else {
            continue;
        };
        let owner = tab_of
            .get(&pid)
            .map_or(inherited, |t| Owner::Tab((*t).clone()));
        if let Some(usage) = now.usage.get(&pid) {
            // The same process before: same pid, same start (a reused pid is another one).
            let earlier = before.and_then(|b| {
                let was = b.usage.get(&pid).filter(|u| u.started == usage.started)?;
                Some((was.cpu_ns, b.at))
            });
            let row = Row {
                pid,
                name: process_label(&p.args),
                footprint: usage.footprint,
                cpu: cpu_percent((usage.cpu_ns, now.at), earlier),
            };
            match owners.iter_mut().find(|(o, _)| *o == owner) {
                Some((_, rows)) => rows.push(row),
                None => owners.push((owner.clone(), vec![row])),
            }
        }
        for &child in children.get(&pid).into_iter().flatten().rev() {
            stack.push((child, owner.clone()));
        }
    }
    let mut owners: Vec<OwnerCost<T>> = owners
        .into_iter()
        .map(|(owner, mut rows)| {
            rows.sort_by_key(|r| std::cmp::Reverse(r.footprint));
            let cost = Cost {
                footprint: rows.iter().map(|r| r.footprint).sum(),
                cpu: rows.iter().map(|r| r.cpu).sum(),
            };
            OwnerCost { owner, cost, rows }
        })
        .collect();
    owners.sort_by_key(|o| std::cmp::Reverse(o.cost.footprint));
    let total = Cost {
        footprint: owners.iter().map(|o| o.cost.footprint).sum(),
        cpu: owners.iter().map(|o| o.cost.cpu).sum(),
    };
    Breakdown { total, owners }
}

/// CPU % (100 = one core) from a process's CPU time now and before: none before, or less time
/// than before (the pid is another process now), reads 0.
pub fn cpu_percent(now: (u64, Instant), before: Option<(u64, Instant)>) -> f32 {
    let Some((then_ns, then)) = before else {
        return 0.0;
    };
    let wall = now.1.saturating_duration_since(then).as_secs_f64();
    if now.0 < then_ns || wall <= 0.0 {
        return 0.0;
    }
    ((now.0 - then_ns) as f64 / 1e9 / wall * 100.0) as f32
}

/// A footprint as the bar and the popover show it: `411 MB` below 1 GB, `1.8 GB` from it.
pub fn memory_text(bytes: u64) -> String {
    let mb = (bytes as f64 / MB as f64).round();
    if bytes < GB && mb < 1024.0 {
        format!("{mb:.0} MB")
    } else {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    }
}

/// A process as its row names it: a known agent by its name; else its program and the most
/// telling part of its first argument that isn't a flag (`node context7-mcp`, `cargo test`).
pub fn process_label(args: &str) -> String {
    let name = program_name(args);
    if is_known_agent(&name) {
        return name;
    }
    let line = args.split("\\012").next().unwrap_or_default();
    let line = line.split('\n').next().unwrap_or_default();
    let first = line
        .split_whitespace()
        .skip(1)
        .find(|w| !w.starts_with('-'));
    match first.and_then(telling_part) {
        Some(part) => format!("{name} {part}"),
        None => name,
    }
}

/// A path's last part that says something: build folders and entry files (`dist`, `index.js`,
/// `cli.js`) skipped.
fn telling_part(word: &str) -> Option<&str> {
    const FOLDERS: &[&str] = &["dist", "build", "bin", "lib", "src"];
    const FILES: &[&str] = &["index.", "cli.", "main."];
    word.rsplit('/').find(|part| {
        !part.is_empty() && !FOLDERS.contains(part) && !FILES.iter().any(|f| part.starts_with(f))
    })
}
