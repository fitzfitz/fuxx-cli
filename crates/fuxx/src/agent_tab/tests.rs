use super::*;

// ---- Prompt suggestions (a chore after M11ar) ----

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn with_suggestions_adds_the_flags_only_when_on() {
    let argv = words(&["claude", "-p"]);
    let flags = words(&["--prompt-suggestions", "true"]);
    assert_eq!(
        with_suggestions(argv.clone(), &flags, true),
        words(&["claude", "-p", "--prompt-suggestions", "true"])
    );
    assert_eq!(with_suggestions(argv.clone(), &flags, false), argv);
    // An agent with no such flags (agy) gets nothing.
    assert_eq!(with_suggestions(argv.clone(), &[], true), argv);
}

/// A preset that names the flag itself wins: nothing is added.
#[test]
fn with_suggestions_leaves_a_preset_that_names_the_flag() {
    let flags = words(&["--prompt-suggestions", "true"]);
    let preset = words(&["claude", "-p", "--prompt-suggestions", "false"]);
    assert_eq!(with_suggestions(preset.clone(), &flags, true), preset);
    let joined = words(&["claude", "--prompt-suggestions=false"]);
    assert_eq!(with_suggestions(joined.clone(), &flags, true), joined);
}

/// A resume's replay (ACP's `History`, gathered until the session starts) is the past, not news:
/// the Done it brings makes no "Finished" banner (the flood on reopening fuxx, 2026-12-12).
#[test]
fn a_replayed_history_is_not_news() {
    let started = || Event::Started {
        conversation: "c".into(),
        model: None,
    };
    let past = vec![Past::You {
        text: "hi".into(),
        id: None,
    }];
    assert!(!news(&[Event::History(past), started()]));
    assert!(news(&[started()]), "a fresh start has no history");
    assert!(news(&[Event::TurnDone {
        ok: true,
        message: None,
    }]));
}

/// A suggestion is kept only while Main is idle with nothing waiting to go.
#[test]
fn keeps_suggestion_only_when_idle() {
    assert!(keeps_suggestion(Status::Done, false));
    assert!(keeps_suggestion(Status::Idle, false));
    assert!(!keeps_suggestion(Status::Working, false), "a turn runs");
    assert!(
        !keeps_suggestion(Status::Waiting, false),
        "a permission waits"
    );
    assert!(!keeps_suggestion(Status::Done, true), "a message is queued");
}

#[test]
fn ghost_for_shows_only_in_the_idle_main_view() {
    let s = Some("go ahead and create it");
    let ghost = |s, main, permission, status| ghost_for(s, main, permission, status);
    assert_eq!(
        ghost(s, true, false, Status::Done).as_deref(),
        Some("go ahead and create it")
    );
    assert_eq!(ghost(None, true, false, Status::Done), None);
    assert_eq!(ghost(s, false, false, Status::Done), None, "a lane view");
    assert_eq!(ghost(s, true, true, Status::Waiting), None, "a permission");
    assert_eq!(ghost(s, true, false, Status::Working), None, "a turn runs");
}

#[test]
fn pasted_images_are_numbered_and_drawn_as_they_are() {
    assert_eq!(pasted_name(1), "Image #1");
    assert_eq!(pasted_name(12), "Image #12");
    assert_eq!(ext_for("image/jpeg"), "jpg", "a pasted JPEG's file for agy");
    assert_eq!(ext_for("image/webp"), "webp");
    assert_eq!(ext_for("image/png"), "png");
    assert!(matches!(image_format("image/gif"), gpui::ImageFormat::Gif));
    assert!(matches!(image_format("image/png"), gpui::ImageFormat::Png));
}

/// Your report (2026-11-22: "it first show blinking first then show the modal"): the open
/// motion runs only while the modal is fresh. After that nothing animates it — a new
/// animation (its id changed) starts again at 0 and drew the modal see-through for a frame.
#[test]
fn the_modal_moves_only_while_fresh() {
    assert_eq!(
        modal_motion(true),
        Some((Duration::from_millis(180), Duration::from_millis(140)))
    );
    assert_eq!(modal_motion(false), None, "settled: drawn as it is");
}
use crate::code_ask::CodeLines;
use fuxx_agent::providers::Picture;
use fuxx_ui::theme::tokens::contrast;

#[test]
fn an_agent_pick_inserts_at_name() {
    use crate::agent_box::AtRow;
    use fuxx_agent::providers::{AgentCommand, CommandKind};
    let file = FileHit {
        rel: "src/a.rs".into(),
        positions: Vec::new(),
        score: 0,
    };
    let named = |name: &str, kind| AgentCommand {
        name: name.into(),
        about: String::new(),
        kind,
        aliases: Vec::new(),
    };
    let commands = vec![
        named("example-skill", CommandKind::Skill),
        named("example-agent", CommandKind::Agent),
    ];
    let root = Path::new("/tmp/fx");
    let claude = fuxx_agent::providers::by_name("claude").unwrap();
    let insert = |row: AtRow| {
        at_insertion(
            &row,
            std::slice::from_ref(&file),
            &commands,
            root,
            root,
            claude,
        )
    };
    assert_eq!(insert(AtRow::File(0)).as_deref(), Some("src/a.rs "));
    let named_row = |ix| AtRow::Named {
        ix,
        positions: Vec::new(),
    };
    assert_eq!(insert(named_row(1)).as_deref(), Some("@example-agent "));
    assert_eq!(insert(named_row(0)).as_deref(), Some("/example-skill "));
    assert_eq!(insert(named_row(9)), None, "no such command");
    assert_eq!(insert(AtRow::Heading("Files")), None);
}

