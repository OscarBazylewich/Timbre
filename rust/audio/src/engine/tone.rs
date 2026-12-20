//! The tone row's frequency (ui\listen.py's tone_range, tone_hz and _tone_text): the slider moves the tone between
//! From and To on a log scale, never above what the sound card plays.

/// The tone's From and To as used: From at least 20 Hz, To not below From, both at most the sound card's top (half
/// its rate less 1 Hz, at most 20 kHz).
pub fn range(from: f64, to: f64, rate: f64) -> (f64, f64) {
    let top = 20000f64.min(rate / 2.0 - 1.0);
    let lo = from.max(20.0).min(top);
    (lo, to.max(lo).min(top))
}

/// The frequency at the slider's place (0 at From, 1 at To), on a log scale.
pub fn at(place: f64, lo: f64, hi: f64) -> f64 {
    lo * (hi / lo).powf(place)
}

/// The frequency as the tone row shows it: "632 Hz", "1.25 kHz".
pub fn words(hz: f64) -> String {
    if hz >= 1000.0 { format!("{:.2} kHz", hz / 1000.0) } else { format!("{} Hz", hz.round_ties_even()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_hertz_below_1000_rounded_as_python_rounds() {
        assert_eq!(words(632.4), "632 Hz");
        assert_eq!(words(632.5), "632 Hz");
        assert_eq!(words(633.5), "634 Hz");
        assert_eq!(words(1250.0), "1.25 kHz");
    }
}
