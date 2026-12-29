use super::*;

#[test]
fn a_file_is_read_with_its_name_and_type() {
    let dir = fuxx_base::test_temp::dir("browser-upload");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Notes.TXT");
    std::fs::write(&file, "hi").unwrap();
    let read = Upload::read(&file).unwrap();
    assert_eq!(
        (read.name.as_str(), read.mime.as_str(), read.base64.as_str()),
        ("Notes.TXT", "text/plain", "aGk=")
    );
    assert_eq!(
        format!("{read:?}"),
        r#"Upload("Notes.TXT", "text/plain", …)"#
    );
    std::fs::write(dir.join("data.bin"), [0]).unwrap();
    let other = Upload::read(&dir.join("data.bin")).unwrap();
    assert_eq!(other.mime, "application/octet-stream");
}

#[test]
fn what_a_page_can_t_get_is_said() {
    let dir = fuxx_base::test_temp::dir("browser-upload-big");
    std::fs::create_dir_all(&dir).unwrap();
    let big = dir.join("film.mp4");
    let file = std::fs::File::create(&big).unwrap();
    file.set_len(MAX_BYTES).unwrap();
    assert!(Upload::read(&big).is_ok());
    file.set_len(MAX_BYTES + 1).unwrap();
    let e = Upload::read(&big).unwrap_err();
    assert!(
        e.ends_with("film.mp4 is 11 MB: a page gets files up to 10 MB"),
        "{e}"
    );
    let e = Upload::read(&dir).unwrap_err();
    assert!(e.ends_with(" is not a file"), "{e}");
    let e = Upload::read(&dir.join("gone")).unwrap_err();
    assert!(e.starts_with("couldn't read "), "{e}");
}
