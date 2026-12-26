use super::*;
use fuxx_agent::providers::EffortChoice;
use fuxx_agent::providers::agy::AGY;
use fuxx_agent::providers::claude::CLAUDE;

#[test]
fn the_notch_svgs_fit_the_box_its_constants_give() {
    use fuxx_ui::icons::{Icon, view_box};
    let side = NOTCH_REACH + NOTCH_OVER;
    assert_eq!(
        side, 58.0,
        "redraw the notch SVGs if the box's sizes change"
    );
    for i in [Icon::NotchFill, Icon::NotchEdge] {
        assert_eq!(view_box(i), (0.0, 0.0, side, side), "{i:?}");
    }
}
use Applies::{Live, NextConversation, Restart};
use Step::{Held, NextStart, RestartNow};

fn model(id: &str, label: &str, resolves_to: Option<&str>, efforts: &[&str]) -> ModelChoice {
    ModelChoice {
        id: id.into(),
        label: label.into(),
        resolves_to: resolves_to.map(String::from),
        efforts: efforts
            .iter()
            .map(|l| EffortChoice {
                level: l.to_string(),
                model_id: None,
            })
            .collect(),
    }
}

fn catalog(models: Vec<ModelChoice>) -> Catalog {
    Catalog {
        models,
        ..Catalog::default()
    }
}

fn command(name: &str, kind: CommandKind, aliases: &[&str]) -> AgentCommand {
    AgentCommand {
        name: name.into(),
        about: format!("About {name}"),
        kind,
        aliases: aliases.iter().map(|a| a.to_string()).collect(),
    }
}

#[test]
fn slash_query_only_at_the_start() {
    assert_eq!(slash_query("/mo", 3), Some("mo"));
    assert_eq!(slash_query("/", 1), Some(""));
    assert_eq!(
        slash_query("/model", 3),
        Some("mo"),
        "the caret inside the word"
    );
    assert_eq!(slash_query("/model", 6), Some("model"));
    assert_eq!(slash_query("a /mo", 5), None, "not at the start");
    assert_eq!(slash_query(" /mo", 4), None, "not at the start");
    assert_eq!(
        slash_query("/model x", 8),
        None,
        "caret past the first word"
    );
    assert_eq!(slash_query("/model x", 9), None);
    assert_eq!(slash_query("/model ", 7), None, "the space ends the word");
    assert_eq!(
        slash_query("/model x", 3),
        Some("mo"),
        "caret still in the word"
    );
    assert_eq!(slash_query("/mo", 0), None, "caret before the slash");
    assert_eq!(slash_query("", 0), None);
    assert_eq!(slash_query("/a\nb", 4), None);
}

#[test]
fn at_rows_have_sections_in_order() {
    use CommandKind::{Agent, Command, Skill};
    let file = |rel: &str| FileHit {
        rel: rel.into(),
        positions: Vec::new(),
        score: 0,
    };
    let files = vec![file("src/a.rs"), file("src/b.rs")];
    let list = vec![
        command("model", Command, &[]),
        command("example-skill", Skill, &[]),
        command("example-agent", Agent, &[]),
        command("example-review", Skill, &[]),
    ];
    let named = |ix: usize| AtRow::Named {
        ix,
        positions: Vec::new(),
    };
    // Files, then Agents, then Skills, then the way to the tabs; commands are not in it.
    assert_eq!(
        at_rows(&files, &list, ""),
        vec![
            AtRow::Heading("Files"),
            AtRow::File(0),
            AtRow::File(1),
            AtRow::Heading("Agents"),
            named(2),
            AtRow::Heading("Skills"),
            named(1),
            named(3),
            AtRow::Heading("Tabs"),
            AtRow::Tabs,
        ]
    );
    // A section with nothing is left out.
    assert_eq!(
        at_rows(&[], &list, "agent"),
        vec![
            AtRow::Heading("Agents"),
            AtRow::Named {
                ix: 2,
                positions: vec![8, 9, 10, 11, 12]
            }
        ]
    );
    assert_eq!(
        at_rows(&files, &[], ""),
        vec![
            AtRow::Heading("Files"),
            AtRow::File(0),
            AtRow::File(1),
            AtRow::Heading("Tabs"),
            AtRow::Tabs
        ]
    );
    // The way to `@tab:` shows while what is typed could become it.
    let leads = |query| at_rows(&[], &[], query).contains(&AtRow::Tabs);
    assert!(leads("t") && leads("tab"));
    assert!(!leads("tabs") && !leads("b"));
    assert!(at_rows(&[], &list, "zzz").is_empty());
    // At most five of each.
    let many: Vec<AgentCommand> = (0..7)
        .map(|i| command(&format!("skill-{i}"), Skill, &[]))
        .collect();
    assert_eq!(at_rows(&[], &many, "skill").len(), 1 + AT_NAMED_LIMIT);
}

