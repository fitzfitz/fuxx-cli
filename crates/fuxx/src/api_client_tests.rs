use super::*;

#[test]
fn fuxx_socket_wins_over_home() {
    let home = Path::new("/Users/me");
    let via_home = PathBuf::from("/Users/me/Library/Application Support/fuxx/fuxx.sock");
    assert_eq!(
        client_socket_path(Some("/tmp/f.sock"), Some(home)),
        Some(PathBuf::from("/tmp/f.sock"))
    );
    assert_eq!(
        client_socket_path(Some(""), Some(home)),
        Some(via_home.clone())
    );
    assert_eq!(client_socket_path(None, Some(home)), Some(via_home));
    assert_eq!(client_socket_path(None, None), None);
    assert_eq!(client_socket_path(Some(""), None), None);
}

/// A fuxx that takes the request but never answers (its window stuck): given up on after
/// the time limit, as not reachable, so a shim falls back to the real `open`.
#[test]
fn a_reply_that_never_comes_is_given_up_on() {
    let dir = fuxx_base::test_temp::dir("api-client-silent");
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("s.sock");
    let listener = std::os::unix::net::UnixListener::bind(&sock).unwrap();
    let held = std::thread::spawn(move || {
        let (conn, _) = listener.accept().unwrap();
        std::thread::sleep(std::time::Duration::from_secs(2));
        drop(conn);
    });
    let request = Request {
        id: None,
        method: "link.open".into(),
        params: serde_json::json!({}),
    };
    let started = std::time::Instant::now();
    let got = call_within(&sock, &request, std::time::Duration::from_millis(200));
    assert!(matches!(got, Err(ClientError::Unreachable(_))), "{got:?}");
    assert!(started.elapsed() < std::time::Duration::from_secs(1));
    held.join().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
