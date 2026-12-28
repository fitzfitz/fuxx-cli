use super::*;
use std::time::Duration;

#[test]
fn a_suspended_job_is_found_below_its_shell() {
    let t = parse_ps(
        "  500     1   500   500 Ss   -zsh\n\
               600   500   600   500 T    claude --resume c1\n\
               601   600   600   500 T    node helper.js\n\
               700     1   700   700 T    codex\n\
               800   500   800   500 S    vim notes.md\n",
    );
    assert_eq!(stopped_below(&t, 500), ["claude", "node"]);
    assert!(stopped_below(&t, 999).is_empty());
}

fn run(name: &str) -> ProgramState {
    ProgramState::Running(name.into())
}

#[test]
fn programs_are_known_by_an_agent_or_their_file_name() {
    let cases = [
        ("claude", "claude"),
        (
            "node /opt/homebrew/lib/node_modules/@anthropic-ai/claude-code/cli.js",
            "claude",
        ),
        (
            "node /usr/local/lib/node_modules/@openai/codex/bin/codex.js",
            "codex",
        ),
        ("node /x/@google/gemini-cli/dist/index.js", "gemini"),
        ("/opt/homebrew/bin/aider --model x", "aider"),
        ("codex --full-auto", "codex"),
        ("node /usr/local/bin/npm run dev", "node"),
        ("cargo test --release", "cargo"),
        ("/usr/bin/vim src/main.rs", "vim"),
        ("python3 manage.py runserver", "python3"),
        ("-zsh", "zsh"),
        ("/bin/zsh -l", "zsh"),
        ("foo\\012bar", "foo"),
        ("", ""),
    ];
    for (args, name) in cases {
        assert_eq!(program_name(args), name, "{args}");
    }
}

#[test]
fn no_argument_is_kept() {
    for (args, hidden) in [
        ("cargo run -- --token abc123", "abc123"),
        ("docker run -e API_KEY=sk-live-0123456789 img", "sk-live"),
        ("git -C /Users/me/repo status", "/Users"),
    ] {
        let name = program_name(args);
        assert!(!name.contains(hidden), "{args} keeps {hidden}");
        assert!(!name.contains(' '), "{args}: one word ({name})");
    }
}

#[test]
fn agy_is_a_known_agent() {
    assert!(is_known_agent("agy"));
    assert_eq!(program_name("agy --foo"), "agy");
}

#[test]
fn the_known_agents_are_known() {
    for agent in [
        "claude", "codex", "opencode", "aider", "gemini", "goose", "amp",
    ] {
        assert!(is_known_agent(agent), "{agent}");
    }
    for other in ["make", "vim", "npm", "zsh", ""] {
        assert!(!is_known_agent(other), "{other}");
    }
}

#[test]
fn a_new_program_shows_after_two_answers_in_a_row() {
    let mut s = Stable::new();
    assert!(s.offer(ProgramState::Prompt), "the first answer is taken");
    assert!(!s.offer(run("make")));
    assert_eq!(s.shown(), &ProgramState::Prompt);
    assert!(s.offer(run("make")));
    assert_eq!(s.shown(), &run("make"));
    // The same answer again changes nothing.
    assert!(!s.offer(run("make")));
}

#[test]
fn a_known_agent_and_the_prompt_after_it_show_at_once() {
    let mut s = Stable::new();
    s.offer(ProgramState::Prompt);
    assert!(s.offer(run("claude")));
    assert_eq!(s.shown(), &run("claude"));
    assert!(s.offer(ProgramState::Prompt));
    assert_eq!(s.shown(), &ProgramState::Prompt);
}

