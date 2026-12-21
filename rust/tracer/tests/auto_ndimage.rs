//! The parts of SciPy and NumPy the automatic read uses, against python-final's own results on recorded inputs
//! (fixtures\auto\auto.json's routines, record_auto_fixtures.py): bit for bit.

mod auto_kit;
mod common;

use auto_kit::*;
use common::{field, list, number};
use testkit::checks;
use tracer::auto::LOGT;
use tracer::auto::ndimage::{
    gaussian_3, gaussian_weights, median_f32, median_filter, percentile_f32, spline_filter, uniform_down, zoom_cubic,
};

fn routine(name: &str) -> &'static Vec<base::pyjson::Value> {
    list(field(part("routines"), name))
}

fn same32(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}

fn same64(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.to_bits() == y.to_bits())
}

/// How many values differ, and the largest difference.
fn off32(a: &[f32], b: &[f32]) -> (usize, f32) {
    let n = a.iter().zip(b).filter(|(x, y)| x.to_bits() != y.to_bits()).count();
    (n + a.len().abs_diff(b.len()), a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max))
}

#[test]
fn constants_as_python_makes_them() {
    let mut c = checks();
    let logt = f64s(field(part("grid"), "logt"));
    c.check(
        "automatic read: log10 of the ticks over 20 Hz are python-final's to the last bit",
        same64(&logt, &LOGT[..]),
        &(logt.iter().zip(LOGT.iter()).filter(|(a, b)| a.to_bits() != b.to_bits()).count()),
    );
    let gauss = f64s(field(part("routines"), "gauss_3"));
    c.check(
        "automatic read: the weights of SciPy's gaussian_filter for sigma 3 are python-final's to the last bit",
        same64(&gauss, &gaussian_weights()[..]),
        &(gauss.iter().zip(gaussian_weights().iter()).filter(|(a, b)| a.to_bits() != b.to_bits()).count()),
    );
}

#[test]
fn zoom_and_spline_filter_as_scipy() {
    let mut c = checks();
    let (mut spline_wrong, mut zoom_wrong) = (Vec::new(), Vec::new());
    for z in routine("zoom") {
        let (h, w, k) = (int(field(z, "h")) as usize, int(field(z, "w")) as usize, number(field(z, "k")));
        let input = f32s(field(z, "input"));
        let sf = spline_filter(&input, w, h);
        if !same64(&sf, &f64s(field(z, "spline"))) {
            spline_wrong.push((h, w, k));
        }
        let (out, ow, oh) = zoom_cubic(&input, w, h, k);
        let shape: Vec<i64> = list(field(z, "shape")).iter().map(int).collect();
        let want = f32s(field(z, "output"));
        if shape != [oh as i64, ow as i64] || !same32(&out, &want) {
            zoom_wrong.push(((h, w, k), (oh, ow), off32(&out, &want)));
        }
    }
    c.check(
        "automatic read: SciPy's spline filter of order 3 (mode constant) to the last bit, on 12 seeded pictures",
        spline_wrong.is_empty(),
        &spline_wrong,
    );
    c.check(
        "automatic read: SciPy's zoom of order 3 (its sizes, a factor of 1 left as it is, the black last row past the \
         end) to the last bit, on 12 seeded pictures",
        zoom_wrong.is_empty(),
        &zoom_wrong,
    );
}

#[test]
fn filters_as_scipy() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for g in routine("gaussian") {
        let (h, w) = (int(field(g, "h")) as usize, int(field(g, "w")) as usize);
        let got = gaussian_3(&f32s(field(g, "input")), w, h);
        let want = f32s(field(g, "output"));
        if !same32(&got, &want) {
            wrong.push(((h, w), off32(&got, &want)));
        }
    }
    c.check(
        "automatic read: SciPy's gaussian_filter (sigma 3, mode reflect) to the last bit",
        wrong.is_empty(),
        &wrong,
    );
    let mut wrong = Vec::new();
    for u in routine("uniform") {
        let (h, w) = (int(field(u, "h")) as usize, int(field(u, "w")) as usize);
        let got = uniform_down(&f32s(field(u, "input")), w, h, 21);
        let want = f32s(field(u, "output"));
        if !same32(&got, &want) {
            wrong.push(((h, w), off32(&got, &want)));
        }
    }
    c.check(
        "automatic read: SciPy's uniform_filter1d (21 rows down, mode nearest) to the last bit",
        wrong.is_empty(),
        &wrong,
    );
    let mut wrong = Vec::new();
    for m in routine("median_filter") {
        let got = median_filter(&f32s(field(m, "input")), 31);
        // (a median picks one of the values: of a 0 and a -0 in one window, which one SciPy picks is its own, so the
        // values are compared as numbers; the read's profiles hold no -0, being differences and distances)
        let want = f32s(field(m, "output"));
        if got.len() != want.len() || got.iter().zip(&want).any(|(a, b)| a != b) {
            wrong.push(int(field(m, "n")));
        }
    }
    c.check(
        "automatic read: SciPy's median_filter (31 values, mode nearest) gives the same values, 15 to 200 values",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn medians_and_percentiles_as_numpy() {
    let mut c = checks();
    let (mut medians, mut percentiles) = (Vec::new(), Vec::new());
    for s in routine("stats") {
        let input = f32s(field(s, "input"));
        let m = median_f32(&mut input.clone());
        if m.to_bits() != f32s(field(s, "median"))[0].to_bits() {
            medians.push(int(field(s, "n")));
        }
        let p = f64::from(percentile_f32(&mut input.clone(), 99.5));
        if p.to_bits() != number(field(s, "percentile")).to_bits() {
            percentiles.push((int(field(s, "n")), p, number(field(s, "percentile"))));
        }
    }
    c.check(
        "automatic read: NumPy's median of float32 numbers to the last bit, 1 to 1,001 numbers",
        medians.is_empty(),
        &medians,
    );
    c.check(
        "automatic read: NumPy's percentile 99.5 of float32 numbers to the last bit",
        percentiles.is_empty(),
        &percentiles,
    );
}
