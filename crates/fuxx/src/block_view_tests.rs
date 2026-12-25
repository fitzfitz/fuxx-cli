#[test]
fn a_folder_double_clicked_in_files_is_a_cd_at_an_empty_prompt_only() {
    use fuxx_term::blocks::RerunFacts;
    let ready = RerunFacts {
        ours: false,
        prompt_ready: true,
        at_input_start: true,
        bracketed: true,
        alt_screen: false,
    };
    assert_eq!(
        super::cd_bytes("/Users/me/code/api", ready).unwrap(),
        b"cd -- '/Users/me/code/api'\r"
    );
    // Spaces and quotes stay one argument; nothing in the name runs.
    assert_eq!(
        super::cd_bytes("/tmp/it's a $dir", ready).unwrap(),
        b"cd -- '/tmp/it'\\''s a $dir'\r"
    );
    // Not at an empty prompt: nothing is typed.
    let busy = RerunFacts {
        prompt_ready: false,
        ..ready
    };
    assert_eq!(super::cd_bytes("/tmp", busy), Err(Refusal::NotAtPrompt));
    let typed = RerunFacts {
        at_input_start: false,
        ..ready
    };
    assert_eq!(super::cd_bytes("/tmp", typed), Err(Refusal::Typed));
    let vim = RerunFacts {
        alt_screen: true,
        ..ready
    };
    assert_eq!(super::cd_bytes("/tmp", vim), Err(Refusal::NotAtPrompt));
    // A newline or a control character in the name: refused.
    assert!(super::cd_bytes("/tmp/a\nb", ready).is_err());
    assert!(super::cd_bytes("/tmp/a\x1bb", ready).is_err());
}

use super::*;
use fuxx_ui::theme::every_theme;
use fuxx_ui::theme::tokens::{MARK_MIN, TEXT_MIN, contrast, ensure_contrast};

#[test]
fn block_inks_meet_the_floors() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let bg = theme.background;
        assert_eq!(
            ui.block_ok,
            ensure_contrast(theme.palette[8], bg, MARK_MIN),
            "{name}"
        );
        assert_eq!(
            ui.block_failed,
            ensure_contrast(theme.palette[1], bg, MARK_MIN),
            "{name}"
        );
        assert_eq!(
            ui.block_running,
            ensure_contrast(ui.ring_working, bg, MARK_MIN),
            "{name}"
        );
        for (ink, c) in [
            ("block_ok", ui.block_ok),
            ("block_failed", ui.block_failed),
            ("block_running", ui.block_running),
            ("accent", ui.accent),
        ] {
            let r = contrast(c, bg);
            assert!(r >= MARK_MIN - 0.01, "{name}: {ink} on the terminal {r:.2}");
        }
        for (ink, c) in [
            ("text", ui.text),
            ("text_dim", ui.text_dim),
            ("text_faint", ui.text_faint),
        ] {
            for (on, s) in [("panel", ui.panel), ("panel_hover", ui.panel_hover)] {
                let r = contrast(c, s);
                assert!(r >= TEXT_MIN - 0.01, "{name}: {ink} on {on} {r:.2}");
            }
        }
        let failed = outcome_ink(Outcome::Failed(1), &ui);
        let r = contrast(failed, ui.panel);
        assert!(r >= TEXT_MIN - 0.01, "{name}: exit 1 on the chip {r:.2}");
        assert_eq!(outcome_ink(Outcome::Ok, &ui), ui.text_dim, "{name}");
        // Each outcome its colour.
        assert_eq!(bar_color(Outcome::Ok, &ui), ui.block_ok);
        assert_eq!(bar_color(Outcome::Unknown, &ui), ui.block_ok);
        assert_eq!(bar_color(Outcome::Failed(2), &ui), ui.block_failed);
        assert_eq!(bar_color(Outcome::Running, &ui), ui.block_running);
    }
}

