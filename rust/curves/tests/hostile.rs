//! Broken and hostile input: none of it may crash the library, make it hang, or make its memory grow beyond a
//! fixed multiple of the input. Memory is counted by this test program's own allocator (per thread, so the tests
//! running side by side don't mix their counts); time is measured around each large case.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::time::{Duration, Instant};

use curves::filters::{coefficients, filters_db, Filter};
use curves::grid::grid;
use curves::{
    count_points, graphic_eq_text, load_curves, preview_curve, read_curve_file, rows, CurveError, Leveling, Site,
    TargetAdjust,
};

struct Counting;

thread_local! {
    static NOW: Cell<usize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = NOW.try_with(|n| {
            n.set(n.get() + layout.size());
            let _ = PEAK.try_with(|p| p.set(p.get().max(n.get())));
        });
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let _ = NOW.try_with(|n| n.set(n.get().saturating_sub(layout.size())));
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = NOW.try_with(|n| {
            n.set(n.get().saturating_sub(layout.size()) + new_size);
            let _ = PEAK.try_with(|p| p.set(p.get().max(n.get())));
        });
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// Runs `work`, and returns its result, the most memory it held at once beyond what was held before, and its time.
fn measured<T>(work: impl FnOnce() -> T) -> (T, usize, Duration) {
    let before = NOW.with(Cell::get);
    PEAK.with(|p| p.set(before));
    let t = Instant::now();
    let out = work();
    let took = t.elapsed();
    (out, PEAK.with(Cell::get) - before, took)
}

/// The time factor a value of AUTOEQSTUDIO_TIME_FACTOR gives (more time on a busy PC or on GitHub): testkit::factor_of's
/// rule and words, copied, as curves can't use testkit (testkit builds on base, which builds on curves). 1 when it isn't
/// set or is empty, the number for one from 1 to 1000, 1 for one between 0 and 1; anything else (inf, nan, 0, a
/// negative number, past 1000, words) can't multiply a time limit: Err with words saying what to set instead.
fn factor_from(value: Option<&str>) -> Result<f64, String> {
    let Some(value) = value.map(str::trim) else { return Ok(1.0) };
    if value.is_empty() {
        return Ok(1.0);
    }
    match value.parse::<f64>() {
        Ok(f) if f > 0.0 && f <= 1000.0 => Ok(f.max(1.0)),
        _ => Err(format!(
            "AUTOEQSTUDIO_TIME_FACTOR is \"{value}\", which can't multiply a time limit: set it to a number from 1 to \
             1000 (3 with several agents at once, 4 as on GitHub), or leave it out for 1"
        )),
    }
}

/// A time limit: these seconds times AUTOEQSTUDIO_TIME_FACTOR (a value that can't be one stops the test with words
/// saying what to set, as testkit's time_factor does).
fn seconds(s: f64) -> Duration {
    let factor =
        factor_from(std::env::var("AUTOEQSTUDIO_TIME_FACTOR").ok().as_deref()).unwrap_or_else(|w| panic!("{w}"));
    Duration::from_secs_f64(s * factor)
}

#[test]
fn the_time_limits_follow_the_time_factor() {
    let taken = [
        (None, 1.0),
        (Some(""), 1.0),
        (Some(" "), 1.0),
        (Some("4"), 4.0),
        (Some(" 3 "), 3.0),
        (Some("2.5"), 2.5),
        (Some("1"), 1.0),
        (Some("0.5"), 1.0),
        (Some("1000"), 1000.0),
    ];
    let wrong: Vec<_> = taken.iter().filter(|(v, want)| factor_from(*v) != Ok(*want)).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
    // (testkit::factor_of's words, character for character)
    let words = |v: &str| {
        format!(
            "AUTOEQSTUDIO_TIME_FACTOR is \"{v}\", which can't multiply a time limit: set it to a number from 1 to 1000 (3 \
             with several agents at once, 4 as on GitHub), or leave it out for 1"
        )
    };
    let refused = ["inf", "-inf", "nan", "NaN", "0", "-0", "-3", "1e400", "1001", "x", " x "];
    let wrong: Vec<_> = refused.iter().filter(|v| factor_from(Some(v)) != Err(words(v.trim()))).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
    let factor = factor_from(std::env::var("AUTOEQSTUDIO_TIME_FACTOR").ok().as_deref()).unwrap();
    assert_eq!(
        (seconds(5.0), seconds(3.0)),
        (Duration::from_secs_f64(5.0 * factor), Duration::from_secs_f64(3.0 * factor))
    );
}

/// A small, fixed random number source (the same files every run).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn sample(rel: &str) -> Vec<u8> {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    std::fs::read(root.join(rel)).expect("a sample file")
}

