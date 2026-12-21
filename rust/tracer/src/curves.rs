//! The curves of a traced picture and their edits (trace_core.Tracer's curves, undo and editing parts, and the curve
//! rows of trace_window): several curves (L and R) make one device; names given as L, R, L2, R2, L3, R3, then
//! numbers; Undo and Redo of all the curves together (80 steps); Smooth (a small Gaussian), Draw (straight pieces
//! between pointer positions), Erase (the points inside a box) and Clear. A change of a curve's data by the user
//! takes away the "target" mark that the automatic read gave its target line: it is a measurement curve from then on.

use base::words;

use crate::core_axes::{Curve, LABELS, Snapshot, Tracer, js_round, py_max, py_min};

/// Undo keeps this many steps.
pub const UNDO_STEPS: usize = 80;
/// A curve's name box holds this many characters at most (Qt's count: UTF-16 units).
pub const NAME_MAX: usize = 12;
/// Clear's message.
pub const CLEARED: &str = "Curve cleared";
/// 2 Trace's note beside Add a curve when more than one measurement curve has points.
pub const ONE_FILE_PER_CURVE: &str = "Saved as one measurement: one file per curve, named after each curve (e.g. L, R)";

impl Curve {
    /// How many columns are traced.
    pub fn traced(&self) -> usize {
        self.ys.iter().filter(|y| y.is_finite()).count()
    }

    /// The curve row's count: "867 px", or "empty".
    pub fn count_words(&self) -> String {
        match self.traced() {
            0 => "empty".to_owned(),
            n => format!("{n} px"),
        }
    }
}

impl Tracer {
    /// A new empty curve after the others, selected, named with the first free name (L, R, L2, R2, L3, R3, then
    /// its number). One Undo step. Returns the status line's message.
    pub fn add_curve(&mut self) -> String {
        self.push_undo();
        let n = self.curves.len();
        let mut c = self.new_curve(n);
        c.label = LABELS
            .iter()
            .find(|l| !self.curves.iter().any(|c| c.label == **l))
            .map_or_else(|| (n + 1).to_string(), |l| (*l).to_owned());
        let said =
            format!("Added curve \u{201c}{}\u{201d}. Click it on the image or use Trace automatically.", c.label);
        self.curves.push(c);
        self.cur = n;
        said
    }

    /// The user changes a curve's data (trace, draw, erase, smooth, clear; i: the selected curve when None): it is a
    /// measurement curve from now on, not the target line that the automatic read found (its "target" mark goes).
    pub fn user_edit(&mut self, i: Option<usize>) {
        let i = i.unwrap_or(self.cur);
        if let Some(c) = self.curves.get_mut(i) {
            c.target = false;
        }
    }

    /// ✕ of curve i: removed (one Undo step); the only curve is emptied instead. The selection stays on the same curve
    /// when it can.
    pub fn remove_curve(&mut self, i: usize) {
        if i >= self.curves.len() {
            return;
        }
        self.push_undo();
        if self.curves.len() == 1 {
            self.user_edit(Some(0));
            self.curves[0].ys.fill(f64::NAN);
            self.curves[0].colour = None;
        } else {
            self.curves.remove(i);
            if i < self.cur {
                self.cur -= 1;
            }
        }
        self.cur = self.cur.min(self.curves.len() - 1);
    }

    /// A curve's dot clicked, or its name box clicked into: that curve is selected for tracing. False when there is
    /// no such curve.
    pub fn select_curve(&mut self, i: usize) -> bool {
        let ok = i < self.curves.len();
        if ok {
            self.cur = i;
        }
        ok
    }

    /// A curve's name typed (12 characters at most; white space around it left out). A renamed target line is a
    /// measurement curve. False when there is no such curve.
    pub fn rename_curve(&mut self, i: usize, text: &str) -> bool {
        let mut units = 0;
        let kept: String = text
            .chars()
            .take_while(|c| {
                units += c.len_utf16();
                units <= NAME_MAX
            })
            .collect();
        let Some(c) = self.curves.get_mut(i) else { return false };
        c.label = words::strip(&kept).to_owned();
        if c.target {
            self.user_edit(Some(i));
        }
        true
    }

