//! The tracer's values and its automatic settings (trace_core.Tracer's `v` and `ta`, fit_settings and the marks;
//! trace_window's value boxes): Color tolerance from the picture's colour noise (10 more for a JPEG), Points per
//! octave from its pixels per octave, Save from and to from its axis, Dashed or dotted line off until a trace needs
//! it. These are the picture's "default" values; a value the user sets is "custom" (theirs) until set back to the
//! default (compared as text) or handed back with Revert to defaults or its tag.

use std::collections::BTreeSet;

use base::words;
use eqset::forms::Limits;
use eqset::py::{float_of, fmt_g};
use eqset::settings::UI_LIMITS;

use crate::core_axes::{Tracer, fmt_hz, js_round, py_max, py_min};

/// The values of the boxes (trace_core's `v`). The axis values, Save from and to are the boxes' texts as typed (a
/// number written as Python writes it when the app sets it).
#[derive(Clone, Debug, PartialEq)]
pub struct Values {
    /// The top and bottom red lines' dB.
    pub d1: String,
    pub d2: String,
    /// The left and right blue lines' Hz.
    pub f1: String,
    pub f2: String,
    /// Color tolerance, 8 to 128.
    pub tol: i64,
    /// Points per octave: 12, 24, 48 or 96.
    pub ppo: i64,
    /// Save from and to (Hz).
    pub fmin: String,
    pub fmax: String,
    /// Dashed or dotted line.
    pub dashed: bool,
    /// Align with grid lines.
    pub snap: bool,
    /// Follow all grid lines.
    pub every: bool,
    /// Name (3 Save).
    pub name: String,
}

impl Default for Values {
    fn default() -> Self {
        Values {
            d1: String::new(),
            d2: String::new(),
            f1: String::new(),
            f2: String::new(),
            tol: 64,
            ppo: 48,
            fmin: "20".to_owned(),
            fmax: "20000".to_owned(),
            dashed: false,
            snap: true,
            every: true,
            name: String::new(),
        }
    }
}

impl Values {
    /// A picture taken from another tracer (Tracer::take): its name, axis values and "every" come with it; the user's
    /// own selections stay (tol, ppo, fmin, fmax, dashed, snap).
    pub(crate) fn take_from(&mut self, other: Values) {
        let Values { d1, d2, f1, f2, tol: _, ppo: _, fmin: _, fmax: _, dashed: _, snap: _, every, name } = other;
        (self.d1, self.d2, self.f1, self.f2, self.every, self.name) = (d1, d2, f1, f2, every, name);
    }
}

/// A setting the automatic settings give a value (its tag in the window says "default" or "custom ↺").
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Setting {
    Tol,
    Ppo,
    Fmin,
    Fmax,
    Dashed,
}

impl Setting {
    /// The setting's name in the window (trace_core.NAMES).
    pub fn name(self) -> &'static str {
        match self {
            Setting::Tol => "Color tolerance",
            Setting::Ppo => "Points per octave",
            Setting::Fmin => "Save from",
            Setting::Fmax => "Save to",
            Setting::Dashed => "Dashed or dotted line",
        }
    }
}

/// The automatic settings' own value for each setting (`ta["auto"]`), also for one that is the user's now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AutoValues {
    pub tol: Option<i64>,
    pub ppo: Option<i64>,
    pub fmin: Option<i64>,
    pub fmax: Option<i64>,
}

/// How each default was set, for its tag's tooltip (`ta["notes"]`): "Color tolerance 64: matches pixels within this
/// color distance (clean colors)" and the like. Save to has none (Save from's tells the range).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes {
    pub tol: Option<String>,
    pub ppo: Option<String>,
    pub fmin: Option<String>,
    pub fmax: Option<String>,
    pub dashed: Option<String>,
}

impl Notes {
    /// The tooltip of a setting's "default" tag: how the app set it (Save to: Save from's note).
    pub fn of(&self, k: Setting) -> Option<&str> {
        match k {
            Setting::Tol => self.tol.as_deref(),
            Setting::Ppo => self.ppo.as_deref(),
            Setting::Fmin => self.fmin.as_deref(),
            Setting::Fmax => self.fmax.as_deref().or(self.fmin.as_deref()),
            Setting::Dashed => self.dashed.as_deref(),
        }
    }
}

