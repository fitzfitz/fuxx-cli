use super::*;
use crate::scripting_state::ScriptingSettings;

fn s(value: &str) -> Entry {
    Entry {
        key: "scripting".into(),
        value: value.into(),
    }
}

/// `on`, as read.
fn read_on(entries: &[Entry]) -> (bool, Vec<String>) {
    let (read, warnings) = ScriptingSettings::from_entries(entries);
    (read.on, warnings)
}

#[test]
fn scripting_setting_defaults_on_and_warns_on_junk() {
    assert_eq!(read_on(&[]), (true, vec![]));
    assert_eq!(read_on(&[s(" OFF ")]), (false, vec![]));
    let (on, warnings) = read_on(&[s("off"), s("maybe")]);
    assert!(!on); // the bad value leaves the previous one in place
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("maybe"));
    assert_eq!(read_on(&[s("off"), s("")]), (true, vec![]));
}

/// Off, only the agent tabs' own tools are answered; whose they are is looked at then.
#[test]
fn an_agent_tab_s_tools_work_with_scripting_off() {
    let ask = |method: &str, params: serde_json::Value| Request {
        id: None,
        method: method.into(),
        params,
    };
    let secret = || serde_json::json!({ "secret": "s3cret" });
    let none = || serde_json::json!({});
    let off = Scripting::new(None, false);
    for (method, params, answered) in [
        ("tab.list", secret(), true),
        ("browser.click", secret(), true),
        ("browser.click", none(), false),
        ("session.send", secret(), false),
    ] {
        assert_eq!(
            off.refuses(&ask(method, params)).is_none(),
            answered,
            "{method}"
        );
    }
    let on = Scripting::new(None, true);
    assert!(on.refuses(&ask("browser.click", none())).is_none());
}
