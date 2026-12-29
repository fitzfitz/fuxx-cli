use proptest::prelude::*;

use super::*;

const GB: u64 = 1024 * 1024 * 1024;

#[test]
fn a_cell_of_memory_is_as_big_as_it_must_be() {
    let steps = [8, 24, 32, 36, 64, 96, 128, 192, 256, 512].map(|gb| memory_step(gb * GB) / GB);
    assert_eq!(steps, [1, 1, 1, 2, 2, 4, 4, 8, 8, 16]);
}

fn gauge(cells: usize) -> Gauge {
    Gauge { cells, step: 1.0 }
}

#[test]
fn cells_fill_from_the_left() {
    let filled = fill(&gauge(10), &[3.9, 2.1, 0.4, 0.8]);
    assert_eq!(filled.len(), 10);
    let touched = filled.iter().filter(|c| !c.is_empty()).count();
    assert_eq!(touched, 8);
    let parts = |i: usize| -> Vec<(usize, i32)> {
        let cell = filled[i].iter();
        cell.map(|(p, s)| (*p, (s * 100.0).round() as i32))
            .collect()
    };
    assert_eq!(parts(0), [(0, 100)]);
    assert_eq!(parts(3), [(0, 90), (1, 10)]);
    assert_eq!(parts(6), [(2, 40), (3, 60)]);
    assert_eq!(parts(7), [(3, 20)]);
}

#[test]
fn more_than_full_stops_at_the_last_cell() {
    let filled = fill(&gauge(2), &[1.5, 9.0, 4.0]);
    assert_eq!(filled[0], [(0, 1.0)]);
    assert_eq!(filled[1], [(0, 0.5), (1, 0.5)]);
}

#[test]
fn a_row_has_cells_of_its_own() {
    assert_eq!(row_cells(3.89, 1.0).len(), 4);
    assert!((row_cells(3.89, 1.0)[3] - 0.89).abs() < 1e-5);
    assert_eq!(row_cells(3.05, 1.0), [1.0; 3], "0.05 of a cell isn't one");
    assert_eq!(row_cells(0.09, 1.0), [0.0; 0]);
    assert_eq!(row_cells(40.0, 1.0), [1.0; 12]);
    assert_eq!(row_cells(4.0, 2.0), [1.0; 2]);
}

proptest! {
    #[test]
    fn nothing_is_lost_or_made_up(
        cells in 1usize..40,
        step in 0.5f64..9.0,
        parts in prop::collection::vec(0.0f64..60.0, 0..8),
    ) {
        let gauge = Gauge { cells, step };
        let filled = fill(&gauge, &parts);
        prop_assert_eq!(filled.len(), cells);
        let shown: f64 = filled.iter().flatten().map(|(_, s)| f64::from(*s) * step).sum();
        let want = parts.iter().sum::<f64>().min(cells as f64 * step);
        prop_assert!((shown - want).abs() < 1e-3, "{shown} for {want}");
        for cell in &filled {
            prop_assert!(cell.iter().map(|(_, s)| s).sum::<f32>() <= 1.0 + 1e-4);
        }
    }
}
