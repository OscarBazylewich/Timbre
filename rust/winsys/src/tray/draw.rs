//! The tray menu's items drawn in the demos' look (demo J's tray menu, web\src\theme\controls.css's .menu rules):
//! rows 32 px tall with 12 px at their sides, a 26 px heading in 12 px gray words, the default item semibold, the EQ
//! in use in the accent's text colour with a tick at the right, the hotkey column at the right in 12 px gray words,
//! a row under the pointer filled with --subtle-hover in 6 px corners, separators as 1 px lines 8 px in from the
//! sides with 5 px above and below. Sizes are the page's CSS pixels times the menu's monitor scale.
//!
//! Windows makes the menu itself (its place, its shadow, the keys, what a screen reader reads; frame.rs paints its
//! frame); each item is "owner-drawn": Windows asks its size (WM_MEASUREITEM) and has it drawn (WM_DRAWITEM), here
//! with Direct2D in software (no graphics card: nothing of a driver's is written) and DirectWrite with the page's
//! Poppins (font.rs).

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_HOLLOW, D2D1_FIGURE_END_OPEN, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_CAP_STYLE_ROUND, D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_FEATURE_LEVEL_DEFAULT,
    D2D1_LINE_JOIN_ROUND, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE, D2D1_ROUNDED_RECT, D2D1_STROKE_STYLE_PROPERTIES, D2D1CreateFactory,
    ID2D1DCRenderTarget, ID2D1Factory, ID2D1PathGeometry, ID2D1RenderTarget, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_LINE_SPACING_METHOD_UNIFORM,
    DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_NO_WRAP, IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::HDC;
use windows::core::{HSTRING, Result};
use windows_numerics::{Matrix3x2, Vector2};

use super::font::Fonts;
use super::menu::{Item, Kind};
use super::theme::{Colours, Rgb};

/// The page's sizes (CSS px at 100 %).
pub const ROW: f32 = 32.0;
pub const HEAD_ROW: f32 = 26.0;
/// A separator: 1 px with 5 px above and below.
pub const SEP_ROW: f32 = 11.0;
pub const SEP_INSET: f32 = 8.0;
pub const PAD: f32 = 12.0;
pub const GAP: f32 = 18.0;
pub const TEXT: f32 = 13.0;
pub const SMALL: f32 = 12.0;
pub const CORNER: f32 = 6.0;
pub const TICK: f32 = 13.0;
/// Between the hotkey and a tick after it (both at the right of a ticked "EQ off, to compare").
pub const TICK_GAP: f32 = 6.0;
/// The menu's smallest width (min-width 190 px) less its 5 px padding and 1 px border on each side: the rows'.
pub const MIN_ROW_WIDTH: f32 = 178.0;
/// From the menu's outer edge to a row's edge in the page: a 1 px border and 5 px padding.
pub const EDGE_TO_ROW: f32 = 6.0;

fn colour(c: Rgb) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c.0 as f32 / 255.0, g: c.1 as f32 / 255.0, b: c.2 as f32 / 255.0, a: 1.0 }
}

pub struct Painter {
    target: ID2D1DCRenderTarget,
    fonts: Fonts,
    ascent: f32,
    descent: f32,
    stroke: ID2D1StrokeStyle,
    tick: ID2D1PathGeometry,
}

/// How an item is drawn now.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// Under the pointer or chosen with the keys (Windows' ODS_SELECTED).
    pub hot: bool,
    pub colours: Colours,
    /// The menu's monitor scale (its DPI / 96).
    pub scale: f32,
    /// A contrast theme: the hot row takes Windows' highlight colours for its words too.
    pub contrast: bool,
    /// Pixels from the item's left and right edges to the row's (the menu's own margin made up to the page's 6 px).
    pub inset: f32,
    /// Pixels above the first row and below the last (Windows' 3 px margin made up to the page's 6 px).
    pub pad_top: f32,
    pub pad_bottom: f32,
}

