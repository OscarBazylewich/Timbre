//! A version's filters as the sound plays them (ui\audio.py's sos_of): each filter a biquad worked out with the app's
//! own formulas (rust\curves, what the graph draws) at the sound card's rate, run as SciPy's sosfilt runs it.

use eqtext::EqFilter;

/// One biquad, divided by its a0: each sample out is b0 × the sample in + b1 and b2 × the two before it, less a1 and
/// a2 × the two samples out before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

/// The filters' sections at this rate, in order. A filter is left out of the sound when it is switched off, has no
/// frequency or Q, or is at or above 49 % of the rate (the card can't play it). A filter of 0 dB stays as a section
/// that changes nothing, as in 1.7.17, so a gain dragged through 0 dB keeps its version's count of sections (and with
/// it the filters' state: the renderer's crossfade). Also left out: another type than PK, LSQ and HSQ (1.7.17 stopped
/// with an error) and a value that isn't a number (1.7.17 played silence or noise for the whole version).
pub fn sections(filters: &[EqFilter], rate: f64) -> Vec<Section> {
    filters.iter().filter_map(|f| section(f, rate)).collect()
}

/// The filters the card plays at this rate, the ones `sections` keeps: Same level measures these only (the owner,
/// 2026-12-21: 1.7.17 also counted a filter at or above 49 % of the rate, which a card slower than about 41 kHz
/// doesn't play).
pub fn heard(filters: &[EqFilter], rate: f64) -> Vec<EqFilter> {
    filters.iter().filter(|f| plays(f, rate)).cloned().collect()
}

fn plays(f: &EqFilter, rate: f64) -> bool {
    let left_out = !f.enabled || f.freq == 0.0 || f.q == 0.0 || f.freq.is_nan() || f.freq >= rate * 0.49;
    !left_out && matches!(f.kind.as_str(), "PK" | "LSQ" | "HSQ") && !f.q.is_nan() && !f.gain.is_nan()
}

fn section(f: &EqFilter, rate: f64) -> Option<Section> {
    if !plays(f, rate) {
        return None;
    }
    if f.gain == 0.0 {
        return Some(zero_db(f.freq, f.q, rate));
    }
    curves::filters::coefficients(&f.curve(), rate).map(|[a1, a2, b0, b1, b2]| Section { b0, b1, b2, a1, a2 })
}

/// A filter of 0 dB as the formulas give it (rust\curves has none: it draws nothing): its zeros on its poles, so it
/// changes nothing; every type gives the same section at 0 dB.
fn zero_db(freq: f64, q: f64, rate: f64) -> Section {
    let w0 = 2.0 * std::f64::consts::PI * (freq / rate).clamp(1e-6, 1.0);
    let alpha = w0.sin() / (2.0 * q.clamp(1e-4, 1000.0));
    let a0 = 1.0 + alpha;
    let (a1, a2) = (-2.0 * w0.cos() / a0, (1.0 - alpha) / a0);
    Section { b0: (1.0 + alpha) / a0, b1: a1, b2: a2, a1, a2 }
}

/// Whether two lists of filters are the same, value for value (1.7.17 compared their texts: a version whose filters
/// are the same keeps playing as it is; any other change crossfades).
pub fn same(a: &[EqFilter], b: &[EqFilter]) -> bool {
    let bits = |f: &EqFilter| (f.freq.to_bits(), f.gain.to_bits(), f.q.to_bits(), f.enabled);
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.kind == y.kind && bits(x) == bits(y))
}

/// The state of one section for both ears: [left, right], each its two delays.
pub type State = [[f64; 2]; 2];

/// One sample of one ear through the sections, the states moved on (SciPy's sosfilt, its order of operations kept).
#[inline]
pub fn run(sections: &[Section], states: &mut [State], ear: usize, x: f64) -> f64 {
    let mut v = x;
    for (s, state) in sections.iter().zip(states.iter_mut()) {
        let z = &mut state[ear];
        let y = s.b0 * v + z[0];
        z[0] = s.b1 * v - s.a1 * y + z[1];
        z[1] = s.b2 * v - s.a2 * y;
        v = y;
    }
    v
}

/// One ear's sound through the sections from silence, as the renderer runs it (for checks).
pub fn filter(sections: &[Section], x: &[f64]) -> Vec<f64> {
    let mut states = vec![[[0.0; 2]; 2]; sections.len()];
    x.iter().map(|&v| run(sections, &mut states, 0, v)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f(kind: &str, freq: f64, gain: f64, q: f64) -> EqFilter {
        EqFilter { kind: kind.to_owned(), freq, gain, q, enabled: true }
    }

    #[test]
    fn what_is_left_out() {
        let off = EqFilter { enabled: false, ..f("PK", 1000.0, 3.0, 1.0) };
        let kept = [f("PK", 1000.0, 3.0, 1.0), f("LSQ", 100.0, 3.0, 0.7), f("HSQ", 9000.0, -3.0, 0.7)];
        let left =
            [off, f("PK", 0.0, 3.0, 1.0), f("PK", 500.0, 3.0, 0.0), f("PK", 23520.0, 3.0, 1.0), f("XX", 9.0, 3.0, 1.0)];
        assert_eq!(sections(&kept, 48000.0).len(), 3);
        assert!(sections(&left, 48000.0).is_empty());
        assert_eq!(sections(&[f("PK", 23519.0, 3.0, 1.0)], 48000.0).len(), 1);
        assert!(sections(&[f("PK", f64::NAN, 3.0, 1.0), f("PK", 500.0, f64::NAN, 1.0)], 48000.0).is_empty());
        let zero = sections(&[f("PK", 500.0, 0.0, 1.0), f("LSQ", 500.0, 0.0, 1.0), f("HSQ", 500.0, 0.0, 1.0)], 48000.0);
        assert!(zero.len() == 3 && zero.iter().all(|s| *s == zero[0]), "{zero:?}");
    }

    #[test]
    fn a_filter_of_0_db_passes_the_sound_as_it_is() {
        let zero = sections(&[f("PK", 500.0, 0.0, 1.0)], 48000.0);
        let x = [0.5, -0.25, 1.0, 0.0, 0.75];
        assert_eq!(filter(&zero, &x), x);
    }
}
