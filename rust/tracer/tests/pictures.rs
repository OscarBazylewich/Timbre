//! Pictures read as 1.7.17 reads them: every picture whose reading by 1.7.17 was recorded (fixtures\qt\records.json,
//! made by rust\tools\record_tracer_pictures.py in a copy of python-final: open_file, then prepared) read here, and
//! spike S8's rules one by one (spikes\S8-pictures\DECISION.md). A check that keeps a Python check's name has it
//! character for character (tests\tracer\test_trace_load.py, test_pictures_hostile.py).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use base::pyjson::Value;
use testkit::checks;
use tracer::picture::{
    CANT_READ, MAX_PIXELS, Picture, Refusal, Rgb, SYNC_PIXELS, name_and_jpeg, read, scaled_size, to8,
};

/// Cases where the reading here differs from 1.7.17's on purpose (DECISION.md says why); each has its own check.
const DIFFERENT: &[&str] = &[
    "png-rgb16-trns.png",
    "jpg-cut.jpg",
    "bmp-cut.bmp",
    "gif-cut.gif",
    "tif-pal4.tif",
    "tif-graya-unassoc.tif",
    "tif-graya16.tif",
    "tif-ycbcr.tif",
    "tif-ycbcr-22.tif",
    "tif-float16.tif",
];

/// The cases of kinds that Qt reads and this reading refuses on purpose (DECISION.md): ICO, CUR, PBM, PGM, PPM, PAM,
/// TGA, SVG, XPM, XBM, WBMP and ICNS. Their own check.
const NOT_READ: &[&str] = &["other-", "ico-", "cur-", "pnm-", "tga-"];

fn on_purpose(name: &str) -> bool {
    DIFFERENT.contains(&name) || NOT_READ.iter().any(|p| name.starts_with(p))
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures")
}

/// One recorded case: its record, the picture file's bytes, and Qt's RGB picture (None when 1.7.17 refused it).
struct Case {
    name: String,
    rec: &'static Value,
    bytes: Vec<u8>,
    qt: Option<Vec<u8>>,
}

impl Case {
    fn ours(&self) -> Result<Picture, Refusal> {
        read(&self.bytes, number(self.rec.at("max_pixels")))
    }

    fn has(&self, key: &str) -> bool {
        self.rec.get(key).is_some_and(|v| !v.is_null())
    }
}

trait Get {
    fn at(&self, key: &str) -> &Value;
}

impl Get for Value {
    fn at(&self, key: &str) -> &Value {
        self.get(key).unwrap_or(&Value::Null)
    }
}

impl std::ops::Index<&str> for Case {
    type Output = Value;
    fn index(&self, key: &str) -> &Value {
        self.rec.at(key)
    }
}

fn number(v: &Value) -> f64 {
    v.as_f64().expect("a number in the record")
}

fn whole(v: &Value) -> u64 {
    v.as_i64().and_then(|i| u64::try_from(i).ok()).expect("a whole number in the record")
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

/// Every case, read once for the test binary.
fn cases() -> &'static [Case] {
    static CASES: OnceLock<Vec<Case>> = OnceLock::new();
    CASES.get_or_init(|| {
        let records = testkit::fixture(&fixtures().join("qt").join("records.json"));
        let mut out = Vec::new();
        for (name, rec) in records.at("cases").as_dict().expect("cases") {
            let file = text(rec.at("file"));
            let bytes = std::fs::read(fixtures().join("pictures").join(file)).expect("the case's picture");
            let qt =
                rec.at("rgb").get("png").and_then(Value::as_str).map(|png| {
                    image::open(fixtures().join("qt").join(png)).expect("Qt's picture").to_rgb8().into_raw()
                });
            out.push(Case { name: name.clone(), rec, bytes, qt });
        }
        out
    })
}

fn case(name: &str) -> &'static Case {
    cases().iter().find(|c| c.name == name).unwrap_or_else(|| panic!("no case {name}"))
}

