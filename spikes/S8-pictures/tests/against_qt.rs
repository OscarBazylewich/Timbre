//! Spike S8's checks: every picture whose reading by 1.7.17 was recorded (qt\records.json, made by
//! record_pictures.py in a copy of python-final: open_file, then prepared) read here, and DECISION.md's rules one by
//! one. A check that keeps a Python check's name has it character for character (tests\tracer\test_trace_load.py,
//! test_pictures_hostile.py).

use s8_pictures::qt::to8;
use s8_pictures::{CANT_READ, MAX_PIXELS, Picture, Refusal, name_and_jpeg, picture_mark, read, scaled_size};
use serde_json::Value;
use std::fmt::Debug;
use std::panic::catch_unwind;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Cases where the reading here differs from 1.7.17's on purpose (DECISION.md says why); each has its own check.
const DIFFERENT: &[&str] = &[
    "png-rgb16-trns.png",
    "jpg-cut.jpg",
    "bmp-cut.bmp",
    "gif-cut.gif",
    "tif-pal4.tif",
    "tif-graya-unassoc.tif",
    "tif-graya16.tif",
];

/// The cases of kinds that Qt reads and this reading refuses on purpose (DECISION.md): ICO, CUR, PBM, PGM, PPM,
/// PAM, TGA, SVG, XPM, XBM, WBMP and ICNS. Their own check.
const NOT_READ: &[&str] = &["other-", "ico-", "cur-", "pnm-", "tga-"];

fn on_purpose(name: &str) -> bool {
    DIFFERENT.contains(&name) || NOT_READ.iter().any(|p| name.starts_with(p))
}

/// The plain-words checks: each prints "ok name" or "FAIL name (detail)"; the test fails at its end, listing every
/// failed name.
struct Checks(Vec<String>);

impl Checks {
    fn check(&mut self, name: &str, ok: bool, detail: impl Debug) {
        if ok {
            println!("ok   {name}");
        } else {
            println!("FAIL {name}  ({detail:?})");
            self.0.push(name.to_owned());
        }
    }
}

impl Drop for Checks {
    fn drop(&mut self) {
        if !self.0.is_empty() && !std::thread::panicking() {
            panic!("{} check(s) failed: {:?}", self.0.len(), self.0);
        }
    }
}

fn here() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// One recorded case: its record, the picture file's bytes, and Qt's RGB picture (None when 1.7.17 refused it).
struct Case {
    name: String,
    rec: Value,
    bytes: Vec<u8>,
    qt: Option<Vec<u8>>,
}

impl Case {
    fn ours(&self) -> Result<Picture, Refusal> {
        read(&self.bytes, self.rec["max_pixels"].as_f64().expect("max_pixels"))
    }
}

