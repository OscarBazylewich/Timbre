//! The menu's font: Poppins, the page's own (web\src\theme\fonts, SIL Open Font License), so the tray menu has the
//! demos' letters. The page's .woff2 files are opened by DirectWrite itself (IDWriteFactory5's UnpackFontFile,
//! Windows 10 1703 and later) into a font collection of this process only: nothing is installed, nothing written.
//! Without it (an older Windows, a damaged file) the menu falls back to Segoe UI, Windows' own.

use windows::Win32::Graphics::DirectWrite::{
    DWRITE_CONTAINER_TYPE_WOFF2, DWRITE_FACTORY_TYPE_ISOLATED, DWRITE_FONT_METRICS, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWriteCreateFactory, IDWriteFactory, IDWriteFactory5,
    IDWriteFontCollection, IDWriteFontFile,
};
use windows::core::{HSTRING, Interface};

static REGULAR: &[u8] = include_bytes!("../../../web/src/theme/fonts/Poppins-Regular.woff2");
static SEMIBOLD: &[u8] = include_bytes!("../../../web/src/theme/fonts/Poppins-SemiBold.woff2");

pub struct Fonts {
    pub factory: IDWriteFactory,
    /// Poppins, regular and semibold; None: Windows' own fonts.
    pub collection: Option<IDWriteFontCollection>,
    pub family: &'static str,
    /// How long opening the fonts took (ms), for the numbers.
    pub ms: f64,
    /// Why Poppins couldn't be used, if so.
    pub fallback_why: Option<String>,
}

/// The bytes of an OpenType font inside a .woff2 file, as DirectWrite unpacks them.
fn unpack(factory: &IDWriteFactory5, woff2: &[u8]) -> windows::core::Result<Vec<u8>> {
    let stream =
        unsafe { factory.UnpackFontFile(DWRITE_CONTAINER_TYPE_WOFF2, woff2.as_ptr().cast(), woff2.len() as u32) }?;
    let size = unsafe { stream.GetFileSize() }?;
    let mut start = std::ptr::null_mut();
    let mut context = std::ptr::null_mut();
    unsafe { stream.ReadFileFragment(&mut start, 0, size, &mut context) }?;
    let bytes = unsafe { std::slice::from_raw_parts(start.cast::<u8>(), size as usize) }.to_vec();
    unsafe { stream.ReleaseFileFragment(context) };
    Ok(bytes)
}

fn poppins(factory: &IDWriteFactory5) -> windows::core::Result<IDWriteFontCollection> {
    let loader = unsafe { factory.CreateInMemoryFontFileLoader() }?;
    unsafe { factory.RegisterFontFileLoader(&loader) }?;
    let builder = unsafe { factory.CreateFontSetBuilder() }?;
    for woff2 in [REGULAR, SEMIBOLD] {
        let bytes = unpack(factory, woff2)?;
        // (no owner object: DirectWrite keeps its own copy of the bytes)
        let file: IDWriteFontFile = unsafe {
            loader.CreateInMemoryFontFileReference(factory, bytes.as_ptr().cast(), bytes.len() as u32, None)
        }?;
        unsafe { builder.AddFontFile(&file) }?;
    }
    let set = unsafe { builder.CreateFontSet() }?;
    let collection = unsafe { factory.CreateFontCollectionFromFontSet(&set) }?;
    collection.cast()
}

impl Fonts {
    /// The fonts, opened once per process (an isolated factory: nothing shared with other parts of the program).
    pub fn open() -> windows::core::Result<Fonts> {
        let t = std::time::Instant::now();
        let factory5: IDWriteFactory5 = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED) }?;
        let (collection, family, fallback_why) = match poppins(&factory5) {
            Ok(c) => (Some(c), "Poppins", None),
            Err(e) => (None, "Segoe UI", Some(e.message())),
        };
        Ok(Fonts {
            factory: factory5.cast()?,
            collection,
            family,
            ms: t.elapsed().as_secs_f64() * 1000.0,
            fallback_why,
        })
    }

    /// Ascent and descent of the family's regular face as parts of the font size: where a line's baseline goes.
    pub fn ascent_descent(&self) -> (f32, f32) {
        let fallback = (1.05, 0.35);
        let Some(collection) = &self.collection else { return fallback };
        let found = (|| -> windows::core::Result<(f32, f32)> {
            let mut index = 0u32;
            let mut exists = false.into();
            unsafe { collection.FindFamilyName(&HSTRING::from(self.family), &mut index, &mut exists) }?;
            let family = unsafe { collection.GetFontFamily(index) }?;
            let font = unsafe {
                family.GetFirstMatchingFont(
                    DWRITE_FONT_WEIGHT(400),
                    DWRITE_FONT_STRETCH_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                )
            }?;
            let mut m = DWRITE_FONT_METRICS::default();
            unsafe { font.GetMetrics(&mut m) };
            let em = m.designUnitsPerEm as f32;
            Ok((m.ascent as f32 / em, m.descent as f32 / em))
        })();
        found.unwrap_or(fallback)
    }
}
