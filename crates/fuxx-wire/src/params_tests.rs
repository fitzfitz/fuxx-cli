//! A request's text fields.

use serde_json::json;

use super::*;

#[test]
fn params_text() {
    let p = json!({"text": "hi", "n": 3, "enter": true, "no": false, "off": null});
    assert_eq!(opt_str(&p, "text"), Ok(Some("hi")));
    assert_eq!(opt_str(&p, "off"), Ok(None));
    assert_eq!(opt_str(&p, "missing"), Ok(None));
    assert_eq!(opt_str(&p, "n").unwrap_err().code, "bad_request");
    assert_eq!(required_str(&p, "text"), Ok("hi"));
    assert_eq!(required_str(&p, "off").unwrap_err().code, "bad_request");
}