#[test]
fn disabled_buttons_look_disabled() {
    for (name, theme) in every_theme() {
        let ui = theme.ui();
        let off = disabled_ink(&ui);
        // `text_dim` at half opacity on the chip's panel.
        assert_eq!(
            off,
            fuxx_ui::theme::mix(ui.panel, ui.text_dim, DISABLED_ALPHA),
            "{name}"
        );
        let apart = contrast(ui.text_dim, off);
        assert!(apart >= 1.5, "{name}: enabled vs disabled {apart:.2}");
        // Still there to see on the chip.
        let r = contrast(off, ui.panel);
        assert!(r >= 1.5, "{name}: disabled on the panel {r:.2}");
    }
}

#[test]
fn chip_texts() {
    assert_eq!(chip_outcome(Outcome::Failed(1)).as_deref(), Some("exit 1"));
    assert_eq!(chip_outcome(Outcome::Ok).as_deref(), Some("exit 0"));
    assert_eq!(chip_outcome(Outcome::Running).as_deref(), Some("running"));
    assert_eq!(chip_outcome(Outcome::Unknown), None);
    assert_eq!(chip_command("npm test\nsecond"), "npm test");
    let fifty = "x".repeat(50);
    let cut = chip_command(&fifty);
    assert_eq!(cut, format!("{}…", "x".repeat(40)));
    assert_eq!(
        chip_command(&"é".repeat(40)),
        "é".repeat(40),
        "40 chars stay"
    );
    // Short in a grid under `CHIP_NARROW`, or with less room than the long ones need.
    assert_eq!(chip_buttons(219.0, 400.0), ["Cmd", "Output", "Rerun"]);
    assert_eq!(
        chip_buttons(400.0, CHIP_LONG_MIN),
        ["Copy command", "Copy output", "Rerun"]
    );
    assert_eq!(
        chip_buttons(400.0, CHIP_LONG_MIN - 1.0),
        ["Cmd", "Output", "Rerun"]
    );
    assert_eq!(gutter_x(false), 8.0);
    assert_eq!(gutter_x(true), 6.0);
    assert_eq!(
        chip_label(Outcome::Failed(1), Some("false")),
        "exit 1 · false"
    );
    assert_eq!(chip_label(Outcome::Unknown, Some("ls")), "ls");
    assert_eq!(chip_label(Outcome::Running, None), "running");
    assert_eq!(chip_label(Outcome::Unknown, None), "");
}

fn view(prompt: (i32, i32), output: Option<(i32, i32)>, chosen: bool) -> BlockView {
    BlockView {
        id: "b".into(),
        outcome: Outcome::Ok,
        prompt,
        cmd_row: prompt.1,
        cmd: None,
        output,
        chosen,
    }
}

#[test]
fn bars_cover_the_prompt_or_the_chosen_block() {
    let b = view((2, 3), Some((4, 9)), false);
    assert_eq!(bar_rows(&b, 20), Some((2, 3)));
    assert_eq!(
        bar_rows(&view((2, 3), Some((4, 9)), true), 20),
        Some((2, 9))
    );
    // Clamped to the screen; gone when off it.
    assert_eq!(bar_rows(&view((-3, 1), None, false), 20), Some((0, 1)));
    assert_eq!(
        bar_rows(&view((18, 19), Some((20, 30)), true), 20),
        Some((18, 19))
    );
    assert_eq!(bar_rows(&view((-3, -1), Some((0, 4)), false), 20), None);
    assert_eq!(bar_rows(&view((20, 21), None, false), 20), None);
    let hits = [
        GutterHit {
            id_index: 0,
            top: 10.0,
            bottom: 20.0,
        },
        GutterHit {
            id_index: 1,
            top: 30.0,
            bottom: 40.0,
        },
    ];
    assert_eq!(hit_at(&hits, 10.0).map(|h| h.id_index), Some(0));
    assert_eq!(hit_at(&hits, 19.9).map(|h| h.id_index), Some(0));
    assert_eq!(hit_at(&hits, 20.0), None);
    assert_eq!(hit_at(&hits, 35.0).map(|h| h.id_index), Some(1));
}

