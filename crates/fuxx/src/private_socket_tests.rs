use super::*;

#[test]
fn peer_check_accepts_only_the_same_user() {
    assert!(same_user(unsafe { getuid() }));
    assert!(!same_user(unsafe { getuid() } + 1));
}
