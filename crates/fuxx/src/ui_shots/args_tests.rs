use super::*;

fn parse(args: &[&str]) -> Result<RunOptions, String> {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    parse_args(&args)
}

#[test]
fn no_arguments_are_the_defaults() {
    assert_eq!(parse(&["__ui-shots"]), Ok(RunOptions::default()));
    assert_eq!(parse(&[]), Ok(RunOptions::default()));
}

#[test]
fn a_filter_and_png() {
    let o = parse(&["file-tab", "--png"]).unwrap();
    assert_eq!(o.filter.as_deref(), Some("file-tab"));
    assert!(o.png);
    assert!(!o.all_themes);
    assert_eq!(parse(&["--png", "file-tab"]), Ok(o));
}

#[test]
fn a_shard_is_i_of_n() {
    let o = parse(&["--shard", "3/8"]).unwrap();
    assert_eq!(o.shard, Some((3, 8)));
    assert_eq!(o.filter, None);
}

#[test]
fn serial_only_combines_with_a_filter_but_not_a_shard() {
    let o = parse(&["--serial-only", "file-tab"]).unwrap();
    assert!(o.serial_only);
    assert_eq!(o.filter.as_deref(), Some("file-tab"));
    assert!(!parse(&[]).unwrap().serial_only);
    assert!(
        parse(&["--serial-only", "--shard", "1/2"]).is_err(),
        "a shard never runs the serial scenes"
    );
}

#[test]
fn a_shard_out_of_range_or_malformed_is_an_error() {
    for bad in ["9/8", "0/8", "1/0", "3", "a/8", "3/"] {
        assert!(parse(&["--shard", bad]).is_err(), "--shard {bad}");
    }
    assert!(parse(&["--shard"]).is_err(), "--shard with no value");
}

#[test]
fn changed_takes_a_base_and_combines_with_all_themes() {
    let o = parse(&["--changed", "master", "--all-themes"]).unwrap();
    assert_eq!(o.changed.as_deref(), Some("master"));
    assert!(o.all_themes);
    assert_eq!(o.filter, None);
    assert!(parse(&["--changed"]).is_err(), "--changed with no base");
}

#[test]
fn plan_goes_with_changed() {
    let o = parse(&["--changed", "HEAD", "--plan"]).unwrap();
    assert!(o.plan);
    assert!(parse(&["--plan"]).is_err());
}

#[test]
fn update_refs_shoots_every_theme() {
    // A reference for each theme a scene can be shot in, whatever else is asked.
    let o = parse(&["--update-refs"]).unwrap();
    assert!(o.all_themes);
    assert!(parse(&["file-tab", "--update-refs"]).unwrap().all_themes);
    assert!(!parse(&[]).unwrap().all_themes);
}

#[test]
fn update_refs_and_unknown_flags_and_a_second_filter() {
    assert!(parse(&["--update-refs"]).unwrap().update_refs);
    assert!(parse(&["--pngs"]).is_err(), "an unknown flag");
    assert!(parse(&["smoke", "tokens"]).is_err(), "two filters");
}
