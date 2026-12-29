use fuxx_term::term_colors::hex;

use super::*;

fn colors() -> SceneColors {
    SceneColors {
        page: hex(0x000001),
        glow: hex(0x000002),
        sun: hex(0x000003),
        rim: hex(0x000004),
        moon: hex(0x000005),
        stars: hex(0x000006),
        lake: hex(0x000007),
        hills: [
            (hex(0x000010), hex(0x000011)),
            (hex(0x000020), hex(0x000021)),
            (hex(0x000030), hex(0x000031)),
        ],
        dark: true,
    }
}

const W: usize = 200;
const H: usize = 80;

fn at(hour: u8) -> Quarter {
    Quarter(hour * 4)
}

/// Where the cells of `color` over the lake are, on average, from the left (none: there are none).
fn middle(quarter: Quarter, color: Rgb) -> Option<usize> {
    let picture = cells(W, H, &colors(), quarter);
    let sky = &picture[..W * H / 2];
    let xs: Vec<usize> = (0..sky.len())
        .filter(|&i| sky[i] == color)
        .map(|i| i % W)
        .collect();
    (!xs.is_empty()).then(|| xs.iter().sum::<usize>() / xs.len())
}

#[test]
fn the_same_input_gives_the_same_pixels() {
    let one = cells(W, H, &colors(), at(17));
    assert_eq!(one.len(), W * H);
    assert_eq!(one, cells(W, H, &colors(), at(17)));
    assert_ne!(one, cells(W, H, &colors(), at(12)));
}

#[test]
fn every_size_is_whole() {
    for width in [1, 2, 3, 7, 40, 101, 215, 400] {
        for height in [1, 2, 5, 13, 41, 80, 140] {
            for quarter in [0, 22, 48, 73, 74, 95] {
                let picture = cells(width, height, &colors(), Quarter(quarter));
                assert_eq!(picture.len(), width * height, "{width}x{height}");
            }
        }
    }
    assert!(cells(0, 10, &colors(), at(12)).is_empty());
    assert!(cells(10, 0, &colors(), at(12)).is_empty());
}

#[test]
fn the_sun_goes_left_to_right_and_the_moon_by_night() {
    let c = colors();
    let [morning, noon, evening] = [6, 12, 18].map(|h| middle(at(h), c.sun).expect("the sun"));
    assert!(
        morning < noon && noon < evening,
        "{morning} {noon} {evening}"
    );
    assert_eq!(middle(at(12), c.moon), None);
    assert_eq!(middle(at(22), c.sun), None);
    assert!(middle(at(22), c.moon).is_some());
}

#[test]
fn day_starts_at_half_past_five_and_ends_at_half_past_six() {
    let c = colors();
    for (quarter, day) in [(21, false), (22, true), (73, true), (74, false)] {
        assert_eq!(middle(Quarter(quarter), c.sun).is_some(), day, "{quarter}");
        assert_eq!(
            middle(Quarter(quarter), c.moon).is_some(),
            !day,
            "{quarter}"
        );
    }
}

#[test]
fn the_top_row_is_sky() {
    let c = colors();
    for height in [20, 41, 80, 140] {
        for quarter in 0..96 {
            let picture = cells(W, height, &c, Quarter(quarter));
            let sky = [c.page, c.glow, c.stars];
            assert!(
                picture[..W].iter().all(|cell| sky.contains(cell)),
                "{height} high, quarter {quarter}"
            );
        }
    }
}

#[test]
fn thin_behind_the_words_clear_below() {
    let (page, white) = (hex(0x000000), hex(0xffffff));
    let rows = |clear| {
        let mut cells = vec![white; 2 * 60];
        thin(&mut cells, 2, page, clear);
        assert!(cells.chunks(2).all(|row| row[0] == row[1]));
        cells.chunks(2).map(|row| row[0].r).collect::<Vec<u8>>()
    };
    let thinned = mix(page, white, 0.16).r;
    let clear = mix(page, white, 0.85).r;
    let got = rows(Some(10));
    assert!(got[..=10].iter().all(|&r| r == thinned), "{got:?}");
    assert!(got[26..].iter().all(|&r| r == clear), "{got:?}");
    assert!(got.is_sorted(), "never less further down: {got:?}");
    assert!(got[18] > thinned && got[18] < clear);
    assert!(rows(None).iter().all(|&r| r == thinned));
    assert!(rows(Some(200)).iter().all(|&r| r == thinned));
}
