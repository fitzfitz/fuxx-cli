use super::super::Row;
use super::*;
use crate::procs::Proc;

#[test]
fn a_program_is_named_by_what_it_is() {
    let cases = [
        ("rustc --crate-name x --edition=2024", "rustc"),
        ("node /p/node_modules/.bin/next dev", "next dev"),
        ("node /p/node_modules/.bin/tsc --watch", "tsc --watch"),
        ("node --max-old-space-size=4096 /p/server.js", "server.js"),
        ("node -r dotenv/config /p/server.js", "server.js"),
        ("node -e console.log(1)", "node"),
        ("node", "node"),
        ("python3 -m http.server 8080", "python http.server"),
        ("/bin/zsh -l", "zsh"),
        ("-zsh", "zsh"),
        ("cargo test -p x", "cargo test"),
        ("clang a.o -o b", "clang"),
        ("bun run dev", "bun run"),
        ("sleep 100", "sleep"),
        ("npm exec @scope/some-mcp@latest --key v", "some-mcp"),
        ("npm exec some-mcp@latest", "some-mcp"),
        ("npx -y @scope/some-mcp", "some-mcp"),
        ("npx", "npx"),
        (
            "node /u/lib/node_modules/@anthropic-ai/claude-code/cli.js",
            "claude",
        ),
        ("", ""),
    ];
    for (args, name) in cases {
        assert_eq!(program_label(args), name, "{args}");
    }
}

#[test]
fn an_app_and_its_helpers_have_the_app_s_name() {
    let helper = "/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Versions/1/\
        Helpers/Google Chrome Helper.app/Contents/MacOS/Google Chrome Helper --type=gpu";
    let chrome = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome --headless";
    assert_eq!(program_label(helper), "Google Chrome");
    assert_eq!(program_label(chrome), "Google Chrome");
    let python =
        "/opt/Python.framework/Versions/3.13/Resources/Python.app/Contents/MacOS/Python /p/tool.py";
    assert_eq!(program_label(python), "tool.py", "not an app of its own");
    let argument = "/usr/bin/plutil /Applications/Some.app/Contents/Info.plist";
    assert_eq!(program_label(argument), "plutil");
}

/// pid, parent, group, command line, CPU %.
struct P(u32, u32, u32, &'static str, f32);

fn made(all: &[P]) -> (Vec<Row>, Vec<Proc>) {
    let rows = all.iter().map(|p| Row {
        pid: p.0,
        name: p.3.into(),
        footprint: 10,
        cpu: p.4,
        ended: 0.0,
    });
    let procs = all.iter().map(|p| Proc {
        pid: p.0,
        ppid: p.1,
        pgid: p.2,
        tpgid: 0,
        stat: "S".into(),
        args: p.3.into(),
    });
    (rows.collect(), procs.collect())
}

fn said(all: &[P]) -> Vec<(String, usize, f32)> {
    let (rows, procs) = made(all);
    let found = programs(&rows, &procs);
    let cpu: f32 = found.iter().map(|p| p.cost.cpu).sum();
    let footprint: u64 = found.iter().map(|p| p.cost.footprint).sum();
    assert_eq!(cpu, all.iter().map(|p| p.4).sum::<f32>(), "nothing lost");
    assert_eq!(footprint, 10 * all.len() as u64);
    let listed: usize = found.iter().map(|p| p.processes.len()).sum();
    assert_eq!(listed, all.len(), "each process in one of them");
    (found.into_iter())
        .map(|p| (p.name, p.count, p.cost.cpu))
        .collect()
}

#[test]
fn one_program_is_one_row() {
    let got = said(&[
        P(1, 0, 1, "cargo build", 2.0),
        P(2, 1, 1, "rustc --crate-name a", 90.0),
        P(3, 1, 1, "rustc --crate-name b", 80.0),
        P(4, 1, 1, "rustc --crate-name c", 70.0),
    ]);
    assert_eq!(
        got,
        [("rustc".into(), 3, 240.0), ("cargo build".into(), 1, 2.0)]
    );
}

#[test]
fn npx_gives_way_to_what_it_runs() {
    let got = said(&[
        P(1, 0, 1, "npm exec next dev", 1.0),
        P(2, 1, 1, "sh -c next dev", 2.0),
        P(3, 2, 1, "node /p/node_modules/.bin/next dev", 40.0),
    ]);
    assert_eq!(got, [("next dev".into(), 1, 43.0)]);
    let alone = said(&[P(1, 0, 1, "npm exec some-tool@1", 1.0)]);
    assert_eq!(alone, [("some-tool".into(), 1, 1.0)]);
}

#[test]
fn an_agent_s_servers_are_one_row() {
    let mut all = vec![P(10, 1, 9, "claude --model x", 6.0)];
    for i in 0..4 {
        all.push(P(20 + i, 10, 9, "npm exec @scope/some-mcp@latest", 0.0));
        all.push(P(30 + i, 20 + i, 9, "node /c/.bin/some-mcp", 1.0));
    }
    all.push(P(40, 10, 9, "/opt/bin/python3 /p/own-server.py", 1.0));
    // What a turn runs has a group of its own, and so has a browser a server opened.
    all.push(P(50, 10, 50, "cargo test", 30.0));
    let chrome = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
    all.push(P(60, 30, 60, chrome, 3.0));
    all.push(P(61, 60, 60, chrome, 3.0));
    // Not a server: it keeps the Mac awake.
    all.push(P(70, 10, 9, "caffeinate -i", 0.0));
    let got = said(&all);
    let want = [
        ("cargo test".to_string(), 1, 30.0),
        ("claude".into(), 1, 6.0),
        ("Google Chrome".into(), 2, 6.0),
        ("MCP servers".into(), 5, 5.0),
        ("caffeinate".into(), 1, 0.0),
    ];
    assert_eq!(got, want);
}

#[test]
fn an_agent_started_by_another_isnt_a_server() {
    let got = said(&[
        P(1, 0, 1, "npx @anthropic-ai/claude-code", 0.0),
        P(2, 1, 1, "claude", 5.0),
    ]);
    assert_eq!(got, [("claude".into(), 1, 5.0)]);
}

#[test]
fn a_ring_of_parents_ends() {
    let got = said(&[P(1, 2, 1, "npx a", 1.0), P(2, 1, 1, "npx b", 1.0)]);
    assert_eq!(got.iter().map(|g| g.1).sum::<usize>(), 2);
}

#[test]
fn fuxx_is_the_app_and_its_service() {
    let (mut rows, procs) = made(&[
        P(1, 0, 1, "fuxx", 5.0),
        P(2, 1, 1, "/bin/ps -axo", 1.0),
        P(5, 0, 5, "fuxx daemon run", 9.0),
        P(6, 5, 5, "-zsh", 1.0),
    ]);
    rows[1].ended = 0.5;
    let found = fuxx_programs(&rows, &procs, Some(5));
    let said: Vec<_> = (found.iter())
        .map(|p| (p.name.as_str(), p.count, p.cost.cpu, p.ended))
        .collect();
    let want = [
        ("App", 1, 6.0, true),
        ("Background service", 1, 10.0, false),
    ];
    assert_eq!(said, want);
    assert_eq!(fuxx_programs(&rows[..2], &procs, None).len(), 1);
}
