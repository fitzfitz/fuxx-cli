use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use proptest::prelude::*;

use super::*;
use crate::procs::Proc;

fn proc(pid: u32, ppid: u32, args: &str) -> Proc {
    Proc {
        pid,
        ppid,
        pgid: pid,
        tpgid: 0,
        stat: "S".into(),
        args: args.into(),
    }
}

fn zombie(pid: u32, ppid: u32) -> Proc {
    Proc {
        stat: "Z".into(),
        ..proc(pid, ppid, "<defunct>")
    }
}

const MB: u64 = 1024 * 1024;

/// A sample of `procs`, each `MB × pid / 100` bytes and no CPU time.
fn sample_of(procs: Vec<Proc>, at: Instant) -> Sample {
    let usage = procs
        .iter()
        .map(|p| {
            let usage = Usage {
                footprint: MB * u64::from(p.pid) / 100,
                started: 1,
                ..Usage::default()
            };
            (p.pid, usage)
        })
        .collect();
    Sample::new(at, 1, procs, usage)
}

fn owner_of<T: Clone + Eq + std::hash::Hash>(b: &Breakdown<T>, pid: u32) -> Option<Owner<T>> {
    b.owners
        .iter()
        .find(|o| o.rows.iter().any(|r| r.pid == pid))
        .map(|o| o.owner.clone())
}

#[test]
fn descendants_belong_to_nearest_root() {
    let procs = vec![
        proc(1, 0, "/sbin/launchd"),
        proc(100, 1, "/Applications/fuxx.app/Contents/MacOS/fuxx"),
        proc(200, 100, "claude"),
        proc(300, 200, "node /x/mcp/index.js"),
        proc(400, 300, "sh -c ls"),
        proc(500, 1, "fuxx daemon run"),
        proc(600, 500, "-zsh"),
        proc(700, 600, "cargo test"),
        proc(800, 100, "git status"),
    ];
    let roots = Roots {
        app: 100,
        service: Some(500),
        tabs: vec![(200, 'A'), (600, 'B')],
    };
    let b = breakdown(&sample_of(procs, Instant::now()), None, &roots);
    for pid in [200, 300, 400] {
        assert_eq!(owner_of(&b, pid), Some(Owner::Tab('A')), "pid {pid}");
    }
    for pid in [600, 700] {
        assert_eq!(owner_of(&b, pid), Some(Owner::Tab('B')), "pid {pid}");
    }
    for pid in [100, 500, 800] {
        assert_eq!(owner_of(&b, pid), Some(Owner::Fuxx), "pid {pid}");
    }
    assert_eq!(owner_of(&b, 1), None);
}

#[test]
fn unknown_service_shell_counts_under_fuxx() {
    let procs = vec![
        proc(100, 1, "fuxx"),
        proc(500, 1, "fuxx daemon run"),
        proc(600, 500, "-zsh"),
    ];
    let roots: Roots<char> = Roots {
        app: 100,
        service: Some(500),
        tabs: vec![],
    };
    let b = breakdown(&sample_of(procs, Instant::now()), None, &roots);
    assert_eq!(owner_of(&b, 600), Some(Owner::Fuxx));
}

#[test]
fn zombie_counts_nothing() {
    let procs = vec![proc(100, 1, "fuxx"), zombie(900, 100)];
    let roots: Roots<char> = Roots {
        app: 100,
        service: None,
        tabs: vec![],
    };
    let b = breakdown(&sample_of(procs, Instant::now()), None, &roots);
    assert_eq!(owner_of(&b, 900), None);
    assert_eq!(b.total.footprint, MB);
}

#[test]
fn orphan_reparented_to_launchd_is_not_counted() {
    let procs = vec![proc(100, 1, "fuxx"), proc(300, 1, "node orphan.js")];
    let roots: Roots<char> = Roots {
        app: 100,
        service: None,
        tabs: vec![],
    };
    let b = breakdown(&sample_of(procs, Instant::now()), None, &roots);
    assert_eq!(owner_of(&b, 300), None);
    assert_eq!(b.total.footprint, MB);
}

