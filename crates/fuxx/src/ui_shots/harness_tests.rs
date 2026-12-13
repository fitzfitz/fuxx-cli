use super::*;
use gpui::{px, size};

#[test]
fn shots_and_refs_live_at_the_repo_root() {
    let root = crate::repo_root();
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).expect("the repo's Cargo.toml");
    assert!(
        manifest.contains("[workspace]") && !manifest.contains("[package]"),
        "{} is the repo root (a virtual workspace)",
        root.display()
    );
    assert_eq!(shots_dir(), root.join("target").join("ui-shots"));
    assert_eq!(refs_dir(), root.join("tests").join("ui-shots-ref"));
    assert!(refs_dir().is_dir());
}

/// A `w` × `h` device-pixel shot of `bg`, with column `x` (all rows) mixed `cover` of the
/// way from `bg` to `ink`.
fn columns(w: u32, h: u32, bg: [u8; 3], ink: [u8; 3], cover: &[(u32, f32)]) -> Shot {
    let mut rgba = Vec::new();
    for _ in 0..h {
        for x in 0..w {
            let c = cover
                .iter()
                .find(|(cx, _)| *cx == x)
                .map_or(0.0, |(_, c)| *c);
            for k in 0..3 {
                let v = f32::from(bg[k]) + (f32::from(ink[k]) - f32::from(bg[k])) * c;
                rgba.push(v.round() as u8);
            }
            rgba.push(255);
        }
    }
    Shot {
        width: w,
        height: h,
        rgba,
    }
}

/// A stem whose left edge column is `left` covered and right edge column `right` covered,
/// solid in between (device columns 9 to 20 of 40, 1x).
fn stem(bg: [u8; 3], ink: [u8; 3], left: f32, right: f32) -> Shot {
    let mut cover = vec![(9, left), (20, right)];
    cover.extend((10..20).map(|x| (x, 1.0)));
    columns(40, 4, bg, ink, &cover)
}

/// A `w` × `h` device-pixel shot, each pixel `paint(x, y)`.
fn painted(w: u32, h: u32, paint: impl Fn(u32, u32) -> [u8; 3]) -> Shot {
    let mut rgba = Vec::new();
    for y in 0..h {
        for x in 0..w {
            rgba.extend_from_slice(&paint(x, y));
            rgba.push(255);
        }
    }
    Shot {
        width: w,
        height: h,
        rgba,
    }
}

#[test]
fn an_edge_snaps_to_a_device_pixel_as_gpui_draws_it() {
    // On a half point: kept at 2x, half toward zero at 1x.
    assert_eq!(device_snap(286.5, 2.0), 286.5);
    assert_eq!(device_snap(286.5, 1.0), 286.0);
    assert_eq!(device_snap(12.5, 1.0), 12.0);
    assert_eq!(device_snap(26.4, 2.0), 26.5);
    assert_eq!(device_snap(26.4, 1.0), 26.0);
    assert_eq!(device_snap(286.6, 1.0), 287.0);
}

#[test]
fn a_round_corners_first_pixel_is_covered_by_the_scale() {
    // A 3 pt bar's 1.5 pt ends: clear of the curve at 2x, mostly covered at 1x.
    assert_eq!(corner_cover(1.5, 2.0), 0.0);
    let one = corner_cover(1.5, 1.0);
    assert!((one - 0.586).abs() < 0.001, "{one}");
    // A rounder corner leaves more of it out.
    assert!(corner_cover(3.0, 1.0) < one);
}

#[test]
fn a_fingerprint_is_one_grey_byte_a_cell_of_8_points() {
    // At the default 2x, a cell is 16 device pixels: 40 × 20 px is 3 × 2 cells (the last
    // column and row partly filled).
    let grey = painted(40, 20, |_, _| [100, 100, 100]);
    assert_eq!(fingerprint(&grey), vec![100; 6]);
    // Greyscale by luma: pure red, green and blue.
    assert_eq!(fingerprint(&painted(16, 16, |_, _| [255, 0, 0])), vec![76]);
    assert_eq!(fingerprint(&painted(16, 16, |_, _| [0, 255, 0])), vec![150]);
    assert_eq!(fingerprint(&painted(16, 16, |_, _| [0, 0, 255])), vec![29]);
}

#[test]
fn a_fingerprint_cell_is_the_mean_of_its_pixels() {
    // Left half white, right half black, in one cell: mid grey. A partial last cell is the
    // mean of the pixels it has (the 17th column, white, is a cell of its own).
    let half = painted(16, 16, |x, _| if x < 8 { [255; 3] } else { [0; 3] });
    assert_eq!(fingerprint(&half), vec![128]);
    let edge = painted(17, 16, |x, _| if x == 16 { [255; 3] } else { [0; 3] });
    assert_eq!(fingerprint(&edge), vec![0, 255]);
}

#[test]
fn distance_is_zero_for_the_same_fingerprint() {
    let a: Vec<u8> = (0..1000).map(|i| (i % 256) as u8).collect();
    assert_eq!(distance(&a, &a), 0.0);
}

#[test]
fn distance_is_the_mean_absolute_difference() {
    // One cell in 1,000 changed by 80: 0.08.
    let a = vec![100u8; 1000];
    let mut b = a.clone();
    b[500] = 180;
    assert!(
        (distance(&a, &b) - 0.08).abs() < 1e-6,
        "{}",
        distance(&a, &b)
    );
    assert!((distance(&b, &a) - 0.08).abs() < 1e-6);
}

#[test]
fn distance_between_different_sizes_is_infinite() {
    assert_eq!(distance(&[1, 2, 3], &[1, 2]), f32::INFINITY);
}

