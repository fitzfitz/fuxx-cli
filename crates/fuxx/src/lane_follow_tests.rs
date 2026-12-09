use super::*;
use std::io::Write;

struct Gone(std::path::PathBuf);
impl Drop for Gone {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn temp(name: &str) -> Gone {
    Gone(fuxx_base::test_temp::dir(&format!(
        "fuxx-lane-follow-{name}"
    )))
}

fn append(path: &Path, s: &str) {
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap();
    f.write_all(s.as_bytes()).unwrap();
}

fn poll(tail: &mut Tail, path: &Path) -> Vec<String> {
    let bytes = read_new(path, tail.offset, MAX_READ).unwrap();
    tail.feed(&bytes)
}

#[test]
fn new_lines_arrive_in_order() {
    let f = temp("order");
    let mut tail = Tail::default();
    append(&f.0, "one\ntwo\n");
    assert_eq!(poll(&mut tail, &f.0), ["one", "two"]);
    append(&f.0, "three\n");
    assert_eq!(poll(&mut tail, &f.0), ["three"], "only what is new");
    assert!(poll(&mut tail, &f.0).is_empty());
}

#[test]
fn a_half_written_line_waits() {
    let f = temp("half");
    let mut tail = Tail::default();
    append(&f.0, "{\"a\":");
    assert!(poll(&mut tail, &f.0).is_empty(), "no newline yet");
    append(&f.0, "1}\n");
    assert_eq!(poll(&mut tail, &f.0), ["{\"a\":1}"]);
}

#[test]
fn a_missing_file_reads_nothing_yet() {
    let f = temp("missing");
    assert_eq!(read_new(&f.0, 0, MAX_READ).unwrap(), Vec::<u8>::new());
}

#[test]
fn a_shrunk_file_stops_the_tail() {
    let f = temp("shrunk");
    append(&f.0, "a long first line\n");
    let mut tail = Tail::default();
    poll(&mut tail, &f.0);
    std::fs::write(&f.0, "x\n").unwrap();
    assert!(read_new(&f.0, tail.offset, MAX_READ).is_err());
}

#[test]
fn reads_are_capped() {
    let f = temp("capped");
    append(&f.0, &"x".repeat(100));
    assert_eq!(read_new(&f.0, 0, 40).unwrap().len(), 40);
    assert_eq!(
        read_new(&f.0, 40, 40).unwrap().len(),
        40,
        "then on from there"
    );
}
