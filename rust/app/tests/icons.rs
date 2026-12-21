//! The app's icon (SH-IC-01, SW-148), recorded once from python-final by rust\tools\record_icons.py: icons\icon.ico
//! (tauri-build puts it in the exe; X1's shortcuts and Setup use it) and the blue and grey pictures at each size (the
//! tray's, R17).

use std::path::PathBuf;

use testkit::checks;

const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

fn icons() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("icons")
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// (width, height) of a PNG, from its header.
fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    (png.len() > 24 && png.starts_with(b"\x89PNG\r\n\x1a\n")).then(|| {
        (
            u32::from_be_bytes([png[16], png[17], png[18], png[19]]),
            u32::from_be_bytes([png[20], png[21], png[22], png[23]]),
        )
    })
}

#[test]
fn the_icon_file_holds_the_blue_icon_at_each_size() {
    let mut c = checks();
    let ico = std::fs::read(icons().join("icon.ico")).unwrap_or_default();
    let mut entries = Vec::new();
    if ico.len() >= 6 && u16_at(&ico, 2) == 1 {
        for i in 0..usize::from(u16_at(&ico, 4)) {
            let at = 6 + 16 * i;
            let (w, h) = (u32::from(ico[at]), u32::from(ico[at + 1]));
            let (size, offset) = (u32_at(&ico, at + 8) as usize, u32_at(&ico, at + 12) as usize);
            let png = ico.get(offset..offset + size).unwrap_or_default().to_vec();
            entries.push((if w == 0 { 256 } else { w }, if h == 0 { 256 } else { h }, png));
        }
    }
    let blue: Vec<Vec<u8>> =
        SIZES.iter().map(|s| std::fs::read(icons().join(format!("blue-{s}.png"))).unwrap_or_default()).collect();
    let grey: Vec<Vec<u8>> =
        SIZES.iter().map(|s| std::fs::read(icons().join(format!("grey-{s}.png"))).unwrap_or_default()).collect();
    c.check(
        "icon: icon.ico holds 1.7.17's icon at 16 to 256 px, each a PNG of its size, the blue pictures byte for byte",
        entries.len() == SIZES.len()
            && entries
                .iter()
                .zip(SIZES)
                .zip(&blue)
                .all(|(((w, h, png), s), b)| (*w, *h) == (s, s) && png == b && png_size(png) == Some((s, s))),
        &entries.iter().map(|(w, h, p)| (w, h, p.len())).collect::<Vec<_>>(),
    );
    c.check(
        "icon: the grey icon (EQ off, to compare) is there at each size, unlike the blue one",
        grey.iter().zip(SIZES).zip(&blue).all(|((g, s), b)| png_size(g) == Some((s, s)) && g != b),
        &grey.iter().map(Vec::len).collect::<Vec<_>>(),
    );
}