/// How a reading here differs from 1.7.17's, in a few words ("" when it doesn't).
fn difference(c: &Case) -> String {
    match (c.ours(), &c.qt) {
        (Err(_), None) => String::new(),
        (Err(r), Some(_)) => format!("refused here ({r:?}), read by 1.7.17"),
        (Ok(_), None) => "read here, refused by 1.7.17".into(),
        (Ok(p), Some(qt)) => {
            let rgb = &c["rgb"];
            let mark = p.rgb.mark();
            let mut wrong = Vec::new();
            if (p.rgb.width as u64, p.rgb.height as u64) != (whole(rgb.at("w")), whole(rgb.at("h"))) {
                wrong.push(format!("size {}x{}", p.rgb.width, p.rgb.height));
            }
            if p.header.qt.name() != text(c["qt"].at("format")) {
                wrong.push(format!("format {} (Qt {})", p.header.qt.name(), text(c["qt"].at("format"))));
            }
            if p.rgb.data != *qt {
                let n = p.rgb.data.iter().zip(qt).filter(|(a, b)| a != b).count();
                wrong.push(format!("{n} bytes differ"));
            }
            if (u64::from(mark.crc32), u64::from(mark.adler32)) != (whole(rgb.at("crc32")), whole(rgb.at("adler32"))) {
                wrong.push("the same-picture mark differs".into());
            }
            wrong.join(", ")
        }
    }
}

/// The cases whose names start with `prefix` and don't differ on purpose, with how each differs (none expected).
fn differing(prefix: &str, also: impl Fn(&Case) -> bool) -> Vec<(String, String)> {
    let chosen: Vec<&Case> =
        cases().iter().filter(|c| c.name.starts_with(prefix) && !on_purpose(&c.name) && also(c)).collect();
    assert!(!chosen.is_empty(), "no case for {prefix}");
    chosen.into_iter().map(|c| (c.name.clone(), difference(c))).filter(|(_, d)| !d.is_empty()).collect()
}

/// The named cases with how each differs from 1.7.17's reading (none expected; a missing case stops the test).
fn unlike_qt(names: &[&str]) -> Vec<(String, String)> {
    names.iter().map(|n| (n.to_string(), difference(case(n)))).filter(|(_, d)| !d.is_empty()).collect()
}

fn scaled(k: &Case) -> bool {
    number(&k["max_pixels"]) != MAX_PIXELS
}

#[test]
fn every_picture_as_1_7_17_reads_it() {
    let mut c = checks();
    for case in cases().iter().filter(|c| !on_purpose(&c.name)) {
        let d = difference(case);
        c.check(&format!("pictures: {} as 1.7.17 reads it", case.name), d.is_empty(), &d);
    }
    c.check("pictures: the records hold every kind of case", cases().len() >= 160, &cases().len());
}

