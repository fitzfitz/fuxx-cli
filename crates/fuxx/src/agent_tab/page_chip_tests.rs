//! A page's part as a chip and as sent.

use super::*;
use crate::agent_tab::{labels, pictures, wire_text};
use fuxx_agent::providers::by_name;
use fuxx_base::test_temp;

const CARD: &str = "Card · localhost:5173";

fn part(png: Option<Vec<u8>>) -> PagePart {
    PagePart {
        label: CARD.into(),
        text: "From the page http://localhost:5173/.\nElement: #a (section)".into(),
        png,
    }
}

fn made(agent: &str, png: Option<Vec<u8>>) -> (PageChip, Option<String>) {
    let dir = test_temp::dir(&format!("page-chip-{agent}"));
    PageChip::make(part(png), by_name(agent).expect("an agent"), &dir)
}

fn sent(chips: &[Attachment], inline: bool) -> String {
    wire_text("make it blue", chips, inline, Path::new("/p"))
}

#[test]
fn an_agent_that_takes_pictures_gets_it_named_as_the_text_names_it() {
    let (chip, note) = made("claude", Some(b"png".to_vec()));
    assert_eq!((note, &chip.path), (None, &None), "nothing is written");
    let chips = [Attachment::Page(chip)];
    assert_eq!(
        sent(&chips, true),
        format!("make it blue\n\n{}\nScreenshot: [{CARD}]", part(None).text)
    );
    let pictures = pictures(&chips);
    assert_eq!(pictures.len(), 1);
    assert_eq!(&*pictures[0].bytes, b"png");
    assert_eq!(pictures[0].label.as_deref(), Some(&*format!("[{CARD}]")));
    assert_eq!(labels(&chips), [CARD]);
    assert_eq!(chips[0].shown_picture().expect("a picture").0, CARD);
}

#[test]
fn an_agent_told_paths_gets_the_file_on_the_last_line() {
    let (chip, note) = made("agy", Some(b"png".to_vec()));
    assert_eq!(note, None);
    let path = chip.path.clone().expect("written");
    assert_eq!(std::fs::read(&path).expect("the picture"), b"png");
    let sent = sent(&[Attachment::Page(chip)], false);
    assert_eq!(
        sent.lines().last(),
        Some(&*format!("Screenshot: {}", path.display()))
    );
}

#[test]
fn a_part_without_a_picture_is_its_text() {
    let (chip, note) = made("claude", None);
    assert_eq!(note, None);
    let chips = [Attachment::Page(chip)];
    assert_eq!(
        sent(&chips, true),
        format!("make it blue\n\n{}", part(None).text)
    );
    assert!(pictures(&chips).is_empty() && chips[0].shown_picture().is_none());
}

#[test]
fn a_picture_too_big_is_left_out_and_said() {
    let limit = by_name("claude").unwrap().image_limit().raw_max();
    let (chip, note) = made("claude", Some(vec![0; limit + 1]));
    assert_eq!(chip.picture, None);
    assert_eq!(chip.text, part(None).text, "the rest goes");
    let note = note.expect("a notice");
    assert!(note.contains("too big") && note.contains(CARD), "{note}");
}

#[test]
fn two_parts_of_one_message_keep_their_order_and_their_pictures() {
    let first = made("claude", Some(b"one".to_vec())).0;
    let mut names = vec![first.label.clone()];
    let mut chips = vec![Attachment::Page(first)];
    for png in [b"two", b"six"] {
        let taken = names.clone();
        let next = made("claude", Some(png.to_vec())).0;
        let next = next.named_apart(|name| taken.iter().any(|t| t == name));
        names.push(next.label.clone());
        chips.push(Attachment::Page(next));
    }
    let named = [CARD.to_string(), format!("{CARD} #2"), format!("{CARD} #3")];
    assert_eq!(labels(&chips), named);
    let bytes: Vec<Vec<u8>> = pictures(&chips).iter().map(|p| p.bytes.to_vec()).collect();
    assert_eq!(bytes, [b"one", b"two", b"six"]);
    let text = sent(&chips, true);
    let shots: Vec<&str> = text
        .lines()
        .filter(|l| l.starts_with("Screenshot"))
        .collect();
    assert_eq!(shots, named.map(|n| format!("Screenshot: [{n}]")));
}
