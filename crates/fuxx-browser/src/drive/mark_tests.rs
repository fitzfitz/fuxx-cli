use super::*;

fn drawn(text: &str) -> Option<Value> {
    Mark::svg(text, 0xd97757, 0xf1f1f5).map(|m| m.args())
}

#[test]
fn an_svg_is_its_elements() {
    let mark = drawn(
        "<svg viewBox=\"0 0 8 8\" xmlns=\"http://www.w3.org/2000/svg\">\n  <defs><linearGradient id='a'>\
         <stop offset=\"0\"/></linearGradient></defs>\n<path d=\"M0 0h8\" fill=\"url(#a)\"></path></svg>\n",
    );
    let stop = json!(["stop", { "offset": "0" }, []]);
    let defs = json!(["defs", {}, [["linearGradient", { "id": "a" }, [stop]]]]);
    let path = json!(["path", { "d": "M0 0h8", "fill": "url(#a)" }, []]);
    assert_eq!(
        mark,
        Some(json!({
            "svg": ["svg", { "viewBox": "0 0 8 8" }, [defs, path]],
            "color": "217, 119, 87",
            "light": "241, 241, 245",
        }))
    );
}

#[test]
fn only_shapes_and_gradients() {
    let svg = |inner: &str| drawn(&format!("<svg viewBox=\"0 0 8 8\">{inner}</svg>"));
    assert!(svg("<path d=\"M0 0\"/>").is_some());
    for inner in [
        "<image href=\"https://a.example/x.png\"/>",
        "<filter id=\"a\"/>",
        "<script/>",
        "<style/>",
        "<foreignObject/>",
        "<path onclick=\"x()\"/>",
        "<path href=\"#a\"/>",
        "<path style=\"fill:red\"/>",
        "<path fill=\"url(https://a.example/x)\"/>",
        "<path fill=\"url(#a) url(//b)\"/>",
        "words",
        "<path d=\"M0 0\">",
        "</g>",
        "<path d=M0/>",
        "<path d=\"M0 0\"",
    ] {
        assert_eq!(svg(inner), None, "{inner}");
    }
    for text in ["", "words", "<g/>", "<svg/><svg/>", "<svg>"] {
        assert_eq!(drawn(text), None, "{text}");
    }
}

#[test]
fn an_agent_without_a_mark_has_letters() {
    assert_eq!(
        Mark::letters(">_", 0x6b6b6b).args(),
        json!({ "letters": ">_", "color": "107, 107, 107", "light": "241, 241, 245" })
    );
}