#[test]
fn alternating_answers_never_change_what_is_shown() {
    let mut s = Stable::new();
    s.offer(ProgramState::Prompt);
    for _ in 0..4 {
        assert!(!s.offer(run("ls")));
        assert!(!s.offer(run("grep")));
    }
    assert_eq!(s.shown(), &ProgramState::Prompt);
    // Nor does a one-off answer between two of the same.
    assert!(!s.offer(run("make")));
    assert!(!s.offer(ProgramState::Prompt));
    assert!(!s.offer(run("make")));
    assert_eq!(s.shown(), &ProgramState::Prompt);
}

fn proc(pid: u32, ppid: u32, pgid: u32, tpgid: u32, stat: &str, args: &str) -> Proc {
    Proc {
        pid,
        ppid,
        pgid,
        tpgid,
        stat: stat.into(),
        args: args.into(),
    }
}

fn p(pid: u32, ppid: u32, pgid: u32, tpgid: u32, args: &str) -> Proc {
    proc(pid, ppid, pgid, tpgid, "S", args)
}

/// A zombie: it has ended, its parent hasn't reaped it.
fn zombie(pid: u32, ppid: u32, pgid: u32, tpgid: u32, args: &str) -> Proc {
    proc(pid, ppid, pgid, tpgid, "Z+", args)
}

#[test]
fn ps_lines_read_as_four_numbers_the_state_and_the_command_line() {
    // As `ps` printed them on this Mac (right-aligned numbers).
    let out = "39856 39855 39856 39882 Ss -/bin/zsh\n39882 39856 39882 39882 S+ claude\n";
    assert_eq!(
        parse_ps(out),
        [
            proc(39856, 39855, 39856, 39882, "Ss", "-/bin/zsh"),
            proc(39882, 39856, 39882, 39882, "S+", "claude"),
        ]
    );
    let padded = "  501     1   501     0 S    /usr/bin/vim src/main.rs  \n";
    assert_eq!(
        parse_ps(padded),
        [p(501, 1, 501, 0, "/usr/bin/vim src/main.rs")]
    );
    // A newline in an argument is `\012`; it stays as written.
    let newline = "7 1 7 7 S sh -c echo\\012hi\n";
    assert_eq!(parse_ps(newline)[0].args, "sh -c echo\\012hi");
}

#[test]
fn lines_that_dont_read_are_skipped() {
    let out = "12 1 12\nabc 1 2 3 S zsh\n\n40 1 40 40 S vim\n13 1 13 13 S\n14 1 14 14\n";
    assert_eq!(parse_ps(out), [p(40, 1, 40, 40, "vim")]);
    assert_eq!(parse_ps(""), []);
}

#[test]
fn output_that_isn_t_utf_8_still_reads_every_line() {
    // One process's argv isn't UTF-8 (Latin-1 é): its line reads lossily, the rest as is.
    let out = b"40 1 40 40 S vim caf\xe9.txt\n41 1 41 41 S+ claude\n";
    let procs = parse_ps_bytes(out);
    assert_eq!(procs.len(), 2);
    assert_eq!(procs[0].args, "vim caf\u{fffd}.txt");
    assert_eq!(procs[1], proc(41, 1, 41, 41, "S+", "claude"));
}

#[test]
fn ps_asks_for_the_state_column_and_utf_8() {
    let ps = ps_command();
    assert_eq!(ps.get_program(), "/bin/ps");
    let args: Vec<_> = ps.get_args().collect();
    assert_eq!(args, ["-A", "-o", "pid=,ppid=,pgid=,tpgid=,stat=,args="]);
    // In the C locale (an app opened from the Finder) ps writes `é` as `M-CM-)`.
    let lc_all = ps
        .get_envs()
        .find(|(k, _)| *k == "LC_ALL")
        .and_then(|(_, v)| v);
    assert_eq!(lc_all, Some(std::ffi::OsStr::new("en_US.UTF-8")));
}