#[test]
fn a_reference_is_named_scene_then_slug_in_its_scene_s_folder() {
    // The scene's name leads most stems already; it is added where it doesn't.
    assert_eq!(
        ref_path("tabs", "tabs-mocha"),
        PathBuf::from("tabs/tabs-mocha.fp")
    );
    assert_eq!(
        ref_path("chrome-pixels-same", "stale-now"),
        PathBuf::from("chrome-pixels-same/chrome-pixels-same-stale-now.fp")
    );
    // A stem that only starts with the scene's letters isn't the scene's.
    assert_eq!(
        ref_path("files", "files-follow-mocha"),
        PathBuf::from("files/files-follow-mocha.fp")
    );
    assert_eq!(
        ref_path("tab", "tabs-mocha"),
        PathBuf::from("tab/tab-tabs-mocha.fp")
    );
}

#[test]
fn the_pictures_that_vary_between_runs_have_no_reference() {
    assert!(varies("activity-mocha"));
    assert!(varies("files-panel-follows-active-tab-latte"));
    assert!(!varies("activity-switch-mocha"));
    assert_eq!(VARIES.len(), 11);
}

#[test]
fn orphans_are_folders_no_visual_scene_claims() {
    let folders = ["tabs", "gone-scene", "smoke", "a-state-scene"].map(String::from);
    assert_eq!(
        orphans(&folders, &["smoke", "tabs", "tokens"]),
        ["gone-scene", "a-state-scene"].map(String::from)
    );
    assert!(orphans(&[], &["smoke"]).is_empty());
}

#[test]
fn two_empty_fingerprints_are_the_same() {
    assert_eq!(distance(&[], &[]), 0.0);
}

#[test]
fn ink_span_reads_an_edge_pixel_s_coverage_as_a_fraction_of_it() {
    let (bg, ink) = ([25, 25, 38], [156, 162, 186]);
    let dims = size(px(40.0), px(4.0));
    let shot = stem(bg, ink, 0.4, 0.3);
    let (x0, x1, y0, y1) = ink_span(&shot, dims, (0.0, 0.0, 40.0, 4.0), bg, ink).expect("ink");
    assert!((x0 - 9.6).abs() < 0.02, "left edge {x0}");
    assert!((x1 - 20.3).abs() < 0.02, "right edge {x1}");
    assert_eq!((y0, y1), (0.0, 4.0));
}

#[test]
fn ink_span_moves_a_little_where_ink_box_jumps_a_whole_pixel() {
    // The same edge pixel just under and just over half covered: `ink_box` (a half-way
    // threshold) moves its left edge by a whole device pixel, `ink_span` by 0.04.
    let (bg, ink) = ([232, 235, 239], [90, 90, 108]);
    let dims = size(px(40.0), px(4.0));
    let area = (0.0, 0.0, 40.0, 4.0);
    let under = stem(bg, ink, 0.48, 1.0);
    let over = stem(bg, ink, 0.52, 1.0);
    let jump = ink_box(&under, dims, area, bg, ink).expect("ink").0
        - ink_box(&over, dims, area, bg, ink).expect("ink").0;
    assert_eq!(jump, 1.0);
    let slide = ink_span(&under, dims, area, bg, ink).expect("ink").0
        - ink_span(&over, dims, area, bg, ink).expect("ink").0;
    assert!((slide - 0.04).abs() < 0.02, "moved {slide}");
}

#[test]
fn ink_span_is_the_same_on_a_dark_and_a_light_background() {
    // Light text on dark and dark text on light, the same coverage: the same span.
    let dims = size(px(40.0), px(4.0));
    let area = (0.0, 0.0, 40.0, 4.0);
    let (dark, light) = (
        ([25, 25, 38], [156, 162, 186]),
        ([232, 235, 239], [90, 90, 108]),
    );
    let a = ink_span(
        &stem(dark.0, dark.1, 0.45, 0.35),
        dims,
        area,
        dark.0,
        dark.1,
    );
    let b = ink_span(
        &stem(light.0, light.1, 0.45, 0.35),
        dims,
        area,
        light.0,
        light.1,
    );
    let (a, b) = (a.expect("ink"), b.expect("ink"));
    assert!(
        (a.0 - b.0).abs() < 0.02 && (a.1 - b.1).abs() < 0.02,
        "{a:?} {b:?}"
    );
}

#[test]
fn ink_span_works_in_points_at_2x_and_finds_nothing_on_bare_background() {
    let (bg, ink) = ([25, 25, 38], [156, 162, 186]);
    // 40 device pixels across a 20 pt window: the edges come back in points.
    let dims = size(px(20.0), px(2.0));
    let shot = stem(bg, ink, 0.5, 0.5);
    let (x0, x1, _, _) = ink_span(&shot, dims, (0.0, 0.0, 20.0, 2.0), bg, ink).expect("ink");
    assert!(
        (x0 - 4.75).abs() < 0.02 && (x1 - 10.25).abs() < 0.02,
        "{x0} {x1}"
    );
    // Over the bare background beside the stem: nothing.
    assert_eq!(ink_span(&shot, dims, (12.0, 0.0, 8.0, 2.0), bg, ink), None);
}

/// A scene's window must be the size it asked for: the screen caps an off-screen window too
/// (Arch 2c: a 1600 pt window came out 1512 on a 14" MacBook, so `agent-tab-wide` passed or failed
/// by the machine). Refused with both sizes named.
#[test]
fn a_window_the_screen_capped_is_refused() {
    let asked = size(px(1600.0), px(640.0));
    assert!(window_size_ok(asked, asked).is_ok());
    let e = window_size_ok(asked, size(px(1512.0), px(640.0))).unwrap_err();
    assert!(e.contains("1512") && e.contains("1600"), "{e}");
}