#[test]
fn an_edit_tool_call_emits_edit_with_paths_joined_to_cwd() {
    let mut open = HashSet::new();
    let cwd = Path::new("/tmp/fx");
    let started = Event::ToolStarted {
        id: "t1".into(),
        name: "Write".into(),
        summary: "hello.txt".into(),
        parent: None,
        detail: None,
        writes: vec!["hello.txt".into(), String::new()],
        texts: Vec::new(),
    };
    assert_eq!(
        edit_events(&started, cwd, None, &mut open, &mut Reasons::default()),
        vec![AgentTabEvent::Edit {
            call: "t1".into(),
            paths: vec![PathBuf::from("/tmp/fx/hello.txt")],
        }]
    );
    let other = Event::ToolFinished {
        id: "t0".into(),
        ok: true,
        summary: String::new(),
        output: None,
    };
    assert!(edit_events(&other, cwd, None, &mut open, &mut Reasons::default()).is_empty());
    let finished = Event::ToolFinished {
        id: "t1".into(),
        ok: true,
        summary: String::new(),
        output: None,
    };
    assert_eq!(
        edit_events(&finished, cwd, None, &mut open, &mut Reasons::default()),
        vec![AgentTabEvent::EditDone {
            call: "t1".into(),
            ok: true
        }]
    );
    assert!(open.is_empty());
    // A call that writes nothing says nothing.
    let read = Event::ToolStarted {
        id: "t2".into(),
        name: "Read".into(),
        summary: String::new(),
        parent: None,
        detail: None,
        writes: vec![],
        texts: Vec::new(),
    };
    assert!(edit_events(&read, cwd, None, &mut open, &mut Reasons::default()).is_empty());
}

fn said(text: &str, parent: Option<&str>) -> Event {
    Event::MessageDone {
        message: "m".into(),
        text: text.into(),
        parent: parent.map(String::from),
    }
}

fn edit_call(id: &str, parent: Option<&str>) -> Event {
    Event::ToolStarted {
        id: id.into(),
        name: "Edit".into(),
        summary: "a.rs".into(),
        parent: parent.map(String::from),
        detail: None,
        writes: vec!["a.rs".into()],
        texts: vec![fuxx_agent::providers::EditText::Inserted("x".into())],
    }
}

fn finish(id: &str, ok: bool) -> Event {
    Event::ToolFinished {
        id: id.into(),
        ok,
        summary: String::new(),
        output: None,
    }
}

/// Feeds events through `edit_events` as the tab does; what it told, in order.
fn told_by(events: &[Event]) -> Vec<AgentTabEvent> {
    let (mut open, mut reasons) = (HashSet::new(), Reasons::default());
    let cwd = Path::new("/tmp/fx");
    events
        .iter()
        .flat_map(|e| edit_events(e, cwd, None, &mut open, &mut reasons))
        .collect()
}

fn noted(told: &[AgentTabEvent]) -> Vec<&crate::edit_notes::EditNote> {
    told.iter()
        .filter_map(|t| match t {
            AgentTabEvent::EditNoted { note, .. } => Some(note),
            _ => None,
        })
        .collect()
}

#[test]
fn a_reason_is_the_last_text_before_the_edit() {
    let told = told_by(&[
        said("reuse an open tab", None),
        edit_call("t1", None),
        finish("t1", true),
    ]);
    let notes = noted(&told);
    assert_eq!(notes.len(), 1);
    assert_eq!(&*notes[0].reason, "reuse an open tab");
    assert_eq!(
        notes[0].texts,
        vec![fuxx_agent::providers::EditText::Inserted("x".into())]
    );
    assert!(matches!(
        told[told.len() - 2],
        AgentTabEvent::EditDone { .. }
    ));
}

#[test]
fn an_earlier_text_in_the_turn_counts() {
    let bash = Event::ToolStarted {
        id: "b1".into(),
        name: "Bash".into(),
        summary: "ls".into(),
        parent: None,
        detail: None,
        writes: vec![],
        texts: vec![],
    };
    let told = told_by(&[
        said("first look around", None),
        bash,
        finish("b1", true),
        edit_call("t1", None),
        finish("t1", true),
    ]);
    let notes = noted(&told);
    assert_eq!(notes.len(), 1);
    assert_eq!(&*notes[0].reason, "first look around");
}

#[test]
fn an_edit_with_no_text_before_it_in_the_turn_gets_no_note() {
    let done = Event::TurnDone {
        ok: true,
        message: None,
    };
    let told = told_by(&[
        said("last turn's words", None),
        done,
        edit_call("t1", None),
        finish("t1", true),
    ]);
    assert!(noted(&told).is_empty());
    assert!(
        told.iter()
            .any(|t| matches!(t, AgentTabEvent::EditDone { ok: true, .. }))
    );
}

#[test]
fn a_sub_agent_edit_takes_its_own_text() {
    let told = told_by(&[
        said("main words", None),
        said("sub words", Some("t0")),
        edit_call("t1", Some("t0")),
        finish("t1", true),
        edit_call("t2", None),
        finish("t2", true),
    ]);
    let notes = noted(&told);
    assert_eq!(notes.len(), 2);
    assert_eq!(&*notes[0].reason, "sub words");
    assert_eq!(&*notes[1].reason, "main words");
    assert_ne!(notes[0].reason_id, notes[1].reason_id);
}