#[test]
fn owners_and_rows_are_largest_first() {
    let procs = vec![
        proc(100, 1, "fuxx"),
        proc(200, 100, "claude"),
        proc(900, 200, "node big.js"),
        proc(300, 100, "-zsh"),
    ];
    let roots = Roots {
        app: 100,
        service: None,
        tabs: vec![(200, 'A'), (300, 'B')],
    };
    let b = breakdown(&sample_of(procs, Instant::now()), None, &roots);
    let order: Vec<Owner<char>> = b.owners.iter().map(|o| o.owner).collect();
    assert_eq!(order, vec![Owner::Tab('A'), Owner::Tab('B'), Owner::Fuxx]);
    let rows: Vec<u32> = b.owners[0].rows.iter().map(|r| r.pid).collect();
    assert_eq!(rows, vec![900, 200]);
}

#[test]
fn cpu_comes_from_the_same_pid_before() {
    let t0 = Instant::now();
    let t1 = t0 + Duration::from_secs(1);
    let procs = vec![proc(100, 1, "fuxx")];
    let mut before = sample_of(procs.clone(), t0);
    before.usage.get_mut(&100).unwrap().cpu_ns = 1_000_000_000;
    let mut now = sample_of(procs, t1);
    now.usage.get_mut(&100).unwrap().cpu_ns = 1_250_000_000;
    let roots: Roots<char> = Roots {
        app: 100,
        service: None,
        tabs: vec![],
    };
    let b = breakdown(&now, Some(&before), &roots);
    assert!((b.total.cpu - 25.0).abs() < 0.01, "{}", b.total.cpu);
}

#[test]
fn cpu_ignores_another_process_on_the_same_pid() {
    let t0 = Instant::now();
    let t1 = t0 + Duration::from_secs(1);
    let procs = vec![proc(100, 1, "fuxx")];
    let mut before = sample_of(procs.clone(), t0);
    before.usage.get_mut(&100).unwrap().cpu_ns = 1_000_000_000;
    let mut now = sample_of(procs, t1);
    let usage = now.usage.get_mut(&100).unwrap();
    // A process started since, on the old one's pid, already past its CPU time.
    usage.cpu_ns = 1_500_000_000;
    usage.started = 2;
    let roots: Roots<char> = Roots {
        app: 100,
        service: None,
        tabs: vec![],
    };
    let b = breakdown(&now, Some(&before), &roots);
    let cpu = b.total.cpu;
    assert!(
        (cpu - 150.0).abs() < 0.01,
        "{cpu}: all its own, not the 50 past the other's"
    );
}

#[test]
fn memory_text_formats() {
    assert_eq!(memory_text(0), "0 MB");
    assert_eq!(memory_text(431_000_000), "411 MB");
    assert_eq!(memory_text(1_932_735_283), "1.8 GB");
}

#[test]
fn process_label_names() {
    assert_eq!(
        process_label("node /x/y/context7-mcp/dist/index.js --stdio"),
        "node context7-mcp"
    );
    assert_eq!(process_label("/bin/zsh -l"), "zsh");
    assert_eq!(
        process_label("node /u/lib/node_modules/@anthropic-ai/claude-code/cli.js"),
        "claude"
    );
    assert_eq!(process_label("cargo test -p fuxx"), "cargo test");
}

#[test]
fn rusage_reads_self() {
    let usage = read_usage(std::process::id()).expect("our own usage");
    assert!(usage.footprint > MB, "{}", usage.footprint);
    assert!(usage.cpu_ns > 0);
    rusage::check_layout();
    mac::check_layout();
}

/// A random tree under the app: each process's parent is an earlier one (or launchd, 1);
/// some processes are tab roots.
fn tree() -> impl Strategy<Value = (Vec<Proc>, Vec<(u32, u32)>)> {
    prop::collection::vec(
        (any::<prop::sample::Index>(), any::<bool>(), any::<bool>()),
        0..40,
    )
    .prop_map(|spec| {
        let mut procs = vec![proc(100, 1, "fuxx")];
        let mut roots = Vec::new();
        for (i, (parent, is_root, is_zombie)) in spec.into_iter().enumerate() {
            let pid = 1000 + i as u32;
            let parents: Vec<u32> = std::iter::once(1)
                .chain(procs.iter().map(|p| p.pid))
                .collect();
            let ppid = parents[parent.index(parents.len())];
            procs.push(if is_zombie {
                zombie(pid, ppid)
            } else {
                proc(pid, ppid, "x")
            });
            if is_root {
                roots.push((pid, pid));
            }
        }
        (procs, roots)
    })
}

