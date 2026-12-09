use super::*;

#[test]
fn the_service_s_banner_sound_is_the_file_the_settings_name() {
    use fuxx_base::config::Entry;
    let e = |key: &str, value: &str| Entry {
        key: key.into(),
        value: value.into(),
    };
    let home = Path::new("/Users/me");
    let yes = |_: &Path| true;
    let no = |_: &Path| false;
    // None set, a blank line, switched off: silent.
    assert_eq!(banner_file(&[], home, &yes), None);
    assert_eq!(banner_file(&[e("sound-banner", "  ")], home, &yes), None);
    assert_eq!(
        banner_file(
            &[e("sound-banner", "~/a.wav"), e("sound-banner-on", "off")],
            home,
            &yes
        ),
        None
    );
    // A file: under home for `~/`; the last line wins.
    assert_eq!(
        banner_file(
            &[e("sound-banner", "/b.aiff"), e("sound-banner", "~/a.wav")],
            home,
            &no
        ),
        Some(PathBuf::from("/Users/me/a.wav"))
    );
    // A web link: the app's downloaded copy, if there is one yet.
    let url = "https://x.io/chime.wav";
    let copy = cache_file(&cache_dir(home), url);
    assert_eq!(
        banner_file(&[e("sound-banner", url)], home, &|p: &Path| p == copy),
        Some(copy.clone())
    );
    assert_eq!(banner_file(&[e("sound-banner", url)], home, &no), None);
    assert_eq!(
        afplay_args(Path::new("/x.wav")),
        vec![OsString::from("/x.wav")]
    );
}

#[test]
fn the_banner_s_sound_has_its_own_keys_and_no_key_press() {
    assert_eq!(SoundKey::ALL.len(), 3);
    assert_eq!(SoundKey::Banner.key(), "sound-banner");
    assert_eq!(SoundKey::Banner.switch_key(), "sound-banner-on");
    assert_eq!(SoundKey::Banner.label(), "Banner sound");
    for bytes in [&b"\r"[..], &[0x03], b"b", b"\x07"] {
        assert_ne!(key_for_bytes(bytes), Some(SoundKey::Banner));
    }
}

#[test]
fn enter_and_ctrl_c_are_known_by_the_bytes_they_send() {
    assert_eq!(key_for_bytes(b"\r"), Some(SoundKey::Enter));
    assert_eq!(key_for_bytes(&[0x03]), Some(SoundKey::CtrlC));
    assert_eq!(key_for_bytes(b"a"), None);
    assert_eq!(key_for_bytes(b"\x1b[A"), None);
    assert_eq!(key_for_bytes(b"\r\n"), None);
    assert_eq!(
        SoundKey::ALL.map(SoundKey::key),
        ["sound-enter", "sound-ctrl-c", "sound-banner"]
    );
    assert_eq!(
        SoundKey::ALL.map(SoundKey::label),
        ["Enter", "Ctrl + C", "Banner sound"]
    );
    assert_eq!(
        SoundKey::ALL.map(SoundKey::switch_key),
        ["sound-enter-on", "sound-ctrl-c-on", "sound-banner-on"]
    );
    // On is the default: no line; off writes one.
    assert!(switch_values(true).is_empty());
    assert_eq!(switch_values(false), ["off"]);
}

#[test]
fn a_link_is_a_file_or_a_web_link() {
    let home = Some(Path::new("/Users/me"));
    assert_eq!(Link::parse("  ", home), None);
    assert_eq!(
        Link::parse(" ~/Sounds/click.wav ", home),
        Some(Link::File("/Users/me/Sounds/click.wav".into()))
    );
    assert_eq!(
        Link::parse("/System/Library/Sounds/Tink.aiff", home),
        Some(Link::File("/System/Library/Sounds/Tink.aiff".into()))
    );
    assert_eq!(
        Link::parse("https://x.io/a.mp3", home),
        Some(Link::Web("https://x.io/a.mp3".into()))
    );
    assert_eq!(
        Link::parse("HTTP://x.io/a", home),
        Some(Link::Web("HTTP://x.io/a".into()))
    );
    assert_eq!(
        Link::parse("~/a.wav", None),
        Some(Link::File("~/a.wav".into()))
    );
}

#[test]
fn a_web_link_s_copy_is_named_from_it_and_keeps_its_extension() {
    let cache = Path::new("/c");
    let a = cache_file(cache, "https://x.io/s/click.MP3?v=2");
    assert_eq!(a.extension().and_then(|e| e.to_str()), Some("mp3"));
    assert_eq!(a, cache_file(cache, "https://x.io/s/click.MP3?v=2"));
    assert_ne!(a, cache_file(cache, "https://x.io/s/click.MP3?v=3"));
    assert_eq!(cache_file(cache, "https://x.io/sound").extension(), None);
    assert_eq!(
        cache_file(cache, "https://x.io/a.toolong").extension(),
        None
    );
    assert_eq!(
        cache_dir(Path::new("/Users/me")),
        Path::new("/Users/me/Library/Caches/fuxx/sounds")
    );
    let args = download_args("https://x.io/a.wav", Path::new("/c/f.wav"));
    assert_eq!(
        args,
        [
            "-fsSL",
            "--max-time",
            "20",
            "-o",
            "/c/f.wav",
            "--url",
            "https://x.io/a.wav"
        ]
        .map(OsString::from)
    );
}

/// What macOS can play loads; a missing file and a file that isn't a sound say why.
#[test]
fn a_file_loads_as_a_sound_or_says_why_not() {
    let tink = Path::new("/System/Library/Sounds/Tink.aiff");
    if tink.exists() {
        assert!(matches!(load(tink), State::Ready(_)), "a macOS sound");
    }
    assert!(matches!(
        load(Path::new("/no/such/sound.wav")),
        State::Failed(NO_FILE)
    ));
    let not_sound = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    assert!(matches!(load(&not_sound), State::Failed(NOT_A_SOUND)));
}

#[test]
fn a_blank_link_removes_its_line() {
    assert!(values("  ").is_empty());
    assert_eq!(values(" ~/a.wav "), ["~/a.wav"]);
}
