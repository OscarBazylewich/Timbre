//! What a run with these settings will try, in words: Settings to try's short line ("36 EQs, 1 to 32 filters") and its
//! tooltip, the whole text (autoset.describe_short, describe), and the time a run takes ("~3.3 min", fmt_time).

use base::pyjson::Value;
use eqset::layouts;
use eqset::py::{self, fmt_g};

/// "1 EQ", "36 EQs".
pub fn many(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

fn len_of(bf: &Value, key: &str) -> usize {
    bf.get(key).and_then(Value::as_list).map_or(0, Vec::len)
}

/// The most filters of Best fit's filter counts; 0 for none, where 1.7.17 stopped with an error (max() of nothing):
/// settings checked by with_auto always have some.
fn most_filters(bf: &Value) -> Value {
    bf.get("filter_counts").and_then(Value::as_list).and_then(|l| py::max_of(l)).unwrap_or(Value::Int(0))
}

/// The shelves that every EQ of the run has beside the filters that filter_counts counts. 1.7.17 left them out: it
/// said "1 to 31 filters" before a result with 32.
fn shelves(bf: &Value) -> i64 {
    ["low_shelf", "high_shelf"].iter().filter(|k| bf.get(k).is_some_and(py::truthy)).count() as i64
}

fn mode_of(cfg: &Value) -> &str {
    cfg.get("mode").and_then(Value::as_str).unwrap_or("")
}

fn layout_of(bf: &Value) -> &str {
    bf.get("layout").and_then(Value::as_str).unwrap_or("")
}

/// The whole text of what a run tries (Settings to try's tooltip): "36 EQs (3 gain × 6 Q × 2 opposite-filter
/// penalties): adds up to 32 filters one by one, stopping once it matches the target", "within <app> limits" for an
/// EQ app with limits; a graphic EQ app: "FxSound: 5 EQs (5, 10, 15, 20, and 31 bands), -12 to 12 dB (1 dB steps)".
pub fn describe(cfg: &Value) -> String {
    let mode = mode_of(cfg);
    if mode != "best_fit" {
        return mode.to_owned();
    }
    let none = Value::Null;
    let bf = cfg.get("best_fit").unwrap_or(&none);
    let layout = layout_of(bf);
    if layouts::is_fixed(layout) {
        // (a graphic EQ app's own range and steps kept)
        let (lo, hi, step) = layouts::sliders(bf).unwrap_or((f64::NAN, f64::NAN, f64::NAN));
        let tried = layouts::counts(layout);
        let what = if tried.is_empty() {
            many(layouts::bands(bf, None).map_or(0, |(freqs, _)| freqs.len()), "band gain")
        } else {
            let counts: Vec<f64> = tried.iter().map(|&n| n as f64).collect();
            format!("{} ({} bands)", many(tried.len(), "EQ"), layouts::listed(&counts, "and"))
        };
        return format!(
            "{}: {what}, {} to {} dB ({} dB steps)",
            layouts::name(layout),
            fmt_g(lo),
            fmt_g(hi),
            fmt_g(step)
        );
    }
    let bf = layouts::device_settings(bf);
    let fp = fit::fight_penalties(&bf).len();
    let times = if fp > 1 { format!(" × {fp} opposite-filter penalties") } else { String::new() };
    let limits_text = format!("{} gain × {} Q{times}", len_of(&bf, "gain_max"), len_of(&bf, "q_max"));
    let limits_of = match layouts::device(layout) {
        Some(_) => format!(", within {} limits", layouts::name(layout)),
        None => String::new(),
    };
    let stops = cfg.get("scoring").and_then(|s| s.get("pick")).and_then(Value::as_str) == Some("audible");
    let most = (py::as_f64(&most_filters(&bf)).unwrap_or(0.0) as i64 + shelves(&bf)) as usize;
    format!(
        "{} ({limits_text}): adds up to {} one by one{}{limits_of}",
        many(fit::fit_count(&bf), "EQ"),
        many(most, "filter"),
        if stops { ", stopping once it matches the target" } else { "" }
    )
}

/// What a run tries in a few words (Settings to try: "36 EQs, 1 to 32 filters", "1 EQ, 1 filter", "5 EQs, 5 to 31
/// bands", "10 bands"); describe has the whole text.
pub fn describe_short(cfg: &Value) -> String {
    let mode = mode_of(cfg);
    if mode != "best_fit" {
        return mode.to_owned();
    }
    let none = Value::Null;
    let bf = cfg.get("best_fit").unwrap_or(&none);
    let layout = layout_of(bf);
    if layouts::is_fixed(layout) {
        let tried = layouts::counts(layout);
        // (an EQ app with several band counts, one EQ each: the ends only; the tooltip has the list)
        return match (tried.first(), tried.last()) {
            (Some(lo), Some(hi)) => format!("{}, {lo} to {hi} bands", many(tried.len(), "EQ")),
            _ => many(layouts::bands(bf, None).map_or(0, |(freqs, _)| freqs.len()), "band"),
        };
    }
    let bf = layouts::device_settings(bf);
    let n = many(fit::fit_count(&bf), "EQ");
    // (settings that were not checked: no filter counts to say)
    if len_of(&bf, "filter_counts") == 0 {
        return n;
    }
    // (the EQs are grown: every count from 1 is made on the way)
    let with = shelves(&bf);
    let most = most_filters(&bf);
    if py::eq(&most, &Value::Int(1)) {
        format!("{n}, {}", many(1 + with as usize, "filter"))
    } else {
        format!("{n}, {} to {} filters", 1 + with, py::as_f64(&most).unwrap_or(0.0) as i64 + with)
    }
}

/// A run's time as Settings to try says it: "~1 s", "~20 s", "~2.0 min", "~2.0 h".
pub fn fmt_time(s: f64) -> String {
    if s < 1.5 {
        "~1 s".to_owned()
    } else if s < 90.0 {
        format!("~{} s", s.round_ties_even())
    } else if s < 5400.0 {
        format!("~{} min", tenths(s / 60.0))
    } else {
        format!("~{} h", tenths(s / 3600.0))
    }
}

/// Python's format(x, ".1f"): one decimal, "nan" and "inf" in its words.
fn tenths(x: f64) -> String {
    if x.is_nan() {
        "nan".to_owned()
    } else if x.is_infinite() {
        if x > 0.0 { "inf" } else { "-inf" }.to_owned()
    } else {
        format!("{x:.1}")
    }
}
