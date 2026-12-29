use super::*;

/// A PNG of `size` bytes in a folder of its own, and the answer that names it.
fn shot(name: &str, size: usize) -> (std::path::PathBuf, Value) {
    let dir = fuxx_base::test_temp::dir(name);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("page.png");
    std::fs::write(&file, vec![7u8; size]).unwrap();
    let answer = json!({ "path": file.display().to_string() });
    (dir, answer)
}

#[test]
fn a_screenshot_is_the_picture_itself() {
    let (dir, answer) = shot("mcp-picture", 3);
    let sent = result("browser.screenshot", &answer);
    assert_eq!(sent["content"][0]["text"], answer["path"]);
    assert_eq!(
        sent["content"][1],
        json!({"type": "image", "data": "BwcH", "mimeType": "image/png"})
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_picture_too_large_or_gone_is_only_named() {
    let (dir, answer) = shot("mcp-large-picture", MAX_PICTURE + 1);
    let sent = result("browser.screenshot", &answer);
    assert_eq!(sent["content"].as_array().unwrap().len(), 1);
    let text = sent["content"][0]["text"].as_str().unwrap();
    assert!(
        text.ends_with("page.png (too large to show here)"),
        "{text}"
    );
    std::fs::remove_dir_all(dir).unwrap();
    let gone = result("browser.screenshot", &answer);
    assert_eq!(
        gone["content"],
        json!([{"type": "text", "text": answer["path"]}])
    );
}

#[test]
fn an_answer_with_nothing_to_say_is_ok() {
    let sent = result("browser.close", &json!({}));
    assert_eq!(sent, tool_result("ok".into(), false));
}