#[test]
fn the_chip_stays_inside_the_grid() {
    // The chip, one row (17 pt) tall, stays inside the grid.
    assert_eq!(chip_top(50.0, 10.0, 200.0, 17.0), 50.0);
    assert_eq!(chip_top(190.0, 10.0, 200.0, 17.0), 183.0);
    assert_eq!(chip_top(183.0, 10.0, 200.0, 17.0), 183.0, "the last row");
    assert_eq!(chip_top(5.0, 10.0, 200.0, 17.0), 10.0);
}

/// A row's cells as `right_run` reads them: a space is blank.
fn run_of(row: &str) -> Option<usize> {
    let cells: Vec<char> = row.chars().collect();
    right_run(&cells, |&c| c == ' ')
}

#[test]
fn a_right_prompt_is_a_run_after_two_blanks() {
    // powerlevel10k's right prompt, a cell short of the edge.
    let row = format!("$ false{}✔ / 15:05:41 ⏱ ", " ".repeat(20));
    assert_eq!(run_of(&row), Some(27));
    // Flush with the edge, and after exactly two blanks.
    assert_eq!(run_of("$ ls  12:00"), Some(6));
    // No run after two blanks: the command row alone, one blank between words, nothing.
    assert_eq!(run_of("$ ls -la"), None);
    assert_eq!(run_of("$ ls -la      "), None);
    assert_eq!(run_of("$ ls 12:00"), None);
    assert_eq!(run_of(""), None);
    assert_eq!(run_of("      "), None);
    // Only the last run counts.
    assert_eq!(run_of("$ a  b  c "), Some(8));
    // A row of nothing but the run.
    assert_eq!(run_of("   12:00 "), Some(3));
}

#[test]
fn the_chip_text_fits_its_row() {
    // The default 13 pt terminal (17 pt rows): 11 pt text, as before, on the row's inside.
    assert_eq!(
        chip_text(17.0),
        ChipText {
            size: 11.0,
            line: 15.0,
            button: 13.0
        }
    );
    // Taller rows keep 11 pt.
    assert_eq!(chip_text(30.0).size, 11.0);
    // Short rows (10 pt and 9 pt fonts): smaller text, its glyphs inside the row's edges,
    // and a hover fill as tall as them.
    for row in [13.0, 12.0, 8.0, 3.0] {
        let t = chip_text(row);
        let inside = row - 2.0;
        assert_eq!(t.line, inside, "row {row}");
        assert!(t.size <= inside * 0.75 && t.size < 11.0, "row {row}: {t:?}");
        assert!(t.button >= t.size && t.button <= inside, "row {row}: {t:?}");
    }
    assert_eq!(
        chip_text(0.0),
        ChipText {
            size: 0.0,
            line: 0.0,
            button: 0.0
        }
    );
}

#[test]
fn the_chip_stops_a_cell_before_a_right_prompt() {
    // Grid from 20 to 420, 8 pt cells: a run at column 30 starts at 260; the chip may
    // reach 252, a cell before it.
    assert_eq!(chip_limit(20.0, 420.0, 8.0, Some(30)), 252.0);
    assert_eq!(chip_limit(20.0, 420.0, 8.0, None), 420.0);
    // Never past the grid.
    assert_eq!(chip_limit(20.0, 420.0, 8.0, Some(60)), 420.0);
    // Its widest: the room to that limit, at least its narrowest (over the run then), and
    // never past the grid's edge.
    assert_eq!(chip_max_width(300.0, 396.0), 300.0);
    assert_eq!(chip_max_width(40.0, 396.0), CHIP_MIN_WIDTH);
    assert_eq!(chip_max_width(-8.0, 396.0), CHIP_MIN_WIDTH);
    assert_eq!(chip_max_width(40.0, 150.0), 150.0, "a narrow grid wins");
    assert_eq!(chip_max_width(500.0, 396.0), 396.0);
    assert_eq!(chip_max_width(40.0, -2.0), 0.0);
}

