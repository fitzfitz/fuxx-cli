use super::*;

#[test]
fn a_tab_rests_only_when_nothing_of_it_would_be_lost() {
    assert_eq!(rest(true, true, true), Rest::Quiet);
    assert_eq!(rest(true, false, false), Rest::NoProcess);
    // Something it started still runs, or the process list couldn't be read.
    assert_eq!(rest(true, true, false), Rest::Busy);
    // A turn, or a tab still starting (no process yet).
    assert_eq!(rest(false, true, true), Rest::Busy);
    assert_eq!(rest(false, false, false), Rest::Busy);
}

#[test]
fn what_waited_goes_on_by_what_became_of_its_process() {
    assert_eq!(go_on(true, false, false, false), GoOn::Nothing);
    assert_eq!(go_on(false, false, false, false), GoOn::Nothing);
    // Its process ended for the update: the check first, as for any asleep tab.
    assert_eq!(go_on(true, false, true, false), GoOn::Wake);
    assert_eq!(go_on(true, true, false, false), GoOn::Wake);
    // A new tab, or a restart, asked for meanwhile.
    assert_eq!(go_on(false, true, true, false), GoOn::Start);
    // Another tab was at work, so nothing was updated: its process is still there.
    assert_eq!(go_on(false, false, true, false), GoOn::Send);
    // It still opens: it starts its program, once, when it has.
    assert_eq!(go_on(false, false, true, true), GoOn::Nothing);
}