const MEAS: &str = "samples/measurements/Apple EarPods - B&K 5128/Apple EarPods (EA IEM) L.txt";
const TARGET: &str = "samples/targets/Diffuse field 5128 -1dB per octave (AutoEq).csv";

/// Everything the library does with one file's bytes, as a measurement and as a target: it must come back with
/// curves of the grid's length or a refusal.
fn everything(bytes: &[u8], other: &str) {
    let Ok(text) = read_curve_file(bytes) else { return };
    let _ = rows(&text);
    let _ = count_points(&text);
    let site = Site::default();
    let adjust = TargetAdjust::default();
    if let Ok(v) = preview_curve(&site, &[&text]) {
        assert_eq!(v.len(), grid().len());
    }
    for c in [load_curves(&site, &adjust, &[&text], other), load_curves(&site, &adjust, &[other], &text)]
        .into_iter()
        .flatten()
    {
        assert_eq!((c.meas.len(), c.target.len(), c.channels.len()), (grid().len(), grid().len(), 1));
        assert!(c.meas.iter().chain(&c.target).all(|v| v.is_finite()));
    }
}

#[test]
fn empty_and_blank_files_are_refused_politely() {
    let target = read_curve_file(&sample(TARGET)).unwrap();
    for bytes in
        [&b""[..], b" ", b"\n\n\r\r", b"\t \x0b\x0c", b"*", b"Frequency dB", b"\xef\xbb\xbf", b"\xff\xfe", b"\xfe\xff"]
    {
        let text = read_curve_file(bytes).unwrap();
        assert!(rows(&text).is_empty(), "{bytes:?}");
        assert_eq!(count_points(&text), 0);
        assert_eq!(preview_curve(&Site::default(), &[&text]), Err(CurveError::NoRows { file: Some(0) }));
        assert_eq!(
            load_curves(&Site::default(), &TargetAdjust::default(), &[&text], &target).unwrap_err(),
            CurveError::NoRows { file: Some(0) }
        );
        assert_eq!(
            load_curves(&Site::default(), &TargetAdjust::default(), &[&target], &text).unwrap_err(),
            CurveError::NoRows { file: None }
        );
    }
    assert_eq!(preview_curve(&Site::default(), &[]), Err(CurveError::NoMeasurements));
    assert_eq!(
        load_curves(&Site::default(), &TargetAdjust::default(), &[], &target).unwrap_err(),
        CurveError::NoMeasurements
    );
}

#[test]
fn a_file_over_20_mb_is_refused_before_it_is_read() {
    let big = vec![b'1'; 20_000_001];
    let (out, peak, _) = measured(|| read_curve_file(&big));
    assert_eq!(out, Err(CurveError::TooLarge { bytes: 20_000_001 }));
    assert!(peak < 4096, "refusing it used {peak} bytes");
}

#[test]
fn huge_files_take_memory_in_step_with_their_size_and_finish_quickly() {
    let target = read_curve_file(&sample(TARGET)).unwrap();
    let mut rng = Rng(99);
    let many_rows: Vec<u8> = (0..1_600_000)
        .flat_map(|i| format!("{} {}\n", 20 + i % 20000, rng.below(100)).into_bytes())
        .take(20_000_000)
        .collect();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("5 million tiny rows", b"1 1\n".repeat(5_000_000)),
        ("1.6 million real-looking rows", many_rows),
        ("one line of 20 million digits", vec![b'7'; 20_000_000]),
        ("20 MB of commas and digits", b"1,2;".repeat(5_000_000)),
        ("20 MB of zero bytes", vec![0u8; 20_000_000]),
        ("20 MB of white space", b" \t\r\n".repeat(5_000_000)),
        ("20 MB of stars", b"*\n".repeat(10_000_000)),
        ("a number of 10 million digits", [b"1 ".to_vec(), vec![b'9'; 10_000_000]].concat()),
    ];
    for (name, bytes) in cases {
        let ((), peak, took) = measured(|| {
            let text = read_curve_file(&bytes).unwrap();
            let r = rows(&text);
            let _ = count_points(&text);
            if !r.is_empty() {
                let _ = preview_curve(&Site::default(), &[&text]);
                let _ = load_curves(&Site::default(), &TargetAdjust::default(), &[&text], &target);
            }
        });
        // (the text twice, the rows at 16 bytes each, a list growing by doubling: at most 12 times the file)
        let limit = 12 * bytes.len() + (64 << 20);
        println!("{name}: {} MB at most, {:.2} s", peak >> 20, took.as_secs_f64());
        assert!(peak <= limit, "{name}: {peak} bytes at once, the limit is {limit}");
        assert!(took < seconds(5.0), "{name}: {took:?}");
    }
}

