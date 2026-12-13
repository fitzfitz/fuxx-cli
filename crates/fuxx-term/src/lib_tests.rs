use crate::term_colors::TermColors;
use crate::term_dims::TermDims;
use crate::terminal::TerminalCore;

/// The crate builds and runs on its own (Arch 2b): a terminal fed `hi` through its parser shows
/// it on its grid.
#[test]
fn term_builds_alone() {
    let mut cmd = portable_pty::CommandBuilder::new("/bin/sh");
    cmd.args(["-c", "sleep 5"]);
    let (tx, _rx) = futures::channel::mpsc::unbounded();
    let core = TerminalCore::spawn(
        cmd,
        TermDims { cols: 10, rows: 3 },
        tx,
        TermColors::default(),
    )
    .unwrap();
    core.show_local("hi\r\n");
    let row: String = core.snapshot().lines[0].iter().map(|c| c.ch).collect();
    assert_eq!(row.trim_end(), "hi");
}
