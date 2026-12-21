//! The app's icon for the tray and the balloons: three white sliders on a rounded square, blue while the playing
//! device has an EQ on, grey otherwise (SH-TR-01, SH-IC-01). Drawn here with the shapes of 1.7.17's
//! icons.py `_sliders` (corner 22 % of the side, lines 8 % wide from 20 % to 80 % of the height at 28, 50 and 72 % of
//! the width, knobs of 13 % at 62, 32 and 52 % of the line), 4 x 4 samples a pixel. Only for this spike: R17 takes
//! the pictures G5 records once from python-final (plan 6.2, SH-IC-01), so the app's icon stays 1.7.17's pixel for
//! pixel.

use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS, DeleteObject, HGDIOBJ,
};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

/// 1.7.17's colours (icons.py ON and OFF): the icon's own, never the theme's.
pub const BLUE: [u8; 3] = [0x2f, 0x6f, 0xde];
pub const GREY: [u8; 3] = [0x7a, 0x7f, 0x87];

/// The sizes written into the program's .ico (icons\icon.ico): Windows picks the nearest for each place.
pub const ICO_SIZES: [u32; 4] = [16, 24, 32, 48];

/// How much of the point (x, y) is inside the shape `inside`, from 4 x 4 samples.
fn cover(x: u32, y: u32, inside: impl Fn(f64, f64) -> bool) -> f64 {
    let mut n = 0;
    for i in 0..4 {
        for j in 0..4 {
            if inside(x as f64 + (i as f64 + 0.5) / 4.0, y as f64 + (j as f64 + 0.5) / 4.0) {
                n += 1;
            }
        }
    }
    n as f64 / 16.0
}

/// The icon at `size` px as straight (not premultiplied) RGBA, rows from the top: what Windows' icons hold.
pub fn rgba(size: u32, on: bool) -> Vec<u8> {
    let s = size as f64;
    let colour = if on { BLUE } else { GREY };
    let radius = s * 0.22;
    let half_line = (s * 0.08).max(1.0) / 2.0;
    let knob = s * 0.13;
    let xs = [0.28, 0.50, 0.72].map(|f| s * f);
    let knobs = [0.62, 0.32, 0.52].map(|level| s * (0.2 + 0.6 * level));
    let (top, bottom) = (s * 0.2, s * 0.8);
    let in_square = |x: f64, y: f64| {
        // (a rounded square: inside unless in a corner's cut-off part)
        let cx = x.clamp(radius, s - radius);
        let cy = y.clamp(radius, s - radius);
        (x - cx).powi(2) + (y - cy).powi(2) <= radius * radius && (0.0..=s).contains(&x) && (0.0..=s).contains(&y)
    };
    let in_white = |x: f64, y: f64| {
        xs.iter().zip(knobs).any(|(&lx, ky)| {
            // (a line with round ends, as Qt's RoundCap draws it, and its knob)
            let ny = y.clamp(top, bottom);
            let line = (x - lx).powi(2) + (y - ny).powi(2) <= half_line * half_line;
            let dot = (x - lx).powi(2) + (y - ky).powi(2) <= knob * knob;
            line || dot
        })
    };
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let a = cover(x, y, in_square);
            if a == 0.0 {
                continue;
            }
            let w = cover(x, y, |px, py| in_square(px, py) && in_white(px, py)) / a;
            let i = ((y * size + x) * 4) as usize;
            for c in 0..3 {
                out[i + c] = (255.0 * w + colour[c] as f64 * (1.0 - w)).round() as u8;
            }
            out[i + 3] = (255.0 * a).round() as u8;
        }
    }
    out
}

