//! The menu's font: Poppins, the page's own (web\src\theme\fonts, SIL Open Font License), so the tray menu has the
//! demos' letters. The page's .woff2 files are built into the program (`POPPINS`) and opened by DirectWrite itself
//! (IDWriteFactory5's UnpackFontFile, Windows 10 1703 and later) into a font collection of this process only: nothing
//! is installed, nothing written, no folder read. Without them (an older Windows, none given) the menu falls back to
//! Segoe UI, Windows' own.

use windows::Win32::Graphics::DirectWrite::{
    DWRITE_CONTAINER_TYPE_WOFF2, DWRITE_FACTORY_TYPE_ISOLATED, DWRITE_FONT_METRICS, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWriteCreateFactory, IDWriteFactory, IDWriteFactory5,
    IDWriteFontCollection, IDWriteFontFile,
};
use windows::core::{HSTRING, Interface};

/// Poppins Regular and SemiBold, the page's own files built in: the installed app has no web\src folder, and the
/// main session chose (2026-12-21) that winsys reads them from there, which the rules allow it, so there is no second
/// copy.
pub const POPPINS: [&[u8]; 2] = [
    include_bytes!("../../../../web/src/theme/fonts/Poppins-Regular.woff2"),
    include_bytes!("../../../../web/src/theme/fonts/Poppins-SemiBold.woff2"),
];

pub struct Fonts {
    pub factory: IDWriteFactory,
    /// Poppins, regular and semibold; None: Windows' own fonts.
    pub collection: Option<IDWriteFontCollection>,
    pub family: &'static str,
    /// How long opening the fonts took (ms).
    pub ms: f64,
    /// Why Poppins couldn't be used, if so.
    pub fallback_why: Option<String>,
}

/// The bytes of an OpenType font inside a .woff2 file, as DirectWrite unpacks them.
fn unpack(factory: &IDWriteFactory5, woff2: &[u8]) -> windows::core::Result<Vec<u8>> {
    // SAFETY: DirectWrite reads `woff2` during the call only; the fragment is read, copied and given back.
    unsafe {
        let stream = factory.UnpackFontFile(DWRITE_CONTAINER_TYPE_WOFF2, woff2.as_ptr().cast(), woff2.len() as u32)?;
        let size = stream.GetFileSize()?;
        let mut start = std::ptr::null_mut();
        let mut context = std::ptr::null_mut();
        stream.ReadFileFragment(&mut start, 0, size, &mut context)?;
        let bytes = std::slice::from_raw_parts(start.cast::<u8>(), size as usize).to_vec();
        stream.ReleaseFileFragment(context);
        Ok(bytes)
    }
}

fn poppins(factory: &IDWriteFactory5, files: &[&[u8]]) -> windows::core::Result<IDWriteFontCollection> {
    // SAFETY: plain COM calls; DirectWrite keeps its own copy of each font's bytes (no owner object is given).
    unsafe {
        let loader = factory.CreateInMemoryFontFileLoader()?;
        factory.RegisterFontFileLoader(&loader)?;
        let builder = factory.CreateFontSetBuilder()?;
        for woff2 in files {
            let bytes = unpack(factory, woff2)?;
            let file: IDWriteFontFile =
                loader.CreateInMemoryFontFileReference(factory, bytes.as_ptr().cast(), bytes.len() as u32, None)?;
            builder.AddFontFile(&file)?;
        }
        let set = builder.CreateFontSet()?;
        let collection = factory.CreateFontCollectionFromFontSet(&set)?;
        collection.cast()
    }
}

impl Fonts {
    /// The fonts (Poppins' .woff2 files, regular and semibold), opened once per tray (an isolated factory: nothing
    /// shared with other parts of the program). No files: Segoe UI.
    pub fn open(woff2: &[&[u8]]) -> windows::core::Result<Fonts> {
        let t = std::time::Instant::now();
        // SAFETY: plain call.
        let factory5: IDWriteFactory5 = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_ISOLATED) }?;
        let (collection, family, fallback_why) = if woff2.is_empty() {
            (None, "Segoe UI", Some("no font files given".to_owned()))
        } else {
            match poppins(&factory5, woff2) {
                Ok(c) => (Some(c), "Poppins", None),
                Err(e) => (None, "Segoe UI", Some(e.message())),
            }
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
            // SAFETY: plain COM calls with values that live across them.
            unsafe {
                collection.FindFamilyName(&HSTRING::from(self.family), &mut index, &mut exists)?;
                let family = collection.GetFontFamily(index)?;
                let font = family.GetFirstMatchingFont(
                    DWRITE_FONT_WEIGHT(400),
                    DWRITE_FONT_STRETCH_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                )?;
                let mut m = DWRITE_FONT_METRICS::default();
                font.GetMetrics(&mut m);
                let em = m.designUnitsPerEm as f32;
                Ok((m.ascent as f32 / em, m.descent as f32 / em))
            }
        })();
        found.unwrap_or(fallback)
    }
}