#[test]
fn a_turn_ended_without_turn_done_leaves_no_reason() {
    // A force stop or a crash ends the turn with no `TurnDone` event: `end_turn` is what
    // they call.
    let (mut open, mut reasons) = (HashSet::new(), Reasons::default());
    let cwd = Path::new("/tmp/fx");
    edit_events(&said("old turn", None), cwd, None, &mut open, &mut reasons);
    reasons.end_turn();
    let told: Vec<_> = [edit_call("t1", None), finish("t1", true)]
        .iter()
        .flat_map(|e| edit_events(e, cwd, None, &mut open, &mut reasons))
        .collect();
    assert!(noted(&told).is_empty());
}

#[test]
fn a_failed_edit_gives_no_note() {
    let told = told_by(&[
        said("why", None),
        edit_call("t1", None),
        finish("t1", false),
    ]);
    assert!(noted(&told).is_empty());
    assert!(
        told.iter()
            .any(|t| matches!(t, AgentTabEvent::EditDone { ok: false, .. }))
    );
}

#[test]
fn process_end_is_reported_once() {
    let mut e = ProcessEnd::default();
    assert!(e.ended(Some(1)));
    assert_eq!(
        e.exited(Some(1), "nope".into()),
        Some((Some(1), "nope".into()))
    );
    assert_eq!(e.waited(), None);
    assert!(!e.ended(Some(1)), "a second Ended starts no timer");
}

#[test]
fn a_late_exited_after_the_wait_is_not_reported_again() {
    let mut e = ProcessEnd::default();
    assert_eq!(
        e.waited(),
        None,
        "no end yet: the timer has nothing to report"
    );
    assert!(e.ended(Some(2)));
    assert_eq!(e.waited(), Some((Some(2), String::new())));
    assert_eq!(e.exited(Some(2), "late".into()), None);
    // Exited with no Ended first (killed before it started): reported at once.
    let mut never = ProcessEnd::default();
    assert_eq!(
        never.exited(None, String::new()),
        Some((None, String::new()))
    );
    assert!(!never.ended(None));
}

#[test]
fn bad_resume_becomes_one_notice() {
    assert!(resume_failed(false, true));
    assert!(!resume_failed(true, true));
    assert!(!resume_failed(false, false));
    assert!(!resume_failed(true, false));
}

/// The 2026-11-25 chores ("branch on outer chatbox is not align"): the branch is read again
/// after the agent's tool calls finish and at a turn's end, not while words stream.
#[test]
fn the_branch_is_read_again_after_tools_and_turns() {
    assert!(rereads_branch(&Event::ToolFinished {
        id: "t".into(),
        ok: true,
        summary: String::new(),
        output: None,
    }));
    assert!(rereads_branch(&Event::TurnDone {
        ok: true,
        message: None,
    }));
    assert!(!rereads_branch(&Event::TextDelta {
        message: "m".into(),
        text: "hi".into(),
        parent: None,
    }));
}

/// Chore 23: an answered permission's line keeps a long command's first line, "…" after it
/// when there is more (its rows spilled over the chat's).
#[test]
fn a_long_command_shows_its_first_line() {
    assert_eq!(
        command_line("cargo test"),
        ("cargo test".to_string(), false)
    );
    assert_eq!(
        command_line("cat > a.sh <<'EOF'\nset -e\nEOF"),
        ("cat > a.sh <<'EOF' \u{2026}".to_string(), true)
    );
    assert_eq!(command_line("  \n  ls\n"), ("ls".to_string(), false));
    // A single line long enough to be cut opens too (the review of chore 23).
    let long = "cd my-app && cargo test retry -- --nocapture 2>&1 | grep -E 'FAILED|panicked'";
    assert_eq!(command_line(long), (long.to_string(), true));
}

/// The 2026-11-25 chores: an answered plan says how it went (chore 23: on its one line,
/// "Plan approved · auto-accept edits ✓").
#[test]
fn a_plan_answer_says_how_it_went() {
    assert_eq!(
        plan_answer_line(&Answer::AlwaysAllowed),
        "Plan approved \u{b7} auto-accept edits \u{2713}"
    );
    // Chore 26: approved into a mode, it says which.
    let auto = Answer::ApprovedInto {
        mode: "auto".into(),
        label: "Auto".into(),
    };
    assert_eq!(
        plan_answer_line(&auto),
        "Plan approved \u{b7} Auto mode \u{2713}"
    );
    assert_eq!(answer_line(&auto), "Allowed \u{b7} Auto mode");
    assert_eq!(plan_answer_line(&Answer::Allowed), "Plan approved \u{2713}");
    assert_eq!(
        plan_answer_line(&Answer::Denied(Some("split it".into()))),
        "Kept planning: split it"
    );
    assert_eq!(plan_answer_line(&Answer::Denied(None)), "Kept planning");
    assert_eq!(plan_answer_line(&Answer::Expired), "Expired");
}

#[test]
fn words_and_chips() {
    assert_eq!(lines_label(1), "1 line");
    assert_eq!(lines_label(84), "84 lines");
    assert_eq!(
        answer_line(&Answer::Denied(Some("no".into()))),
        "Denied: no"
    );
    assert_eq!(answer_line(&Answer::Expired), "Expired");
}