fn start(model: Option<&str>, effort: Option<&str>) -> Start {
    Start {
        tools: None,
        env: Vec::new(),
        cwd: "/tmp/my-app".into(),
        resume: None,
        new_id: None,
        mode: None,
        model: model.map(String::from),
        effort: effort.map(String::from),
        extra_args: Vec::new(),
        branch: None,
    }
}

/// Claude's list as its `initialize` gives it: the default entry first, standing for the
/// same model as `opus`.
fn claude_list() -> Catalog {
    catalog(vec![
        model(
            "default",
            "Default (recommended)",
            Some("claude-opus-5-5"),
            &["low", "high"],
        ),
        model(
            "opus",
            "Opus 5.5",
            Some("claude-opus-5-5"),
            &["low", "high"],
        ),
        model(
            "sonnet",
            "Sonnet 5.5",
            Some("claude-sonnet-5-5"),
            &["low", "high"],
        ),
    ])
}

/// agy's grouped list: the effort is in each level's id.
fn agy_list() -> Catalog {
    let with_ids = |id: &str, label: &str, levels: &[&str]| ModelChoice {
        id: id.into(),
        label: label.into(),
        resolves_to: None,
        efforts: levels
            .iter()
            .map(|l| EffortChoice {
                level: l.to_string(),
                model_id: Some(format!("{id}-{l}")),
            })
            .collect(),
    };
    catalog(vec![
        with_ids("gemini-3.8-flash", "Gemini 3.8 Flash", &["low", "high"]),
        with_ids(
            "claude-opus-5-5",
            "Claude Opus 5.5",
            &["low", "medium", "high"],
        ),
    ])
}

#[test]
fn chip_model_label_prefers_the_named_model() {
    let list = claude_list();
    // Nothing chosen, Claude reports the model the default stands for: its own name.
    assert_eq!(
        chip_model_label(
            Some(&list),
            &start(None, None),
            Some("claude-opus-5-5"),
            &CLAUDE
        ),
        "Opus 5.5"
    );
    // Chosen: that model's label, whatever is reported.
    assert_eq!(
        chip_model_label(
            Some(&list),
            &start(Some("sonnet"), Some("low")),
            Some("claude-opus-5-5"),
            &CLAUDE
        ),
        "Sonnet 5.5"
    );
    // Chosen by a full id the list doesn't name, reported as such: the provider's name.
    assert_eq!(
        chip_model_label(
            Some(&list),
            &start(Some("claude-haiku-9"), None),
            Some("claude-haiku-9"),
            &CLAUDE
        ),
        "haiku"
    );
    // No list yet: the provider's name for what is reported; nothing known: `Model`.
    assert_eq!(
        chip_model_label(None, &start(None, None), Some("claude-opus-5-5"), &CLAUDE),
        "opus"
    );
    assert_eq!(
        chip_model_label(None, &start(None, None), None, &CLAUDE),
        "Model"
    );
}

#[test]
fn choice_of_finds_agy_effort_ids() {
    let list = agy_list();
    assert_eq!(
        choice_of(&list, "claude-opus-5-5-high", None),
        Some((1, Some("high".into())))
    );
    // The model's own id, with an effort flag (Claude's way): that model, that effort.
    assert_eq!(
        choice_of(&list, "gemini-3.8-flash", Some("low")),
        Some((0, Some("low".into())))
    );
    assert_eq!(choice_of(&list, "gemini-3.8-flash", None), Some((0, None)));
    assert_eq!(choice_of(&list, "gpt-oss-120b-medium", None), None);
    // As the chip reads it: agy's name and the effort its id carries.
    let s = start(Some("claude-opus-5-5-high"), None);
    assert_eq!(
        chip_model_label(Some(&list), &s, None, &AGY),
        "Claude Opus 5.5"
    );
    assert_eq!(chip_effort(Some(&list), &s).as_deref(), Some("high"));
    // Claude's: the effort flag.
    let s = start(Some("opus"), Some("xhigh"));
    assert_eq!(
        chip_effort(Some(&claude_list()), &s).as_deref(),
        Some("xhigh")
    );
    assert_eq!(chip_effort(None, &s).as_deref(), Some("xhigh"));
    assert_eq!(chip_effort(None, &start(None, None)), None);
}