/// The automatic settings (trace_core's `ta`).
#[derive(Clone, Debug, PartialEq)]
pub struct Auto {
    /// On (no control turns them off: the code and the tests can).
    pub enabled: bool,
    /// The settings that are the user's.
    pub manual: BTreeSet<Setting>,
    pub notes: Notes,
    pub auto: AutoValues,
    /// The picture's colour noise: the average distance of background pixels from the background colour.
    pub noise: f64,
    pub jpeg: bool,
    /// The graph's pixels per octave.
    pub px_oct: f64,
    /// A trace needed "Dashed or dotted line" (its default is then on).
    pub dashed_found: bool,
}

impl Default for Auto {
    fn default() -> Self {
        Auto {
            enabled: true,
            manual: BTreeSet::new(),
            notes: Notes::default(),
            auto: AutoValues::default(),
            noise: 0.0,
            jpeg: false,
            px_oct: 0.0,
            dashed_found: false,
        }
    }
}

impl Auto {
    /// A picture taken from another tracer: what describes the picture comes with it; "enabled" stays; the user's
    /// marks are set back by the caller.
    pub(crate) fn take_from(&mut self, other: Auto) {
        let Auto { enabled: _, manual: _, notes, auto, noise, jpeg, px_oct, dashed_found } = other;
        (self.notes, self.auto, self.noise, self.jpeg, self.px_oct, self.dashed_found) =
            (notes, auto, noise, jpeg, px_oct, dashed_found);
    }
}

/// One of the six value boxes: Top, Bottom (red lines, dB), Left, Right (blue lines, Hz), Save from and to (Hz).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueBox {
    D1,
    D2,
    F1,
    F2,
    Fmin,
    Fmax,
}

impl ValueBox {
    /// The box's limits in eqset's table (UI_LIMITS, the page's limits too): -194 to 194 dB, 1 to 96000 Hz, 20 to
    /// 20000 Hz.
    pub fn limit(self) -> &'static str {
        match self {
            ValueBox::D1 | ValueBox::D2 => "trace.db",
            ValueBox::F1 | ValueBox::F2 => "trace.hz",
            ValueBox::Fmin | ValueBox::Fmax => "trace.save",
        }
    }

    /// The box's limits in words: "-194 to 194 dB".
    pub fn allowed(self) -> String {
        limits().text(self.limit())
    }
}

/// Whether f is a frequency that the blue lines' boxes take.
pub(crate) fn hz_allowed(f: f64) -> bool {
    let limit = *limits().of(ValueBox::F1.limit()).expect("the tracer's limits are in UI_LIMITS");
    let (min, max) = (limit.min.value().as_f64(), limit.max.value().as_f64());
    min.is_none_or(|m| f >= m) && max.is_none_or(|m| f <= m)
}

fn limits() -> Limits<'static> {
    Limits { table: UI_LIMITS, pairs: &[] }
}

/// What a value box does as it is typed in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Typed {
    /// The value is used (an empty box too).
    Used,
    /// The box is marked bad, these words its tooltip; the value is not used ("Enter a number", "Allowed: -194 to
    /// 194 dB").
    Bad(String),
}

/// What leaving a value box with a value past its limit does: the box shows the limit, which is used, and the status
/// line says "Adjusted to 194 (allowed: -194 to 194 dB)".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adjusted {
    pub shown: String,
    pub said: String,
}

/// A value box's text as a number, as trace_window reads it: a comma or a point, white space around it ignored; None
/// for no number. (1.7.17 took "nan" as a value, and leaving the box said "Adjusted to nan": here it is no number.)
fn box_number(text: &str) -> Option<f64> {
    float_of(&words::strip(text).replace(',', ".")).filter(|x| !x.is_nan())
}

impl Tracer {
    pub fn is_your_value(&self, k: Setting) -> bool {
        self.ta.manual.contains(&k)
    }

