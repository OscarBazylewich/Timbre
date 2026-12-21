//! The pieces of the band's colour (trace_auto's _piece_rows, _gap_to, _piece_cols and _piece_form): each piece of
//! touching solid pixels, the rows it covers in each column, how far it is from other rows, and its form (a line has
//! one run of rows in almost each column, as high as the line's width and its slope; a word has two or three runs in
//! many columns, the strokes of its letters).

use std::collections::BTreeMap;

use super::band_np::{Bounds, Mask, find_objects, label, percentile, share};
use super::plot::runs;

/// The rows of a piece in each column it covers: {column: (first row, last row)}.
pub type PieceRows = BTreeMap<usize, (usize, usize)>;

/// A column of a piece as _piece_cols gives it: the count of runs of rows, the height less the move of its middle from
/// the column before, and the height of the first run.
pub type PieceCol = (usize, f64, usize);

/// A piece's columns: {column: PieceCol}.
pub type PieceCols = BTreeMap<usize, PieceCol>;

/// The pieces of the solid pixels of the band's part (SciPy's label with the 8 neighbours): piece i has number i + 1.
pub struct Pieces {
    pub lab: Vec<u32>,
    pub w: usize,
    pub boxes: Vec<Bounds>,
}

impl Pieces {
    pub fn of(solid: &Mask) -> Pieces {
        let (lab, n) = label(solid);
        let boxes = find_objects(&lab, solid.w, n);
        Pieces { lab, w: solid.w, boxes }
    }

    pub fn len(&self) -> usize {
        self.boxes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.boxes.is_empty()
    }

    /// Whether the pixel at column x, row y is of piece i.
    pub fn has(&self, i: usize, x: usize, y: usize) -> bool {
        self.lab[y * self.w + x] == i as u32 + 1
    }

    /// The pixels of piece i, row by row in its box: (column, row).
    pub fn pixels(&self, i: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        let b = self.boxes[i];
        (b.r0..b.r1).flat_map(move |y| (b.c0..b.c1).map(move |x| (x, y))).filter(move |&(x, y)| self.has(i, x, y))
    }

    /// _piece_rows: {column: (first row, last row)} of piece i.
    pub fn rows(&self, i: usize) -> PieceRows {
        let b = self.boxes[i];
        let mut out = PieceRows::new();
        for x in b.c0..b.c1 {
            let mut rows = (b.r0..b.r1).filter(|&y| self.has(i, x, y));
            if let Some(first) = rows.next() {
                out.insert(x, (first, rows.next_back().unwrap_or(first)));
            }
        }
        out
    }

    /// _piece_cols: {column: (runs of rows, height less the move of its middle from the column before, height of the
    /// first run)} of piece i.
    pub fn cols(&self, i: usize) -> PieceCols {
        let b = self.boxes[i];
        let mut out = BTreeMap::new();
        let mut last: Option<f64> = None;
        for x in b.c0..b.c1 {
            let col: Vec<bool> = (b.r0..b.r1).map(|y| self.has(i, x, y)).collect();
            let rs = runs(&col);
            let (Some(&f), Some(&l)) = (rs.first(), rs.last()) else {
                last = None;
                continue;
            };
            let (h, c) = ((l.1 - f.0) as f64, (l.1 + f.0) as f64 / 2.0);
            out.insert(x, (rs.len(), h - last.map_or(0.0, |p| (c - p).abs()), f.1 - f.0));
            last = Some(c);
        }
        out
    }
}

/// _gap_to: the rows between a piece and the reference rows, in the columns of both, column by column (0 where they
/// overlap).
pub fn gap_to(rows: &PieceRows, reference: &PieceRows) -> Vec<f64> {
    rows.iter()
        .filter_map(|(x, &(a, b))| {
            reference.get(x).map(|&(ra, rb)| 0i64.max(ra as i64 - b as i64).max(a as i64 - rb as i64) as f64)
        })
        .collect()
}

/// _piece_form: the form of a piece from its columns: (the share of its columns that have one run of rows, the 90th
/// percentile of the columns' height less their slope, the 10th percentile of the height of the first run).
pub fn piece_form(cols: &PieceCols) -> (f64, f64, f64) {
    if cols.len() < 2 {
        return (0.0, f64::INFINITY, 1.0);
    }
    let one: Vec<bool> = cols.values().map(|c| c.0 == 1).collect();
    let thick: Vec<f64> = cols.values().map(|c| c.1).collect();
    let first: Vec<f64> = cols.values().map(|c| c.2 as f64).collect();
    (share(&one), percentile(&thick, 90.0), percentile(&first, 10.0))
}
