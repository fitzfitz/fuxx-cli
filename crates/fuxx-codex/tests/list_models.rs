//! Asking for the models without opening a thread (fuxx's M11bk): the lines written, and the answer read.

use serde_json::Value;

#[test]
fn the_models_are_asked_for_without_a_thread() {
    let lines = fuxx_codex::list_models_lines("1.0");
    let parsed: Vec<Value> = lines
        .iter()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let methods: Vec<&str> = parsed
        .iter()
        .map(|m| m["method"].as_str().unwrap())
        .collect();
    assert_eq!(methods, ["initialize", "initialized", "model/list"]);
    let id = parsed[2]["id"].clone();

    let answer = format!(
        r#"{{"id":{id},"result":{{"data":[
            {{"id":"gpt-6","displayName":"GPT-6"}},
            {{"id":"gpt-6-codex","displayName":"GPT-6 Codex","isDefault":true,"defaultReasoningEffort":"medium",
              "supportedReasoningEfforts":[{{"reasoningEffort":"low"}},{{"reasoningEffort":"medium"}}]}}]}}}}"#
    )
    .replace('\n', "");
    let menus = fuxx_codex::list_models_reply(&answer).unwrap().unwrap();
    let model = &menus.options[0];
    let names: Vec<_> = model.choices.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["GPT-6", "GPT-6 Codex"]);
    assert_eq!(model.current, "gpt-6-codex");
    let efforts: Vec<_> = menus.options[1].choices.iter().map(|c| &*c.value).collect();
    assert_eq!(efforts, ["low", "medium"]);

    let refused = format!(r#"{{"id":{id},"error":{{"message":"log in first"}}}}"#);
    let said = fuxx_codex::list_models_reply(&refused).unwrap();
    assert_eq!(said.unwrap_err(), "log in first");
    // `initialize`'s own answer, a notification, junk.
    for other in [
        r#"{"id":1,"result":{}}"#,
        r#"{"method":"x","params":{}}"#,
        "junk",
    ] {
        assert!(fuxx_codex::list_models_reply(other).is_none());
    }
}