#[test]
fn kinds_and_forms() {
    let mut c = checks();
    for (kind, prefix) in
        [("PNG", "png-"), ("JPEG", "jpg-"), ("GIF", "gif-"), ("WebP", "webp-"), ("TIFF", "tif-"), ("BMP", "bmp-")]
    {
        let wrong = differing(prefix, |_| true);
        c.check(
            &format!("pictures: every form of {kind} gives 1.7.17's RGB pixels, byte for byte"),
            wrong.is_empty(),
            &wrong,
        );
    }
    let stray = [
        "jpg-stray-after-soi.jpg",
        "jpg-stray-before-dqt.jpg",
        "jpg-stray-junk.jpg",
        "jpg-stray-before-sof.jpg",
        "jpg-stray-ff00.jpg",
        "jpg-stray-before-sos.jpg",
        "jpg-fill-ff.jpg",
    ];
    let wrong = unlike_qt(&stray);
    c.check(
        "pictures: a JPEG with stray bytes before a marker is read as 1.7.17 reads it (libjpeg skips them)",
        wrong.is_empty(),
        &wrong,
    );
    let masks = [
        "bmp-24-v4-alphamask.bmp",
        "bmp-24-v5-alphamask.bmp",
        "bmp-16-v5-alphamask.bmp",
        "bmp-16-v5-565masks.bmp",
        "bmp-32-v4-alpha.bmp",
        "bmp-32-v4-bitfields.bmp",
        "bmp-32-v5-swapped.bmp",
        "bmp-32-v5-swapped-bitfields.bmp",
    ];
    let wrong = unlike_qt(&masks);
    c.check(
        "pictures: a BMP's alpha mask counts only for 32-bit pictures and 16-bit bit fields, and a 32-bit picture without bit fields takes its colours from their usual bytes, as in 1.7.17",
        wrong.is_empty(),
        &wrong,
    );
    let refused = ["bmp-32-v2-bitfields.bmp", "bmp-32-v3-alpha.bmp", "bmp-32-v3-bitfields.bmp"];
    let os2 = ["bmp-24-os2v2.bmp", "bmp-8-os2v2.bmp"];
    let wrong: Vec<_> = refused
        .iter()
        .filter(|n| case(n).qt.is_some() || case(n).ours().is_ok())
        .map(|n| (n.to_string(), String::new()))
        .chain(unlike_qt(&os2))
        .chain(os2.iter().filter(|n| case(n).qt.is_none()).map(|n| (n.to_string(), "refused by Qt".into())))
        .collect();
    c.check(
        "pictures: BMP headers of 52 and 56 bytes are refused and OS/2 2.x headers of 64 bytes read, as 1.7.17 does",
        wrong.is_empty(),
        &wrong,
    );
    let alpha16 =
        ["tif-rgba16-assoc.tif", "tif-rgba16-unassoc.tif", "tif-rgba16-unspecified.tif", "tif-rgba16-noextra.tif"];
    let wrong = unlike_qt(&alpha16);
    c.check(
        "pictures: a 16-bit RGBA TIFF keeps 1.7.17's alpha for each ExtraSamples (premultiplied, straight, unspecified, none)",
        wrong.is_empty(),
        &wrong,
    );
    let gifs = ["gif-screen0.gif", "gif-screen0-offset.gif", "gif-frame-beyond.gif"];
    let wrong = unlike_qt(&gifs);
    c.check(
        "pictures: a GIF whose screen is 0 × 0 takes its first frame's corner, and a first frame past the screen is cut, as in 1.7.17",
        wrong.is_empty() && gifs.iter().all(|n| case(n).qt.is_some()),
        &wrong,
    );
    let wrong = unlike_qt(&["tif-bigtiff.tif"]);
    c.check(
        "pictures: a BigTIFF is read as 1.7.17 reads it",
        wrong.is_empty() && case("tif-bigtiff.tif").qt.is_some(),
        &wrong,
    );
    let named = ["png-named.jpg", "png-named.txt", "png-no-suffix", "jpg-named.png", "jpg-named.jfif"];
    let wrong: Vec<_> = named.iter().map(|n| (n, difference(case(n)))).filter(|(_, d)| !d.is_empty()).collect();
    c.check("pictures: a picture is read by what it holds, whatever its file's suffix", wrong.is_empty(), &wrong);
}

#[test]
fn name_and_jpeg_mark() {
    let mut c = checks();
    let wrong: Vec<_> = cases()
        .iter()
        .filter(|k| k.has("name"))
        .filter_map(|k| {
            let file = text(&k["file"]);
            let got = name_and_jpeg(file);
            let want = (text(&k["name"]).to_owned(), k["jpeg"].as_bool().expect("the JPEG mark"));
            (got != want).then_some((file, got, want))
        })
        .collect();
    c.check(
        "tracer: the picture's name is its file's without the suffix; .jpg, .jpeg and .jfif mark a JPEG",
        wrong.is_empty(),
        &wrong,
    );
    c.check(
        "tracer: the suffix is Python's: from the last dot, not a name of dots only",
        name_and_jpeg("C:\\a.b\\graph.v2.JPEG") == ("graph.v2".into(), true)
            && name_and_jpeg("...jpg") == ("...jpg".into(), false)
            && name_and_jpeg("..x.jfif") == ("..x".into(), true),
        &name_and_jpeg("C:\\a.b\\graph.v2.JPEG"),
    );
}

#[test]
fn refused_pictures() {
    let mut c = checks();
    let words: Vec<_> = cases().iter().filter(|k| k.qt.is_none()).map(|k| (k.name.as_str(), &k["said"])).collect();
    let all_same = words.iter().all(|(_, s)| {
        let s = s.as_list().map(Vec::as_slice).unwrap_or_default();
        s.len() == 3 && text(&s[0]) == "warning" && text(&s[1]) == "Trace" && text(&s[2]) == CANT_READ
    });
    c.check("tracer: a file that is not a picture: the message says so", all_same && words.len() >= 18, &words);
    let not_pictures = ["bad-words.png", "bad-empty.png", "bad-noise.jpg", "bad-png-zero.png"];
    let refused = not_pictures.iter().all(|n| case(n).ours().err() == Some(Refusal::NotAPicture));
    c.check("pictures: words, an empty file, noise and a picture of no pixels are no picture", refused, &not_pictures);
    let broken = ["bad-png-cut.png", "bad-png-crc.png", "webp-cut.webp", "tif-cut.tif"];
    let refused = broken.iter().all(|n| matches!(case(n).ours(), Err(Refusal::Broken(_)) | Err(Refusal::NotAPicture)));
    c.check(
        "pictures: a cut PNG, WebP or TIFF and a PNG with a broken check sum are refused, as 1.7.17 does",
        refused,
        &broken,
    );
}