    /// 2 Trace's note beside Add a curve: said when more than one measurement curve has points (not the marked
    /// target line of a picture from a website: that one is not saved with them).
    pub fn curves_note(&self) -> &'static str {
        if self.curves.iter().filter(|c| c.has_data() && !c.target).count() > 1 { ONE_FILE_PER_CURVE } else { "" }
    }

    // ---------------------------------------------------------------- Undo and Redo

    /// The curves now, for Undo and Redo.
    pub fn snapshot(&self) -> Snapshot {
        Snapshot { cur: self.cur, curves: self.curves.clone() }
    }

    /// The curves of a snapshot back.
    pub fn restore(&mut self, s: Snapshot) {
        self.curves = s.curves;
        self.cur = s.cur.min(self.curves.len().saturating_sub(1));
    }

    /// The curves kept for Undo before a change (UNDO_STEPS at most); Redo's steps go.
    pub fn push_undo(&mut self) {
        self.undo_stack.push(self.snapshot());
        if self.undo_stack.len() > UNDO_STEPS {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    /// Undo: all curves as before the last change (not the axes or the settings).
    pub fn undo(&mut self) {
        if let Some(s) = self.undo_stack.pop() {
            self.redo_stack.push(self.snapshot());
            self.restore(s);
        }
    }

    /// Redo: the change that Undo took back.
    pub fn redo(&mut self) {
        if let Some(s) = self.redo_stack.pop() {
            self.undo_stack.push(self.snapshot());
            self.restore(s);
        }
    }

    // ---------------------------------------------------------------- edits

    /// Clear: the selected curve emptied (one Undo step). Returns the message ("": nothing to clear).
    pub fn clear(&mut self) -> String {
        if !self.curves.get(self.cur).is_some_and(Curve::has_data) {
            return String::new();
        }
        self.push_undo();
        self.user_edit(None);
        self.curves[self.cur].ys.fill(f64::NAN);
        CLEARED.to_owned()
    }

    /// Smooth: pixel steps smoothed out, a Gaussian of 7 columns (σ 1.5) over the selected curve's traced columns,
    /// each weighted by the traced columns around it. One Undo step.
    pub fn smooth(&mut self) {
        if self.cur >= self.curves.len() {
            return;
        }
        self.push_undo();
        self.user_edit(None);
        let w: Vec<f64> = (-3..=3).map(|i: i32| (-f64::from(i * i) / (2.0 * 1.5 * 1.5)).exp()).collect();
        let ys = &self.curves[self.cur].ys;
        let n = ys.len();
        // (NumPy's convolve of the traced values, NaN as 0, and of the traced columns, in its "same" mode)
        let around = |at: usize, value: &dyn Fn(usize) -> f64| {
            let mut s = 0.0;
            for (j, wj) in w.iter().enumerate() {
                let Some(m) = (at + j).checked_sub(3).filter(|&m| m < n) else { continue };
                s += value(m) * wj;
            }
            s
        };
        let out: Vec<f64> = (0..n)
            .map(|i| {
                if !ys[i].is_finite() {
                    return ys[i];
                }
                let s = around(i, &|m| if ys[m].is_finite() { ys[m] } else { 0.0 });
                let k = around(i, &|m| if ys[m].is_finite() { 1.0 } else { 0.0 });
                s / k
            })
            .collect();
        self.curves[self.cur].ys = out;
    }

    /// Draw: a straight piece from (xa, ya) to (xb, yb) into the selected curve, a point in each column between them
    /// on the picture. The drag's first press keeps one Undo step for the whole drag (push_undo, then a piece of no
    /// length).
    pub fn draw_segment(&mut self, xa: f64, ya: f64, xb: f64, yb: f64) {
        let (xa, ya, xb, yb) = if xa > xb { (xb, yb, xa, ya) } else { (xa, ya, xb, yb) };
        if self.cur >= self.curves.len() {
            return;
        }
        self.user_edit(None);
        let (from, to) = (js_round(xa).max(0.0), js_round(xb).min(self.width as f64 - 1.0));
        let ys = &mut self.curves[self.cur].ys;
        let mut x = from;
        while x <= to {
            if let Some(slot) = ys.get_mut(x as usize) {
                *slot = if xb == xa { yb } else { ya + (yb - ya) * (x - xa) / (xb - xa) };
            }
            x += 1.0;
        }
    }

    /// Erase: the selected curve's points inside the box (x0, y0)–(x1, y1) taken out (one Undo step, only when some
    /// went). Returns how many columns.
    pub fn erase(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) -> usize {
        let a = js_round(py_min(x0, x1)).max(0.0);
        let b = js_round(py_max(x0, x1)).min(self.width as f64 - 1.0);
        // (a box beside the picture: nothing; a negative end would take nearly the whole trace)
        if b < a || self.cur >= self.curves.len() {
            return 0;
        }
        let (lo, hi) = (py_min(y0, y1), py_max(y0, y1));
        let ys = &self.curves[self.cur].ys;
        let hit: Vec<usize> =
            (a as usize..=b as usize).filter(|&x| ys.get(x).is_some_and(|&y| lo <= y && y <= hi)).collect();
        if !hit.is_empty() {
            self.push_undo();
            self.user_edit(None);
            for &x in &hit {
                self.curves[self.cur].ys[x] = f64::NAN;
            }
        }
        hit.len()
    }
}
