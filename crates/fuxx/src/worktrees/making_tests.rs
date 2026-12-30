use std::path::Path;

use super::*;

const AT: &str = "/r/.fuxx/worktrees/x";

fn listed(path: &str, main: bool) -> Listed {
    Listed {
        path: path.into(),
        head: "1".into(),
        branch: Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into()),
        main,
        lock: None,
    }
}

/// Two windows, one name: the one refused must not unhide the other's.
#[gpui::test]
fn one_made_twice_is_hidden_till_both_are_over(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        let hidden = |cx: &App| {
            let listed = vec![listed(AT, false)];
            (Making::now(cx).leave_out(listed, &|p| p.to_path_buf())).is_empty()
        };
        Making::begin(AT.into(), cx);
        Making::begin(AT.into(), cx);
        Making::end(Path::new(AT), cx);
        assert!(hidden(cx));
        Making::end(Path::new(AT), cx);
        assert!(!hidden(cx));
    });
}

#[test]
fn one_being_made_has_no_row() {
    let making = Making([PathBuf::from(AT), PathBuf::from("/r")].into());
    let as_it_is = |p: &Path| p.to_path_buf();
    let all = vec![listed("/r", true), listed("/r/a", false), listed(AT, false)];
    let left = making.leave_out(all, &as_it_is);
    let left: Vec<_> = left.iter().map(|l| l.path.as_path()).collect();
    assert_eq!(
        left,
        [Path::new("/r"), Path::new("/r/a")],
        "nor the main folder left out"
    );
    // As the disk has it.
    let real = |p: &Path| PathBuf::from("/private").join(p.strip_prefix("/").unwrap_or(p));
    let through_link = Making([PathBuf::from("/private/r/b")].into());
    let real = |p: &Path| match p.starts_with("/private") {
        true => p.to_path_buf(),
        false => real(p),
    };
    assert!(
        through_link
            .leave_out(vec![listed("/r/b", false)], &real)
            .is_empty()
    );
}