#[test]
fn size_limit() {
    let mut c = checks();
    let bomb = case("huge-png-30000.png");
    c.check(
        "pictures: a picture whose header claims 30,000 × 30,000 pixels is said as not readable, the app goes on",
        bomb.ours().err() == Some(Refusal::TooLarge)
            && text(&bomb["said"].as_list().expect("its words")[2]) == CANT_READ,
        &bomb.ours().err(),
    );
    // (Qt's own words when its limit refuses a header, kept by the records. A PNG at the largest size passes the
    // limit and fails for its missing pixels, as here; BMP and GIF headers of 30,000 Qt's readers refuse earlier)
    let limit = |k: &Case| k["warnings"].as_list().expect("the warnings").iter().any(|w| text(w).contains("Rejecting"));
    let huge: Vec<&Case> = cases().iter().filter(|k| k.name.starts_with("huge-")).collect();
    let wrong: Vec<_> = huge
        .iter()
        .filter(|k| {
            let ours = k.ours().err();
            k.qt.is_some()
                || ours.is_none()
                || (limit(k) && ours != Some(Refusal::TooLarge))
                || (!limit(k) && k.name.starts_with("huge-png") && ours == Some(Refusal::TooLarge))
        })
        .map(|k| (&k.name, k.ours().err()))
        .collect();
    c.check(
        "pictures: Qt's size limit is kept (256 MB at 4 bytes a pixel, 8 for 16-bit colour): the largest PNG is read, a row more is refused, and a header of 30,000 of each kind is refused",
        wrong.is_empty() && huge.len() >= 12,
        &wrong,
    );
    // (the size in bytes of such a header overflowed 64 bits: a build that checks stopped there, one that doesn't
    // took a size under the limit)
    let vast = ["vast-png-2147483648.png", "vast-png-4294967295.png", "vast-bmp.bmp", "vast-tif.tif"];
    let wrong: Vec<_> = vast
        .iter()
        .map(|n| (n, std::panic::catch_unwind(|| case(n).ours()).map(|r| r.err()), case(n).qt.is_some()))
        .filter(|(_, ours, by_qt)| *by_qt || !matches!(ours, Ok(Some(Refusal::TooLarge))))
        .collect();
    c.check(
        "pictures: a header whose sides are near 2^32 is refused, as 1.7.17 refuses it, without stopping the reading",
        wrong.is_empty(),
        &wrong,
    );
    let over = ["wide-png-1000001.png", "png-tall-1000001.png", "jpg-wide-65501.jpg"];
    let wrong: Vec<_> = over
        .iter()
        .filter(|n| case(n).qt.is_some() || case(n).ours().err() != Some(Refusal::TooLarge))
        .map(|n| (n.to_string(), String::new()))
        .chain(unlike_qt(&["wide-png-1000000.png", "jpg-wide-65500.jpg"]))
        .collect();
    c.check(
        "pictures: a PNG side over 1,000,000 and a JPEG side over 65,500 are refused and the longest sides read, as 1.7.17 does (libpng's and libjpeg's limits)",
        wrong.is_empty() && case("jpg-wide-65500.jpg").qt.is_some(),
        &wrong,
    );
}

