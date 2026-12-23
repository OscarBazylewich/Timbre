//! Saving the traced curves (trace_core.Tracer's saving part, and the words of trace_window's 3 Save): each curve
//! resampled at the points per octave within Save from and to, as a curve file ("<Hz>\t<dB>" lines under a first line
//! that names the picture), one file per curve ("<Name> <label>.txt", or "<Name>.txt" for one); what the add does
//! for each type of graph ("The graph shows"); the target of a graph that shows a difference from it, added back; and
//! the messages before and after an add or a Save .txt.
//!
//! A file's points are at 1000·2^(n/ppo) Hz from max(Save from, the first traced frequency) to min(Save to, the
//! last), 32 at least; between traced columns the curve is a straight line (NumPy's interp, so the numbers match
//! 1.7.17's to the last bit), and an untraced part over 40 px is said after the save.

use base::ntpath;
use base::words;

use crate::core_axes::{Curve, NO_NAME, Tracer, fmt_hz, num, py_max, py_min};

/// A file needs this many points at least.
pub const MIN_POINTS: usize = 32;
/// An untraced part wider than this many columns is said after a save (the drawing joins gaps up to the same width).
pub const GAP_PX: usize = 40;
/// Between a tab's number and its name ("2 Trace"), so the name stays on one line.
pub const NBSP: char = '\u{a0}';
/// The first of the things to do before a save.
pub const ENTER_VALUES: &str = "Enter all 4 axis line values first (2 dB and 2 Hz)";
/// A curve with fewer than 20 traced columns, or no curve with points.
pub const TRACE_FIRST: &str = "Trace a curve first";
/// The traced part is outside Save from and to.
pub const OUTSIDE_RANGE: &str =
    "Traced curve is outside the export frequency range. Adjust \u{201c}Save from (Hz)\u{201d}.";
/// A difference from a target with no target selected under "Target of the graph": 3 Save's gray line, and the
/// bubble of an add or a Save .txt.
pub const SELECT_TARGET: &str = "Choose a target under \u{201c}Target of the graph\u{201d} to add it to the curve";
/// The same, when the app has no target.
pub const NO_TARGETS: &str =
    "No targets available. Add one on Make an EQ via Find\u{2026} or Add\u{2026} next to Target.";
/// 3 Save's second note when the axis values are in but no curve has points.
pub const TRACE_TO_SAVE: &str = "Trace a curve to save it";
/// The add's note after a target added while other curves have points.
pub const ONLY_SELECTED: &str = " (Only the selected curve was added: targets hold one curve.)";
/// The longest name an add's or a save's note shows (then "…"), as the wait window's (picture_wait.NAME_MAX).
pub const NOTE_NAME_MAX: usize = 80;

/// One file to save: its name, its text, the curve's name, and its untraced parts over 40 px as (Hz, Hz).
#[derive(Clone, Debug, PartialEq)]
pub struct Output {
    pub file: String,
    pub text: String,
    pub label: String,
    pub gaps: Vec<(f64, f64)>,
}

/// A curve as a file's points: ([(Hz, dB)], the untraced parts over 40 px as (Hz, Hz)).
pub type Points = (Vec<(f64, f64)>, Vec<(f64, f64)>);

/// "The graph shows": the types of graph, in the list's order (also A to Z).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    Measurement,
    Difference,
    Target,
    TargetDifference,
}

impl Shows {
    pub const ALL: [Shows; 4] = [Shows::Measurement, Shows::Difference, Shows::Target, Shows::TargetDifference];