proptest! {
    #[test]
    fn parts_sum_to_total((procs, tabs) in tree()) {
        let roots = Roots { app: 100, service: None, tabs };
        let b = breakdown(&sample_of(procs, Instant::now()), None, &roots);
        let sum: u64 = b.owners.iter().map(|o| o.cost.footprint).sum();
        prop_assert_eq!(sum, b.total.footprint);
        let mut seen = std::collections::HashSet::new();
        for o in &b.owners {
            prop_assert_eq!(o.cost.footprint, o.rows.iter().map(|r| r.footprint).sum::<u64>());
            for r in &o.rows {
                prop_assert!(seen.insert(r.pid), "pid {} counted twice", r.pid);
            }
        }
    }
}

/// The CPU time is in nanoseconds on this Mac (Apple silicon's Mach units are 125/3 ns): a
/// 300 ms spin adds at least 250 ms and no more than every core's share of the wall time.
#[test]
fn cpu_time_is_in_nanoseconds() {
    let me = std::process::id();
    let before = read_usage(me).expect("before").cpu_ns;
    let start = Instant::now();
    let mut x = 0u64;
    while start.elapsed() < Duration::from_millis(300) {
        x = std::hint::black_box(x.wrapping_add(1));
    }
    let wall = start.elapsed().as_nanos() as u64;
    let spent = read_usage(me).expect("after").cpu_ns - before;
    let cores = std::thread::available_parallelism().map_or(8, |n| n.get()) as u64;
    assert!(spent >= 250_000_000, "{spent} ns for a 300 ms spin");
    assert!(
        spent <= wall * cores,
        "{spent} ns in {wall} ns of wall time"
    );
}

#[test]
fn start_time_is_read_and_steady() {
    let me = std::process::id();
    let first = read_usage(me).expect("first").started;
    assert_ne!(first, 0, "this process's start time");
    assert_eq!(read_usage(me).expect("again").started, first);
}

/// Seconds of CPU `sh -c script` and its children used, by what the kernel told this process (`wait4`), beside what
/// `breakdown` counted for them between the samples taken while the shell stayed.
#[test]
fn programs_that_ended_between_two_samples_are_counted() {
    use std::process::{Command, Stdio};
    let me = std::process::id();
    // A child that spins and ends, then one the shell doesn't collect at once; the shell stays.
    let spin = "i=0; while [ $i -lt 400000 ]; do i=$((i+1)); done";
    let script = format!("read a; /bin/sh -c '{spin}'; echo done; read b");
    let mut shell = Command::new("/bin/sh")
        .args(["-c", &script])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("a shell");
    let roots = Roots {
        app: me,
        service: None,
        tabs: vec![(shell.id(), 'S')],
    };
    let before = sample(me, None, &HashMap::new()).expect("before");
    let mut stdin = shell.stdin.take().expect("its input");
    std::io::Write::write_all(&mut stdin, b"go\n").expect("told to go");
    let mut out = std::io::BufReader::new(shell.stdout.take().expect("its output"));
    let mut line = String::new();
    std::io::BufRead::read_line(&mut out, &mut line).expect("it is done");
    let now = sample(me, None, &before.known()).expect("after");
    let was = read_usage(shell.id()).expect("the shell");
    let exact = (was.cpu_ns + was.children_ns) as f64 / 1e9;
    drop(stdin);
    shell.wait().expect("the shell ends");
    let b = breakdown(&now, Some(&before), &roots);
    let tab = b.owners.iter().find(|o| o.owner == Owner::Tab('S'));
    let row = &tab.expect("the shell's tab").rows[0];
    let wall = now.at.duration_since(before.at).as_secs_f64();
    let counted = f64::from(row.cpu) / 100.0 * wall;
    assert!(exact > 0.1, "it spun for {exact} s");
    assert!(
        (counted - exact).abs() < exact * 0.1,
        "{counted} s of {exact}"
    );
    assert!(row.ended > row.cpu * 0.8, "most of it is the ended one's");
}