#[test]
fn the_at_query_is_one_word_after_the_at() {
    assert_eq!(at_query("see @src/ma", 4, 11), Some("src/ma"));
    assert_eq!(at_query("see @", 4, 5), Some(""));
    assert_eq!(at_query("see @src x", 4, 10), None, "a space ends it");
    assert_eq!(at_query("see src", 4, 7), None, "the @ is gone");
    assert_eq!(at_query("see @", 4, 4), None, "the caret went before it");
}

#[test]
fn a_picked_file_is_relative_to_the_agent_s_folder() {
    let root = Path::new("/w");
    assert_eq!(inserted_path(root, Path::new("/w"), "src/a.rs"), "src/a.rs");
    assert_eq!(inserted_path(root, Path::new("/w/src"), "src/a.rs"), "a.rs");
    assert_eq!(
        inserted_path(root, Path::new("/w/docs"), "src/a.rs"),
        "/w/src/a.rs"
    );
}

#[test]
fn an_attachment_is_removed_by_its_place() {
    let mut list = vec!["a".to_string(), "b".to_string(), "c".to_string()];
    assert!(remove_attachment(&mut list, 1));
    assert_eq!(list, ["a", "c"]);
    // Out of range (a chip from a frame before a send): nothing changes.
    assert!(!remove_attachment(&mut list, 2));
    assert_eq!(list, ["a", "c"]);
    assert!(remove_attachment(&mut list, 0));
    assert!(remove_attachment(&mut list, 0));
    assert!(list.is_empty());
    assert!(!remove_attachment(&mut list, 0));
}

static CWD_STR: &str = "/p/fuxx-cli";

fn code(first: usize, last: usize) -> CodeRef {
    CodeRef {
        path: PathBuf::from("/p/fuxx-cli/src/workspace.rs"),
        real: None,
        lines: CodeLines::Lines { first, last },
        fence: Some("rust".into()),
        body: "if let Some(tab) = pane.find(&path) {\n    return self.show(tab);\n}".into(),
    }
}

#[test]
fn wire_text_gives_code_with_its_path_from_the_agent_folder() {
    let list = [Attachment::Code(code(43, 45))];
    assert_eq!(
        wire_text("why?", &list, false, Path::new(CWD_STR)),
        "why?\n\nsrc/workspace.rs:43-45\n```rust\nif let Some(tab) = pane.find(&path) {\n    return self.show(tab);\n}\n```"
    );
    // A folder that doesn't hold the file gets the whole path.
    assert!(
        wire_text("", &list, false, Path::new("/q"))
            .starts_with("/p/fuxx-cli/src/workspace.rs:43-45\n")
    );
}

#[test]
fn the_same_code_twice_is_one_chip() {
    let a = Attachment::Code(code(43, 45));
    assert!(attachable(&[], &a));
    assert!(!attachable(
        std::slice::from_ref(&a),
        &Attachment::Code(code(43, 45))
    ));
    assert!(attachable(
        std::slice::from_ref(&a),
        &Attachment::Code(code(43, 46))
    ));
    assert!(attachable(
        std::slice::from_ref(&a),
        &Attachment::File(PathBuf::from("/p/fuxx-cli/src/workspace.rs"))
    ));
}

#[test]
fn the_code_chip_says_its_lines_and_tips_its_path() {
    let a = Attachment::Code(code(43, 45));
    assert_eq!(a.label(), "workspace.rs:43\u{2013}45");
    assert_eq!(a.glyph(), "</>");
    assert_eq!(a.tip().as_deref(), Some("/p/fuxx-cli/src/workspace.rs"));
    assert_eq!(Attachment::Text("x".into()).tip(), None);
}

fn pasted(n: usize, path: Option<&str>) -> Attachment {
    Attachment::Image {
        name: pasted_name(n),
        picture: Picture::new("image/png", b"x".to_vec()),
        path: path.map(PathBuf::from),
        inline: true,
    }
}

#[test]
fn a_pasted_image_is_its_marker_in_the_text() {
    assert_eq!(marker("Image #1"), "[Image #1]");
    let text = "compare [Image #1] with [Image #2]";
    let names = vec!["Image #2".to_string(), "Image #1".to_string()];
    assert_eq!(
        marker_ranges(text, &names),
        vec![
            (8..18, "Image #1".to_string()),
            (24..34, "Image #2".to_string())
        ]
    );
    // A pill deleted from the text: that image isn't sent; a file's chip still is.
    let sent = kept(
        "only [Image #2]",
        vec![pasted(1, None), pasted(2, None), image("a.png", None)],
    );
    let names: Vec<String> = sent.iter().map(Attachment::label).collect();
    assert_eq!(names, ["Image #2", "a.png"]);
    // No chip under your message for it: it's in the text.
    assert_eq!(labels(&sent), ["a.png"]);
    // Claude: the picture carries its marker; agy: the text names its file by it.
    assert_eq!(pictures(&sent)[0].label.as_deref(), Some("[Image #2]"));
    assert_eq!(pictures(&sent)[1].label, None);
    let agy = wire_text(
        "look at [Image #1]",
        &[pasted(1, Some("/tmp/fuxx-images/a.png"))],
        false,
        Path::new("/"),
    );
    assert_eq!(
        agy,
        "look at [Image #1]\n\n[Image #1]: /tmp/fuxx-images/a.png"
    );
}