    /// The type's key in 1.7.17 (trace_window.SHOWS).
    pub fn key(self) -> &'static str {
        match self {
            Shows::Measurement => "measurement",
            Shows::Difference => "difference",
            Shows::Target => "target",
            Shows::TargetDifference => "target_difference",
        }
    }

    /// The type's words in the list.
    pub fn words(self) -> &'static str {
        match self {
            Shows::Measurement => "A measurement",
            Shows::Difference => "A measurement as the difference from a target",
            Shows::Target => "A target line",
            Shows::TargetDifference => "A target line as the difference from a target",
        }
    }

    /// The two types with "Target of the graph": the app adds that target to the curve.
    pub fn from_target(self) -> bool {
        matches!(self, Shows::Difference | Shows::TargetDifference)
    }

    /// The two types whose add button is Add as target.
    pub fn as_target(self) -> bool {
        matches!(self, Shows::Target | Shows::TargetDifference)
    }

    /// The add button's words.
    pub fn add_words(self) -> &'static str {
        if self.as_target() { "Add as target" } else { "Add as measurement" }
    }

    /// What to do first for a type with "Target of the graph" when no target is chosen there (`targets`: the app has
    /// a target to choose): the gray line's words, and the bubble of an add or a Save .txt. None: nothing.
    pub fn missing_target(self, chosen: bool, targets: bool) -> Option<&'static str> {
        (self.from_target() && !chosen).then_some(if targets { SELECT_TARGET } else { NO_TARGETS })
    }
}

/// The target of a graph that shows the difference from it, to add back to each point: its curve as Make an EQ's
/// preview gives it unsmoothed (480 values on the 1/48-octave grid from 20 Hz), read between grid points on a log
/// frequency scale (outside the grid, its end values).
#[derive(Clone, Debug, PartialEq)]
pub struct Compensation {
    name: String,
    log_f: Vec<f64>,
    vals: Vec<f64>,
}

impl Compensation {
    /// The target `name` (its file's name) with its 480 values; refused, with NumPy's words, when the values aren't
    /// one per grid point.
    pub fn new(name: &str, vals: Vec<f64>) -> Result<Compensation, String> {
        // (the grid as 1.7.17 makes it: each point the last times 2^(1/48), from 20 Hz to the first at 20 kHz or more;
        // 2^x by the C library's pow, as Python's, not worked out by the compiler)
        let step = two().powf(1.0 / 48.0);
        let mut f = vec![20.0f64];
        while f[f.len() - 1] < 20000.0 {
            f.push(f[f.len() - 1] * step);
        }
        if f.len() != vals.len() {
            return Err("fp and xp are not of the same length.".to_owned());
        }
        Ok(Compensation { name: name.to_owned(), log_f: f.iter().map(|x| x.ln()).collect(), vals })
    }

    /// The target's dB at frequency f.
    pub fn at(&self, f: f64) -> f64 {
        interp(f.ln(), &self.log_f, &self.vals)
    }

    /// The traced file's first line says so: " (the graph showed the difference from <target>: the app added this
    /// target)".
    pub fn note(&self) -> String {
        format!(" (the graph showed the difference from {}: the app added this target)", ntpath::splitext(&self.name).0)
    }
}

/// 2, hidden from the compiler: pow(2, x) then stays the C library's pow, as Python's 2 ** x (the compiler may make it
/// exp2, which can differ in the last bit).
fn two() -> f64 {
    std::hint::black_box(2.0)
}

/// NumPy's interp at one point x: the straight line between the two points of xp around it (xp rising), the end
/// values outside them, NaN at NaN.
pub fn interp(x: f64, xp: &[f64], fp: &[f64]) -> f64 {
    let n = xp.len().min(fp.len());
    if n == 0 {
        return f64::NAN;
    }
    // (one point: its value everywhere, also at NaN)
    if n == 1 {
        return fp[0];
    }
    if x.is_nan() {
        return x;
    }
    if x > xp[n - 1] {
        return fp[n - 1];
    }
    if x < xp[0] {
        return fp[0];
    }
    // (the last j with xp[j] <= x)
    let j = xp[..n].partition_point(|&p| p <= x) - 1;
    if j == n - 1 || xp[j] == x {
        return fp[j];
    }
    let slope = (fp[j + 1] - fp[j]) / (xp[j + 1] - xp[j]);
    let mut res = slope * (x - xp[j]) + fp[j];
    if res.is_nan() {
        res = slope * (x - xp[j + 1]) + fp[j + 1];
        if res.is_nan() && fp[j] == fp[j + 1] {
            res = fp[j];
        }
    }
    res
}