/// A process that ended and isn't collected yet still says what it used, so nothing is counted twice when its parent
/// collects it.
#[test]
fn a_zombie_still_says_its_time() {
    let spin = "i=0; while [ $i -lt 200000 ]; do i=$((i+1)); done";
    let mut child = std::process::Command::new("/bin/sh")
        .args(["-c", spin])
        .spawn()
        .expect("a child");
    let dead = |pid: u32| {
        let table = crate::procs::ps_table().expect("ps");
        table.iter().any(|p| p.pid == pid && p.is_zombie())
    };
    let end = Instant::now() + Duration::from_secs(20);
    while !dead(child.id()) {
        assert!(Instant::now() < end, "it never ended");
        std::thread::sleep(Duration::from_millis(50));
    }
    let used = read_usage(child.id()).map(|u| u.cpu_ns);
    child.wait().expect("collected");
    assert!(used.is_some_and(|ns| ns > 50_000_000), "{used:?}");
}

#[test]
fn one_out_of_the_tree_but_running_is_elsewhere() {
    let me = std::process::id();
    let mut other = std::process::Command::new("/bin/sleep")
        .arg("30")
        .spawn()
        .expect("a sleeper");
    let started = read_usage(other.id()).expect("its start").started;
    // Its own tree's root is the sleeper; `me` is known from before and out of it.
    let mine = read_usage(me).expect("mine").started;
    let known = HashMap::from([(me, mine), (other.id(), started), (4_000_000, 1)]);
    let now = sample(other.id(), None, &known).expect("a sample");
    other.kill().expect("ended");
    other.wait().expect("collected");
    assert_eq!(now.elsewhere, HashSet::from([me]));
    assert!(now.mark > started && now.mac.is_some());
}

/// `top` is root's: refused.
#[test]
fn one_macos_wont_tell_of_is_refused() {
    let mut top = std::process::Command::new("/usr/bin/top")
        .args(["-l", "0", "-s", "5"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("top");
    let end = Instant::now() + Duration::from_secs(20);
    let now = loop {
        let now = sample(std::process::id(), None, &HashMap::new()).expect("a sample");
        if now.refused.contains(&top.id()) || Instant::now() > end {
            break now;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    top.kill().expect("ended");
    top.wait().expect("collected");
    // (Other tests' `ps` may run just now.)
    assert!(now.refused.contains(&top.id()));
    assert!(!now.refused.contains(&std::process::id()));
    assert!(!now.usage.contains_key(&top.id()));
}

/// Whatever a read gets wrong, 100% stays the whole Mac, and each owner keeps its share.
#[test]
fn no_read_is_more_than_the_mac() {
    let at = Instant::now();
    let read = |at: Instant, secs: [u64; 2]| {
        let mut s = sample_of(vec![proc(100, 1, "fuxx"), proc(200, 100, "zsh")], at);
        for (pid, secs) in [100, 200].into_iter().zip(secs) {
            s.usage.get_mut(&pid).expect("its usage").cpu_ns = secs * 1_000_000_000;
        }
        s.mac = Some(MacRead {
            cores: 4,
            ticks: [0; 4],
            memory_used: 0,
            memory_total: 0,
        });
        s
    };
    let roots = Roots {
        app: 100,
        service: None,
        tabs: vec![(200, 'A')],
    };
    let before = read(at, [0, 0]);
    let cpus = |secs| {
        let now = read(at + Duration::from_secs(5), secs);
        let b = breakdown(&now, Some(&before), &roots);
        let of = |owner| {
            b.owners
                .iter()
                .find(|o| o.owner == owner)
                .map(|o| o.cost.cpu.round())
        };
        (b.total.cpu.round(), of(Owner::Fuxx), of(Owner::Tab('A')))
    };
    assert_eq!(
        cpus([5, 15]),
        (400.0, Some(100.0), Some(300.0)),
        "4 cores full"
    );
    assert_eq!(cpus([50, 150]), (400.0, Some(100.0), Some(300.0)));
}
