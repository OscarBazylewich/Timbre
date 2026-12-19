//! Every recorded case against the reading here, one line each: Qt's result, this one's, and how far apart.
//!
//!     cargo run --release --example compare [part of a case's name]
//!
//! With S8_DUMP=<folder>, this reading's picture of each case is also saved there as a PNG, to compare by eye.

use s8_pictures::qt::{over_white, premultiply, to8};
use s8_pictures::{Refusal, picture_mark, read};
use serde_json::Value;
use std::path::Path;

/// The cases of kinds that Qt reads and this reading refuses (DECISION.md): ICO, CUR, PBM, PGM, PPM, PAM, TGA, SVG,
/// XPM, XBM, WBMP, ICNS.
const NOT_READ: &[&str] = &["other-", "ico-", "cur-", "pnm-", "tga-"];

fn main() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let records: Value =
        serde_json::from_str(&std::fs::read_to_string(here.join("qt").join("records.json")).unwrap()).unwrap();
    let only = std::env::args().nth(1).unwrap_or_default();
    let (mut same, mut total) = (0, 0);
    for (case, rec) in records["cases"].as_object().unwrap() {
        if !case.contains(&only) {
            continue;
        }
        total += 1;
        let file = rec["file"].as_str().unwrap();
        let bytes = std::fs::read(here.join("pictures").join(file)).unwrap();
        let ours = read(&bytes, rec["max_pixels"].as_f64().unwrap());
        let line = match (&rec["rgb"], ours) {
            (Value::Null, Err(r)) => {
                same += 1;
                let alone = if NOT_READ.iter().any(|p| case.starts_with(p)) {
                    match alone(&bytes) {
                        Ok(img) => format!("; image alone reads it, {}x{}", img.width(), img.height()),
                        Err(e) => format!("; image alone can't ({e})"),
                    }
                } else {
                    String::new()
                };
                format!("both refuse ({r:?}){alone}")
            }
            (Value::Null, Ok(p)) => format!("QT REFUSES, here {}x{} {}", p.width, p.height, p.header.qt.name()),
            (want, Err(Refusal::NotAPicture)) if NOT_READ.iter().any(|p| case.starts_with(p)) => format!(
                "not read here; Qt {} {}; image alone: {}",
                want["w"],
                rec["qt"]["format"],
                image_alone(&bytes, &here.join("qt").join(want["png"].as_str().unwrap()))
            ),
            (want, Err(r)) => format!("HERE REFUSED {r:?}; Qt {}x{} {}", want["w"], want["h"], rec["qt"]["format"]),
            (want, Ok(p)) => {
                let img = image::open(here.join("qt").join(want["png"].as_str().unwrap())).unwrap().to_rgb8();
                let fmt = if rec["qt"]["format"] == p.header.qt.name() {
                    String::new()
                } else {
                    format!(" FORMAT {} here, Qt {}", p.header.qt.name(), rec["qt"]["format"])
                };
                if (img.width() as usize, img.height() as usize) != (p.width, p.height) {
                    format!("SIZE {}x{} here, Qt {}x{}{fmt}", p.width, p.height, img.width(), img.height())
                } else {
                    let diffs: Vec<i32> =
                        img.as_raw().iter().zip(&p.rgb).map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs()).collect();
                    let n = diffs.iter().filter(|d| **d > 0).count();
                    if let Ok(dir) = std::env::var("S8_DUMP") {
                        let path = Path::new(&dir).join(format!("{case}.png"));
                        image::save_buffer(path, &p.rgb, p.width as u32, p.height as u32, image::ColorType::Rgb8)
                            .unwrap();
                    }
                    let mark = picture_mark(&p);
                    let mark_ok = (u64::from(mark.2), u64::from(mark.3))
                        == (want["crc32"].as_u64().unwrap(), want["adler32"].as_u64().unwrap());
                    if n == 0 && mark_ok {
                        same += 1;
                        format!("same{fmt}")
                    } else {
                        let max = diffs.iter().max().unwrap();
                        let mean = diffs.iter().map(|d| f64::from(*d)).sum::<f64>() / diffs.len() as f64;
                        format!("DIFF {n} of {} bytes, max {max}, mean {mean:.3}{fmt}", diffs.len())
                    }
                }
            }
        };
        println!("{case:40} {line}");
    }
    println!("{same} of {total} the same as Qt");
}

/// A file of a kind the reader leaves out, read by image alone (a TGA found by its 2.0 footer, as Qt finds it).
fn alone(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    let kind = match image::guess_format(bytes) {
        Ok(kind) => kind,
        Err(_) if bytes.ends_with(b"TRUEVISION-XFILE.\0") => image::ImageFormat::Tga,
        Err(e) => return Err(e.to_string()),
    };
    image::load_from_memory_with_format(bytes, kind).map_err(|e| e.to_string())
}

/// A kind the reader leaves out, read by image alone (the white and Qt's premultiplication added): how far from Qt.
fn image_alone(bytes: &[u8], qt_png: &Path) -> String {
    let img = match alone(bytes) {
        Ok(img) => img,
        Err(e) => return format!("can't ({e})"),
    };
    let rgb: Vec<u8> = if img.color() == image::ColorType::L16 {
        img.to_luma16().pixels().flat_map(|p| [to8(p.0[0]) as u8; 3]).collect()
    } else {
        img.to_rgba8()
            .pixels()
            .flat_map(|p| {
                let [r, g, b, a] = p.0.map(u32::from);
                over_white(premultiply((a << 24) | (r << 16) | (g << 8) | b))
            })
            .collect()
    };
    let want = image::open(qt_png).unwrap().to_rgb8();
    let n = want.as_raw().iter().zip(&rgb).filter(|(a, b)| a != b).count();
    if want.as_raw().len() != rgb.len() {
        "another size".into()
    } else if n == 0 {
        "the same".into()
    } else {
        format!("{n} bytes differ")
    }
}