/// A number with `places` decimals as Python's "%.3f" writes it ("nan", "inf" and "-inf" in its words).
pub fn fixed(x: f64, places: usize) -> String {
    if x.is_nan() {
        "nan".to_owned()
    } else if x.is_infinite() {
        if x > 0.0 { "inf" } else { "-inf" }.to_owned()
    } else {
        format!("{x:.places$}")
    }
}

/// A name for a file: <>:"/\|?* made "_", white space around it left out.
fn safe(s: &str) -> String {
    let swapped: String = s.chars().map(|c| if "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    words::strip(&swapped).to_owned()
}

/// A name as an add's or a save's note shows it: NOTE_NAME_MAX characters at most, then "…" (picture_wait.short_words;
/// the window also cuts a word wider than the note, by its font).
pub fn short_words(text: &str) -> String {
    if words::char_len(text) <= NOTE_NAME_MAX {
        text.to_owned()
    } else {
        format!("{}\u{2026}", words::cut(text, NOTE_NAME_MAX).trim_end_matches(words::is_space))
    }
}

/// The message after a save with untraced parts over 40 px: each range, "gap" for one and "gaps" for more ("": every
/// part is traced).
pub fn gaps_text(outs: &[Output]) -> String {
    let g: Vec<&(f64, f64)> = outs.iter().flat_map(|o| &o.gaps).collect();
    if g.is_empty() {
        return String::new();
    }
    let many = g.len() > 1;
    let ranges: Vec<String> = g.iter().map(|(a, b)| format!("{}\u{2013}{}", fmt_hz(*a), fmt_hz(*b))).collect();
    format!(
        "Saved a straight line across untraced gap{} at {}. Trace or draw across {} for an accurate curve.",
        if many { "s" } else { "" },
        ranges.join(", "),
        if many { "those gaps" } else { "that gap" }
    )
}

/// The note after an add (`target`: Add as target or Add the target line as target; `names`: the files' names as
/// the app added them): "Added measurement “X”.", "Added 2-curve measurement “X L”, “X R”." or "Added target “X”.",
/// then what to do next. `only_selected`: Add as target while more curves have points.
pub fn added_words(target: bool, names: &[String], only_selected: bool) -> String {
    let what = if target {
        "target".to_owned()
    } else if names.len() > 1 {
        format!("{}-curve measurement", names.len())
    } else {
        "measurement".to_owned()
    };
    let shown: Vec<String> = names.iter().map(|n| short_words(ntpath::splitext(n).0)).collect();
    format!(
        "Added {what} \u{201c}{}\u{201d}. Close this window to view it on the graph, or keep tracing.{}",
        shown.join("\u{201d}, \u{201c}"),
        if only_selected { ONLY_SELECTED } else { "" }
    )
}

/// The note after a Save .txt: "Saved <files>" (each file's name, without its folder).
pub fn saved_words(paths: &[String]) -> String {
    let names: Vec<String> = paths.iter().map(|p| short_words(ntpath::basename(p))).collect();
    format!("Saved {}", names.join(", "))
}

/// The box titled "Trace" when a file of Save .txt can't be written (`error`: the system's words; an end period of
/// them goes).
pub fn cant_save_words(path: &str, error: &str) -> String {
    format!("Couldn't save {}: {}. Try another folder.", ntpath::basename(path), error.trim_end_matches('.'))
}

/// The question titled "Save .txt" when files of these names are in the folder chosen.
pub fn replace_question(names: &[String]) -> String {
    format!("These files already exist in this folder:\n\n{}\n\nReplace them?", names.join("\n"))
}

/// The part of a traced file's first line that names the website and the entry's link of a picture from a website
/// ("": no link). The entry's words are one line each already (the wait cleaned them). A link with no site says
/// "None" there, as 1.7.17 wrote it (no list's entry has a link and no site).
pub fn source_note(site: Option<&str>, link: Option<&str>) -> String {
    match link.filter(|l| !l.is_empty()) {
        Some(link) => format!(" (an image from {}: {link})", site.unwrap_or("None")),
        None => String::new(),
    }
}

/// The words for a curve with too few points to save.
fn too_few(n: usize) -> String {
    format!("Only {n} points ({MIN_POINTS} min). Trace more of the curve or increase points per octave.")
}

impl Tracer {
    /// A curve's points for its file, within Save from and to (comp: a target's dB to add at each frequency), and its
    /// untraced parts over 40 px; or the words of what to do first.
    pub fn points(&self, ys: &[f64], comp: Option<&Compensation>) -> Result<Points, String> {
        let k = self.calib().ok_or_else(|| ENTER_VALUES.to_owned())?;
        let valid: Vec<usize> = (0..ys.len()).filter(|&i| ys[i].is_finite()).collect();
        if valid.len() < 20 {
            return Err(TRACE_FIRST.to_owned());
        }
        let ppo = self.v.ppo as f64;
        let (fa, fb) = (k.hz_at(valid[0] as f64), k.hz_at(valid[valid.len() - 1] as f64));
        // (a box of 0 counts as empty, as 1.7.17's `or`)
        let fmin = num(&self.v.fmin).filter(|&f| f != 0.0).unwrap_or(20.0);
        let fmax = num(&self.v.fmax).filter(|&f| f != 0.0).unwrap_or(20000.0);
        let lo = py_max(fmin, py_min(fa, fb));
        let hi = py_min(fmax, py_max(fa, fb));
        // (a NaN of either says so too)
        if hi.partial_cmp(&lo) != Some(std::cmp::Ordering::Greater) {
            return Err(OUTSIDE_RANGE.to_owned());
        }
        // (none at 0 or fewer: 0 made the first frequency NaN, and a negative number never ended the loop below. The
        // box offers 12, 24, 48 or 96, and trace_set refuses any other)
        if self.v.ppo <= 0 {
            return Err(too_few(0));
        }
        let vx: Vec<f64> = valid.iter().map(|&i| i as f64).collect();
        let vy: Vec<f64> = valid.iter().map(|&i| ys[i]).collect();
        let mut out = Vec::new();
        let mut n = (ppo * (lo / 1000.0).log2() - 1e-9).ceil();
        loop {
            let f = 1000.0 * two().powf(n / ppo);
            if f > hi * (1.0 + 1e-9) {
                break;
            }
            let y = interp(k.x_at(f), &vx, &vy);
            // (+ 0.0 also with no target to add: no "-0.000" in the file)
            out.push((f, k.db_at(y) + comp.map_or(0.0, |c| c.at(f))));
            n += 1.0;
        }
        if out.len() < MIN_POINTS {
            return Err(too_few(out.len()));
        }
        // (the drawing shows a break there; the file can only bridge it with a straight line)
        let mut gaps = Vec::new();
        for w in valid.windows(2) {
            if w[1] - w[0] > GAP_PX {
                let (f1, f2) = (k.hz_at(w[0] as f64), k.hz_at(w[1] as f64));
                if py_max(f1, f2) > lo && py_min(f1, f2) < hi {
                    gaps.push((py_min(f1, f2), py_max(f1, f2)));
                }
            }
        }
        Ok((out, gaps))
    }

    /// A curve file's text: "* Traced from <name> with AutoEQ Studio<note>", then "<Hz>\t<dB>" per point (Hz with 3
    /// decimals under 100 Hz, else 2; dB with 3), a line end after each line.
    pub fn file_text(&self, pts: &[(f64, f64)], note: &str) -> String {
        let mut text = format!("* Traced from {} with AutoEQ Studio{note}\n", self.src_name);
        let lines: Vec<String> =
            pts.iter().map(|&(f, v)| format!("{}\t{}", fixed(f, if f < 100.0 { 3 } else { 2 }), fixed(v, 3))).collect();
        text.push_str(&lines.join("\n"));
        text.push('\n');
        text
    }

    /// The files to save: every curve with points (not the target line that the automatic read marked) as "<name>
    /// <label>.txt", or "<name>.txt" for one; only_current: the selected curve alone (Add as target, a target line
    /// alone). name: in place of the Name box's (empty: the picture's name, else "Traced graph"). comp: the graph's
    /// target to add back; note: the end of each file's first line. Err: the words of what to do first; for one of
    /// several curves, its name and "(or remove it on 2 Trace)".
    pub fn outputs(
        &self,
        only_current: bool,
        comp: Option<&Compensation>,
        note: &str,
        name: Option<&str>,
    ) -> Result<Vec<Output>, String> {
        self.outputs_of(&self.listed(only_current), comp, note, name)
    }

    fn listed(&self, only_current: bool) -> Vec<&Curve> {
        if only_current {
            self.curves.get(self.cur).into_iter().collect()
        } else {
            self.curves.iter().filter(|c| c.has_data() && !c.target).collect()
        }
    }

    fn outputs_of(
        &self,
        list: &[&Curve],
        comp: Option<&Compensation>,
        note: &str,
        name: Option<&str>,
    ) -> Result<Vec<Output>, String> {
        let given = name.unwrap_or(&self.v.name);
        let name = safe(if given.is_empty() { &self.src_name } else { given });
        let name = if name.is_empty() { NO_NAME.to_owned() } else { name };
        if !list.iter().any(|c| c.has_data()) {
            return Err(TRACE_FIRST.to_owned());
        }
        let mut outs = Vec::new();
        for (i, c) in list.iter().enumerate() {
            let label = if c.label.is_empty() { (i + 1).to_string() } else { c.label.clone() };
            let (pts, gaps) = self.points(&c.ys, comp).map_err(|e| {
                if list.len() == 1 {
                    e
                } else {
                    // (which of several curves: a stray bit on a third one stopped L and R; the error's end period
                    // goes before the bracket)
                    format!("Curve \u{201c}{label}\u{201d}: {} (or remove it on 2{NBSP}Trace)", e.trim_end_matches('.'))
                }
            })?;
            let file = if list.len() > 1 {
                let l = safe(&c.label);
                format!("{name} {}.txt", if l.is_empty() { (i + 1).to_string() } else { l })
            } else {
                format!("{name}.txt")
            };
            outs.push(Output { file, text: self.file_text(&pts, note), label: c.label.clone(), gaps });
        }
        // (each curve its own file name: the same name twice was saved as another device)
        let mut seen: Vec<String> = Vec::new();
        for o in &outs {
            let key = words::lower(&o.file);
            if seen.contains(&key) {
                return Err(format!(
                    "Duplicate curve name \u{201c}{}\u{201d}. Give each curve a unique name (e.g. L, R).",
                    o.label
                ));
            }
            seen.push(key);
        }
        Ok(outs)
    }

    /// No measurement curve has points (only the automatic read's target line, or nothing): Add as measurement and
    /// Save .txt then save the selected curve alone.
    pub fn target_line_alone(&self) -> bool {
        !self.curves.iter().any(|c| c.has_data() && !c.target)
    }

    /// The files of an add (Add as measurement, or Add as target: the selected curve alone) or of Save .txt (`target`
    /// false), with the graph's target and the website's words in each file's first line.
    pub fn save_outputs(
        &self,
        target: bool,
        comp: Option<&Compensation>,
        source_note: &str,
    ) -> Result<Vec<Output>, String> {
        let note = format!("{}{source_note}", comp.map(Compensation::note).unwrap_or_default());
        self.outputs_of(&self.curves_to_save(target), comp, &note, None)
    }

    /// The curves of `save_outputs`' files.
    pub fn curves_to_save(&self, target: bool) -> Vec<&Curve> {
        self.listed(target || self.target_line_alone())
    }

    /// The target line that the automatic read marked, with points: Add the target line as target's curve.
    pub fn target_line(&self) -> Option<&Curve> {
        self.curves.iter().find(|c| c.target && c.has_data())
    }

    /// Add the target line as target: the curve that the automatic read marked as the target line, as one file named
    /// `name` (white space around it left out). None: nothing to add (no such curve with points, or no name).
    pub fn target_line_outputs(
        &self,
        name: &str,
        comp: Option<&Compensation>,
        source_note: &str,
    ) -> Option<Result<Vec<Output>, String>> {
        let line = self.target_line()?;
        let name = Some(words::strip(name)).filter(|n| !n.is_empty())?;
        let note = format!("{}{source_note}", comp.map(Compensation::note).unwrap_or_default());
        Some(self.outputs_of(&[line], comp, &note, Some(name)))
    }

    /// The name that Add the target line as target suggests.
    pub fn target_line_name(&self) -> String {
        format!("Target from {}", self.src_name)
    }

    /// Whether "Add the target line as target" shows: a marked target line and a measurement curve both have points.
    pub fn has_target_line_to_add(&self) -> bool {
        self.has_image()
            && self.curves.iter().any(|c| c.target && c.has_data())
            && self.curves.iter().any(|c| !c.target && c.has_data())
    }

    /// 3 Save's second note, what is needed first: "" with no picture; the axis values; a curve to trace; None when
    /// nothing is needed (the note then says what the app did last, or the automatic read's words).
    pub fn save_need(&self) -> Option<String> {
        if !self.has_image() {
            Some(String::new())
        } else if self.calib().is_none() {
            // (an impossible guess leaves the Hz boxes empty)
            let empty = |a: &str, b: &str| words::strip(a).is_empty() || words::strip(b).is_empty();
            let (no_db, no_hz) = (empty(&self.v.d1, &self.v.d2), empty(&self.v.f1, &self.v.f2));
            Some(if no_db && no_hz {
                format!("To save, enter the red dB and blue Hz line values on 1{NBSP}Axes")
            } else if no_hz {
                format!("To save, enter the blue Hz line values on 1{NBSP}Axes")
            } else {
                format!("To save, enter the red dB line values on 1{NBSP}Axes and check the blue Hz values")
            })
        } else if !self.curves.iter().any(Curve::has_data) {
            Some(TRACE_TO_SAVE.to_owned())
        } else {
            None
        }
    }

    /// 3 Save's note when the user changed the automatic read's target line (it lost its mark, and Add as
    /// measurement would save it with the others).
    pub fn edited_line_words(&self) -> Option<String> {
        let c = self.curves.iter().find(|c| c.website_line && !c.target && c.has_data())?;
        Some(format!(
            "Edited curve \u{201c}{}\u{201d} will be included in Add as measurement. To save it as a target instead, select it, choose \u{201c}A target line\u{201d} under \u{201c}The graph shows\u{201d}, and click Add as target. To exclude it, click \u{2715} on 2{NBSP}Trace.",
            c.label
        ))
    }

    /// 3 Save's gray line, what the add does for the type of graph: Add as measurement saves each measurement curve
    /// (more than one: one device); Add as target saves one curve, the selected one. A difference from a target with
    /// no target chosen (`chosen`): what to do first (`targets`: the app has a target to choose).
    pub fn what_words(&self, shows: Shows, chosen: bool, targets: bool) -> String {
        if let Some(first) = shows.missing_target(chosen, targets) {
            return first.to_owned();
        }
        if shows.as_target() {
            let one = self.curves.iter().filter(|c| c.has_data()).count() <= 1;
            return match (shows, one) {
                (Shows::TargetDifference, true) => {
                    "Adds the graph's target to the curve and saves the result as a new target".to_owned()
                }
                (Shows::TargetDifference, false) => format!(
                    "Adds the graph's target to the curve selected in 2{NBSP}Trace and saves it as a new target"
                ),
                (_, true) => "Saves the curve as a target without altering it".to_owned(),
                (_, false) => format!("Saves only the curve selected in 2{NBSP}Trace as a target, without altering it"),
            };
        }
        let many = self.curves.iter().filter(|c| c.has_data() && !c.target).count() > 1;
        match (shows, many) {
            (Shows::Difference, true) => "Adds the selected target to each curve and saves them as one measurement",
            (Shows::Difference, false) => "Adds the selected target to the curve and saves it as a measurement",
            (_, true) => "Saves all curves as one measurement without altering them",
            (_, false) => "Saves the curve as a measurement without altering it",
        }
        .to_owned()
    }

    /// Whether the note after Add as target says that only the selected curve was added (more curves have points).
    pub fn only_selected_added(&self) -> bool {
        self.curves.iter().filter(|c| c.has_data()).count() > 1
    }
}
