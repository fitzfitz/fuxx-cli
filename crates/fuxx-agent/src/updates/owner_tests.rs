use super::*;
use crate::updates::OwnUpdater;

const CODEX: Updates = Updates {
    label: "Codex",
    program: "codex",
    package: Some("@openai/codex"),
    own: Some(OwnUpdater {
        words: &["codex", "update"],
        takes_version: false,
    }),
    by_itself: false,
    lists_models: true,
};
const OPENCODE: Updates = Updates {
    label: "OpenCode",
    program: "opencode",
    package: Some("opencode-ai"),
    own: Some(OwnUpdater {
        words: &["opencode", "upgrade"],
        takes_version: true,
    }),
    by_itself: false,
    lists_models: false,
};
const ADAPTER: Updates = Updates {
    label: "Claude (Native)",
    program: "claude-agent-acp",
    package: Some("@agentclientprotocol/claude-agent-acp"),
    own: None,
    by_itself: false,
    lists_models: false,
};

fn npm(prefix: &str) -> Owner {
    Owner::Npm {
        prefix: PathBuf::from(prefix),
    }
}

#[test]
fn npms_program_is_npms_wherever_its_prefix_is() {
    let at = |p: &str, u| owner(Path::new(p), u);
    assert_eq!(
        at("/h/lib/node_modules/@openai/codex/bin/codex.js", &CODEX),
        npm("/h")
    );
    assert_eq!(
        at(
            "/opt/homebrew/lib/node_modules/opencode-ai/bin/x",
            &OPENCODE
        ),
        npm("/opt/homebrew")
    );
}

#[test]
fn another_managers_program_is_left_to_it() {
    for path in [
        "/h/Cellar/opencode/1.0/libexec/lib/node_modules/opencode-ai/bin/opencode",
        "/h/Caskroom/codex/0.1/codex",
        "/Users/me/Library/pnpm/global/5/node_modules/opencode-ai/bin/x",
        "/Users/me/.bun/install/global/node_modules/opencode-ai/bin/x",
        // A copy inside a project, and another package's.
        "/w/app/node_modules/opencode-ai/bin/x",
        "/h/lib/node_modules/another/bin/x",
    ] {
        assert_eq!(
            owner(Path::new(path), &OPENCODE),
            Owner::Elsewhere,
            "{path}"
        );
    }
}

#[test]
fn its_own_installers_program_is_its_own_when_it_has_an_updater() {
    let own = Path::new("/Users/me/.opencode/bin/opencode");
    assert_eq!(owner(own, &OPENCODE), Owner::Itself);
    let adapter = Path::new("/Users/me/bin/claude-agent-acp");
    assert_eq!(owner(adapter, &ADAPTER), Owner::Elsewhere);
}

#[test]
fn the_command_pins_the_prefix_and_the_version() {
    let to = Some(Version(0, 180, 0));
    assert_eq!(
        command(&npm("/h"), &CODEX, to).unwrap(),
        [
            "npm",
            "install",
            "-g",
            "--prefix",
            "/h",
            "@openai/codex@0.180.0",
            "--no-audit",
            "--no-fund"
        ]
    );
    let to = Some(Version(1, 20, 0));
    assert_eq!(
        command(&Owner::Itself, &OPENCODE, to).unwrap(),
        ["opencode", "upgrade", "1.20.0"]
    );
    assert_eq!(
        command(&Owner::Itself, &CODEX, to).unwrap(),
        ["codex", "update"]
    );
    assert_eq!(command(&Owner::Elsewhere, &CODEX, to), None);
}

#[test]
fn only_a_way_that_takes_a_version_can_put_one_back() {
    assert!(can_pin(&npm("/h"), &CODEX));
    assert!(can_pin(&Owner::Itself, &OPENCODE));
    assert!(!can_pin(&Owner::Itself, &CODEX));
    assert!(!can_pin(&Owner::Elsewhere, &OPENCODE));
}