fn image(name: &str, path: Option<&str>) -> Attachment {
    Attachment::Image {
        name: name.into(),
        picture: Picture::new("image/png", b"x".to_vec()),
        path: path.map(PathBuf::from),
        inline: false,
    }
}

#[test]
fn attachments_follow_the_text() {
    let text = |s: &str| Attachment::Text(s.into());
    assert_eq!(wire_text("fix", &[], false, Path::new(CWD_STR)), "fix");
    assert_eq!(
        wire_text("fix", &[text("out")], false, Path::new(CWD_STR)),
        "fix\n\nout"
    );
    assert_eq!(
        wire_text("", &[text("out")], false, Path::new(CWD_STR)),
        "out"
    );
}

#[test]
fn wire_text_puts_paths_after_the_text() {
    let list = [
        Attachment::File(PathBuf::from("/p/notes.txt")),
        image("shot.png", Some("/p/shot.png")),
        Attachment::Text("out".into()),
    ];
    // An agent that takes no image in the message gets its path, as a file's.
    assert_eq!(
        wire_text("look", &list, false, Path::new(CWD_STR)),
        "look\n\n/p/notes.txt\n\n/p/shot.png\n\nout"
    );
    // One that does gets the image apart (`Action::Send`'s images): not in the text.
    assert_eq!(
        wire_text("look", &list, true, Path::new(CWD_STR)),
        "look\n\n/p/notes.txt\n\nout"
    );
    assert_eq!(
        wire_text(
            "",
            &[image("a.png", Some("/p/a.png"))],
            true,
            Path::new(CWD_STR)
        ),
        ""
    );
    // Without a path (nothing wrote one) there is nothing to say.
    assert_eq!(
        wire_text("hi", &[image("a.png", None)], false, Path::new(CWD_STR)),
        "hi"
    );
}

/// Batch 3, chore 5: a sent path pill is already in the text (as typed), so the wire adds
/// nothing for it; the message's row lists it as a chip by its words.
#[test]
fn a_sent_path_pill_is_in_the_text_and_listed_as_a_chip() {
    let pill = Attachment::PathPill {
        path: PathBuf::from("/p/my-app/src/main.rs"),
        is_dir: false,
        label: "main.rs".into(),
    };
    assert_eq!(
        wire_text(
            "look at src/main.rs",
            std::slice::from_ref(&pill),
            false,
            Path::new(CWD_STR)
        ),
        "look at src/main.rs"
    );
    assert_eq!(labels(std::slice::from_ref(&pill)), ["main.rs"]);
    assert_eq!(pill.tip().as_deref(), Some("/p/my-app/src/main.rs"));
}

#[test]
fn labels_and_glyphs() {
    assert_eq!(
        Attachment::File(PathBuf::from("/p/notes.txt")).label(),
        "notes.txt"
    );
    assert_eq!(image("shot.png", None).label(), "shot.png");
    assert_eq!(Attachment::Text("a\nb".into()).label(), "a\nb");
    assert_eq!(image("shot.png", None).glyph(), "\u{1f5bc}");
    assert_eq!(Attachment::File(PathBuf::from("/p/a")).glyph(), "\u{1f4ce}");
}

/// Batch 3, chore 2's core for wave 3's Add to Chat: a quote's chip says its first line
/// (cut at 40), its tip where it came from, and it goes as a Markdown block quote under a
/// line naming its source, after your text.
#[test]
fn a_quote_is_labelled_tipped_and_sent_as_a_block_quote() {
    let quote = Attachment::Quote {
        text: "error: the build failed\n\n  at src/main.rs:4".into(),
        from: "Terminal api".into(),
    };
    assert_eq!(quote.label(), "error: the build failed");
    assert_eq!(quote.tip().as_deref(), Some("Quoted from Terminal api"));
    assert_eq!(quote.glyph(), "\u{275d}");
    let long = Attachment::Quote {
        text: "x".repeat(60),
        from: "Claude".into(),
    };
    assert_eq!(long.label(), format!("{}…", "x".repeat(39)));
    assert_eq!(
        wire_text("why?", &[quote], true, Path::new(CWD_STR)),
        "why?\n\nFrom Terminal api:\n> error: the build failed\n>\n>   at src/main.rs:4"
    );
    // It is listed under the message like any chip.
    assert_eq!(labels(&[long]), [format!("{}…", "x".repeat(39))]);
}

#[test]
fn media_types_by_extension() {
    for (name, want) in [
        ("a.png", Some("image/png")),
        ("a.PNG", Some("image/png")),
        ("a.jpg", Some("image/jpeg")),
        ("a.jpeg", Some("image/jpeg")),
        ("a.gif", Some("image/gif")),
        ("a.webp", Some("image/webp")),
        ("a.svg", None),
        ("a.txt", None),
        ("png", None),
        ("a.png.bak", None),
    ] {
        assert_eq!(media_type_for(Path::new(name)), want, "{name}");
    }
}

/// 5 MB (MiB): agy's raw limit, and Claude's after base64 (the API's per-image limit).
const FIVE_MB: usize = 5 * 1024 * 1024;

