//! s9-digits serve [nearest|whole|exact] [kern|nokern] [gamma] [outline px]
//!     For the Python measurements (measure.py): reads "text<TAB>font<TAB>px" lines from stdin and answers each
//!     with "height width" and a line end, then height x width bytes of ink (0 paper to 255 ink), row by row;
//!     "0 0" when nothing is drawn. The look defaults to Look::CHOSEN, the outlines to fontdue's 40 px.
//! s9-digits table
//!     How large the drawn numbers would be as shipped data: every number drawn_labels asks for on a graph up to
//!     about 4,200 px wide (-40 to 140 dB in steps of 5) in the four fonts at 15 to 54 pixels.

use s9_digits::{Drawer, FONTS, Look, Pen};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

/// Windows' font folder: %WINDIR%\Fonts. (The spike's own: in the app it comes from base's places or winsys,
/// DECISION.md's rule 2.)
fn windows_fonts() -> PathBuf {
    let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    Path::new(&windir).join("Fonts")
}

/// The look and fontdue's outline size from serve's arguments.
fn look_of(args: &[String]) -> Result<(Look, Option<f32>), String> {
    let mut look = Look::CHOSEN;
    if let Some(pen) = args.first() {
        look.pen = match pen.as_str() {
            "nearest" => Pen::Nearest,
            "whole" => Pen::Whole,
            "exact" => Pen::Exact,
            other => return Err(format!("unknown pen {other:?}")),
        };
    }
    if let Some(kern) = args.get(1) {
        look.kerning = kern == "kern";
    }
    if let Some(gamma) = args.get(2) {
        look.gamma = gamma.parse().map_err(|_| format!("not a gamma: {gamma:?}"))?;
    }
    let outline = match args.get(3) {
        Some(px) => Some(px.parse().map_err(|_| format!("not an outline size: {px:?}"))?),
        None => None,
    };
    Ok((look, outline))
}

fn serve(drawer: &Drawer, look: Look) -> Result<(), String> {
    let stdin = std::io::stdin();
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = line.map_err(|e| e.to_string())?;
        let mut parts = line.split('\t');
        let (Some(text), Some(font), Some(px)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(format!("not a request: {line:?}"));
        };
        let px: u32 = px.trim().parse().map_err(|_| format!("not a size: {px:?}"))?;
        match drawer.number(text, font, px, look) {
            Some(d) => {
                writeln!(out, "{} {}", d.height, d.width).map_err(|e| e.to_string())?;
                out.write_all(&d.ink).map_err(|e| e.to_string())?;
            }
            None => writeln!(out, "0 0").map_err(|e| e.to_string())?,
        }
        out.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn table(drawer: &Drawer) {
    let (mut count, mut bytes) = (0usize, 0usize);
    let start = std::time::Instant::now();
    for v in (-40..=140).step_by(5) {
        for (font, _) in FONTS {
            for px in 15..=54 {
                if let Some(d) = drawer.number(&v.to_string(), font, px, Look::CHOSEN) {
                    count += 1;
                    bytes += d.ink.len() + 4;
                }
            }
        }
    }
    println!("{count} numbers, {bytes} bytes (one byte a value, 4 for the size), drawn in {:?}", start.elapsed());
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let run = || -> Result<(), String> {
        match args.first().map(String::as_str) {
            Some("serve") => {
                let (look, outline) = look_of(&args[1..])?;
                let drawer = match outline {
                    Some(px) => Drawer::prepared_for(&windows_fonts(), px)?,
                    None => Drawer::from_folder(&windows_fonts())?,
                };
                serve(&drawer, look)
            }
            Some("table") => {
                table(&Drawer::from_folder(&windows_fonts())?);
                Ok(())
            }
            _ => Err("use: s9-digits serve [nearest|whole|exact] [kern|nokern] [gamma] [outline px] | s9-digits table"
                .into()),
        }
    };
    if let Err(e) = run() {
        eprintln!("s9-digits: {e}");
        std::process::exit(1);
    }
}