#[test]
fn hostile_numbers_and_encodings_do_not_crash_it() {
    let target = read_curve_file(&sample(TARGET)).unwrap();
    let texts: Vec<Vec<u8>> = vec![
        b"NaN NaN\nnan 1\n1 nan\nInfinity -Infinity\n-Infinity Infinity\ninf 1\n".to_vec(),
        b"1e308 1e308\n2e308 -1e308\n4.9e-324 1\n1e-99999999999999999999 2\n1e99999999999999999999 3\n".to_vec(),
        format!("{} {}\n{} 1\n", "9".repeat(400), "1".repeat(400), "0.".to_owned() + &"0".repeat(5000) + "1")
            .into_bytes(),
        b"20 80\n20 81\n20 82\n20 83\n".to_vec(),
        b"-1 5\n-2 6\n0 7\n".to_vec(),
        b"1000 Infinity\n2000 -Infinity\n".to_vec(),
        b"Infinity 1\nInfinity 2\n-Infinity 3\n".to_vec(),
        b"20 1e308\n20000 -1e308\n".to_vec(),
        b"\xff".to_vec(),
        b"\xfe\xff\x00".to_vec(),
        b"\xff\xfe\x00\xd8\x00\xd8\x00\xdc\x00".to_vec(),
        (0u8..=255).collect(),
        b"\xc3\x28\xa0\xa1\xe2\x28\xa1\xe2\x82\x28\xf0\x28\x8c\xbc\xf0\x90\x28\xbc\xf8\xa1\xa1\xa1\xa1".to_vec(),
        [vec![0u8; 300], b"20 80\n1000 75\n".to_vec()].concat(),
        "\u{0662}\u{0660},\u{0665};\u{0668}\u{0660}\n\u{FEFF}20\u{3000}80\n\u{2028}30\u{2029}81".as_bytes().to_vec(),
        b"20,5;80,5\n,;,;\n;;;\n,,,\n".to_vec(),
        b"+ - . e E , ; * \t".to_vec(),
    ];
    for t in &texts {
        everything(t, &target);
    }
    // infinite values come back as a refusal, never as curves with infinities in them
    let inf = read_curve_file(b"20 80\n1000 Infinity\n20000 70\n").unwrap();
    assert_eq!(
        load_curves(&Site::default(), &TargetAdjust::default(), &[&inf], &target).unwrap_err(),
        CurveError::InvalidMeasurement
    );
    assert_eq!(
        load_curves(&Site::default(), &TargetAdjust::default(), &[&target], &inf).unwrap_err(),
        CurveError::InvalidTarget
    );
}

#[test]
fn absurd_settings_and_filters_do_not_crash_it() {
    let meas = read_curve_file(&sample(MEAS)).unwrap();
    let target = read_curve_file(&sample(TARGET)).unwrap();
    let odd = [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e308, -1e308, 5e-324, 1e6];
    for &x in &odd {
        let sites = [
            Site { smooth_level: x, ..Site::default() },
            Site { scale_smoothing: x, ..Site::default() },
            Site { norm_hz: x, ..Site::default() },
            Site { norm_hz: x, normalization: Leveling::Hz, ..Site::default() },
            Site { sample_rate: x, ..Site::default() },
            Site { normalization: Leveling::Phon, norm_db: x, ..Site::default() },
            Site {
                normalization: Leveling::Phon,
                smooth_level: x,
                phon_table: curves::LoudnessTable::Iso2003,
                ..Site::default()
            },
        ];
        for s in &sites {
            let _ = preview_curve(s, &[&meas]);
            let _ = load_curves(s, &TargetAdjust::default(), &[&meas], &target);
        }
        let adjusts = [
            TargetAdjust { tilt: x, ..Default::default() },
            TargetAdjust { bass_gain: x, bass_freq: x, bass_q: x, ..Default::default() },
            TargetAdjust { ear_gain: 3.0, ear_freq: x, ear_q: x, ..Default::default() },
            TargetAdjust { air_gain: x, halftilt_gain: x, treble_gain: x, treble_q: x, ..Default::default() },
        ];
        for a in &adjusts {
            let _ = load_curves(&Site::default(), a, &[&meas], &target);
        }
        for kind in ["PK", "LSQ", "HSQ", "", "PK\0"] {
            for f in
                [Filter::new(kind, x, 3.0, 1.0), Filter::new(kind, 1000.0, x, 1.0), Filter::new(kind, 1000.0, 3.0, x)]
            {
                for rate in odd {
                    let _ = coefficients(&f, rate);
                    let _ = filters_db(grid(), std::slice::from_ref(&f), rate);
                }
                let _ = graphic_eq_text(std::slice::from_ref(&f), 48000.0);
            }
        }
    }
    // many filters, many files
    let mut rng = Rng(5);
    let lots: Vec<Filter> = (0..10_000)
        .map(|_| Filter::new("PK", rng.below(30000) as f64, rng.below(80) as f64 - 40.0, rng.below(100) as f64 / 10.0))
        .collect();
    let (text, _, took) = measured(|| graphic_eq_text(&lots, 48000.0));
    assert!(text.starts_with("GraphicEQ: 20 ") && took < seconds(3.0), "{took:?}");
    let files: Vec<&str> = std::iter::repeat_n(meas.as_str(), 2000).collect();
    let (c, peak, _) = measured(|| load_curves(&Site::default(), &TargetAdjust::default(), &files, &target).unwrap());
    assert_eq!(c.n_files, 2000);
    assert!(peak < 64 << 20, "{peak}");
}

