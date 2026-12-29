//! A gauge's cells (M11bo), each an amount: a core, or some GB. What one stands for, how the parts fill them from the left,
//! and a row's own. Pure. Must not: know what the parts are, or draw.

const GB: u64 = 1024 * 1024 * 1024;
/// The most cells a memory gauge has, and a row.
const MOST: u64 = 32;
const ROW_MOST: usize = 12;
/// Less of a cell than this isn't shown on a row.
const LEAST: f64 = 0.1;

/// The bytes one cell stands for on a Mac with `total` of memory: 1 GB, doubled until 32 cells do.
pub fn memory_step(total: u64) -> u64 {
    let mut step = GB;
    while total.div_ceil(step) > MOST {
        step *= 2;
    }
    step
}

/// How many cells a gauge has, and what each stands for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gauge {
    pub cells: usize,
    pub step: f64,
}

/// Each cell's parts from the left: which of `parts`, and how much of the cell (0..=1). What doesn't fit is left out.
pub fn fill(gauge: &Gauge, parts: &[f64]) -> Vec<Vec<(usize, f32)>> {
    let mut cells = vec![Vec::new(); gauge.cells];
    let mut from = 0.0;
    for (part, value) in parts.iter().enumerate() {
        let to = from + value.max(0.0) / gauge.step;
        for (i, cell) in cells.iter_mut().enumerate().skip(from as usize) {
            let (start, end) = (from.max(i as f64), to.min(i as f64 + 1.0));
            if end <= start {
                break;
            }
            cell.push((part, (end - start) as f32));
        }
        from = to;
    }
    cells
}

/// A row's cells for `value`, at a gauge's `step`: how full each is.
pub fn row_cells(value: f64, step: f64) -> Vec<f32> {
    let cells = value.max(0.0) / step;
    let rest = cells.fract();
    let mut all = vec![1.0; (cells as usize).min(ROW_MOST)];
    if all.len() < ROW_MOST && rest >= LEAST {
        all.push(rest as f32);
    }
    all
}

#[cfg(test)]
#[path = "cells_tests.rs"]
mod tests;
