//! The peaks of a curve as SciPy 1.18's scipy.signal finds them (find_peaks with a prominence, peak_widths), the
//! three loops of scipy\signal\_peak_finding_utils.pyx ported step for step, so every peak, prominence and width is
//! SciPy's (tests\fixtures\autoset.json holds SciPy's answers on recorded arrays).

/// The local maxima of x: a sample higher than the one before it, and than the next sample that isn't equal to it (a
/// flat top counts once, at its middle, rounded down). The first and last samples are never one
/// (_local_maxima_1d).
pub fn local_maxima(x: &[f64]) -> Vec<usize> {
    let mut out = Vec::new();
    if x.len() < 3 {
        return out;
    }
    let last = x.len() - 1;
    let mut i = 1;
    while i < last {
        if x[i - 1] < x[i] {
            let mut ahead = i + 1;
            while ahead < last && x[ahead] == x[i] {
                ahead += 1;
            }
            if x[ahead] < x[i] {
                out.push((i + ahead - 1) / 2);
                i = ahead;
            }
        }
        i += 1;
    }
    out
}

/// A peak's prominence, and its bases (the lowest samples on each side before the curve rises above the peak).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prominence {
    pub prominence: f64,
    pub left_base: usize,
    pub right_base: usize,
}

/// Each peak's prominence, with no window (_peak_prominences with wlen -1): how far it stands above the higher of
/// its two bases.
pub fn prominences(x: &[f64], peaks: &[usize]) -> Vec<Prominence> {
    peaks
        .iter()
        .map(|&peak| {
            let top = x[peak];
            let (mut left_base, mut left_min) = (peak, top);
            let mut i = peak as isize;
            while i >= 0 && x[i as usize] <= top {
                if x[i as usize] < left_min {
                    left_min = x[i as usize];
                    left_base = i as usize;
                }
                i -= 1;
            }
            let (mut right_base, mut right_min) = (peak, top);
            let mut i = peak;
            while i < x.len() && x[i] <= top {
                if x[i] < right_min {
                    right_min = x[i];
                    right_base = i;
                }
                i += 1;
            }
            // (Cython's max(left_min, right_min): the right one only when it is greater)
            let higher = if right_min > left_min { right_min } else { left_min };
            Prominence { prominence: top - higher, left_base, right_base }
        })
        .collect()
}

/// scipy.signal.find_peaks(x, prominence=least): the local maxima whose prominence is at least `least`, with it.
pub fn find_peaks(x: &[f64], least: f64) -> Vec<(usize, Prominence)> {
    let peaks = local_maxima(x);
    let found = prominences(x, &peaks);
    peaks.into_iter().zip(found).filter(|(_, p)| least <= p.prominence).collect()
}

/// A peak's width at a height below its top, and where that height is crossed (in samples, between them by straight
/// lines).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Width {
    pub width: f64,
    pub height: f64,
    pub left: f64,
    pub right: f64,
}

/// scipy.signal.peak_widths(x, peaks, rel_height): each peak's width where the curve crosses its top minus
/// rel_height × its prominence (0.5: half its prominence), its prominence and bases worked out again.
pub fn peak_widths(x: &[f64], peaks: &[usize], rel_height: f64) -> Vec<Width> {
    peaks
        .iter()
        .zip(prominences(x, peaks))
        .map(|(&peak, p)| {
            let height = x[peak] - p.prominence * rel_height;
            let mut i = peak;
            while p.left_base < i && height < x[i] {
                i -= 1;
            }
            let mut left = i as f64;
            if x[i] < height {
                left += (height - x[i]) / (x[i + 1] - x[i]);
            }
            let mut i = peak;
            while i < p.right_base && height < x[i] {
                i += 1;
            }
            let mut right = i as f64;
            if x[i] < height {
                right -= (height - x[i]) / (x[i - 1] - x[i]);
            }
            Width { width: right - left, height, left, right }
        })
        .collect()
}