    /// The automatic settings' value for a setting, and how it was set: the setting takes it unless it is the user's.
    pub fn set_auto_value(&mut self, k: Setting, value: i64, why: Option<String>) {
        let (ta, v) = (&mut self.ta, &mut self.v);
        match k {
            Setting::Tol => (ta.notes.tol, ta.auto.tol) = (why, Some(value)),
            Setting::Ppo => (ta.notes.ppo, ta.auto.ppo) = (why, Some(value)),
            Setting::Fmin => (ta.notes.fmin, ta.auto.fmin) = (why, Some(value)),
            Setting::Fmax => (ta.notes.fmax, ta.auto.fmax) = (why, Some(value)),
            Setting::Dashed => return,
        }
        if self.ta.enabled && !self.ta.manual.contains(&k) {
            match k {
                Setting::Tol => v.tol = value,
                Setting::Ppo => v.ppo = value,
                Setting::Fmin => v.fmin = value.to_string(),
                Setting::Fmax => v.fmax = value.to_string(),
                Setting::Dashed => {}
            }
        }
    }

    /// The average distance of background pixels from the background colour, over every pixel (or a grid of them,
    /// about 60,000, on a large picture) nearer to it than INK.
    pub fn colour_noise(&self) -> f64 {
        let Some(dbg) = &self.dbg else { return 0.0 };
        let (w, h) = (self.width, self.height);
        let step = ((w * h) as f64 / 60_000.0).sqrt().max(1.0) as usize;
        let ink2 = crate::core_axes::INK * crate::core_axes::INK;
        let near: Vec<f64> = (0..h)
            .step_by(step)
            .flat_map(|y| (0..w).step_by(step).map(move |x| dbg[y * w + x]))
            .filter(|&d| d < ink2)
            .map(|d| f64::from(d).sqrt())
            .collect();
        if near.is_empty() { 0.0 } else { crate::core_axes::np_sum(&near) / near.len() as f64 }
    }

    /// The default values of this picture: Color tolerance from its colour noise, Points per octave from its pixels
    /// per octave and Save from and to from its axis (these two with all four axis values only).
    pub fn fit_settings(&mut self) {
        if !self.has_image() {
            return;
        }
        let (noise, jpeg) = (self.ta.noise, self.ta.jpeg);
        let tol = 40f64.max(110f64.min(js_round((45.0 + 3.0 * noise + if jpeg { 10.0 } else { 0.0 }) / 5.0) * 5.0));
        let how = if noise < 3.0 {
            "clean colors".to_owned()
        } else {
            format!("color noise, avg {noise:.1}{}", if jpeg { ", JPEG" } else { "" })
        };
        let tol = tol as i64;
        self.set_auto_value(
            Setting::Tol,
            tol,
            Some(format!("Color tolerance {tol}: matches pixels within this color distance ({how})")),
        );
        let Some(k) = self.calib() else { return };
        self.ta.px_oct = (k.x_at(2000.0) - k.x_at(1000.0)).abs();
        let po = self.ta.px_oct;
        let ppo = if po >= 48.0 {
            48
        } else if po >= 24.0 {
            24
        } else {
            12
        };
        self.set_auto_value(
            Setting::Ppo,
            ppo,
            Some(format!(
                "{ppo} pts/octave: graph is {:.0} px/octave{}",
                js_round(po),
                if ppo == 48 { " (sufficient detail)" } else { "; more points add no detail" }
            )),
        );
        let frame = self.frame.expect("a picture has its frame");
        let (fa, fb) = (k.hz_at(frame.x0 as f64), k.hz_at(frame.x1 as f64));
        let (lo, hi) = (py_min(fa, fb), py_max(fa, fb));
        // (a frame drawn a hair inside 20 Hz or 20 kHz still means the whole range)
        let fmin = if lo < 21.5 { 20.0 } else { js_round(py_min(lo, 19000.0)) };
        let fmax = if hi > 18500.0 { 20000.0 } else { js_round(py_max(hi, fmin + 100.0)) };
        // (the note from the range itself: a frame from 20.5 Hz to 19 kHz saves 20 Hz to 20 kHz)
        let range =
            if (fmin, fmax) == (20.0, 20000.0) { "audible range (covered by graph)" } else { "visible graph range" };
        self.set_auto_value(
            Setting::Fmin,
            fmin as i64,
            Some(format!("Save {}\u{2013}{}: {range}", fmt_hz(fmin), fmt_hz(fmax))),
        );
        self.set_auto_value(Setting::Fmax, fmax as i64, None);
    }