#[test]
fn hostile_changes() {
    let mut c = checks();
    // (each small picture cut at 7 places, and its first 48 bytes changed: one byte to 0 or 255, or two bytes 4 apart
    // to 255, as the top bytes of a width and a height)
    let small: Vec<&Case> = cases()
        .iter()
        .filter(|k| {
            !scaled(k)
                && k.bytes.len() <= 16_000
                && k.qt.as_ref().is_none_or(|q| q.len() <= 30_000)
                && !["huge-", "vast-", "wide-", "png-tall-", "jpg-wide-"].iter().any(|p| k.name.starts_with(p))
        })
        .collect();
    // (variant j of a file: the cuts first, then for each of the first 48 bytes: 0, 255, and 255 with the byte 4 on)
    let variant = |b: &[u8], j: usize| -> Vec<u8> {
        if j < 7 {
            return b[..b.len() * (j + 1) / 8].to_vec();
        }
        let (i, how) = ((j - 7) / 3, (j - 7) % 3);
        let mut x = b.to_vec();
        match how {
            0 => x[i] = 0,
            1 => x[i] = 255,
            _ if i + 4 < x.len() => (x[i], x[i + 4]) = (255, 255),
            _ => {}
        }
        x
    };
    let jobs: Vec<(&Case, usize)> =
        small.iter().flat_map(|k| (0..7 + 3 * k.bytes.len().min(48)).map(move |j| (*k, j))).collect();
    // (a changed size often makes a valid picture of a few million pixels: the variants go to 8 threads, a few at a
    // time)
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut stopped: Vec<String> = Vec::new();
    std::thread::scope(|s| {
        let workers: Vec<_> = (0..8)
            .map(|_| {
                s.spawn(|| {
                    let mut stopped = Vec::new();
                    loop {
                        let from = next.fetch_add(16, std::sync::atomic::Ordering::Relaxed);
                        for &(k, j) in jobs.get(from..(from + 16).min(jobs.len())).unwrap_or_default() {
                            let v = variant(&k.bytes, j);
                            if std::panic::catch_unwind(|| read(&v, MAX_PIXELS)).is_err() {
                                stopped.push(format!("{} ({j})", k.name));
                            }
                        }
                        if from >= jobs.len() {
                            return stopped;
                        }
                    }
                })
            })
            .collect();
        for w in workers {
            stopped.extend(w.join().expect("a worker of the check"));
        }
    });
    let tried = jobs.len();
    c.check(
        "pictures: cut pictures and pictures with header bytes changed are refused or read, and never stop the reading",
        stopped.is_empty() && tried > 10_000,
        &(tried, stopped),
    );
}

#[test]
fn a_decoder_that_stops() {
    let mut c = checks();
    // (byte 168, in the first frame's pixels, changed from 0x4b to 0x4a: image-webp 0.2.5 stops at one of its own
    // checks as it blends the frame, in a build with debug assertions, as every test build is; a release build reads
    // the file)
    let mut damaged = case("webp-anim.webp").bytes.clone();
    damaged[168] = 0x4a;
    let got = std::panic::catch_unwind(|| read(&damaged, MAX_PIXELS));
    let refused = matches!(&got, Ok(Err(Refusal::Broken(words))) if !words.is_empty());
    c.check(
        "pictures: a damaged animated WebP that stops the decoder is refused as a broken file, and the reading goes on",
        if cfg!(debug_assertions) { refused } else { got.is_ok() },
        &got.map(|r| r.map(|p| (p.rgb.width, p.rgb.height))).map_err(|_| "stopped"),
    );
}

#[test]
fn exif_orientation_not_applied() {
    let mut c = checks();
    let same_as = |a: &str, b: &str| match (case(a).ours(), case(b).ours()) {
        (Ok(x), Ok(y)) => x.rgb == y.rgb,
        _ => false,
    };
    let pairs = [
        ("jpg-exif2.jpg", "jpg-q90.jpg"),
        ("jpg-exif3.jpg", "jpg-q90.jpg"),
        ("jpg-exif6.jpg", "jpg-q90.jpg"),
        ("jpg-exif8.jpg", "jpg-q90.jpg"),
        ("png-exif6.png", "png-rgb8.png"),
        ("tif-orient6.tif", "tif-rgb.tif"),
        ("webp-exif6.webp", "webp-lossless.webp"),
    ];
    let wrong: Vec<_> = pairs.iter().filter(|(a, b)| !same_as(a, b)).collect();
    // (Qt saw the JPEG's and the TIFF's orientation, and turned nothing)
    let seen =
        ["jpg-exif6.jpg", "tif-orient6.tif"].iter().all(|n| case(n)["reader"].at("transformation").as_i64() == Some(4));
    c.check(
        "pictures: EXIF orientation is not applied, as 1.7.17 doesn't (JPEG, PNG, TIFF, WebP)",
        wrong.is_empty() && seen,
        &wrong,
    );
}

