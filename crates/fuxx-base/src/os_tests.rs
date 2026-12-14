use super::*;

#[test]
fn macos_version_is_dotted_numbers() {
    let version = macos_version().expect("sw_vers answers on a Mac");
    assert!(
        version.split('.').all(|part| part.parse::<u32>().is_ok()),
        "{version:?}"
    );
}

#[test]
fn random_bytes_differ_each_time() {
    let a: [u8; 16] = random_bytes().expect("the system's random source");
    let b: [u8; 16] = random_bytes().expect("the system's random source");
    assert_ne!(a, b);
}
