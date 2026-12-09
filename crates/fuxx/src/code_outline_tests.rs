use super::*;

fn make(lines: &[&str]) -> Outline {
    outline(lines, false, Duration::from_secs(5)).unwrap()
}

fn spans(o: &Outline) -> Vec<(usize, usize)> {
    o.blocks.iter().map(|b| (b.start, b.end)).collect()
}

#[test]
fn indentation_opens_a_block_when_the_next_line_is_deeper() {
    let o = make(&["fn a() {", "    x();", "}", "fn b() {}"]);
    assert_eq!(spans(&o), vec![(0, 3)]);
    assert_eq!(o.starting_at(0), Some(0));
    assert_eq!(o.starting_at(3), None);
    assert!(o.has_structure());
}

#[test]
fn closers_join_their_block() {
    for closer in ["}", ")", "]", "end", "end;", "</div>"] {
        let o = make(&["open", "    body", closer, "after"]);
        assert_eq!(spans(&o), vec![(0, 3)], "{closer}");
    }
    // Not a closer: a word that only starts with `end`, or a line that opens a block itself.
    assert_eq!(spans(&make(&["a", "    b", "endless", "c"])), vec![(0, 2)]);
    let chained = make(&["if x {", "    a", "} else {", "    b", "}"]);
    assert_eq!(spans(&chained), vec![(0, 2), (2, 5)]);
    // A deeper `}` is inside the block, not its closer (and not `b`'s either: it is deeper).
    let deeper = make(&["a {", "    b", "        }", "c"]);
    assert_eq!(spans(&deeper), vec![(0, 3), (1, 3)]);
    // Only the block at the closer's own indent takes it.
    let nested = make(&["a {", "    b {", "        c", "    }", "}"]);
    assert_eq!(spans(&nested), vec![(0, 5), (1, 4)]);
    assert_eq!((nested.blocks[0].depth, nested.blocks[1].depth), (0, 1));
}

#[test]
fn blank_lines_inside_a_block_belong_to_it() {
    let o = make(&["fn a() {", "    x();", "", "    y();", "}"]);
    assert_eq!(spans(&o), vec![(0, 5)]);
    assert_eq!(o.containing(2), vec![0]);
    assert_eq!(o.levels(2), 1, "the blank line takes the block's guide");
    assert_eq!((o.levels(1), o.levels(4)), (1, 0));
}

#[test]
fn a_trailing_blank_line_does_not() {
    let o = make(&["fn a() {", "    x();", "", ""]);
    assert_eq!(spans(&o), vec![(0, 2)]);
    assert_eq!((o.levels(2), o.levels(3)), (0, 0));
    assert!(o.containing(2).is_empty());
}