    /// A setting the user changed: theirs. Set back to the value the automatic settings give it (compared as text),
    /// it is default again (as Make an EQ's settings).
    pub fn mark_your_value(&mut self, k: Setting) {
        if !self.ta.enabled {
            return;
        }
        let (v, auto) = (&self.v, &self.ta.auto);
        let same = match k {
            Setting::Dashed => v.dashed == self.ta.dashed_found,
            Setting::Tol => auto.tol == Some(v.tol),
            Setting::Ppo => auto.ppo == Some(v.ppo),
            Setting::Fmin => auto.fmin.is_some_and(|a| words::strip(&v.fmin) == a.to_string()),
            Setting::Fmax => auto.fmax.is_some_and(|a| words::strip(&v.fmax) == a.to_string()),
        };
        if same {
            self.ta.manual.remove(&k);
        } else {
            self.ta.manual.insert(k);
        }
    }

    /// A setting handed back (Revert to defaults: all of them): the automatic settings' value again.
    pub fn make_auto(&mut self, k: Option<Setting>) {
        match k {
            Some(k) => {
                self.ta.manual.remove(&k);
            }
            None => self.ta.manual.clear(),
        }
        if k.is_none_or(|k| k == Setting::Dashed) && self.ta.enabled {
            self.v.dashed = self.ta.dashed_found;
        }
        self.fit_settings();
    }

    /// A value box typed in (trace_window.value_typed): an empty box empties the value; a number within the box's
    /// limits is used as it was typed (a comma read as a point); else the box is marked bad with its words and the
    /// value isn't used. A typed axis value is the user's (a label read doesn't write over it) and the default values
    /// follow it; Save from and to are the user's values (custom) unless typed back to the default.
    pub fn typed(&mut self, key: ValueBox, text: &str) -> Typed {
        let text = words::strip(text).replace(',', ".");
        if !text.is_empty() {
            let Some(x) = box_number(&text) else { return Typed::Bad("Enter a number".to_owned()) };
            let lim = limits();
            let limit = lim.of(key.limit()).expect("the tracer's limits are in UI_LIMITS");
            let (min, max) =
                (limit.min.value().as_f64().unwrap_or(f64::MIN), limit.max.value().as_f64().unwrap_or(f64::MAX));
            if x < min || x > max {
                return Typed::Bad(format!("Allowed: {}", lim.text(key.limit())));
            }
        }
        let v = &mut self.v;
        match key {
            ValueBox::D1 => v.d1 = text,
            ValueBox::D2 => v.d2 = text,
            ValueBox::F1 => v.f1 = text,
            ValueBox::F2 => v.f2 = text,
            ValueBox::Fmin => v.fmin = text,
            ValueBox::Fmax => v.fmax = text,
        }
        match key {
            ValueBox::D1 | ValueBox::D2 => {
                self.typed.d = true;
                self.fit_settings();
            }
            ValueBox::F1 | ValueBox::F2 => {
                self.typed.f = true;
                self.fit_settings();
            }
            ValueBox::Fmin => self.mark_your_value(Setting::Fmin),
            ValueBox::Fmax => self.mark_your_value(Setting::Fmax),
        }
        Typed::Used
    }

    /// Leaving a value box (trace_window.value_left): a number past its limit moves to the limit, which is used and
    /// said; anything else stays as it is (None).
    pub fn left(&mut self, key: ValueBox, text: &str) -> Option<Adjusted> {
        let x = box_number(text)?;
        let limit = *limits().of(key.limit()).expect("the tracer's limits are in UI_LIMITS");
        let (min, max) = (limit.min.value().as_f64()?, limit.max.value().as_f64()?);
        let y = py_min(py_max(x, min), max);
        if y == x {
            return None;
        }
        let shown = fmt_g(y);
        self.typed(key, &shown);
        Some(Adjusted { said: format!("Adjusted to {shown} (allowed: {})", key.allowed()), shown })
    }
}