#[test]
fn model_rows_loading_failed_and_fallback() {
    let s = start(None, None);
    let words = |rows: &[ModelRow]| -> Vec<String> {
        rows.iter()
            .map(|r| match r {
                ModelRow::Heading => "Model".into(),
                ModelRow::Model { label, .. } => label.clone(),
                ModelRow::Note(n) => n.to_string(),
                ModelRow::NewConversation => "New conversation".into(),
            })
            .collect()
    };
    let loading = model_rows(&Lookup::Loading, &s, Live, &[]);
    assert_eq!(words(&loading), ["Model", "Loading\u{2026}"]);
    let failed = model_rows(&Lookup::Failed("boom".into()), &s, Live, &[]);
    assert_eq!(
        words(&failed),
        ["Model", "Couldn't read the model list"],
        "the reason is for logs, not made-up words"
    );
    let fallback = Catalog {
        fallback_models: true,
        ..claude_list()
    };
    let rows = model_rows(&Lookup::Ready(fallback), &s, Live, &[]);
    assert_eq!(
        words(&rows)[..3],
        ["Model", "(default list)", "Default (recommended)"],
        "{rows:?}"
    );
    let read = model_rows(&Lookup::Ready(claude_list()), &s, Live, &[]);
    assert!(!words(&read).contains(&"(default list)".to_string()));
    // A provider that takes a change only in a new conversation says so, and offers one.
    let next = model_rows(&Lookup::Ready(claude_list()), &s, NextConversation, &[]);
    assert_eq!(
        words(&next)[..2],
        ["Model", "applies to a new conversation"]
    );
    assert!(next.contains(&ModelRow::NewConversation));
    assert!(!read.contains(&ModelRow::NewConversation));
    // Usage has its own button beside the model pill (your word, 2026-11-21): the menu ends
    // with its models (or the new conversation), no line, no Usage row.
    assert_eq!(next.last(), Some(&ModelRow::NewConversation));
    assert!(
        matches!(read.last(), Some(ModelRow::Model { .. })),
        "{read:?}"
    );
    assert!(!read.iter().any(|r| matches!(r, ModelRow::NewConversation)));
}

#[test]
fn model_rows_mark_the_new() {
    let new = ["sonnet".to_string(), "gone".to_string()];
    let rows = model_rows(
        &Lookup::Ready(claude_list()),
        &start(None, None),
        Live,
        &new,
    );
    let marked: Vec<_> = rows
        .iter()
        .filter(|r| matches!(r, ModelRow::Model { new: true, .. }))
        .collect();
    let [ModelRow::Model { label, .. }] = marked[..] else {
        panic!("{marked:?}");
    };
    assert!(label.starts_with("Sonnet"), "{label}");
}

#[test]
fn model_rows_mark_the_chosen() {
    let list = Lookup::Ready(claude_list());
    let models = |s: &Start| -> Vec<(usize, bool, Option<String>, bool)> {
        model_rows(&list, s, Live, &[])
            .into_iter()
            .filter_map(|r| match r {
                ModelRow::Model {
                    ix,
                    current,
                    effort,
                    has_efforts,
                    ..
                } => Some((ix, current, effort, has_efforts)),
                _ => None,
            })
            .collect()
    };
    let rows = models(&start(Some("sonnet"), Some("low")));
    let current: Vec<_> = rows.iter().filter(|r| r.1).collect();
    assert_eq!(current.len(), 1, "one is chosen: {rows:?}");
    assert_eq!(current[0].2.as_deref(), Some("low"), "its effort, in grey");
    assert!(
        rows.iter().filter(|r| !r.1).all(|r| r.2.is_none()),
        "the others show no effort"
    );
    // Nothing chosen: nothing is ticked.
    assert!(models(&start(None, None)).iter().all(|r| !r.1));
    // agy's effort rides in the id.
    let agy = Lookup::Ready(agy_list());
    let rows = model_rows(
        &agy,
        &start(Some("claude-opus-5-5-high"), None),
        Restart,
        &[],
    );
    assert!(rows.iter().any(|r| matches!(
            r,
            ModelRow::Model { ix: 1, current: true, effort: Some(e), has_efforts: true, .. } if e == "high"
        )));
}

#[test]
fn a_model_switch_keeps_the_effort_it_has() {
    let list = claude_list();
    let sonnet = &list.models[2];
    assert_eq!(
        effort_on_switch(sonnet, Some("low")).as_deref(),
        Some("low")
    );
    // Claude clamps an effort the model lacks; nothing is made up for it.
    let no_effort = model("haiku", "Haiku", None, &[]);
    assert_eq!(effort_on_switch(&no_effort, Some("low")), None);
    assert_eq!(effort_on_switch(sonnet, Some("max-ish")), None);
    // agy's model ids carry the effort: one must be named (the current, else medium).
    let agy = agy_list();
    let opus = &agy.models[1];
    assert_eq!(
        effort_on_switch(opus, Some("high")).as_deref(),
        Some("high")
    );
    assert_eq!(effort_on_switch(opus, None).as_deref(), Some("medium"));
    assert_eq!(
        effort_on_switch(opus, Some("xhigh")).as_deref(),
        Some("medium")
    );
    let (id, effort) = AGY.model_flags(opus, effort_on_switch(opus, None).as_deref());
    assert_eq!((id.as_str(), effort), ("claude-opus-5-5-medium", None));
}

