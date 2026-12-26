use super::*;

fn list(models: &[&str]) -> Catalog {
    let model = |label: &&str| ModelChoice {
        id: label.to_lowercase(),
        label: label.to_string(),
        resolves_to: None,
        efforts: Vec::new(),
    };
    Catalog {
        models: models.iter().map(model).collect(),
        ..Catalog::default()
    }
}

#[test]
fn the_banner_names_one_model_and_counts_more() {
    let list = list(&["GPT-6", "GPT-6 Codex", "GPT-6 Mini", "GPT-6 Nano"]);
    let fresh =
        |at: &[usize]| -> Vec<&ModelChoice> { at.iter().map(|i| &list.models[*i]).collect() };
    assert_eq!(banner("Codex", &fresh(&[]), &list), None);
    let one = banner("Codex", &fresh(&[1]), &list).unwrap();
    assert_eq!(one.words, "Codex has a new model: GPT-6 Codex");
    assert_eq!(one.one, Some(1));
    let three = banner("OpenCode", &fresh(&[1, 2, 3]), &list).unwrap();
    assert_eq!(three.words, "OpenCode has 3 new models");
    assert_eq!(three.one, None);
}

#[test]
fn only_what_a_short_process_lists_is_read_again() {
    let asked = |again| -> Vec<String> {
        let providers = asked_again(again).into_iter();
        providers.map(|p| p.catalog_key()).collect()
    };
    // Native Codex once its version changed; agy's Terminal Agentic list then and daily.
    let codex = asked(Again::Program("codex"));
    assert_eq!(codex.len(), 1, "{codex:?}");
    assert!(codex[0].starts_with("codex"), "{codex:?}");
    assert_eq!(asked(Again::Program("agy")), ["agy"]);
    assert_eq!(asked(Again::Daily), ["agy"]);
    // They can't be asked without a conversation: their banner comes when a tab starts.
    for program in ["opencode", "claude-agent-acp"] {
        assert!(asked(Again::Program(program)).is_empty(), "{program}");
    }
}