#[test]
fn an_image_told_as_a_path_is_refused_over_5_mb_raw() {
    let raw = ImageLimit::Raw(FIVE_MB);
    let ok = picture("big.png", "image/png", vec![0; FIVE_MB], raw, "agy")
        .expect("exactly 5 MB is taken");
    assert_eq!(ok.bytes.len(), FIVE_MB);
    assert_eq!(
        picture("big.png", "image/png", vec![0; FIVE_MB + 1], raw, "agy"),
        Err("Image over 5 MB: big.png".to_string())
    );
}

#[test]
fn an_image_sent_inline_is_refused_when_its_base64_is_over_5_mb() {
    let encoded = ImageLimit::Encoded(FIVE_MB);
    // 3,932,160 bytes are exactly 5 MB as base64; one more byte is 4 more digits.
    let ok = picture(
        "big.png",
        "image/png",
        vec![0; 3_932_160],
        encoded,
        "Claude",
    )
    .expect("exactly 5 MB once encoded is taken");
    assert_eq!(ok.data.len(), FIVE_MB);
    assert_eq!(
        picture(
            "big.png",
            "image/png",
            vec![0; 3_932_161],
            encoded,
            "Claude"
        ),
        Err("Image too big for Claude (3.75 MB max): big.png".to_string())
    );
}

