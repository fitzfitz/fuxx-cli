use super::*;

const COMING: Came = Came {
    booting: false,
    paused: false,
    resumes: true,
    replays: true,
    started: false,
    failed: false,
};

/// An agent that tells its chat itself has told it once it says it started.
#[test]
fn a_told_chat_is_in_when_the_agent_started() {
    assert_eq!(came(COMING), None);
    let started = Came {
        started: true,
        ..COMING
    };
    assert_eq!(came(started), Some(true));
}

#[test]
fn a_new_conversation_or_one_read_from_its_file_is_in_after_the_boot() {
    for c in [
        Came {
            resumes: false,
            ..COMING
        },
        Came {
            replays: false,
            ..COMING
        },
    ] {
        assert_eq!(came(c), Some(true));
        assert_eq!(came(Came { booting: true, ..c }), None);
    }
}

/// Nothing more comes, and nobody waits for it; but it wasn't read.
#[test]
fn a_start_that_fails_or_is_held_elsewhere_settles_without_the_chat() {
    for c in [
        Came {
            paused: true,
            ..COMING
        },
        Came {
            failed: true,
            ..COMING
        },
    ] {
        assert_eq!(came(c), Some(false));
    }
}
