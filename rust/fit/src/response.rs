//! A filter's response as the fit and the scores work it out (engines.py: biquad, _response, _phi, filter_db,
//! eq_gain): the Audio EQ Cookbook's peak and shelves, value for value as the app. curves::filters works out the
//! same filters for the target's adjustments and the GraphicEQ text, holding frequency, gain and Q within limits,
//! which these don't (the same within the app's limits).

use std::f64::consts::PI;

use curves::Filter;

use crate::numpy;

/// A filter's type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Peak,
    LowShelf,
    HighShelf,
}

impl Kind {
    /// The app's name of the type: "PK", "LSQ" or "HSQ".
    pub fn code(self) -> &'static str {
        match self {
            Kind::Peak => "PK",
            Kind::LowShelf => "LSQ",
            Kind::HighShelf => "HSQ",
        }
    }

    /// The type of an app's name, or None.
    pub fn of(code: &str) -> Option<Kind> {
        match code {
            "PK" => Some(Kind::Peak),
            "LSQ" => Some(Kind::LowShelf),
            "HSQ" => Some(Kind::HighShelf),
            _ => None,
        }
    }
}

/// 4 sin²(πf/fs), what a filter's response at the frequency f is worked out from (engines._phi).
pub fn phi(f: f64, fs: f64) -> f64 {
    4.0 * (PI * f / fs).sin().powi(2)
}

/// A filter's coefficients [a1, a2, b0, b1, b2], divided by a0 (engines.biquad).
pub fn biquad(kind: Kind, fc: f64, gain: f64, q: f64, fs: f64) -> [f64; 5] {
    let w0 = 2.0 * PI * fc / fs;
    let a = numpy::pow(10.0, gain / 40.0);
    let alpha = w0.sin() / (2.0 * q);
    let cos = w0.cos();
    match kind {
        Kind::Peak => {
            let a0 = 1.0 + alpha / a;
            [-2.0 * cos / a0, (1.0 - alpha / a) / a0, (1.0 + alpha * a) / a0, -2.0 * cos / a0, (1.0 - alpha * a) / a0]
        }
        Kind::LowShelf => {
            let am = 2.0 * a.sqrt() * alpha;
            let a0 = (a + 1.0) + (a - 1.0) * cos + am;
            [
                -2.0 * ((a - 1.0) + (a + 1.0) * cos) / a0,
                ((a + 1.0) + (a - 1.0) * cos - am) / a0,
                a * ((a + 1.0) - (a - 1.0) * cos + am) / a0,
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos) / a0,
                a * ((a + 1.0) - (a - 1.0) * cos - am) / a0,
            ]
        }
        Kind::HighShelf => {
            let am = 2.0 * a.sqrt() * alpha;
            let a0 = (a + 1.0) - (a - 1.0) * cos + am;
            [
                2.0 * ((a - 1.0) - (a + 1.0) * cos) / a0,
                ((a + 1.0) - (a - 1.0) * cos - am) / a0,
                a * ((a + 1.0) + (a - 1.0) * cos + am) / a0,
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos) / a0,
                a * ((a + 1.0) + (a - 1.0) * cos - am) / a0,
            ]
        }
    }
}

/// A filter's response in dB as a ratio of two quadratics in phi, worked out once a filter (engines._response).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Response {
    n0: f64,
    n1: f64,
    n2: f64,
    m0: f64,
    m1: f64,
    m2: f64,
}

impl Response {
    /// A filter as the fit works its filters out, all at once in arrays: NumPy squares an array as x·x.
    pub(crate) fn in_array(kind: Kind, fc: f64, gain: f64, q: f64, fs: f64) -> Response {
        Response::with(biquad(kind, fc, gain, q, fs), |x| x * x)
    }

    /// The filter of the fit's parameters (log10 of its frequency, its gain, ln of its Q), as `in_array`.
    pub(crate) fn of_params(kind: Kind, p: &[f64], fs: f64) -> Response {
        Response::in_array(kind, numpy::pow(10.0, p[0]), p[1], p[2].exp(), fs)
    }

    /// One filter of single numbers, as eq_gain works it out: NumPy squares a single number by pow.
    pub(crate) fn single(kind: Kind, fc: f64, gain: f64, q: f64, fs: f64) -> Response {
        Response::with(biquad(kind, fc, gain, q, fs), |x| numpy::pow(x, 2.0))
    }

    fn with(c: [f64; 5], square: fn(f64) -> f64) -> Response {
        let [a1, a2, b0, b1, b2] = c;
        Response {
            n0: square(b0 + b1 + b2),
            n1: b0 * b2,
            n2: b1 * (b0 + b2) + 4.0 * b0 * b2,
            m0: square(1.0 + a1 + a2),
            m1: a2,
            m2: a1 * (1.0 + a2) + 4.0 * a2,
        }
    }

    /// Its dB at phi(f, fs).
    pub(crate) fn db(&self, phi: f64) -> f64 {
        10.0 * self.ratio(phi).log10()
    }

    /// Its power ratio at phi(f, fs), what `db` takes the logarithm of.
    pub(crate) fn ratio(&self, phi: f64) -> f64 {
        (self.n0 + (self.n1 * phi - self.n2) * phi) / (self.m0 + (self.m1 * phi - self.m2) * phi)
    }
}

/// One filter's dB at each frequency (engines.filter_db of single numbers).
pub fn filter_db(kind: Kind, freqs: &[f64], fc: f64, gain: f64, q: f64, fs: f64) -> Vec<f64> {
    let r = Response::single(kind, fc, gain, q, fs);
    freqs.iter().map(|&f| r.db(phi(f, fs))).collect()
}

/// What the filters do together at each frequency, in dB, added in their order (engines.eq_gain): a filter with a
/// frequency, gain or Q of 0 does nothing, and so does a type the app doesn't have (the Python app stopped with an
/// error there). The caller leaves out the filters that are switched off.
pub fn eq_gain(freqs: &[f64], filters: &[Filter], fs: f64) -> Vec<f64> {
    let mut g = vec![0.0; freqs.len()];
    for f in filters {
        let Some(kind) = Kind::of(&f.kind) else { continue };
        if f.freq == 0.0 || f.gain == 0.0 || f.q == 0.0 {
            continue;
        }
        for (total, db) in g.iter_mut().zip(filter_db(kind, freqs, f.freq, f.gain, f.q, fs)) {
            *total += db;
        }
    }
    g
}
