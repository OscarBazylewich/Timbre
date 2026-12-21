//! The settings a run can't use, refused before any fit in plain words (pipeline.check_run), instead of an error from
//! deep inside the method: a from/to pair in the wrong order, a fit range with fewer than 2 points of the curves
//! (said after the pairs: Fit from above Fit up to holds no points either, and its cause is the order), your bands
//! with no frequency, too many EQs to calculate.

use base::pyjson::Value;
use eqset::layouts;
use eqset::py::{self, fmt_g, get_path};
use eqset::settings::{LIMIT_PAIRS, PAIR_NAMES, pair_wrong};

use crate::run::{band_of, section};
use crate::run_score::band_problem;
use crate::task::fit_count;

/// The most fits one run may ask for: the lists multiply, so a few long typed lists could mean millions of fits
/// (hours, and gigabytes just to list them); the automatic settings ask for about 216 at most.
pub const MAX_FITS: usize = 2000;

/// Why a run can't use these settings on curves of these frequencies, in Calculate's words, or Ok.
pub fn check_run(cfg: &Value, freqs: &[f64]) -> Result<(), String> {
    for pair in LIMIT_PAIRS {
        if !matches!(pair.lo.split('.').next(), Some("best_fit" | "scoring")) {
            continue;
        }
        if pair_wrong(cfg, pair.lo, pair.hi, pair.strict) != Some(true) {
            continue;
        }
        // (pair_wrong said so, so both are numbers)
        let number = |v: Option<&Value>| v.and_then(py::as_f64).map(fmt_g).unwrap_or_default();
        let a = get_path(cfg, pair.lo);
        let b = match get_path(cfg, pair.hi) {
            Some(Value::List(items)) => py::min_of(items),
            other => other.cloned(),
        };
        let name = PAIR_NAMES.iter().find(|(k, _)| *k == pair.lo).map_or(pair.lo, |(_, n)| n);
        let rule = if pair.strict { "less than" } else { "at most" };
        return Err(format!("{name}: minimum ({}) must be {rule} maximum ({})", number(a), number(b.as_ref())));
    }
    if let Some(problem) = band_problem(freqs, band_of(cfg)) {
        return Err(problem);
    }
    let bf = section(cfg, "best_fit");
    if layouts::is_fixed(bf.get("layout").and_then(Value::as_str).unwrap_or("")) {
        if layouts::bands(bf, None).is_none_or(|(freqs, _)| freqs.is_empty()) {
            return Err("Your bands: enter at least one frequency (Settings \u{203a} Limits)".to_owned());
        }
        return Ok(());
    }
    let fits = fit_count(bf);
    if fits > MAX_FITS {
        return Err(format!(
            "Too many Best fit EQs to calculate: {} (max {}). Reduce the number of values in Settings \u{203a} Limits.",
            thousands(fits),
            thousands(MAX_FITS)
        ));
    }
    Ok(())
}

/// A whole number with a comma between each three digits (Python's format(n, ",")).
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comma_between_each_three_digits() {
        assert_eq!(
            [thousands(0), thousands(999), thousands(2000), thousands(1234567)],
            ["0", "999", "2,000", "1,234,567"]
        );
    }
}