#[test]
fn ten_thousand_random_files_do_not_crash_it() {
    let real = sample(MEAS);
    let target = read_curve_file(&sample(TARGET)).unwrap();
    let pieces: [&[u8]; 24] = [
        b"0",
        b"1",
        b"5",
        b"9",
        b"20",
        b"1000",
        b".",
        b"-",
        b"+",
        b"e",
        b"E",
        b",",
        b";",
        b" ",
        b"\t",
        b"\n",
        b"\r",
        b"*",
        b"\0",
        b"Infinity",
        b"NaN",
        "\u{3000}".as_bytes(),
        b"\xff\xfe",
        b"\xc3",
    ];
    let mut rng = Rng(0x5eed);
    let t = Instant::now();
    for i in 0..10_000 {
        let bytes: Vec<u8> = match i % 3 {
            0 => (0..rng.below(3000)).map(|_| rng.next() as u8).collect(),
            1 => (0..rng.below(800)).flat_map(|_| pieces[rng.below(pieces.len())].to_vec()).collect(),
            _ => {
                let mut b = real.clone();
                for _ in 0..1 + rng.below(40) {
                    let at = rng.below(b.len());
                    match rng.below(3) {
                        0 => b[at] = rng.next() as u8,
                        1 => b.truncate(at),
                        _ => b.insert(at, pieces[rng.below(pieces.len())][0]),
                    }
                    if b.is_empty() {
                        break;
                    }
                }
                b
            }
        };
        everything(&bytes, &target);
    }
    println!("10,000 random files: {:.2} s", t.elapsed().as_secs_f64());
}

#[test]
fn results_go_out_as_json_with_null_for_what_is_not_a_number() {
    let meas = read_curve_file(&sample(MEAS)).unwrap();
    let target = read_curve_file(&sample(TARGET)).unwrap();
    let c = load_curves(&Site::default(), &TargetAdjust::default(), &[&meas], &target).unwrap();
    let json = serde_json::to_string(&c).unwrap();
    let back: curves::Curves = serde_json::from_str(&json).unwrap();
    assert_eq!(back.meas.len(), 480);
    assert!(back.meas.iter().zip(&c.meas).all(|(a, b)| (a - b).abs() < 1e-9));
    let preview = preview_curve(&Site::default(), &[&read_curve_file(b"20 80\n1000 -Infinity\n").unwrap()]).unwrap();
    let json = serde_json::to_string(&preview).unwrap();
    assert!(json.contains("null") && !json.contains("inf") && !json.contains("NaN"), "{}", &json[..80]);
    let site: Site = serde_json::from_str(r#"{"scale_smoothing":0.2,"smooth_level":3,"normalization":"Hz~","norm_hz":500,"norm_db":60,"phon_table":"ISO 226:2023","sample_rate":48000}"#).unwrap();
    assert_eq!(site, Site::default());
    let phon: Site = serde_json::from_str(
        r#"{"scale_smoothing":0.2,"smooth_level":3,"normalization":"dB","norm_hz":500,"sample_rate":48000}"#,
    )
    .unwrap();
    assert_eq!((phon.normalization, phon.norm_db), (Leveling::Phon, 60.0));
    let odd: Site = serde_json::from_str(r#"{"scale_smoothing":0.2,"smooth_level":3,"normalization":"dB","norm_hz":500,"phon_table":"ISO 226:1987","sample_rate":48000}"#).unwrap();
    assert_eq!(odd.phon_table, curves::LoudnessTable::Iso2023);
    assert!(serde_json::from_str::<Site>(
        r#"{"scale_smoothing":0.2,"smooth_level":3,"normalization":"phon","norm_hz":500,"sample_rate":48000}"#
    )
    .is_err());
}
