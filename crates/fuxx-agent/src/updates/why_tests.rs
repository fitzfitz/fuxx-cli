use super::*;
use crate::providers::acp::updatable;

fn why(stdout: &str, stderr: &str) -> String {
    super::why(stdout, stderr, of("codex"))
}

fn of(agent: &str) -> &'static Updates {
    let all = updatable();
    let (_, provider) = all.iter().find(|(a, _)| *a == agent).expect(agent);
    provider.updates().expect("its updates")
}

#[test]
fn npms_reason_is_its_sentence_not_its_log() {
    let err = "npm error code ETARGET\nnpm error notarget No matching version found for @openai/codex@9.9.9.\n\
               npm error notarget In most cases you or one of your dependencies are requesting\n\
               npm error A complete log of this run can be found in: /Users/me/.npm/_logs/x.log\n";
    assert_eq!(why("", err), "No matching version found for Codex@9.9.9.");
    let err = "npm error code EACCES\nnpm error syscall mkdir\nnpm error errno -13\n\
               npm error Error: EACCES: permission denied, mkdir '/h/lib'\n";
    assert_eq!(
        why("", err),
        "Error: EACCES: permission denied, mkdir '/h/lib'"
    );
}

#[test]
fn another_updaters_reason_is_its_last_line() {
    assert_eq!(why("one\ntwo\n\n", ""), "two");
    assert_eq!(
        why("downloading\n", "\u{1b}[31mno space left\u{1b}[0m\n"),
        "no space left"
    );
    assert_eq!(why("", " \n"), "it gave no reason");
}

#[test]
fn a_reason_names_the_agent_as_settings_does() {
    for (agent, provider) in updatable() {
        let updates = provider.updates().expect("its updates");
        let Some(package) = updates.package else {
            continue;
        };
        let err = format!("npm error notarget No matching version found for {package}@9.9.9.\n");
        let said = super::why("", &err, updates);
        let label = updates.label;
        assert_eq!(
            said,
            format!("No matching version found for {label}@9.9.9.")
        );
        assert!(!said.to_lowercase().contains("acp"), "{agent}: {said}");
    }
}
