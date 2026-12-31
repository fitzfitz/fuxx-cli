//! What a page says of the hands in it.

use super::*;

fn at(x: f64, y: f64, width: f64, height: f64) -> PageRect {
    PageRect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn each_thing_it_says_is_read() {
    let pointer = told(r#"{"pointer":"text"}"#, 4);
    assert_eq!(pointer, Some(Told::Pointer("text".into())));
    let field = told(r#"{"field":[10,20,200,24]}"#, 4);
    assert_eq!(field, Some(Told::Field(Some(at(10.0, 20.0, 200.0, 24.0)))));
    assert_eq!(told(r#"{"field":null}"#, 4), Some(Told::Field(None)));
    let list = r#"{"choices":{"at":[1,2,3,4],"options":[
        {"label":"One","group":null,"on":true},{"label":"Two","group":"More","on":false}],"chosen":1}}"#;
    let choice = |label: &str, group: Option<&str>, on| Choice {
        label: label.into(),
        group: group.map(Into::into),
        on,
    };
    assert_eq!(
        told(list, 9),
        Some(Told::Choices(Choices {
            at: at(1.0, 2.0, 3.0, 4.0),
            options: vec![
                choice("One", None, true),
                choice("Two", Some("More"), false)
            ],
            chosen: Some(1),
            world: 9,
        }))
    );
    // None is chosen in a list that says so, and an empty one can't have any.
    let none = r#"{"choices":{"at":[1,2,3,4],"options":[],"chosen":-1}}"#;
    let Some(Told::Choices(none)) = told(none, 9) else {
        panic!("a list")
    };
    assert_eq!((none.options.len(), none.chosen), (0, None));
}

#[test]
fn what_makes_no_sense_is_nothing() {
    for words in [
        "",
        "3",
        "{}",
        "[1]",
        r#"{"pointer":3}"#,
        r#"{"field":[1,2]}"#,
        r#"{"field":"x"}"#,
        r#"{"choices":{}}"#,
        r#"{"other":1}"#,
    ] {
        assert_eq!(told(words, 4), None, "{words}");
    }
}