#[test]
fn transparent_parts_white() {
    let mut c = checks();
    let alpha = |k: &Case| k["qt"].at("alpha").as_bool() == Some(true);
    let wrong = differing("", alpha);
    let count = cases().iter().filter(|k| alpha(k)).count();
    c.check(
        "pictures: transparent parts become white, with Qt's roundings (PNG, GIF, WebP, TIFF, BMP)",
        wrong.is_empty() && count >= 30,
        &(count, wrong),
    );
    let full = case("png-rgba8.png").ours().expect("png-rgba8.png is read");
    let clear = full.rgb.data.chunks(3).zip(0..).filter(|(_, i)| i % 256 == 0).all(|(p, _)| p == [255, 255, 255]);
    c.check("pictures: a fully transparent pixel is white", clear, &&full.rgb.data[..3]);
    // (Qt holds a 1-bit PNG as Format_Mono, which has no alpha, but its reader gives the two colours of the colour
    // table the transparent colour's alpha: the spike took them for opaque)
    let ones = ["png-gray1-trns.png", "png-pal1-trns.png"];
    let wrong = unlike_qt(&ones);
    let white = ones
        .iter()
        .all(|n| case(n).ours().is_ok_and(|p| p.header.alpha && p.rgb.data.chunks(3).any(|px| px == [255, 255, 255])));
    c.check(
        "pictures: a 1-bit PNG with a transparent colour has its transparent parts white, as 1.7.17 draws them",
        wrong.is_empty() && white,
        &wrong,
    );
}