/// An icon Windows can show (the tray, a balloon), made from `rgba` pixels; DestroyIcon frees it.
pub fn hicon(size: u32, on: bool) -> windows::core::Result<HICON> {
    let pixels = rgba(size, on);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            // (negative: rows from the top, as `pixels` has them)
            biHeight: -(size as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits = std::ptr::null_mut();
    let colour = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) }?;
    let bgra = unsafe { std::slice::from_raw_parts_mut(bits.cast::<u8>(), pixels.len()) };
    for (to, from) in bgra.as_chunks_mut::<4>().0.iter_mut().zip(pixels.as_chunks::<4>().0) {
        *to = [from[2], from[1], from[0], from[3]];
    }
    // (the mask is all "draw": a 32-bit picture's own alpha decides; Windows still asks for one)
    let mask = unsafe { CreateBitmap(size as i32, size as i32, 1, 1, None) };
    let made = unsafe {
        CreateIconIndirect(&ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: colour })
    };
    unsafe {
        let _ = DeleteObject(HGDIOBJ(colour.0));
        let _ = DeleteObject(HGDIOBJ(mask.0));
    }
    made
}

/// The bytes of an .ico file holding the blue icon at ICO_SIZES (32-bit pictures, rows from the bottom, an empty
/// mask), for the program's own icon (tauri.conf.json, the Windows resource tauri-build makes).
pub fn ico_file() -> Vec<u8> {
    let mut pictures: Vec<Vec<u8>> = Vec::new();
    for &size in &ICO_SIZES {
        let pixels = rgba(size, true);
        let mut p = Vec::new();
        let header = [
            40u32.to_le_bytes(),
            size.to_le_bytes(),
            // (the height of colour and mask together)
            (size * 2).to_le_bytes(),
        ];
        for h in header {
            p.extend(h);
        }
        p.extend(1u16.to_le_bytes());
        p.extend(32u16.to_le_bytes());
        p.extend([0u8; 24]);
        for y in (0..size).rev() {
            for x in 0..size {
                let i = ((y * size + x) * 4) as usize;
                p.extend([pixels[i + 2], pixels[i + 1], pixels[i], pixels[i + 3]]);
            }
        }
        let mask_row = size.div_ceil(32) * 4;
        p.extend(vec![0u8; (mask_row * size) as usize]);
        pictures.push(p);
    }
    let mut out = Vec::new();
    out.extend([0u8, 0, 1, 0]);
    out.extend((pictures.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * pictures.len() as u32;
    for (&size, p) in ICO_SIZES.iter().zip(&pictures) {
        out.extend([size as u8, size as u8, 0, 0]);
        out.extend(1u16.to_le_bytes());
        out.extend(32u16.to_le_bytes());
        out.extend((p.len() as u32).to_le_bytes());
        out.extend(offset.to_le_bytes());
        offset += p.len() as u32;
    }
    for p in pictures {
        out.extend(p);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(pixels: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * size + x) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    }

    #[test]
    fn the_icon_is_blue_when_on_and_grey_when_off_with_white_sliders_and_clear_corners() {
        for size in [16, 20, 24, 32, 48, 256] {
            let (on, off) = (rgba(size, true), rgba(size, false));
            // (a point of the square away from every slider: 10 % in, at half height)
            let (x, y) = (size / 10, size / 2);
            assert_eq!(at(&on, size, x, y), [BLUE[0], BLUE[1], BLUE[2], 255], "{size} px: blue when on");
            assert_eq!(at(&off, size, x, y), [GREY[0], GREY[1], GREY[2], 255], "{size} px: grey when off");
            // (the middle line's centre, between its knob and its end)
            let line = at(&on, size, size / 2, (size as f64 * 0.75) as u32);
            assert!(line[0] > 200 && line[1] > 200 && line[2] > 200, "{size} px: the slider is white: {line:?}");
            assert_eq!(at(&on, size, 0, 0)[3], 0, "{size} px: the corner is clear");
        }
    }

    #[test]
    fn the_ico_file_holds_each_size_whole() {
        let ico = ico_file();
        assert_eq!(&ico[..6], &[0, 0, 1, 0, ICO_SIZES.len() as u8, 0]);
        let expected: usize =
            ICO_SIZES.iter().map(|&s| 40 + (s * s * 4) as usize + (s.div_ceil(32) * 4 * s) as usize).sum();
        assert_eq!(ico.len(), 6 + 16 * ICO_SIZES.len() + expected);
    }
}