#[test]
fn effort_rows_list_only_the_models_levels() {
    let list = claude_list();
    let s = start(Some("sonnet"), Some("low"));
    let levels = |ix| -> Vec<(String, bool)> { effort_rows(&list, ix, &s) };
    let on_sonnet = levels(2);
    assert!(on_sonnet.iter().any(|(l, c)| l == "low" && *c));
    assert!(on_sonnet.iter().filter(|(_, c)| *c).count() == 1);
    let on_opus = levels(1);
    assert!(on_opus.iter().all(|(_, c)| !c), "another model: no tick");
    assert_eq!(
        on_opus.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>(),
        list.models[1]
            .efforts
            .iter()
            .map(|e| e.level.as_str())
            .collect::<Vec<_>>()
    );
}

#[test]
fn effort_words() {
    assert_eq!(effort_word("high"), "High");
    assert_eq!(effort_word("xhigh"), "XHigh");
    assert_eq!(effort_word("low"), "Low");
    assert_eq!(effort_word("max"), "Max");
    assert_eq!(effort_word(""), "");
    assert_eq!(
        model_chip_text("Claude Example 5", Some("high")),
        "Claude Example 5  High"
    );
    // A pill (the designer's details): its chevron is the app's icon, not a ▾ in the text.
    assert_eq!(model_chip_text("Opus 5.5", None), "Opus 5.5");
}

/// The mode pill's icon (the designer's details): shield to ask, a pen to accept edits, a
/// checklist to plan, a bolt for auto; anything else the shield.
#[test]
fn each_mode_has_its_icon() {
    use fuxx_ui::icons::Icon;
    assert_eq!(mode_icon("default"), Icon::Shield);
    assert_eq!(mode_icon("acceptEdits"), Icon::FilePen);
    assert_eq!(mode_icon("plan"), Icon::ListChecks);
    assert_eq!(mode_icon("auto"), Icon::Zap);
    assert_eq!(mode_icon("bypassPermissions"), Icon::Shield);
}

#[test]
fn mode_chip_says_the_mode_in_force() {
    let modes = CLAUDE.info().modes;
    let chip = |chosen, reported, default| mode_chip_text(modes, chosen, reported, default);
    assert_eq!(
        chip(Some("plan"), Some("default"), None).as_deref(),
        Some("Plan"),
        "chosen first"
    );
    assert_eq!(
        chip(None, Some("default"), None).as_deref(),
        Some("Ask before edits"),
        "then what the agent reports"
    );
    assert_eq!(
        mode_chip_text(AGY.info().modes, None, None, AGY.info().default_mode).as_deref(),
        Some("Auto"),
        "then the provider's default"
    );
    assert_eq!(
        chip(None, Some("bypassPermissions"), None).as_deref(),
        Some("bypassPermissions"),
        "a mode not listed: its id"
    );
    assert_eq!(chip(None, None, None), None, "none known");
    assert_eq!(
        mode_chip_text(&[], Some("plan"), None, None),
        None,
        "no modes"
    );
}

#[test]
fn next_mode_steps_through_the_modes_and_wraps() {
    let modes = CLAUDE.info().modes;
    assert_eq!(next_mode(modes, Some("default")), Some("acceptEdits"));
    assert_eq!(next_mode(modes, Some("acceptEdits")), Some("plan"));
    assert_eq!(next_mode(modes, Some("plan")), Some("auto"));
    assert_eq!(next_mode(modes, Some("auto")), Some("default"), "wraps");
    assert_eq!(next_mode(modes, None), Some("default"), "none known: first");
    assert_eq!(
        next_mode(modes, Some("bypassPermissions")),
        Some("default"),
        "one not in the list: first"
    );
    assert_eq!(next_mode(&[], Some("plan")), None, "no modes");
}

#[test]
fn mode_rows_list_the_modes_with_the_current_ticked() {
    let words = |rows: &[ModeRow]| -> Vec<String> {
        rows.iter()
            .map(|r| match r {
                ModeRow::Heading => "Mode".into(),
                ModeRow::Mode { label, current, .. } => {
                    format!("{}{label}", if *current { "+" } else { "" })
                }
                ModeRow::Note(n) => n.to_string(),
                ModeRow::NewConversation => "New conversation".into(),
            })
            .collect()
    };
    let modes = CLAUDE.info().modes;
    let live = mode_rows(modes, Some("plan"), Applies::Live);
    assert_eq!(
        words(&live),
        ["Mode", "Ask before edits", "Accept edits", "+Plan", "Auto"]
    );
    assert!(
        live.iter().all(|r| match r {
            ModeRow::Mode { about, .. } => !about.is_empty(),
            _ => true,
        }),
        "each mode says what it does"
    );
    assert_eq!(
        words(&mode_rows(modes, None, Applies::Restart))[1..],
        ["Ask before edits", "Accept edits", "Plan", "Auto"],
        "none known: none ticked; a restart is no note"
    );
    assert_eq!(
        words(&mode_rows(modes, Some("plan"), Applies::NextConversation)),
        [
            "Mode",
            "applies to a new conversation",
            "Ask before edits",
            "Accept edits",
            "+Plan",
            "Auto",
            "New conversation"
        ]
    );
}