#[test]
fn first_frame() {
    let mut c = checks();
    let wrong = unlike_qt(&["gif-anim.gif", "gif-anim-opaque.gif", "gif-anim-full.gif", "webp-anim.webp"]);
    c.check(
        "pictures: an animated GIF or WebP gives its first frame; around a smaller first GIF frame, white, or the background colour when it has no transparent colour",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn the_16_mp_scale() {
    let mut c = checks();
    let wrong = differing("scale-", scaled);
    let count = cases().iter().filter(|k| scaled(k)).count();
    c.check(
        "pictures: a picture over MAX_PIXELS is scaled down to 1.7.17's pixels, byte for byte (RGB32 to half and past it, the other formats, rows wider than 2048)",
        wrong.is_empty() && count >= 20,
        &(count, wrong),
    );
    c.check(
        "pictures: the scaled size is rgb_of's, Python's round() taking a tie to the even number",
        scaled_size(125, 32, 1000.0) == (62, 16)
            && scaled_size(6000, 4000, 16e6) == (4899, 3266)
            && scaled_size(4000, 4000, 16e6) == (4000, 4000)
            && scaled_size(1, 1, 16e6) == (1, 1),
        &scaled_size(125, 32, 1000.0),
    );
    // (a side over 32,767 px: Qt's 16.16 fixed point can't hold its positions, so Qt fetches those pieces in floating
    // point; the spike wrapped the fixed point there, or stopped where overflows are checked)
    let wide: Vec<&Case> = cases().iter().filter(|k| k.name.starts_with("side-")).collect();
    let wrong: Vec<_> = wide
        .iter()
        .map(|k| (k.name.clone(), std::panic::catch_unwind(|| difference(k)).unwrap_or_else(|_| "stopped".into())))
        .filter(|(_, d)| !d.is_empty())
        .collect();
    c.check(
        "pictures: a picture with a side over 32,767 px is scaled to 1.7.17's pixels, byte for byte (Qt's floating-point fetch there, RGB32 and the other formats, wide and tall)",
        wrong.is_empty() && wide.iter().filter(|k| scaled(k)).count() >= 6,
        &wrong,
    );
}

#[test]
fn same_picture_mark() {
    let mut c = checks();
    let wrong: Vec<_> = cases()
        .iter()
        .filter(|k| k.qt.is_some() && !on_purpose(&k.name))
        .filter(|k| {
            let m = k.ours().map(|p| p.rgb.mark());
            m.map(|m| (u64::from(m.crc32), u64::from(m.adler32))).ok()
                != Some((whole(k["rgb"].at("crc32")), whole(k["rgb"].at("adler32"))))
        })
        .map(|k| &k.name)
        .collect();
    c.check(
        "tracer: the same-picture mark (the size, CRC-32 and Adler-32 of the RGB) is 1.7.17's",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn where_it_differs() {
    let mut c = checks();
    // (1.7.17 reads a 16-bit RGB PNG with a transparent colour as 8-byte pixels: scrambled, and not the same twice)
    let trns = case("png-rgb16-trns.png");
    let truth: Vec<u8> = image::load_from_memory(&trns.bytes)
        .expect("png-rgb16-trns.png")
        .to_rgba16()
        .pixels()
        .flat_map(|p| p.0[..3].iter().map(|v| to8(*v) as u8).collect::<Vec<_>>())
        .collect();
    c.check(
        "pictures: a 16-bit PNG with a transparent colour gives its true colours (1.7.17's are scrambled)",
        trns.ours().map(|p| p.rgb.data == truth).unwrap_or(false),
        &trns.ours().err(),
    );
    let cut = case("jpg-cut.jpg");
    let (ours, qt) = (cut.ours().expect("jpg-cut.jpg is read").rgb.data, cut.qt.clone().expect("Qt's cut JPEG"));
    let row = 83 * 3;
    c.check(
        "pictures: a cut JPEG gives 1.7.17's rows above the cut and gray at the end; the block rows at the cut differ",
        ours[..31 * row] == qt[..31 * row] && ours[49 * row..] == qt[49 * row..] && ours[ours.len() - 3..] == [128; 3],
        &(),
    );
    let broken = [
        "bmp-cut.bmp",
        "gif-cut.gif",
        "tif-pal4.tif",
        "tif-graya-unassoc.tif",
        "tif-graya16.tif",
        "tif-ycbcr.tif",
        "tif-ycbcr-22.tif",
        "tif-float16.tif",
    ];
    c.check(
        "pictures: a cut BMP or GIF, and a TIFF of 4 bits a sample, of gray with alpha, of YCbCr without compression or of 16-bit floats, are refused (1.7.17 showed what it had, or read them)",
        broken.iter().all(|n| matches!(case(n).ours(), Err(Refusal::Broken(_))) && case(n).qt.is_some()),
        &broken.map(|n| case(n).ours().err()),
    );
    let not_read: Vec<&Case> = cases().iter().filter(|k| NOT_READ.iter().any(|p| k.name.starts_with(p))).collect();
    let read_here: Vec<&String> =
        not_read.iter().filter(|k| k.ours().err() != Some(Refusal::NotAPicture)).map(|k| &k.name).collect();
    let by_qt = not_read.iter().filter(|k| k.qt.is_some()).count();
    c.check(
        "pictures: ICO, CUR, PBM, PGM, PPM, PAM, TGA, SVG, XPM, XBM, WBMP and ICNS files are refused (1.7.17 read most of them; the image crate reads none of them as 1.7.17 does, or can't read them)",
        read_here.is_empty() && by_qt >= 18,
        &(read_here, by_qt),
    );
}

#[test]
fn loads_at_once_or_in_a_thread() {
    let mut c = checks();
    let at = |w: usize, h: usize| Rgb::filled(w, h, [255, 255, 255]).loads_in_a_thread();
    c.check(
        "tracer: a picture of SYNC_PIXELS or less (the sample graph, 1200 x 720) loads at once, a larger one in a thread",
        SYNC_PIXELS == 1_000_000 && !at(1200, 720) && !at(1000, 1000) && at(1001, 1000) && at(1600, 960),
        &SYNC_PIXELS,
    );
}

#[test]
fn the_files_kept_small() {
    let mut c = checks();
    let size = |dir: &str| -> (u64, Vec<PathBuf>) {
        let entries: Vec<PathBuf> = std::fs::read_dir(fixtures().join(dir))
            .expect("a fixtures folder")
            .map(|e| e.expect("a file of the folder").path())
            .collect();
        (entries.iter().map(|p| p.metadata().map(|m| m.len()).unwrap_or(0)).sum(), entries)
    };
    let ((pictures, files), (qt, outputs)) = (size("pictures"), size("qt"));
    c.check(
        "pictures: the committed test pictures and records hold under 2 MB",
        pictures + qt < 2_000_000,
        &(pictures + qt),
    );
    let named: Vec<String> =
        cases().iter().filter_map(|k| k["rgb"].get("png").and_then(Value::as_str).map(String::from)).collect();
    let stray: Vec<_> = outputs
        .iter()
        .filter_map(|p| p.file_name()?.to_str().map(String::from))
        .filter(|n| n != "records.json" && !named.contains(n))
        .collect();
    let unrecorded: Vec<_> = files
        .iter()
        .filter_map(|p| p.file_name()?.to_str().map(String::from))
        .filter(|n| !cases().iter().any(|k| text(&k["file"]) == n))
        .collect();
    c.check(
        "pictures: every file in qt\\ is a record's, and every picture has its record",
        stray.is_empty() && unrecorded.is_empty(),
        &(stray, unrecorded),
    );
}