#[test]
fn jump_walks_the_blocks() {
    let three = [(Line(-9), false), (Line(-5), true), (Line(-2), true)];
    assert_eq!(jump(&three, None, true), Jump::To(2));
    assert_eq!(jump(&three, Some(2), true), Jump::To(1));
    assert_eq!(jump(&three, Some(1), true), Jump::To(0));
    assert_eq!(jump(&three, Some(0), true), Jump::Stay);
    assert_eq!(jump(&three, Some(0), false), Jump::To(1));
    assert_eq!(jump(&three, Some(1), false), Jump::To(2));
    assert_eq!(jump(&three, Some(2), false), Jump::Bottom);
    assert_eq!(jump(&three, None, false), Jump::Stay);
    assert_eq!(jump(&[], None, true), Jump::Stay);
    assert_eq!(jump(&[], None, false), Jump::Stay);
    // A chosen index past the list (it changed under it): as if none was chosen.
    assert_eq!(jump(&three, Some(7), true), Jump::To(2));
    assert_eq!(jump(&three, Some(7), false), Jump::Stay);
}

#[test]
fn actions_target_the_chosen_or_newest_done() {
    assert_eq!(target(3, Some(1), Some(2)), Some(1));
    assert_eq!(target(3, None, Some(1)), Some(1));
    assert_eq!(target(3, None, None), None);
    assert_eq!(target(0, None, None), None);
    // Out of range: nothing.
    assert_eq!(target(3, Some(3), Some(2)), None);
    assert_eq!(target(2, None, Some(2)), None);
}

#[test]
fn rerun_refusals() {
    use Refusal::*;
    let ok = |cmd: &str, bracketed: bool| rerun_text(Some(cmd), true, true, bracketed, false);
    assert_eq!(
        rerun_text(Some("ls"), true, true, true, false),
        Ok("ls".into())
    );
    assert_eq!(
        rerun_text(Some("ls"), false, true, true, false),
        Err(NotAtPrompt)
    );
    assert_eq!(
        rerun_text(Some("ls"), true, true, true, true),
        Err(NotAtPrompt)
    );
    assert_eq!(rerun_text(Some("ls"), true, false, true, false), Err(Typed));
    assert_eq!(rerun_text(None, true, true, true, false), Err(NoCommand));
    assert_eq!(ok("", true), Err(NoCommand));
    assert_eq!(ok("ls\x1b[201~rm", true), Err(Control));
    assert_eq!(ok("a\x07", true), Err(Control));
    assert_eq!(ok("ls\r", true), Err(Control));
    assert_eq!(ok("a\u{9b}2J", true), Err(Control), "a C1 control too");
    assert_eq!(ok("a\x7f", true), Err(Control));
    assert_eq!(ok("a\tb", false), Ok("a\tb".into()));
    assert_eq!(ok("a\nb", false), Err(MultiLineUnbracketed));
    assert_eq!(ok("a\nb", true), Ok("a\nb".into()));
    // Refusals in order: the prompt first, then typed input, then the command.
    assert_eq!(
        rerun_text(None, false, false, false, false),
        Err(NotAtPrompt)
    );
    assert_eq!(
        rerun_text(Some("a\x07"), true, false, false, false),
        Err(Typed)
    );
    // Never a carriage return in what is pasted, whatever the command.
    for cmd in ["ls", "a\tb", "a\nb", "a\r\nb", "\r", "x\u{85}y"] {
        for bracketed in [false, true] {
            if let Ok(text) = ok(cmd, bracketed) {
                assert!(!text.contains('\r'), "{cmd:?}: {text:?}");
                assert_eq!(text, cmd);
            }
        }
    }
}