#[test]
fn a_zombie_never_names_the_program() {
    // The leader has ended (not reaped yet); a member still runs: the member names it.
    let procs = [
        p(100, 1, 100, 200, "-zsh"),
        zombie(200, 100, 200, 200, "npm run dev"),
        p(201, 1, 200, 200, "node server.js"),
    ];
    assert_eq!(
        foreground(&procs, 100),
        Foreground::Program("node server.js".into())
    );
    // Only zombies left in the job: the shell has its terminal back.
    let procs = [
        p(100, 1, 100, 200, "-zsh"),
        zombie(200, 100, 200, 200, "make"),
    ];
    assert_eq!(foreground(&procs, 100), Foreground::Prompt);
}

#[test]
fn the_shell_s_own_group_in_front_is_its_prompt() {
    let procs = [p(100, 1, 100, 100, "-zsh")];
    assert_eq!(foreground(&procs, 100), Foreground::Prompt);
    // No terminal in front at all.
    let procs = [p(100, 1, 100, 0, "-zsh")];
    assert_eq!(foreground(&procs, 100), Foreground::Prompt);
}

#[test]
fn another_group_in_front_is_the_program_its_leader_runs() {
    let procs = [
        p(100, 1, 100, 200, "-zsh"),
        p(200, 100, 200, 200, "npm run dev"),
        p(201, 200, 200, 200, "node server.js"),
    ];
    assert_eq!(
        foreground(&procs, 100),
        Foreground::Program("npm run dev".into())
    );
    // The leader is gone but its group isn't: a member names it.
    let procs = [
        p(100, 1, 100, 200, "-zsh"),
        p(201, 1, 200, 200, "node server.js"),
    ];
    assert_eq!(
        foreground(&procs, 100),
        Foreground::Program("node server.js".into())
    );
}

#[test]
fn a_shell_not_in_the_table_is_unknown() {
    let procs = [p(100, 1, 100, 100, "-zsh")];
    assert_eq!(foreground(&procs, 999), Foreground::Unknown);
    assert_eq!(foreground(&[], 100), Foreground::Unknown);
}

#[test]
fn descendants_are_the_whole_tree_below_without_the_root() {
    let procs = [
        p(1, 0, 1, 0, "launchd"),
        p(100, 1, 100, 200, "-zsh"),
        p(200, 100, 200, 200, "npm run dev"),
        p(300, 200, 200, 200, "node server.js"),
        p(400, 300, 200, 200, "esbuild"),
        // A sibling of the shell and its child: not in its tree.
        p(500, 1, 500, 500, "-zsh"),
        p(600, 500, 600, 500, "vim"),
    ];
    let mut below = descendants(&procs, 100);
    below.sort();
    assert_eq!(below, [200, 300, 400]);
    assert_eq!(descendants(&procs, 400), Vec::<u32>::new());
    assert_eq!(descendants(&procs, 999), Vec::<u32>::new());
}

/// The ports of `out`'s listeners, in order.
fn ports_of(out: &str) -> Vec<u16> {
    parse_listeners(out).iter().map(|l| l.port).collect()
}

#[test]
fn lsof_ports_merge_ipv4_ipv6_and_any_and_come_sorted() {
    // As `lsof -Fpn` prints them: a `p` line per process, `f` and `n` lines per socket.
    let out = "p501\nf3\nn*:3000\nf4\nn[::1]:3000\nf5\nn127.0.0.1:3000\n\
                   p502\nf7\nn[::]:8080\nf8\nn127.0.0.1:5173\n";
    assert_eq!(ports_of(out), [3000, 5173, 8080]);
}

#[test]
fn lsof_lines_that_dont_name_a_port_are_skipped() {
    // A process with no socket listed: its `p` line alone.
    assert_eq!(ports_of("p501\n"), Vec::<u16>::new());
    let out = "p7\ngarbage\nn*:abc\nn*:99999\nnlocalhost\nn*:\n\nn10.0.0.1:22->10.0.0.2:5000\n\
               n*:4000\n";
    assert_eq!(ports_of(out), [4000]);
    assert_eq!(ports_of(""), Vec::<u16>::new());
    // An `n` line before any `p` line has no process: skipped.
    assert_eq!(ports_of("n*:4000\n"), Vec::<u16>::new());
}