/// Every case, read once for the test binary.
fn cases() -> &'static [Case] {
    static CASES: OnceLock<Vec<Case>> = OnceLock::new();
    CASES.get_or_init(|| {
        let text = std::fs::read_to_string(here().join("qt").join("records.json")).expect("qt\\records.json");
        let records: Value = serde_json::from_str(&text).expect("records.json is JSON");
        let mut out = Vec::new();
        for (name, rec) in records["cases"].as_object().expect("cases") {
            let file = rec["file"].as_str().expect("file");
            let bytes = std::fs::read(here().join("pictures").join(file)).expect("the case's picture");
            let qt = rec["rgb"]["png"]
                .as_str()
                .map(|png| image::open(here().join("qt").join(png)).expect("Qt's picture").to_rgb8().into_raw());
            out.push(Case { name: name.clone(), rec: rec.clone(), bytes, qt });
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
            let rgb = &c.rec["rgb"];
            let mark = picture_mark(&p);
            let mut wrong = Vec::new();
            if (p.width as u64, p.height as u64) != (rgb["w"].as_u64().unwrap(), rgb["h"].as_u64().unwrap()) {
                wrong.push(format!("size {}x{}", p.width, p.height));
            }
            if p.header.qt.name() != c.rec["qt"]["format"] {
                wrong.push(format!("format {} (Qt {})", p.header.qt.name(), c.rec["qt"]["format"]));
            }
            if p.rgb != *qt {
                let n = p.rgb.iter().zip(qt).filter(|(a, b)| a != b).count();
                wrong.push(format!("{n} bytes differ"));
            }
            if (u64::from(mark.2), u64::from(mark.3))
                != (rgb["crc32"].as_u64().unwrap(), rgb["adler32"].as_u64().unwrap())
            {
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

#[test]
fn every_picture_as_1_7_17_reads_it() {
    let mut c = Checks(Vec::new());
    for case in cases().iter().filter(|c| !on_purpose(&c.name)) {
        let d = difference(case);
        c.check(&format!("pictures: {} as 1.7.17 reads it", case.name), d.is_empty(), d);
    }
    c.check("pictures: the records hold every kind of case", cases().len() >= 160, cases().len());
}

#[test]
fn kinds_and_forms() {
    let mut c = Checks(Vec::new());
    for (kind, prefix) in
        [("PNG", "png-"), ("JPEG", "jpg-"), ("GIF", "gif-"), ("WebP", "webp-"), ("TIFF", "tif-"), ("BMP", "bmp-")]
    {
        c.check(
            &format!("pictures: every form of {kind} gives 1.7.17's RGB pixels, byte for byte"),
            differing(prefix, |_| true).is_empty(),
            differing(prefix, |_| true),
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
    c.check(
        "pictures: a JPEG with stray bytes before a marker is read as 1.7.17 reads it (libjpeg skips them)",
        unlike_qt(&stray).is_empty(),
        unlike_qt(&stray),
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
    c.check(
        "pictures: a BMP's alpha mask counts only for 32-bit pictures and 16-bit bit fields, and a 32-bit picture without bit fields takes its colours from their usual bytes, as in 1.7.17",
        unlike_qt(&masks).is_empty(),
        unlike_qt(&masks),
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
        wrong,
    );
    let alpha16 =
        ["tif-rgba16-assoc.tif", "tif-rgba16-unassoc.tif", "tif-rgba16-unspecified.tif", "tif-rgba16-noextra.tif"];
    c.check(
        "pictures: a 16-bit RGBA TIFF keeps 1.7.17's alpha for each ExtraSamples (premultiplied, straight, unspecified, none)",
        unlike_qt(&alpha16).is_empty(),
        unlike_qt(&alpha16),
    );
    let gifs = ["gif-screen0.gif", "gif-screen0-offset.gif", "gif-frame-beyond.gif"];
    c.check(
        "pictures: a GIF whose screen is 0 × 0 takes its first frame's corner, and a first frame past the screen is cut, as in 1.7.17",
        unlike_qt(&gifs).is_empty() && gifs.iter().all(|n| case(n).qt.is_some()),
        unlike_qt(&gifs),
    );
    c.check(
        "pictures: a BigTIFF is read as 1.7.17 reads it",
        unlike_qt(&["tif-bigtiff.tif"]).is_empty() && case("tif-bigtiff.tif").qt.is_some(),
        unlike_qt(&["tif-bigtiff.tif"]),
    );
    let named = ["png-named.jpg", "png-named.txt", "png-no-suffix", "jpg-named.png", "jpg-named.jfif"];
    let wrong: Vec<_> = named.iter().map(|n| (n, difference(case(n)))).filter(|(_, d)| !d.is_empty()).collect();
    c.check("pictures: a picture is read by what it holds, whatever its file's suffix", wrong.is_empty(), wrong);
}

#[test]
fn name_and_jpeg_mark() {
    let mut c = Checks(Vec::new());
    let wrong: Vec<_> = cases()
        .iter()
        .filter(|k| !k.rec["name"].is_null())
        .filter_map(|k| {
            let file = k.rec["file"].as_str().unwrap();
            let got = name_and_jpeg(file);
            let want = (k.rec["name"].as_str().unwrap().to_owned(), k.rec["jpeg"].as_bool().unwrap());
            (got != want).then_some((file, got, want))
        })
        .collect();
    c.check(
        "tracer: the picture's name is its file's without the suffix; .jpg, .jpeg and .jfif mark a JPEG",
        wrong.is_empty(),
        wrong,
    );
    c.check(
        "tracer: the suffix is Python's: from the last dot, not a name of dots only",
        name_and_jpeg("C:\\a.b\\graph.v2.JPEG") == ("graph.v2".into(), true)
            && name_and_jpeg("...jpg") == ("...jpg".into(), false)
            && name_and_jpeg("..x.jfif") == ("..x".into(), true),
        name_and_jpeg("C:\\a.b\\graph.v2.JPEG"),
    );
}

#[test]
fn refused_pictures() {
    let mut c = Checks(Vec::new());
    let words: Vec<_> = cases().iter().filter(|k| k.qt.is_none()).map(|k| (k.name.as_str(), &k.rec["said"])).collect();
    let all_same = words.iter().all(|(_, s)| s[0] == "warning" && s[1] == "Trace" && s[2] == CANT_READ);
    c.check("tracer: a file that is not a picture: the message says so", all_same && words.len() >= 18, &words);
    let not_pictures = ["bad-words.png", "bad-empty.png", "bad-noise.jpg", "bad-png-zero.png"];
    let refused = not_pictures.iter().all(|n| case(n).ours().err() == Some(Refusal::NotAPicture));
    c.check("pictures: words, an empty file, noise and a picture of no pixels are no picture", refused, not_pictures);
    let broken = ["bad-png-cut.png", "bad-png-crc.png", "webp-cut.webp", "tif-cut.tif"];
    let refused = broken.iter().all(|n| matches!(case(n).ours(), Err(Refusal::Broken(_)) | Err(Refusal::NotAPicture)));
    c.check(
        "pictures: a cut PNG, WebP or TIFF and a PNG with a broken check sum are refused, as 1.7.17 does",
        refused,
        broken,
    );
}

#[test]
fn size_limit() {
    let mut c = Checks(Vec::new());
    let bomb = case("huge-png-30000.png");
    c.check(
        "pictures: a picture whose header claims 30,000 × 30,000 pixels is said as not readable, the app goes on",
        bomb.ours().err() == Some(Refusal::TooLarge) && bomb.rec["said"][2] == CANT_READ,
        bomb.ours().err(),
    );
    // (Qt's own words when its limit refuses a header, kept by the records. A PNG at the largest size passes the
    // limit and fails for its missing pixels, as here; BMP and GIF headers of 30,000 Qt's readers refuse earlier)
    let limit =
        |k: &Case| k.rec["warnings"].as_array().unwrap().iter().any(|w| w.as_str().unwrap().contains("Rejecting"));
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
        wrong,
    );
    // (the size in bytes of such a header overflowed 64 bits: a build that checks stopped there, one that doesn't
    // took a size under the limit)
    let vast = ["vast-png-2147483648.png", "vast-png-4294967295.png", "vast-bmp.bmp", "vast-tif.tif"];
    let wrong: Vec<_> = vast
        .iter()
        .map(|n| (n, catch_unwind(|| case(n).ours()).map(|r| r.err()), case(n).qt.is_some()))
        .filter(|(_, ours, by_qt)| *by_qt || !matches!(ours, Ok(Some(Refusal::TooLarge))))
        .collect();
    c.check(
        "pictures: a header whose sides are near 2^32 is refused, as 1.7.17 refuses it, without stopping the reading",
        wrong.is_empty(),
        wrong,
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
        wrong,
    );
}

#[test]
fn hostile_changes() {
    let mut c = Checks(Vec::new());
    // (each small picture cut at 7 places, and its first 48 bytes changed: one byte to 0 or 255, or two bytes 4
    // apart to 255, as the top bytes of a width and a height)
    let small: Vec<&Case> = cases()
        .iter()
        .filter(|k| {
            k.rec["max_pixels"] == 16e6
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
    // (a changed size often makes a valid picture of a few million pixels: the variants go to 8 threads, a few at
    // a time)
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
                            if catch_unwind(|| read(&v, MAX_PIXELS)).is_err() {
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
        (tried, stopped),
    );
}

#[test]
fn exif_orientation_not_applied() {
    let mut c = Checks(Vec::new());
    let same_as = |a: &str, b: &str| {
        let (x, y) = (case(a).ours().unwrap(), case(b).ours().unwrap());
        (x.width, x.height, x.rgb) == (y.width, y.height, y.rgb)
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
    let seen = ["jpg-exif6.jpg", "tif-orient6.tif"].iter().all(|n| case(n).rec["reader"]["transformation"] == 4);
    c.check(
        "pictures: EXIF orientation is not applied, as 1.7.17 doesn't (JPEG, PNG, TIFF, WebP)",
        wrong.is_empty() && seen,
        wrong,
    );
}

#[test]
fn transparent_parts_white() {
    let mut c = Checks(Vec::new());
    let wrong = differing("", |k| k.rec["qt"]["alpha"] == true);
    let count = cases().iter().filter(|k| k.rec["qt"]["alpha"] == true).count();
    c.check(
        "pictures: transparent parts become white, with Qt's roundings (PNG, GIF, WebP, TIFF, BMP)",
        wrong.is_empty() && count >= 30,
        (count, wrong),
    );
    let full = case("png-rgba8.png").ours().unwrap();
    let clear = full.rgb.chunks(3).zip(0..).filter(|(_, i)| i % 256 == 0).all(|(p, _)| p == [255, 255, 255]);
    c.check("pictures: a fully transparent pixel is white", clear, &full.rgb[..3]);
}

#[test]
fn first_frame() {
    let mut c = Checks(Vec::new());
    let wrong: Vec<_> = ["gif-anim.gif", "gif-anim-opaque.gif", "gif-anim-full.gif", "webp-anim.webp"]
        .iter()
        .map(|n| (n, difference(case(n))))
        .filter(|(_, d)| !d.is_empty())
        .collect();
    c.check(
        "pictures: an animated GIF or WebP gives its first frame; around a smaller first GIF frame, white, or the background colour when it has no transparent colour",
        wrong.is_empty(),
        wrong,
    );
}

#[test]
fn the_16_mp_scale() {
    let mut c = Checks(Vec::new());
    let scaled = |k: &Case| k.rec["max_pixels"].as_f64() != Some(16e6);
    let wrong = differing("scale-", scaled);
    let count = cases().iter().filter(|k| scaled(k)).count();
    c.check(
        "pictures: a picture over MAX_PIXELS is scaled down to 1.7.17's pixels, byte for byte (RGB32 to half and past it, the other formats, rows wider than 2048)",
        wrong.is_empty() && count >= 20,
        (count, wrong),
    );
    c.check(
        "pictures: the scaled size is rgb_of's, Python's round() taking a tie to the even number",
        scaled_size(125, 32, 1000.0) == (62, 16)
            && scaled_size(6000, 4000, 16e6) == (4899, 3266)
            && scaled_size(4000, 4000, 16e6) == (4000, 4000)
            && scaled_size(1, 1, 16e6) == (1, 1),
        scaled_size(125, 32, 1000.0),
    );
}

#[test]
fn same_picture_mark() {
    let mut c = Checks(Vec::new());
    let read_ones: Vec<&Case> = cases().iter().filter(|k| k.qt.is_some() && !on_purpose(&k.name)).collect();
    let wrong: Vec<_> = read_ones
        .iter()
        .filter(|k| {
            let m = picture_mark(&k.ours().unwrap());
            (u64::from(m.2), u64::from(m.3))
                != (k.rec["rgb"]["crc32"].as_u64().unwrap(), k.rec["rgb"]["adler32"].as_u64().unwrap())
        })
        .map(|k| &k.name)
        .collect();
    c.check(
        "tracer: the same-picture mark (the size, CRC-32 and Adler-32 of the RGB) is 1.7.17's",
        wrong.is_empty(),
        wrong,
    );
}

#[test]
fn where_it_differs() {
    let mut c = Checks(Vec::new());
    // (1.7.17 reads a 16-bit RGB PNG with a transparent colour as 8-byte pixels: scrambled, and not the same twice)
    let trns = case("png-rgb16-trns.png");
    let truth: Vec<u8> = image::load_from_memory(&trns.bytes)
        .unwrap()
        .to_rgba16()
        .pixels()
        .flat_map(|p| p.0[..3].iter().map(|v| to8(*v) as u8).collect::<Vec<_>>())
        .collect();
    c.check(
        "pictures: a 16-bit PNG with a transparent colour gives its true colours (1.7.17's are scrambled)",
        trns.ours().map(|p| p.rgb == truth).unwrap_or(false),
        trns.ours().err(),
    );
    let cut = case("jpg-cut.jpg");
    let (ours, qt) = (cut.ours().unwrap().rgb, cut.qt.clone().unwrap());
    let row = 83 * 3;
    c.check(
        "pictures: a cut JPEG gives 1.7.17's rows above the cut and gray at the end; the block rows at the cut differ",
        ours[..31 * row] == qt[..31 * row] && ours[49 * row..] == qt[49 * row..] && ours[ours.len() - 3..] == [128; 3],
        (),
    );
    let broken = ["bmp-cut.bmp", "gif-cut.gif", "tif-pal4.tif", "tif-graya-unassoc.tif", "tif-graya16.tif"];
    c.check(
        "pictures: a cut BMP or GIF and a TIFF of 4 bits a sample or of gray with alpha are refused (1.7.17 showed what it had, or read them)",
        broken.iter().all(|n| matches!(case(n).ours(), Err(Refusal::Broken(_))) && case(n).qt.is_some()),
        broken.map(|n| case(n).ours().err()),
    );
    let not_read: Vec<&Case> = cases().iter().filter(|k| NOT_READ.iter().any(|p| k.name.starts_with(p))).collect();
    let read_here: Vec<&String> =
        not_read.iter().filter(|k| k.ours().err() != Some(Refusal::NotAPicture)).map(|k| &k.name).collect();
    let by_qt = not_read.iter().filter(|k| k.qt.is_some()).count();
    c.check(
        "pictures: ICO, CUR, PBM, PGM, PPM, PAM, TGA, SVG, XPM, XBM, WBMP and ICNS files are refused (1.7.17 read most of them; the image crate reads none of them as 1.7.17 does, or can't read them)",
        read_here.is_empty() && by_qt >= 18,
        (read_here, by_qt),
    );
}

#[test]
fn the_files_kept_small() {
    let mut c = Checks(Vec::new());
    let size = |dir: &str| -> (u64, Vec<PathBuf>) {
        let entries: Vec<PathBuf> = std::fs::read_dir(here().join(dir)).unwrap().map(|e| e.unwrap().path()).collect();
        (entries.iter().map(|p| p.metadata().unwrap().len()).sum(), entries)
    };
    let ((pictures, files), (qt, outputs)) = (size("pictures"), size("qt"));
    c.check(
        "pictures: the committed test pictures and records hold under 2 MB",
        pictures + qt < 2_000_000,
        pictures + qt,
    );
    let named: Vec<String> = cases().iter().filter_map(|k| k.rec["rgb"]["png"].as_str().map(String::from)).collect();
    let stray: Vec<_> = outputs
        .iter()
        .filter_map(|p| p.file_name()?.to_str().map(String::from))
        .filter(|n| n != "records.json" && !named.contains(n))
        .collect();
    let unrecorded: Vec<_> = files
        .iter()
        .filter_map(|p| p.file_name()?.to_str().map(String::from))
        .filter(|n| !cases().iter().any(|k| k.rec["file"] == *n.as_str()))
        .collect();
    c.check(
        "pictures: every file in qt\\ is a record's, and every picture has its record",
        stray.is_empty() && unrecorded.is_empty(),
        (stray, unrecorded),
    );
}