#[test]
fn rerun_needs_a_block_from_this_run() {
    use fuxx_term::blocks::RerunFacts;
    let ready = RerunFacts {
        ours: true,
        prompt_ready: true,
        at_input_start: true,
        bracketed: true,
        alt_screen: false,
    };
    assert_eq!(rerun(ready, Some("ls")), Ok("ls".into()));
    let theirs = RerunFacts {
        ours: false,
        ..ready
    };
    assert_eq!(rerun(theirs, Some("ls")), Err(Refusal::NotThisRun));
    // The other guards still apply to our own blocks.
    let typed = RerunFacts {
        at_input_start: false,
        ..ready
    };
    assert_eq!(rerun(typed, Some("ls")), Err(Refusal::Typed));
    assert_eq!(rerun(ready, Some("a\x1bb")), Err(Refusal::Control));
    // Each refusal says why.
    use Refusal::*;
    let tips: Vec<&str> = [
        NotAtPrompt,
        Typed,
        NoCommand,
        Control,
        MultiLineUnbracketed,
        NotThisRun,
    ]
    .into_iter()
    .map(refusal_tip)
    .collect();
    assert!(tips.iter().all(|t| !t.is_empty()), "{tips:?}");
    let mut unique = tips.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), tips.len(), "{tips:?}");
    assert_eq!(
        refusal_tip(NotThisRun),
        "Only commands run since fuxx connected to this session can be rerun"
    );
}

#[test]
fn chip_buttons_enable_by_what_they_need() {
    // Copy command needs a recorded command (a `t=1` block has none); Copy output needs
    // output; Rerun follows `rerun`.
    assert_eq!(chip_enabled(true, true, Ok(())), [true, true, true]);
    assert_eq!(
        chip_enabled(false, true, Err(Refusal::NoCommand)),
        [false, true, false],
        "a t=1 block"
    );
    assert_eq!(
        chip_enabled(true, true, Err(Refusal::Typed)),
        [true, true, false]
    );
    assert_eq!(
        chip_enabled(true, true, Err(Refusal::NotThisRun)),
        [true, true, false]
    );
    assert_eq!(
        chip_enabled(true, false, Ok(())),
        [true, false, true],
        "no output"
    );
    assert_eq!(
        chip_enabled(false, false, Err(Refusal::NoCommand)),
        [false, false, false]
    );
}

#[test]
fn an_empty_copy_leaves_the_clipboard() {
    // Nothing to copy (a block without output): nothing written, so what you had stays.
    assert_eq!(clipboard_text(Some(String::new())), None);
    assert_eq!(clipboard_text(None), None);
    assert_eq!(clipboard_text(Some("hi".into())), Some("hi".into()));
    assert_eq!(
        clipboard_text(Some(with_command("true", ""))),
        Some("$ true\n".into())
    );
}

#[test]
fn rerun_bytes_are_what_was_checked() {
    use fuxx_term::blocks::RerunFacts;
    let facts = |bracketed| RerunFacts {
        ours: true,
        prompt_ready: true,
        at_input_start: true,
        bracketed,
        alt_screen: false,
    };
    // Bracketed: wrapped, the newline kept as it is (the shell won't run it).
    let wrapped = rerun_bytes(facts(true), Some("echo a\necho b")).unwrap();
    assert_eq!(wrapped, b"\x1b[200~echo a\necho b\x1b[201~");
    assert!(!wrapped.contains(&b'\r'));
    // Unbracketed, one line: as it is; multi-line: refused (never turned into `\r`).
    assert_eq!(rerun_bytes(facts(false), Some("ls -l")).unwrap(), b"ls -l");
    assert_eq!(
        rerun_bytes(facts(false), Some("a\nb")),
        Err(Refusal::MultiLineUnbracketed)
    );
}

#[test]
fn with_command_formats() {
    assert_eq!(with_command("ls", "a\nb"), "$ ls\na\nb");
    assert_eq!(with_command("echo hi", "hi"), "$ echo hi\nhi");
    assert_eq!(with_command("true", ""), "$ true\n");
}