#[test]
fn an_lsof_that_ran_to_its_end_is_read_and_anything_else_is_none() {
    let listed = "p501\nf3\nn*:3000\n".to_string();
    let found = Some(vec![Listener {
        pid: 501,
        port: 3000,
    }]);
    assert_eq!(read_listeners(Ran::Exited(Some(0), listed.clone())), found);
    // 1: a pid had ended (or nothing listened); what it found still counts.
    assert_eq!(read_listeners(Ran::Exited(Some(1), listed)), found);
    assert_eq!(
        read_listeners(Ran::Exited(Some(1), String::new())),
        Some(vec![])
    );
    assert_eq!(read_listeners(Ran::Exited(Some(2), String::new())), None);
    assert_eq!(read_listeners(Ran::Exited(None, String::new())), None);
    assert_eq!(read_listeners(Ran::TimedOut), None);
    // Missing (not on this Mac) or unreadable.
    assert_eq!(read_listeners(Ran::Failed), None);
}

#[test]
fn no_pids_listen_on_nothing_and_run_nothing() {
    // No lsof run for no pids...
    assert!(lsof_command(&[]).is_none());
    // ...and Some, not None (a failure).
    assert_eq!(listeners(&[]), Some(vec![]));
}

#[test]
fn lsof_asks_for_the_pids_listening_tcp_sockets_by_absolute_path() {
    let lsof = lsof_command(&[200, 300, 400]).expect("pids: a run");
    assert_eq!(lsof.get_program(), "/usr/sbin/lsof");
    let args: Vec<_> = lsof.get_args().collect();
    assert_eq!(
        args,
        [
            "-nP",
            "-iTCP",
            "-sTCP:LISTEN",
            "-a",
            "-p",
            "200,300,400",
            "-Fpn"
        ]
    );
}

#[test]
fn listeners_one_per_pid_and_port() {
    let out = "p100\nf5\nn*:3000\nf6\nn[::]:3000\np200\nf7\nn127.0.0.1:5173\nf8\n\
               n127.0.0.1:5173->127.0.0.1:61000\n";
    let want = [
        Listener {
            pid: 100,
            port: 3000,
        },
        Listener {
            pid: 200,
            port: 5173,
        },
    ];
    assert_eq!(parse_listeners(out), want);
}

#[test]
fn listeners_two_pids_one_port() {
    let out = "p300\nf3\nn*:8000\np250\nf3\nn*:8000\n";
    let pids: Vec<u32> = parse_listeners(out).iter().map(|l| l.pid).collect();
    assert_eq!(pids, [250, 300]);
}

#[test]
fn listeners_finds_a_real_server() {
    let server = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = server.local_addr().expect("addr").port();
    let me = std::process::id();
    let found = listeners(&[me]).expect("lsof ran");
    assert!(
        found.contains(&Listener { pid: me, port }),
        "{found:?} lacks {me}:{port}"
    );
    assert_eq!(listeners(&[]), Some(Vec::new()), "no pids: nothing run");
}

#[test]
fn ages_read_every_form() {
    let ages = parse_ages(
        "  100       05\n\
         \x20 200    04:12\n\
         \x20 300 01:02:03\n\
         \x20 400 01-09:57:33\n\
         \x20 500 soon\n\
         \x20 abc 00:01\n\
         \x20 600\n\n",
    );
    let secs = |pid: u32| ages.get(&pid).map(Duration::as_secs);
    assert_eq!(secs(100), Some(5));
    assert_eq!(secs(200), Some(252));
    assert_eq!(secs(300), Some(3723));
    assert_eq!(secs(400), Some(122_253));
    assert_eq!(ages.len(), 4, "a line that doesn't read so is skipped");
}