#[test]
fn markdown_headings_run_to_the_next_same_or_higher() {
    let o = outline(
        &["# A", "## B", "text", "## C", "# D"],
        true,
        Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(spans(&o), vec![(0, 4), (1, 3), (3, 4), (4, 5)]);
    assert_eq!(
        o.blocks.iter().map(|b| b.depth).collect::<Vec<_>>(),
        [0, 1, 1, 0]
    );
    assert_eq!(o.containing(2), vec![0, 1]);
}

#[test]
fn fenced_code_hashes_are_not_headings() {
    let o = outline(
        &[
            "# Setup",
            "```sh",
            "# install",
            "make",
            "```",
            "~~~",
            "# x",
            "~~~",
            "## Next",
        ],
        true,
        Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(spans(&o), vec![(0, 9), (8, 9)]);
}

#[test]
fn tabs_count_four_and_odd_indents_round_down() {
    let o = make(&["a", "  b", "    c", "      d", "   e", "      f"]);
    assert_eq!(o.step, 2);
    assert_eq!(o.levels(4), 1, "three cells in a two-cell file: one level");
    assert_eq!(o.levels(3), 3);
    assert_eq!(indent_cells("\tx"), Some(4));
    assert_eq!(indent_cells(" \t x"), Some(6));
    assert_eq!(indent_cells("   "), None);
    let tabbed = make(&["a", "\tb", "\t\tc"]);
    assert_eq!((tabbed.step, tabbed.levels(1), tabbed.levels(2)), (4, 1, 2));
}

/// Final review: the step count's memory doesn't grow with the content: a jump wider than
/// any real step is not counted (no list as long as the jump), and the step is unaffected.
#[test]
fn a_huge_indent_jump_is_not_counted() {
    let mut steps = Vec::new();
    count_step(&mut steps, 2);
    count_step(&mut steps, usize::MAX / 2);
    assert!(steps.len() <= 65, "no list as long as the jump");
    let deep = format!("{}x", " ".repeat(1_000_000));
    let o = make(&["a", "  b", "    c", &deep, "  d", "    e"]);
    assert_eq!(o.step, 2, "the jump leaves the step alone");
}

#[test]
fn the_step_is_the_most_common_one_default_four() {
    let two = make(&["a", "  b", "    c", "  d", "    e"]);
    assert_eq!(two.step, 2);
    let flat = make(&["a", "b", "c"]);
    assert_eq!(flat.step, 4);
    // A tie goes to the smaller step.
    assert_eq!(make(&["a", "  b", "c", "    d"]).step, 2);
}

#[test]
fn no_structure_in_flat_text() {
    let o = make(&["one", "two", "three"]);
    assert!(!o.has_structure());
    assert_eq!(o.levels(1), 0);
    assert_eq!(o.titled(1), None);
}

#[test]
fn empty_and_blank_files_have_no_blocks() {
    assert!(!make(&[]).has_structure());
    assert!(!make(&[""]).has_structure());
    assert!(!make(&["", "   ", ""]).has_structure());
    let md = outline(&[], true, Duration::from_secs(5)).unwrap();
    assert!(!md.has_structure());
}

#[test]
fn gave_up_over_the_limit() {
    let lines: Vec<String> = (0..50_000).map(|i| " ".repeat(i % 200 + 1) + "x").collect();
    let slices: Vec<&str> = lines.iter().map(String::as_str).collect();
    assert!(outline(&slices, false, Duration::ZERO).is_none());
    assert!(outline(&slices, true, Duration::ZERO).is_none());
    assert!(outline(&slices, false, Duration::from_secs(30)).is_some());
}

fn rust() -> Outline {
    make(&[
        "impl S {",
        "    fn r() {",
        "        if x {",
        "            y();",
        "        }",
        "    }",
        "}",
    ])
}

#[test]
fn names_prefer_the_innermost_named_block() {
    let mut o = rust();
    // No names: the innermost block.
    assert_eq!(o.titled(3), Some(2));
    assert_eq!(o.path(3), vec![0, 1, 2]);
    assert!(o.name(&[0, 1]));
    assert!(!o.name(&[0, 1]), "the same again changes nothing");
    assert_eq!(o.titled(3), Some(1));
    assert_eq!(o.path(3), vec![0, 1]);
    assert_eq!(o.titled(0), Some(0));
    assert_eq!(
        o.sticky(1),
        Some(0),
        "fn's opener is the top; impl's is above"
    );
    assert_eq!(o.sticky(3), Some(1));
    assert_eq!(o.sticky(0), None);
    assert_eq!(o.sticky(6), Some(0));
    // Unnamed: the innermost block whose opener is above the top.
    let plain = rust();
    assert_eq!(plain.sticky(3), Some(2));
    assert_eq!(plain.sticky(2), Some(1));
    assert!(o.name(&[0]), "a name taken back is a change");
    assert_eq!(o.titled(3), Some(0));
}

#[test]
fn part_words_trim_and_cut() {
    assert_eq!(
        part_words("    pub fn refresh(&mut self) -> u8 {", false),
        "pub fn refresh(&mut self) -> u8"
    );
    assert_eq!(part_words("def refresh(self):", false), "def refresh(self)");
    assert_eq!(part_words("    Some(x) => {", false), "Some(x)");
    let long = "a".repeat(40);
    assert_eq!(
        part_words(&long, false),
        format!("{}\u{2026}", "a".repeat(32))
    );
    assert_eq!(part_words(&"b".repeat(32), false), "b".repeat(32));
    assert_eq!(part_words("## Install", true), "Install");
}

#[test]
fn hidden_ranges_merge_nested_folds() {
    // 0 fn a {      block 0..6
    // 1     if x {  block 1..4
    // 2         y
    // 3     }
    // 4     z
    // 5 }
    // 6 fn b {      block 6..9
    // 7     w
    // 8 }
    let o = make(&[
        "fn a {",
        "    if x {",
        "        y",
        "    }",
        "    z",
        "}",
        "fn b {",
        "    w",
        "}",
    ]);
    assert_eq!(spans(&o), vec![(0, 6), (1, 4), (6, 9)]);
    let set = |s: &[usize]| s.iter().copied().collect::<BTreeSet<usize>>();
    assert_eq!(hidden_ranges(&o, &set(&[])), Vec::<Range<usize>>::new());
    assert_eq!(hidden_ranges(&o, &set(&[1])), vec![2..4]);
    // The outer wins: the inner fold is inside it.
    assert_eq!(hidden_ranges(&o, &set(&[0, 1])), vec![1..6]);
    assert_eq!(hidden_ranges(&o, &set(&[1, 6])), vec![2..4, 7..9]);
    // Every block folded: the two top-level ones.
    assert_eq!(hidden_ranges(&o, &set(&[0, 1, 6])), vec![1..6, 7..9]);
    // A start with no block (an old outline's) hides nothing.
    assert_eq!(
        hidden_ranges(&o, &set(&[2, 40])),
        Vec::<Range<usize>>::new()
    );
}
