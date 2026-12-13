//! A terminal's size: in cells (`TermDims`, alacritty's `Dimensions`) and one cell in pixels
//! (`CellPx`). Its own file so the terminal and the daemon client don't import each other (Arch 2b).

use alacritty_terminal::grid::Dimensions;

/// Terminal size in cells. Implements alacritty's `Dimensions` so `Term` can use it directly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TermDims {
    pub cols: usize,
    pub rows: usize,
}

/// Size of one cell in whole pixels, reported to the PTY and to `CSI 14 t`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CellPx {
    pub width: u16,
    pub height: u16,
}

impl Dimensions for TermDims {
    fn total_lines(&self) -> usize {
        self.rows // Term::new/resize only read screen_lines + columns
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}