impl Painter {
    /// A painter with the fonts given (Poppins' .woff2 files; none: Segoe UI).
    pub fn new(fonts: &[&[u8]]) -> Result<Painter> {
        let factory: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_IGNORE },
            // (one unit a pixel: sizes are scaled here, by the menu's monitor)
            dpiX: 96.0,
            dpiY: 96.0,
            usage: D2D1_RENDER_TARGET_USAGE_GDI_COMPATIBLE,
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        let target = unsafe { factory.CreateDCRenderTarget(&props) }?;
        let fonts = Fonts::open(fonts)?;
        let (ascent, descent) = fonts.ascent_descent();
        let stroke = unsafe {
            factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    ..Default::default()
                },
                None,
            )
        }?;
        // (demo J's #i-check: M3 8.5 l3.2 3.2 L13 4.8, in a 16-unit box)
        let tick = unsafe { factory.CreatePathGeometry() }?;
        let sink = unsafe { tick.Open() }?;
        unsafe {
            sink.BeginFigure(Vector2 { x: 3.0, y: 8.5 }, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddLine(Vector2 { x: 6.2, y: 11.7 });
            sink.AddLine(Vector2 { x: 13.0, y: 4.8 });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
        }
        Ok(Painter { target, fonts, ascent, descent, stroke, tick })
    }

    pub fn fonts(&self) -> &Fonts {
        &self.fonts
    }

    fn layout(&self, text: &str, size: f32, weight: u32) -> Result<IDWriteTextLayout> {
        let format = unsafe {
            self.fonts.factory.CreateTextFormat(
                &HSTRING::from(self.fonts.family),
                self.fonts.collection.as_ref(),
                DWRITE_FONT_WEIGHT(weight as i32),
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                &HSTRING::from("en-us"),
            )
        }?;
        unsafe {
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            // (a line exactly the font's height, its baseline at the ascent: where a centred line box puts it)
            format.SetLineSpacing(
                DWRITE_LINE_SPACING_METHOD_UNIFORM,
                (self.ascent + self.descent) * size,
                self.ascent * size,
            )?;
        }
        let units: Vec<u16> = text.encode_utf16().collect();
        unsafe { self.fonts.factory.CreateTextLayout(&units, &format, 100_000.0, 1_000.0) }
    }

    fn width_of(&self, text: &str, size: f32, weight: u32) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let mut m = DWRITE_TEXT_METRICS::default();
        match self.layout(text, size, weight).and_then(|l| unsafe { l.GetMetrics(&mut m) }) {
            Ok(()) => m.widthIncludingTrailingWhitespace,
            Err(_) => text.chars().count() as f32 * size * 0.6,
        }
    }

    fn weight(item: &Item) -> u32 {
        if item.default { 600 } else { 400 }
    }

    /// The size Windows is told for an item (WM_MEASUREITEM), in pixels: its row's, and `pad` more pixels of
    /// height for the first and the last item.
    pub fn measure(&self, item: &Item, scale: f32, pad: f32) -> (u32, u32) {
        let height = match item.kind {
            Kind::Separator => SEP_ROW,
            Kind::Heading => HEAD_ROW,
            Kind::Note | Kind::Command => ROW,
        };
        let text_size = if item.kind == Kind::Heading { SMALL } else { TEXT };
        let mut width = PAD + self.width_of(&item.text, text_size * scale, Self::weight(item)) / scale + PAD;
        let mut end = 0.0;
        if !item.end.is_empty() {
            end += self.width_of(&item.end, SMALL * scale, 400) / scale;
        }
        if item.ticked {
            end += if end > 0.0 { TICK_GAP + TICK } else { TICK };
        }
        if end > 0.0 {
            width += GAP + end;
        }
        let width = if item.kind == Kind::Separator { MIN_ROW_WIDTH } else { width.max(MIN_ROW_WIDTH) };
        ((width * scale).ceil() as u32, (height * scale).round() as u32 + pad.max(0.0) as u32)
    }

    /// Draws an item into Windows' DC (WM_DRAWITEM's hDC and rcItem).
    pub fn draw(&self, hdc: HDC, rect: RECT, item: &Item, look: &Look) -> Result<()> {
        let rt: &ID2D1RenderTarget = &self.target;
        unsafe { self.target.BindDC(hdc, &rect) }?;
        let (w, h) = ((rect.right - rect.left) as f32, (rect.bottom - rect.top) as f32);
        let s = look.scale;
        let c = &look.colours;
        let brush = |rgb: Rgb| unsafe { rt.CreateSolidColorBrush(&colour(rgb), None) };
        unsafe {
            rt.BeginDraw();
            rt.SetTransform(&Matrix3x2::identity());
            rt.Clear(Some(&colour(c.menu)));
        }
        let row =
            D2D_RECT_F { left: look.inset, top: look.pad_top, right: w - look.inset, bottom: h - look.pad_bottom };
        let hot = look.hot && item.kind == Kind::Command;
        if hot {
            let fill = brush(c.hover)?;
            unsafe {
                rt.FillRoundedRectangle(
                    &D2D1_ROUNDED_RECT { rect: row, radiusX: CORNER * s, radiusY: CORNER * s },
                    &fill,
                )
            };
        }
        match item.kind {
            Kind::Separator => {
                let line = brush(c.line)?;
                let thick = s.round().max(1.0);
                let y = ((row.top + row.bottom - thick) / 2.0).round();
                let r = D2D_RECT_F {
                    left: row.left + SEP_INSET * s,
                    top: y,
                    right: row.right - SEP_INSET * s,
                    bottom: y + thick,
                };
                unsafe { rt.FillRectangle(&r, &line) };
            }
            _ => {
                let ink = if hot && look.contrast {
                    c.hover_ink
                } else if item.ticked {
                    c.chosen
                } else if matches!(item.kind, Kind::Heading | Kind::Note) {
                    c.ink2
                } else if hot {
                    c.hover_ink
                } else {
                    c.ink
                };
                let ink_brush = brush(ink)?;
                let size = if item.kind == Kind::Heading { SMALL } else { TEXT } * s;
                // (a line box centred in the row puts the baseline (ascent - descent) / 2 below the middle, as
                // Edge does: the same whatever the line height)
                let middle = (row.top + row.bottom) / 2.0;
                let baseline = |size: f32| middle + (self.ascent - self.descent) / 2.0 * size;
                let text = self.layout(&item.text, size, Self::weight(item))?;
                unsafe {
                    rt.DrawTextLayout(
                        Vector2 { x: row.left + PAD * s, y: baseline(size) - self.ascent * size },
                        &text,
                        &ink_brush,
                        D2D1_DRAW_TEXT_OPTIONS_NONE,
                    )
                };
                let end_ink = if hot && look.contrast {
                    c.hover_ink
                } else if item.ticked {
                    c.chosen
                } else {
                    c.ink2
                };
                let end_brush = brush(end_ink)?;
                let mut right = row.right - PAD * s;
                if item.ticked {
                    let t = TICK * s;
                    let (x, y) = (right - t, middle - t / 2.0);
                    let k = t / 16.0;
                    unsafe {
                        rt.SetTransform(&(Matrix3x2::scale(k, k) * Matrix3x2::translation(x, y)));
                        // (stroke 1.1 in the symbol's 16-unit box, as the page's svg.i)
                        rt.DrawGeometry(&self.tick, &end_brush, 1.1, &self.stroke);
                        rt.SetTransform(&Matrix3x2::identity());
                    }
                    right = x - TICK_GAP * s;
                }
                if !item.end.is_empty() {
                    let small = SMALL * s;
                    let end = self.layout(&item.end, small, 400)?;
                    let mut m = DWRITE_TEXT_METRICS::default();
                    unsafe { end.GetMetrics(&mut m) }?;
                    let x = right - m.widthIncludingTrailingWhitespace;
                    unsafe {
                        rt.DrawTextLayout(
                            Vector2 { x, y: baseline(small) - self.ascent * small },
                            &end,
                            &end_brush,
                            D2D1_DRAW_TEXT_OPTIONS_NONE,
                        )
                    };
                }
            }
        }
        unsafe { rt.EndDraw(None, None) }
    }
}
