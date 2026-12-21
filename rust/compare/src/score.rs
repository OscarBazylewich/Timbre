//! A measurement's score, 0 to 100, with its reasons (compare.py's score): rig 40, agreement with the others on that
//! rig 25, bass (a poor seal loses bass) 15, files averaged 10, data 10. The rig counts by how much error is left
//! after converting the target for it, above the usual spread between units and seatings on one rig.

use rigs::{Expected, How, rig_name};
use serde::Serialize;
use ts_rs::TS;

/// One reason under a measurement: its mark ("+" good, "·" neutral, "−" bad) and its words.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "CmpReason")]
pub struct Reason {
    pub sign: String,
    pub words: String,
}

/// The mark of a good reason.
pub const GOOD: &str = "+";
/// The mark of a reason that neither helps nor hurts.
pub const NEUTRAL: &str = "\u{b7}";
/// The mark of a bad reason (a minus sign, not a hyphen).
pub const BAD: &str = "\u{2212}";

fn reason(sign: &str, words: String) -> Reason {
    Reason { sign: sign.to_owned(), words }
}

/// What a measurement's score is worked out from.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts<'a> {
    pub rig: Option<&'a str>,
    /// Its rig stated by its source (or worked out with high confidence), not a guess.
    pub sure: bool,
    /// Its database's short name, or where your files are.
    pub source: &'a str,
    /// How close it can get to the target's rig (None when the target's rig isn't known).
    pub conv: Option<Expected>,
    /// How far it is from the median of the others on its rig, 20 Hz to 8 kHz (dB); None when it is alone there or
    /// its rig isn't known.
    pub dev: Option<f64>,
    /// The other measurements on its rig.
    pub peers: usize,
    /// Its bass (20 to 150 Hz) against the others' on its rig (dB; below 0 is lower).
    pub bass: Option<f64>,
    pub n_files: usize,
    /// Its lowest and highest frequency, and the fewest points of its files.
    pub fmin: f64,
    pub fmax: f64,
    pub points: u64,
    /// The channels its files name ("L", "R", "LR", or "").
    pub channels: &'a str,
}

/// Python's max(a, b): b only when it is greater (so a NaN b gives a).
fn py_max(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

/// Python's min(a, b): b only when it is smaller (so a NaN b gives a).
fn py_min(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

/// A rig's name for the words: one of the four rigs' names, else its key as it is.
pub(crate) fn name_of(key: &str) -> &str {
    rig_name(key).unwrap_or(key)
}

/// The score (one decimal) and the reasons of a measurement for a target of rig `target_rig` (None: not known).
pub fn score(c: &Facts<'_>, target_rig: Option<&str>) -> (f64, Vec<Reason>) {
    let mut r = Vec::new();
    let mut pts = 0.0;
    let converted = c.conv.filter(|x| matches!(x.how, How::Own | How::Rigs));
    match (target_rig, converted) {
        (None, _) => {
            pts += 20.0;
            r.push(reason(NEUTRAL, "Target rig unknown: rigs not compared".to_owned()));
        }
        (Some(target), Some(x)) => {
            // (converted for the target's rig: full points when that leaves no more than the usual spread between units
            // on one rig, none when the rig still adds 4 dB; a little under a measurement on the target's own rig)
            let p = py_min(38.0, 40.0 * py_max(0.0, 1.0 - x.rig_part.unwrap_or(f64::NAN) / 4.0));
            pts += p;
            let with = if x.how == How::Own {
                c.source.to_owned()
            } else {
                format!("rig average, {} models", x.models.unwrap_or(0))
            };
            let head = if c.rig == Some(target) {
                "Same rig as target, with a slight source offset.".to_owned()
            } else {
                format!("Measured on {}.", c.rig.map_or("an unknown rig", name_of))
            };
            // (Rig change off: the target is not changed, so no "adjusted via" and no error of the change; the owner's
            // words, 2026-11-25)
            let done = if x.enabled == Some(true) {
                format!("Target adjusted via {with} (~{:.1} dB error, 1\u{2013}10 kHz).", x.error.unwrap_or(f64::NAN))
            } else {
                "Target not adjusted (rig change off).".to_owned()
            };
            let sign = if p >= 30.0 {
                GOOD
            } else if p >= 15.0 {
                NEUTRAL
            } else {
                BAD
            };
            r.push(reason(sign, format!("{head} {done}")));
        }
        (Some(target), None) if c.rig == Some(target) => {
            pts += 40.0;
            let typical = if c.sure { "" } else { ", typical for source" };
            r.push(reason(GOOD, format!("Matches target rig ({}){typical}", name_of(target))));
        }
        (Some(_), None) if c.rig.is_none() => {
            pts += 12.0;
            r.push(reason(NEUTRAL, "Unknown rig".to_owned()));
        }
        (Some(target), None) => {
            let rig = c.rig.unwrap_or_default();
            r.push(reason(
                BAD,
                format!("Rig mismatch ({} vs. {}): no compensation data", name_of(rig), name_of(target)),
            ));
        }
    }
    match c.dev {
        None => {
            pts += 12.5;
            if c.rig.is_some() {
                r.push(reason(NEUTRAL, "Only measurement on this rig".to_owned()));
            }
        }
        Some(dev) => {
            pts += 25.0 * py_max(0.0, 1.0 - dev / 3.0);
            let word = if dev < 1.0 {
                "Matches"
            } else if dev < 2.0 {
                "Roughly matches"
            } else {
                "Differs from"
            };
            // ("the other measurement" for one, "the other {n}" for more: the owner, 2026-11-25)
            let other = if c.peers == 1 { "measurement".to_owned() } else { c.peers.to_string() };
            let sign = if dev < 1.5 { GOOD } else { BAD };
            r.push(reason(sign, format!("{word} the other {other} on this rig ({dev:.1} dB difference)")));
        }
    }
    // (full bass and an average of 4 or more files still score, with no line of their own: the line under the name
    // gives the number of files. The text survey, 2026-11-24)
    match c.bass {
        None => pts += 10.0,
        Some(bass) => {
            pts += 15.0 * py_max(0.0, 1.0 - py_max(0.0, -bass - 0.5) / 4.0);
            if bass < -1.5 {
                r.push(reason(BAD, format!("Bass {:.1} dB lower than others", -bass)));
            }
        }
    }
    pts += 10.0 * py_min(1.0, ((c.n_files + 1) as f64).log2() / 11f64.log2());
    if c.n_files == 1 {
        r.push(reason(NEUTRAL, "Single file (one seating or pre-averaged)".to_owned()));
    }
    let mut q = 0.0;
    q += if c.fmin <= 25.0 && c.fmax >= 16000.0 {
        5.0
    } else if c.fmax >= 12000.0 {
        2.0
    } else {
        0.0
    };
    q += if c.points >= 200 {
        3.0
    } else if c.points >= 64 {
        1.0
    } else {
        0.0
    };
    q += if (c.channels.contains('L') && c.channels.contains('R')) || c.n_files == 1 { 2.0 } else { 0.0 };
    pts += q;
    // (Python's "if fmax": a NaN counts as a value)
    if c.fmax != 0.0 && c.fmax < 16000.0 {
        r.push(reason(BAD, format!("No data above {:.0} kHz", c.fmax / 1000.0)));
    }
    (eqtext::py::round(pts, 1), r)
}