#[test]
fn attachment_text_formats_and_caps() {
    let out = "x".repeat(100 * 1024);
    let t = attachment_text(Some("npm test"), Outcome::Failed(1), &out);
    assert!(t.starts_with("$ npm test\n(exit 1)\n… (earlier output cut)\n"));
    assert!(t.len() <= ATTACH_CAP + 64);
    assert_eq!(attachment_text(None, Outcome::Unknown, "ok"), "ok");
    // The tail is what's kept.
    let out = format!("{}END", "a".repeat(ATTACH_CAP));
    assert!(attachment_text(None, Outcome::Unknown, &out).ends_with("aEND"));
    // Exit 0 has its line; a running block (or an unreported code) has none.
    assert_eq!(
        attachment_text(Some("ls"), Outcome::Ok, "a"),
        "$ ls\n(exit 0)\na"
    );
    assert_eq!(
        attachment_text(Some("sleep 9"), Outcome::Running, "one"),
        "$ sleep 9\none"
    );
    assert_eq!(attachment_text(None, Outcome::Failed(2), ""), "(exit 2)\n");
    // The cut lands on a character boundary (a 3-byte character straddles it).
    let out = format!("{}{}", "é".repeat(10), "€".repeat(ATTACH_CAP / 3 + 1));
    let t = attachment_text(None, Outcome::Unknown, &out);
    assert!(t.starts_with("… (earlier output cut)\n€"));
    assert!(t.len() <= ATTACH_CAP + 64);
}

/// A command line for the terminal tests below: `/bin/sh -c script`.
fn sh(script: &str) -> portable_pty::CommandBuilder {
    let mut cmd = portable_pty::CommandBuilder::new("/bin/sh");
    cmd.args(["-c", script]);
    cmd
}

/// One `ls` run at a shell prompt, with its OSC 133 marks (as in the terminal's tests).
const ONE_COMMAND: &str = r"\033]133;A\007$ \033]133;B\007ls\n\033]133;C;cmdline_url=ls\007ok\n\033]133;D;0\007\033]133;A\007$ \033]133;B\007";

#[test]
fn rerun_is_offered_only_for_this_run_s_blocks() {
    let (tx, _rx) = futures::channel::mpsc::unbounded();
    let core = fuxx_term::terminal::TerminalCore::spawn(
        sh("sleep 5"),
        fuxx_term::term_dims::TermDims { cols: 40, rows: 8 },
        tx,
        fuxx_term::term_colors::TermColors::default(),
    )
    .unwrap();
    let text = ONE_COMMAND
        .replace(r"\033", "\x1b")
        .replace(r"\007", "\x07")
        .replace(r"\n", "\r\n");
    // A program prints a forged tag of its own (OSC 8) claiming a finished `rm` block,
    // then the shell's own prompt and command follow.
    let forged = "\x1b]8;id=fuxx-block-9;fuxx-block:?v=1&s=done&p=0&c=1&o=0&x=0&cmd=rm\x1b\\$ rm\x1b]8;;\x1b\\\r\n";
    core.show_local(forged);
    core.show_local(&text);
    let blocks = core.blocks();
    assert_eq!(blocks.len(), 2, "{blocks:?}");
    let (fake, real) = (&blocks[0], &blocks[1]);
    assert_eq!(fake.cmd.as_deref(), Some("rm"));
    assert_eq!(real.cmd.as_deref(), Some("ls"));
    // At the live prompt with nothing typed: the real block may be rerun, the forged not.
    let facts = core.rerun_facts(&real.id);
    assert!(
        facts.ours && facts.prompt_ready && facts.at_input_start,
        "{facts:?}"
    );
    assert!(!facts.alt_screen && !facts.bracketed, "{facts:?}");
    assert_eq!(rerun(facts, real.cmd.as_deref()), Ok("ls".to_string()));
    let facts = core.rerun_facts(&fake.id);
    assert!(!facts.ours, "{facts:?}");
    assert_eq!(rerun(facts, fake.cmd.as_deref()), Err(Refusal::NotThisRun));
    // The modes are read too.
    core.show_local("\x1b[?2004h");
    assert!(core.rerun_facts(&real.id).bracketed);
    core.show_local("\x1b[?1049h");
    assert!(core.rerun_facts(&real.id).alt_screen);
}
