//! Pictures for the checks and for a person to look at: a PNG of RGBA rows, stored without compression (small
//! menus; never committed), and the same rows read back.

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let mut body = kind.to_vec();
    body.extend(data);
    out.extend(&body);
    out.extend(crc32(&body).to_be_bytes());
}

/// The bytes of a PNG file of `w` x `h` RGBA pixels, rows from the top.
pub fn encode(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((w * h * 4 + h) as usize);
    for row in rgba.chunks_exact((w * 4) as usize) {
        raw.push(0);
        raw.extend(row);
    }
    // (zlib with stored blocks: no compression, an Adler-32 at the end)
    let mut z = vec![0x78, 0x01];
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + byte as u32) % 65_521;
        b = (b + a) % 65_521;
    }
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, block) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        z.extend((block.len() as u16).to_le_bytes());
        z.extend((!(block.len() as u16)).to_le_bytes());
        z.extend(*block);
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &ihdr);
    chunk(&mut png, b"IDAT", &z);
    chunk(&mut png, b"IEND", &[]);
    png
}

/// (w, h, RGBA rows) of a PNG that `encode` wrote; None for any other.
pub fn decode(png: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let be = |at: usize| png.get(at..at + 4).map(|s| u32::from_be_bytes([s[0], s[1], s[2], s[3]]));
    let (w, h) = (be(16)?, be(20)?);
    let mut at = 8;
    let mut z = Vec::new();
    while at + 8 <= png.len() {
        let len = be(at)? as usize;
        if png.get(at + 4..at + 8)? == b"IDAT" {
            z.extend(png.get(at + 8..at + 8 + len)?);
        }
        at += 12 + len;
    }
    let mut raw = Vec::new();
    let mut p = 2;
    loop {
        let last = *z.get(p)? & 1;
        let len = u16::from_le_bytes([*z.get(p + 1)?, *z.get(p + 2)?]) as usize;
        raw.extend(z.get(p + 5..p + 5 + len)?);
        p += 5 + len;
        if last == 1 {
            break;
        }
    }
    let row = (w * 4) as usize;
    let mut rgba = Vec::with_capacity(row * h as usize);
    for line in raw.chunks_exact(row + 1) {
        rgba.extend(&line[1..]);
    }
    (rgba.len() == row * h as usize).then_some((w, h, rgba))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_picture_comes_back_as_written() {
        let (w, h) = (300u32, 250u32);
        let rgba: Vec<u8> = (0..w * h * 4).map(|i| (i * 7 % 251) as u8).collect();
        let png = super::encode(w, h, &rgba);
        assert_eq!(&png[1..4], b"PNG");
        assert_eq!(super::decode(&png), Some((w, h, rgba)));
    }
}