#[test]
fn an_image_file_is_read_up_to_the_limit_only() {
    let dir = fuxx_base::test_temp::dir("fuxx-test-read");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let make = |name: &str, len: usize| {
        let path = dir.join(name);
        std::fs::File::create(&path)
            .unwrap()
            .set_len(len as u64)
            .unwrap();
        path
    };
    let raw = ImageLimit::Raw(FIVE_MB);
    let exact = read_image(&make("a.png", FIVE_MB), "a.png", raw, "agy").expect("exactly 5 MB");
    assert_eq!(exact.len(), FIVE_MB);
    assert_eq!(
        read_image(&make("b.png", FIVE_MB + 1), "b.png", raw, "agy"),
        Err("Image over 5 MB: b.png".to_string())
    );
    let encoded = ImageLimit::Encoded(FIVE_MB);
    let exact = read_image(&make("c.png", 3_932_160), "c.png", encoded, "Claude")
        .expect("exactly 5 MB once encoded");
    assert_eq!(exact.len(), 3_932_160);
    assert_eq!(
        read_image(&make("d.png", 3_932_161), "d.png", encoded, "Claude"),
        Err("Image too big for Claude (3.75 MB max): d.png".to_string())
    );
    assert!(read_image(&dir.join("none.png"), "none.png", raw, "agy").is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn old_pasted_images_are_removed_and_new_ones_kept() {
    let dir = fuxx_base::test_temp::dir("fuxx-test-clean");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let old = dir.join("old.png");
    let new = dir.join("new.png");
    std::fs::write(&old, b"x").unwrap();
    std::fs::write(&new, b"x").unwrap();
    let day = Duration::from_secs(24 * 60 * 60);
    let now = std::time::SystemTime::now();
    // Judged at a time 25 h on: both are old; at 1 h on: neither is.
    assert_eq!(
        clean_pasted(&dir, day, now + Duration::from_secs(60 * 60)),
        0
    );
    assert!(old.exists() && new.exists());
    std::fs::File::options()
        .write(true)
        .open(&old)
        .unwrap()
        .set_modified(now - Duration::from_secs(25 * 60 * 60))
        .unwrap();
    assert_eq!(clean_pasted(&dir, day, now), 1);
    assert!(!old.exists() && new.exists());
    // A folder that isn't there is nothing to clean.
    assert_eq!(clean_pasted(&dir.join("none"), day, now), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_pasted_image_goes_to_a_new_file_in_the_temp_folder() {
    let dir = fuxx_base::test_temp::dir("fuxx-test-paste");
    let _ = std::fs::remove_dir_all(&dir);
    let picture = Picture::new("image/png", b"png bytes".to_vec());
    let a = write_pasted(&dir, &picture, "png").expect("written");
    let b = write_pasted(&dir, &picture, "png").expect("written");
    assert_ne!(a, b, "each paste its own file");
    assert!(a.starts_with(&dir) && a.is_absolute());
    assert_eq!(a.extension().and_then(|e| e.to_str()), Some("png"));
    assert_eq!(std::fs::read(&a).unwrap(), b"png bytes");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_tool_s_print_changes_with_its_activity() {
    let a = Item::Tool {
        id: "t1".into(),
        name: "Read".into(),
        summary: "api.rs".into(),
        parent: None,
        running: false,
        ok: Some(true),
        result: String::new(),
        detail: None,
        output: None,
        dropped_lines: 0,
        activity: None,
    };
    let mut b = a.clone();
    if let Item::Tool { activity, .. } = &mut b {
        *activity = Some(Box::new(fuxx_agent::agent_activity::Activity {
            derived: "Read api.rs".into(),
            ..Default::default()
        }));
    }
    assert_ne!(fingerprint(&a), fingerprint(&b));
}

/// The subagent row chore: the robot's ink stands at least 25 degrees from the accent and
/// the three status colours, or is the dim fallback.
#[test]
fn the_lane_ink_stands_apart_or_falls_back_to_dim() {
    use fuxx_ui::theme::tokens::hue_of;
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let c = Colors::of(&theme);
        let ui = theme.ui();
        let p = theme.palette;
        let avoid = [ui.accent, ui.ring_working, ui.ring_waiting, ui.ring_done];
        let floors = [c.panel, c.row_hover, c.ask_fill, c.ask_cursor, c.page];
        match fuxx_ui::theme::tokens::lane_hue(&[p[4], p[5], p[6]], &avoid) {
            Some(_) => {
                let h = hue_of(c.lane_ink).expect("a hue");
                for a in avoid.iter().filter_map(|&a| hue_of(a)) {
                    let d = (h - a).abs() % 360.0;
                    let d = d.min(360.0 - d);
                    // The floor's nudge may move it a degree.
                    assert!(
                        d >= fuxx_ui::theme::tokens::LANE_HUE_MIN - 1.0,
                        "{name}: {d:.1} degrees"
                    );
                }
            }
            None => assert_eq!(
                c.lane_ink,
                readable(c.panel_dim, &floors, MARK_MIN),
                "{name}: the fallback"
            ),
        }
    }
}

/// Step 3: text on the tab's surfaces meets the text floor in every theme (`text_dim` on
/// `panel` and on `card` included).
#[test]
fn the_tab_s_text_meets_the_floor_in_every_theme() {
    for (name, theme) in fuxx_ui::theme::every_theme() {
        let c = Colors::of(&theme);
        for (what, fg, on) in [
            ("text", c.text, c.page),
            ("dim", c.dim, c.page),
            ("dim on panel", c.panel_dim, c.panel),
            ("tool name", c.tool_name, c.panel),
            ("failed", c.failed, c.page),
            ("failed on panel", c.failed_panel, c.panel),
            ("ask head", c.ask_head, c.ask_fill),
            ("ask dim", c.ask_dim, c.ask_fill),
            ("on accent", c.on_accent, c.accent),
            ("code", c.code_text, c.code_fill),
            ("todo active", c.todo_active, c.panel),
            // The composer's controls and pills (the designer's details): their words in
            // `dim` on the control and pill fills.
            ("dim on a control under the pointer", c.dim, c.control_hover),
            (
                "text on a control under the pointer",
                c.text,
                c.control_hover,
            ),
            // The tab's pills have no fill (2026-11-22): their words on the tab.
            ("dim on the tab", c.dim, c.outer),
            ("text on a pill under the pointer", c.text, c.pill_hover),
        ] {
            let got = contrast(fg, on);
            assert!(got >= TEXT_MIN - 0.01, "{name}: {what} {got:.2}");
        }
        // The question card (batch 3, chore 8; the lead designer's tokens): its words on
        // its fill and on the light, its marks, the digit on a filled mark, the answered
        // check on the page and on a hovered line.
        for (what, fg, on, floor) in [
            ("ask head", c.ask_head, c.ask_fill, TEXT_MIN),
            ("ask head lit", c.ask_head, c.ask_cursor, TEXT_MIN),
            ("ask dim lit", c.ask_dim, c.ask_cursor, TEXT_MIN),
            ("ask text", c.ask_text, c.ask_fill, TEXT_MIN),
            ("ask text lit", c.ask_text, c.ask_cursor, TEXT_MIN),
            ("ask mark", c.ask_mark, c.ask_fill, MARK_MIN),
            ("ask mark lit", c.ask_mark, c.ask_cursor, MARK_MIN),
            ("ask mark ink", c.ask_mark_ink, c.ask_mark, TEXT_MIN),
            ("ask key edge", c.ask_key_edge, c.ask_fill, QUIET_LINE_MIN),
            (
                "ask key edge lit",
                c.ask_key_edge,
                c.ask_cursor,
                QUIET_LINE_MIN,
            ),
            (
                "ask light",
                c.ask_cursor,
                c.ask_fill,
                fuxx_ui::theme::tokens::SOFT_LINE_MIN,
            ),
            // The design review: the "Recommended" tag reads as text (Latte's was 3.3:1),
            // and the preview well's code on the well.
            ("ask tag", c.ask_tag, c.ask_fill, TEXT_MIN),
            ("ask tag lit", c.ask_tag, c.ask_cursor, TEXT_MIN),
            ("ask well text", c.ask_well_text, c.ask_well, TEXT_MIN),
            ("ask done", c.ask_done, c.page, MARK_MIN),
            ("ask done hovered", c.ask_done, c.card_hover, MARK_MIN),
            // The lanes chore: the closing bar's words and marks on the box (and a
            // control under the pointer), the relay pill's words on its fill and its fill
            // on the tab.
            ("bar text", c.bar_text, c.box_fill, TEXT_MIN),
            ("bar text hovered", c.bar_text, c.control_hover, TEXT_MIN),
            ("bar dim", c.bar_dim, c.box_fill, TEXT_MIN),
            ("bar dim hovered", c.bar_dim, c.control_hover, TEXT_MIN),
            ("bar failed", c.bar_failed, c.box_fill, TEXT_MIN),
            (
                "bar failed hovered",
                c.bar_failed,
                c.control_hover,
                TEXT_MIN,
            ),
            ("bar ok", c.bar_ok, c.box_fill, MARK_MIN),
            // The subagent row chore: the robot on a row (at rest, hovered, waiting, lit)
            // and on the page (the strip, a lane's header).
            ("lane ink", c.lane_ink, c.panel, MARK_MIN),
            ("lane ink hovered", c.lane_ink, c.row_hover, MARK_MIN),
            ("lane ink waiting", c.lane_ink, c.ask_fill, MARK_MIN),
            ("lane ink waiting lit", c.lane_ink, c.ask_cursor, MARK_MIN),
            ("lane ink on the page", c.lane_ink, c.page, MARK_MIN),
            // The agent activity chore: an edit's ink (at rest and in a hovered column) and
            // the cursor's ring.
            ("bead edit", c.bead_edit, c.panel, MARK_MIN),
            ("track look", c.track_look, c.panel, MARK_MIN),
            ("bead edit hovered", c.bead_edit, c.row_hover, MARK_MIN),
            ("passed bead hovered", c.tool_ok, c.row_hover, MARK_MIN),
            ("track cursor", c.track_cursor, c.panel, MARK_MIN),
            ("ledger failing", c.ledger_failing, c.outer, TEXT_MIN),
            (
                "ledger failing on a pill under the pointer",
                c.ledger_failing,
                c.pill_hover,
                TEXT_MIN,
            ),
            // The lanes review, fix 5: "Ask Main about it" has an edge in every theme.
            ("bar edge", c.bar_edge, c.box_fill, QUIET_LINE_MIN),
            ("relay text", c.relay_text, c.relay_fill, TEXT_MIN),
            ("relay dim", c.relay_dim, c.relay_fill, TEXT_MIN),
            (
                "relay fill",
                c.relay_fill,
                c.outer,
                fuxx_ui::theme::tokens::SOFT_LINE_MIN,
            ),
        ] {
            let got = contrast(fg, on);
            assert!(got >= floor - 0.01, "{name}: {what} {got:.2}");
        }
        // Chore 33: Stop is a solid button (the dusty rose read as disabled): its circle
        // at least 3:1 on the box and on the ring it sits in (WCAG 1.4.11), at rest and
        // under the pointer, its square 3:1 on it, Force stop's square too.
        let mark = fuxx_ui::theme::tokens::MARK_MIN - 0.01;
        for (what, fg, on) in [
            ("stop on the box", c.stop_fill, c.box_fill),
            ("stop on its ring", c.stop_fill, c.outer),
            ("stop hovered on its ring", c.stop_hover, c.outer),
            ("stop's square", c.stop_square, c.stop_fill),
            ("stop's square hovered", c.stop_square, c.stop_hover),
            ("force stop's square", c.force_square, c.stop_fill),
            ("force stop's square hovered", c.force_square, c.stop_hover),
        ] {
            let got = contrast(fg, on);
            assert!(got >= mark, "{name}: {what} {got:.2}");
        }
        // Stopping… is quiet (the empty send's look, below): apart from Stop's circle.
        assert!(
            contrast(c.send_empty, c.stop_fill) >= mark,
            "{name}: Stopping… reads apart from Stop"
        );
        // The empty send circle shows on the ring it sits in, its arrow on it (the lead
        // designer's review, 2026-11-22).
        let ring = contrast(c.send_empty, c.outer);
        assert!(
            ring >= fuxx_ui::theme::tokens::SOFT_LINE_MIN - 0.01,
            "{name}: the empty send on its ring {ring:.2}"
        );
        let arrow = contrast(c.dim, c.send_empty);
        assert!(
            arrow >= fuxx_ui::theme::tokens::MARK_MIN - 0.01,
            "{name}: the empty send's arrow {arrow:.2}"
        );
        // The chat (spec B-B): your bubble and its chips, a queued one, an error card's text;
        // a failed result on a hovered row.
        for (what, fg, on) in [
            ("you", c.you_text, c.you_fill),
            ("you dim", c.you_dim, c.you_fill),
            ("chip", c.you_dim, c.chip_fill),
            ("queued", c.queued_text, c.queued_fill),
            ("error", c.error_text, c.error_fill),
            ("failed on a hovered row", c.failed_panel, c.row_hover),
            ("dim on a hovered row", c.panel_dim, c.row_hover),
        ] {
            let got = contrast(fg, on);
            assert!(got >= TEXT_MIN - 0.01, "{name}: {what} {got:.2}");
        }
        // Marks: the ok dot on a row and a hovered one, the error's octagon.
        let mark = fuxx_ui::theme::tokens::MARK_MIN - 0.01;
        for (what, fg, on) in [
            ("ok dot", c.tool_ok, c.panel),
            ("ok dot hovered", c.tool_ok, c.row_hover),
            ("error mark", c.error_mark, c.error_fill),
        ] {
            let got = contrast(fg, on);
            assert!(got >= mark, "{name}: {what} {got:.2}");
        }
        // The send circle (the designer's details): ready, the arrow on the accent (text's
        // floor, "on accent" above) and under the pointer, a mark; empty, a control ("dim on
        // a control" above).
        // Your reference (2026-11-22): send is the accent's circle with its arrow.
        let got = contrast(c.send_ink, c.send_fill);
        assert!(
            got >= fuxx_ui::theme::tokens::MARK_MIN - 0.01,
            "{name}: send's arrow {got:.2}"
        );
        let got = contrast(c.send_ink, c.send_hover);
        assert!(
            got >= fuxx_ui::theme::tokens::MARK_MIN - 0.01,
            "{name}: send hover {got:.2}"
        );
        // Raw text_dim, as the brief asks: on panel and on card.
        let ui = theme.ui();
        for (on, bg) in [("panel", ui.panel), ("card", ui.card)] {
            let got = contrast(ui.text_dim, bg);
            assert!(got >= TEXT_MIN - 0.01, "{name}: text_dim on {on} {got:.2}");
        }
    }
}
