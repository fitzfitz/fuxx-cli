use super::fake_tests::FakeData;
use super::{SaveSink, TabData, data_as};

fn data(wide: bool) -> Box<dyn TabData> {
    Box::new(FakeData {
        path: "/w/my-app/notes.md".into(),
        wide,
    })
}

#[test]
fn a_tab_data_reads_back_as_its_own_type() {
    let d = data(true);
    assert_eq!(d.kind(), "fake");
    assert_eq!(data_as::<FakeData>(d.as_ref()).map(|f| f.wide), Some(true));
}

#[test]
fn boxed_tab_data_clones_and_compares_by_value() {
    let d = data(false);
    assert!(*d.clone() == *data(false));
    assert!(*d != *data(true));
}

/// A tab restored and never drawn saves what it was restored with (the model keeps the data, not the view).
#[test]
fn a_never_drawn_tab_saves_its_data_unchanged() {
    let saved = super::SavedTab::from_data(data(true).as_ref(), &mut SaveSink::default());
    let text = serde_json::to_string(&saved).unwrap();
    let back: super::SavedTab = serde_json::from_str(&text).unwrap();
    let loaded = super::fake_tests::load(&back.data).unwrap();
    assert!(*loaded == *data(true));
}

/// A kind whose data is its saved fields gets `TabData` from `serde_tab_data!`: it saves its fields as serde writes
/// them, loads them back (a field it doesn't know: ignored; one it needs missing: none), clones and compares by value.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Page {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    url: Option<String>,
}

crate::serde_tab_data!(Page, "page");

#[test]
fn serde_tab_data_saves_and_loads_its_fields() {
    let page = Page {
        url: Some("http://localhost:3000".into()),
    };
    assert_eq!(page.kind(), "page");
    let fields = page.save(&mut SaveSink::default());
    assert_eq!(
        serde_json::to_string(&fields).unwrap(),
        r#"{"url":"http://localhost:3000"}"#
    );
    let back = super::load_as::<Page>(&fields).expect("it reads");
    assert_eq!(data_as::<Page>(back.as_ref()), Some(&page));
    let blank = super::load_as::<Page>(&super::Fields::new()).expect("a blank page");
    assert_eq!(data_as::<Page>(blank.as_ref()), Some(&Page { url: None }));
    assert!(*blank.clone() == *blank);
}
