//! drawn_numbers <fonts folder>
//!     For rust\tools\record_auto_fixtures.py: the automatic read's drawn numbers (tracer::auto::digits) over a pipe,
//!     so python-final's drawn_labels can be recorded with them in place of Qt's. Reads "text<TAB>font<TAB>px" lines
//!     from stdin and answers each with "height width" and a line end, then height × width bytes of ink (0 paper to
//!     255 ink), row by row; "0 0" when nothing is drawn. The fonts folder is given (Windows' Fonts folder).

use std::io::{BufRead, Write};
use std::path::PathBuf;

use tracer::auto::Drawer;

fn main() {
    let run = || -> Result<(), String> {
        let folder = std::env::args().nth(1).map(PathBuf::from).ok_or("use: drawn_numbers <fonts folder>")?;
        let drawer = Drawer::from_folder(&folder)?;
        let mut out = std::io::BufWriter::new(std::io::stdout().lock());
        for line in std::io::stdin().lock().lines() {
            let line = line.map_err(|e| e.to_string())?;
            let mut parts = line.split('\t');
            let (Some(text), Some(font), Some(px)) = (parts.next(), parts.next(), parts.next()) else {
                return Err(format!("not a request: {line:?}"));
            };
            let px: u32 = px.trim().parse().map_err(|_| format!("not a size: {px:?}"))?;
            match drawer.number(text, font, px) {
                Some(d) => {
                    writeln!(out, "{} {}", d.height, d.width).map_err(|e| e.to_string())?;
                    out.write_all(&d.ink).map_err(|e| e.to_string())?;
                }
                None => writeln!(out, "0 0").map_err(|e| e.to_string())?,
            }
            out.flush().map_err(|e| e.to_string())?;
        }
        Ok(())
    };
    if let Err(e) = run() {
        eprintln!("drawn_numbers: {e}");
        std::process::exit(1);
    }
}
