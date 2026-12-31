use super::*;

#[test]
fn a_page_is_as_large_as_its_tab_or_as_a_device() {
    let look = Look {
        size: (900.0, 700.0),
        zoom: 2.0,
        dark: false,
    };
    assert_eq!(
        metrics(look, None, 2.0),
        json!({"width": 450.0, "height": 350.0, "deviceScaleFactor": 4.0, "mobile": false})
    );
    // Neither the tab's size nor its zoom is a phone's.
    assert_eq!(
        metrics(look, "phone".parse().ok(), 2.0),
        json!({"width": 390, "height": 844, "deviceScaleFactor": 3.0, "mobile": true})
    );
    assert_eq!(
        metrics(look, "1280x720".parse().ok(), 1.0),
        json!({"width": 1280, "height": 720, "deviceScaleFactor": 2.0, "mobile": false})
    );
}