#[test]
fn the_mode_in_force_is_chosen_then_reported_then_default() {
    assert_eq!(
        current_mode(Some("plan"), Some("auto"), Some("x")),
        Some("plan")
    );
    assert_eq!(current_mode(None, Some("auto"), Some("x")), Some("auto"));
    assert_eq!(current_mode(None, None, Some("x")), Some("x"));
    assert_eq!(current_mode(None, None, None), None);
}

/// The 2026-11-25 chores ("make it appear in the middle not right aligned"): the clock's
/// panel sits with its middle over the button's middle.
#[test]
fn centred_dx_puts_the_panel_middle_over_the_button() {
    assert_eq!(centred_dx(28., 280.), -126.);
    assert_eq!(centred_dx(280., 280.), 0.);
}

#[test]
fn the_branch_chip_names_the_branch() {
    // A pill as the shell tab's (chores: "redesign the chat on agent tab to be more likely in
    // terminal tab"): the app's branch icon draws beside the name, no ⑂ or ▾ in the text.
    assert_eq!(branch_chip_text("master"), "master");
    assert_eq!(branch_chip_text("feature/rows"), "feature/rows");
}

#[test]
fn the_folder_chip_names_the_folder() {
    assert_eq!(
        folder_chip_text(Path::new("/home/me/code/my-app")),
        "my-app"
    );
    assert_eq!(folder_chip_text(Path::new("/")), "/");
}

/// Your words: "make sure when we already make a prompt, disabled the change
/// project/folder": the folder changes before the first message only (and only with an
/// agent to start there).
#[test]
fn the_folder_is_fixed_once_you_have_spoken() {
    assert!(folder_changeable(true, false));
    assert!(!folder_changeable(true, true), "spoken: fixed");
    assert!(!folder_changeable(false, false), "no agent");
}

#[test]
fn the_top_line_carries_cost_and_context() {
    assert_eq!(
        usage_line(Some(0.2116182), Some(18)).as_deref(),
        Some("$0.21 \u{b7} context 18%")
    );
    assert_eq!(usage_line(Some(1.5), None).as_deref(), Some("$1.50"));
    assert_eq!(usage_line(None, Some(3)).as_deref(), Some("context 3%"));
    assert_eq!(usage_line(None, None), None);
}

#[test]
fn step_for_covers_every_case() {
    // Sending (your message is going, M11ba): today's steps. (applies, running, spoken,
    // working) → step.
    let table = [
        // Before the first message: live on a running process, else a restart (which, with
        // no process, only changes how it starts).
        (Live, true, false, false, Step::Live),
        (Live, false, false, false, RestartNow),
        (Restart, true, false, false, RestartNow),
        (Restart, false, false, false, RestartNow),
        (NextConversation, true, false, false, RestartNow),
        (NextConversation, false, false, false, RestartNow),
        // While a turn runs: held for it.
        (Live, true, true, true, Held),
        (Live, false, true, true, Held),
        (Restart, true, true, true, Held),
        (Restart, false, true, true, Held),
        // Between turns.
        (Live, true, true, false, Step::Live),
        (Live, false, true, false, NextStart),
        (Restart, true, true, false, RestartNow),
        (Restart, false, true, false, NextStart),
        // Only a new conversation takes it: never this one.
        (NextConversation, true, true, false, NextStart),
        (NextConversation, false, true, false, NextStart),
        (NextConversation, true, true, true, NextStart),
        (NextConversation, false, true, true, NextStart),
    ];
    for (applies, running, spoken, working, want) in table {
        assert_eq!(
            step_for(applies, running, spoken, working, false, true),
            want,
            "{applies:?} running {running} spoken {spoken} working {working} sending"
        );
    }
    // A pick on its own (M11ba): nothing reaches a running agent and nothing restarts — it
    // is held for your next message. With no process only the start flags change.
    let picks = [
        (Live, true, true, false, Held),
        (Restart, true, true, false, Held),
        (Live, true, false, false, Held),
        (Restart, true, false, false, Held),
        (NextConversation, true, false, false, Held),
        (Live, false, false, false, RestartNow),
        (Live, false, true, false, NextStart),
        (Live, true, true, true, Held),
        (Restart, true, true, true, Held),
        (NextConversation, true, true, false, NextStart),
        (NextConversation, false, true, true, NextStart),
    ];
    for (applies, running, spoken, working, want) in picks {
        assert_eq!(
            step_for(applies, running, spoken, working, false, false),
            want,
            "{applies:?} running {running} spoken {spoken} working {working} picked"
        );
    }
}

