use super::fake_tests::FakeData;
use super::{SaveSink, SavedTab};

#[test]
fn saved_tab_writes_kind_first_then_the_kinds_fields() {
    let data = FakeData {
        path: "/w/my-app/a.rs".into(),
        wide: true,
    };
    let saved = SavedTab::from_data(&data, &mut SaveSink::default()).expect("it saves");
    assert_eq!(
        serde_json::to_string(&saved).unwrap(),
        r#"{"kind":"fake","path":"/w/my-app/a.rs","wide":true}"#
    );
}

#[test]
fn a_saved_tab_reads_its_kind_and_keeps_the_rest() {
    let saved: SavedTab = serde_json::from_str(r#"{"kind":"fake","path":"/w/x"}"#).unwrap();
    assert_eq!(saved.kind, "fake");
    assert_eq!(
        saved.data.get("path").and_then(|v| v.as_str()),
        Some("/w/x")
    );
    assert!(!saved.data.contains_key("kind"));
}

#[derive(Default, Debug, PartialEq)]
struct Collected(Vec<u32>);

/// A kind may add to the file outside its tab (the terminal kind's `sessions` list): one slot per type, filled in turn.
#[test]
fn the_save_sink_keeps_one_slot_per_type() {
    let mut sink = SaveSink::default();
    sink.slot::<Collected>().0.push(1);
    sink.slot::<Collected>().0.push(2);
    assert_eq!(sink.take::<Collected>(), Some(Collected(vec![1, 2])));
    assert_eq!(sink.take::<Collected>(), None);
}

/// A saved tab keeps its fields in the file's order, read and written back (the byte-for-byte promise), whatever other
/// crate is built with this one.
#[test]
fn a_saved_tab_keeps_its_fields_in_the_file_s_order() {
    let text = r#"{"kind":"fake","wide":true,"path":"/w/x"}"#;
    let saved: SavedTab = serde_json::from_str(text).unwrap();
    assert_eq!(serde_json::to_string(&saved).unwrap(), text);
}