/// Chore 27: a change the agent takes mid-turn (Claude's mode) goes at once on a running
/// process, while a turn runs or a card waits; anything else keeps its step.
#[test]
fn a_mid_turn_change_goes_while_the_turn_runs() {
    for sending in [false, true] {
        assert_eq!(step_for(Live, true, true, true, true, sending), Step::Live);
        assert_eq!(step_for(Live, true, true, true, false, sending), Held);
        // No process: the next start takes it, as before.
        assert_eq!(step_for(Live, false, true, true, true, sending), Held);
        assert_eq!(step_for(Restart, true, true, true, true, sending), Held);
    }
    assert_eq!(step_for(Live, true, true, false, true, true), Step::Live);
    // Between turns a pick waits for your message, mid-turn kind or not.
    assert_eq!(step_for(Live, true, true, false, true, false), Held);
}

#[test]
fn switched_notices() {
    let model = |effort: Option<&str>| Change::Model {
        id: "sonnet".into(),
        effort: effort.map(String::from),
    };
    assert_eq!(
        switched_notice(
            &model(Some("medium")),
            Some("Claude Sonnet 5.5"),
            None,
            None
        ),
        "Switched to Claude Sonnet 5.5 \u{b7} medium"
    );
    assert_eq!(
        switched_notice(&model(None), Some("Claude Sonnet 5.5"), None, None),
        "Switched to Claude Sonnet 5.5"
    );
    assert_eq!(
        switched_notice(&model(None), None, None, None),
        "Switched to sonnet",
        "no label: the id"
    );
    assert_eq!(
        switched_notice(&Change::Mode("plan".into()), None, Some("Plan"), None),
        "Switched to Plan"
    );
    let home = Path::new("/home/me");
    assert_eq!(
        switched_notice(
            &Change::Folder(home.join("code/scratch")),
            None,
            None,
            Some(home)
        ),
        "Moved to ~/code/scratch"
    );
    assert_eq!(
        switched_notice(&Change::Folder("/tmp/x".into()), None, None, Some(home)),
        "Moved to /tmp/x",
        "outside home: as it is"
    );
}

fn rate(name: &str, state: LimitState, resets_at: Option<i64>) -> RateLimit {
    RateLimit {
        limit: name.into(),
        state,
        resets_at,
        used_pct: None,
    }
}

#[test]
fn resets_in_words() {
    assert_eq!(resets_in(316_800), "Resets in 3d 16h");
    assert_eq!(resets_in(7_500), "Resets in 2h 5m");
    assert_eq!(resets_in(3_540), "Resets in 59m");
    assert_eq!(resets_in(0), "Resets now");
    assert_eq!(resets_in(-5), "Resets now");
    // The boundaries: a minute short of an hour, the hour, a day, a day and an hour.
    assert_eq!(resets_in(3_599), "Resets in 59m");
    assert_eq!(resets_in(3_600), "Resets in 1h");
    assert_eq!(resets_in(86_399), "Resets in 23h 59m");
    assert_eq!(resets_in(86_400), "Resets in 1d");
    assert_eq!(resets_in(90_000), "Resets in 1d 1h");
    assert_eq!(
        resets_in(90_059),
        "Resets in 1d 1h",
        "the minutes drop from a day"
    );
    // Under a minute is still a minute left, not "now".
    assert_eq!(resets_in(1), "Resets in 1m");
    assert_eq!(resets_in(59), "Resets in 1m");
    assert_eq!(resets_in(60), "Resets in 1m");
}

#[test]
fn reset_text_counts_a_moment_down_and_keeps_the_agents_words() {
    assert_eq!(
        reset_text(&Reset::At(1_000 + 7_500), 1_000),
        "Resets in 2h 5m"
    );
    assert_eq!(reset_text(&Reset::At(1_000), 1_000), "Resets now");
    assert_eq!(
        reset_text(&Reset::At(500), 1_000),
        "Resets now",
        "a past time"
    );
    assert_eq!(
        reset_text(&Reset::Words("Nov 17 at 8:10pm".into()), 0),
        "Resets Nov 17 at 8:10pm"
    );
}

#[test]
fn limit_lines() {
    assert_eq!(limit_line(&rate("s", LimitState::Fine, None), 0), None);
    assert_eq!(
        limit_line(&rate("s", LimitState::Close, Some(1)), 0).as_deref(),
        Some("Close to limit")
    );
    // 14:00 local at +7 h.
    let at = 7 * 3600;
    assert_eq!(
        limit_line(&rate("s", LimitState::Reached, Some(at)), 7 * 3600).as_deref(),
        Some("Limit reached \u{b7} resets 14:00")
    );
    assert_eq!(
        limit_line(&rate("s", LimitState::Reached, None), 0).as_deref(),
        Some("Limit reached")
    );
}

#[test]
fn the_chip_warns_while_a_limit_is_close_or_reached() {
    assert!(!limits_warn(&[], 0));
    assert!(!limits_warn(&[rate("a", LimitState::Fine, None)], 0));
    assert!(limits_warn(
        &[
            rate("a", LimitState::Fine, None),
            rate("b", LimitState::Close, None)
        ],
        0
    ));
    assert!(limits_warn(&[rate("a", LimitState::Reached, None)], 0));
    // A limit whose reset has come is fine again (no dot), the moment itself included.
    let gone = [rate("a", LimitState::Reached, Some(100))];
    assert!(limits_warn(&gone, 99));
    assert!(!limits_warn(&gone, 100));
    assert!(!limits_warn(&gone, 500));
}

#[test]
fn a_limit_past_its_reset_says_nothing() {
    let found = Lookup::Ready(vec![group("", vec![read("Session", 50, None)])]);
    let said = [
        rate("Session", LimitState::Reached, Some(100)),
        rate("Opus", LimitState::Close, Some(100)),
    ];
    assert_eq!(
        usage_rows(Some(&found), &said, None, 500, 0),
        vec![limit_row("Session", Some(50), None, None)],
        "no note, no reset, no line of its own"
    );
}

fn read(name: &str, left: u8, resets: Option<Reset>) -> UsageLimit {
    UsageLimit::Read {
        name: name.into(),
        left_pct: left,
        resets,
    }
}

fn group(name: &str, limits: Vec<UsageLimit>) -> UsageGroup {
    UsageGroup {
        name: name.into(),
        about: None,
        limits,
    }
}

fn limit_row(name: &str, left: Option<u8>, resets: Option<&str>, note: Option<&str>) -> UsageRow {
    UsageRow::Limit {
        name: name.into(),
        used_pct: left.map(|l| 100 - l),
        resets: resets.map(String::from),
        note: note.map(String::from),
    }
}

/// The usage view's "Top …" lines (the designer's details: a heading, then up to 3 rows,
/// each a name and its percentage, nothing wrapping): read from the agent's text.
#[test]
fn a_top_line_becomes_a_short_list() {
    let (title, items) = top_list(
        "Top skills: /superpowers:executing-plans 8%, /superpowers:writing-plans 3%, \
             /superpowers:systematic-debugging 2%, /ecc:frontend-design-direction 1%",
    )
    .expect("a top line");
    assert_eq!(title, "Top skills");
    assert_eq!(
        items,
        [
            ("/superpowers:executing-plans".to_string(), "8%".to_string()),
            ("/superpowers:writing-plans".to_string(), "3%".to_string()),
            (
                "/superpowers:systematic-debugging".to_string(),
                "2%".to_string()
            ),
        ],
        "the first three"
    );
    let (_, one) = top_list("Top plugins: superpowers 16%").expect("one item");
    assert_eq!(one, [("superpowers".to_string(), "16%".to_string())]);
    assert_eq!(top_list("Current session 38% left"), None, "not a top line");
    assert_eq!(top_list("Top skills:"), None, "nothing listed");
}

#[test]
fn usage_rows_say_checking_failed_and_unavailable() {
    let quiet = |t: &str| vec![UsageRow::Quiet(t.into())];
    assert_eq!(usage_rows(None, &[], None, 0, 0), quiet(CHECKING));
    assert_eq!(
        usage_rows(Some(&Lookup::Loading), &[], None, 0, 0),
        quiet(CHECKING)
    );
    assert_eq!(
        usage_rows(Some(&Lookup::Failed("why".into())), &[], None, 0, 0),
        quiet(USAGE_FAILED)
    );
    assert_eq!(
        usage_rows(Some(&Lookup::Ready(Vec::new())), &[], None, 0, 0),
        quiet(USAGE_FAILED),
        "a reading with nothing in it"
    );
    assert_eq!(
        usage_rows(None, &[], Some("Claude"), 0, 0),
        quiet("Usage isn't available for Claude")
    );
}

/// Your words (2026-11-22): "why it show everything including the top skills etc? i dont
/// need that" — Claude's "Top …" lists after its limits are left out.
/// The model menu (the lead designer's spec, 2026-11-22): each family's first model in the
/// catalog is "Latest", the rest "Older"; a short list (under 7) isn't grouped.
#[test]
fn models_group_into_each_familys_latest_and_the_older() {
    let labels = [
        "Opus 5.5",
        "Fable 5.2",
        "Sonnet 5.5",
        "Haiku 5.5",
        "Fable 5.1",
        "Opus 5",
        "Sonnet 4.6",
    ];
    let (latest, older) = group_models(&labels).expect("seven: grouped");
    assert_eq!(latest, [0, 1, 2, 3]);
    assert_eq!(older, [4, 5, 6]);
    assert_eq!(group_models(&labels[..6]), None, "six: flat");
    assert_eq!(
        group_models(&["A 1", "B 1", "C 1", "D 1", "E 1", "F 1", "G 1"]),
        None,
        "no older: flat"
    );
    assert_eq!(split_label("Opus 5.5"), ("Opus", Some("5.5")));
    assert_eq!(split_label("Default"), ("Default", None));
}

/// The lead designer's second pass (2026-11-22): the current model always shows; an older
/// one sits in the top group right after its family's newest.
#[test]
fn an_older_current_model_shows_after_its_familys_newest() {
    let labels = [
        "Opus 5.5",
        "Fable 5.2",
        "Sonnet 5.5",
        "Haiku 5.5",
        "Fable 5.1",
        "Opus 5",
        "Sonnet 4.6",
    ];
    let (top, older) = model_groups(&labels, Some(5)).expect("grouped");
    assert_eq!(top, [0, 5, 1, 2, 3], "Opus 5 after Opus 5.5");
    assert_eq!(older, [4, 6]);
    assert_eq!(
        model_groups(&labels, Some(2)),
        group_models(&labels),
        "a latest current: as grouped"
    );
    assert_eq!(model_groups(&labels, None), group_models(&labels));
    assert_eq!(model_groups(&labels[..6], Some(5)), None, "flat stays flat");
}

#[test]
fn usage_rows_leave_out_the_top_lists() {
    let found = Lookup::Ready(vec![UsageGroup {
        name: String::new(),
        about: None,
        limits: vec![
            UsageLimit::Read {
                name: "Current session".into(),
                left_pct: 50,
                resets: None,
            },
            UsageLimit::Text("Top skills: /a 8%, /b 6%".into()),
            UsageLimit::Text("Top plugins: x 24%".into()),
        ],
    }]);
    let rows = usage_rows(Some(&found), &[], None, 0, 0);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(matches!(&rows[0], UsageRow::Limit { name, .. } if name == "Current session"));
}

#[test]
fn usage_rows_list_each_group_and_limit() {
    let found = Lookup::Ready(vec![
        group(
            "Pro models",
            vec![
                read("Daily", 63, Some(Reset::At(10_000 + 316_800))),
                UsageLimit::Text("Mystery".into()),
            ],
        ),
        group(
            "",
            vec![read(
                "Session",
                100,
                Some(Reset::Words("Nov 17 at 8:10pm".into())),
            )],
        ),
    ]);
    assert_eq!(
        usage_rows(Some(&found), &[], None, 10_000, 0),
        vec![
            UsageRow::Heading("Pro models".into()),
            limit_row("Daily", Some(63), Some("Resets in 3d 16h"), None),
            UsageRow::Text("Mystery".into()),
            limit_row("Session", Some(100), Some("Resets Nov 17 at 8:10pm"), None),
        ]
    );
}

#[test]
fn usage_rows_put_what_the_agent_said_under_its_limit() {
    let found = Lookup::Ready(vec![group(
        "",
        vec![read("Session", 4, None), read("Weekly", 80, None)],
    )]);
    let said = [
        rate("Session", LimitState::Reached, Some(7 * 3600)),
        rate("Weekly", LimitState::Fine, Some(1)),
        rate("Opus", LimitState::Close, Some(1_000 + 3_540)),
    ];
    assert_eq!(
        usage_rows(Some(&found), &said, None, 1_000, 7 * 3600),
        vec![
            // No reset in the reading: the agent's moment fills it in.
            limit_row(
                "Session",
                Some(4),
                Some("Resets in 6h 43m"),
                Some("Limit reached \u{b7} resets 14:00")
            ),
            // Fine says nothing, and a Fine limit's old moment isn't shown as a reset.
            limit_row("Weekly", Some(80), None, None),
            // A limit the reading doesn't have, on its own.
            limit_row("Opus", None, Some("Resets in 59m"), Some("Close to limit")),
        ]
    );
    // Without a reading, the limits that are close or reached still show.
    assert_eq!(
        usage_rows(Some(&Lookup::Failed("x".into())), &said, None, 1_000, 0)
            .iter()
            .filter(|r| matches!(r, UsageRow::Limit { .. }))
            .count(),
        2
    );
}
