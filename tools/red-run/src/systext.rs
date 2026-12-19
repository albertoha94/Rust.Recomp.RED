//! Text in a system font (Arial): the port's own labels (actions bar, keys,
//! notices). RE:D draws its text from pre-made pictures, with no font the
//! port could reuse. Drawn by Windows (GDI) into a bitmap at the exact pixel
//! size; on Linux and macOS from Liberation Sans Bold, which has Arial's widths
//! (vendor/LiberationSans, SIL OFL 1.1, built into the program).

/// A line of text as coverage (0-255 per pixel, row by row) and where its
/// baseline is.
pub struct Line {
    pub w: u32,
    pub h: u32,
    pub coverage: Vec<u8>,
    /// Pixels from the top to the baseline.
    pub baseline: u32,
}

/// Arial's capital height as a share of its em.
pub const CAP_PER_EM: f32 = 0.716;

/// `text` in Arial (bold when `bold`), `em` pixels high.
#[cfg(windows)]
pub fn render(text: &str, em: i32, bold: bool) -> Option<Line> {
    use windows::core::w;
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::Graphics::Gdi::*;
    let wide: Vec<u16> = text.encode_utf16().collect();
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return None;
        }
        let weight = if bold { FW_BOLD.0 } else { FW_NORMAL.0 } as i32;
        let font = CreateFontW(
            -em,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_TT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            w!("Arial"),
        );
        let old_font = SelectObject(dc, font.into());
        let mut size = windows::Win32::Foundation::SIZE::default();
        let _ = GetTextExtentPoint32W(dc, &wide, &mut size);
        let mut tm = TEXTMETRICW::default();
        let _ = GetTextMetricsW(dc, &mut tm);
        let pad = 2;
        let (w, h) = ((size.cx + 2 * pad).max(1) as u32, (tm.tmHeight + 2 * pad).max(1) as u32);
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w as i32;
        bmi.bmiHeader.biHeight = -(h as i32);
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let line = match CreateDIBSection(Some(dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bmp) if !bits.is_null() => {
                let old_bmp = SelectObject(dc, bmp.into());
                SetBkMode(dc, OPAQUE);
                SetBkColor(dc, COLORREF(0));
                SetTextColor(dc, COLORREF(0x00ff_ffff));
                let _ = TextOutW(dc, pad, pad, &wide);
                let _ = GdiFlush();
                let px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
                let coverage = px.chunks(4).map(|p| p[0].max(p[1]).max(p[2])).collect();
                SelectObject(dc, old_bmp);
                let _ = DeleteObject(bmp.into());
                Some(Line { w, h, coverage, baseline: (pad + tm.tmAscent) as u32 })
            }
            _ => None,
        };
        SelectObject(dc, old_font);
        let _ = DeleteObject(font.into());
        let _ = DeleteDC(dc);
        line
    }
}

/// Liberation Sans Bold: the letters of Arial Bold's widths, so every label
/// takes the room it has on Windows. Whole-pixel advances and no kerning, as
/// GDI. Only bold: all the port's labels are.
#[cfg(not(windows))]
pub fn render(text: &str, em: i32, _bold: bool) -> Option<Line> {
    use ab_glyph_rasterizer::{point, Point, Rasterizer};
    static FACE: std::sync::OnceLock<Option<ttf_parser::Face>> = std::sync::OnceLock::new();
    let face = FACE.get_or_init(|| ttf_parser::Face::parse(include_bytes!("../../../vendor/LiberationSans/LiberationSans-Bold.ttf"), 0).ok()).as_ref()?;

    struct Pen {
        r: Rasterizer,
        k: f32,
        /// Where the glyph's origin is.
        origin: Point,
        at: Point,
        start: Point,
    }
    impl Pen {
        fn p(&self, x: f32, y: f32) -> Point {
            point(self.origin.x + x * self.k, self.origin.y - y * self.k)
        }
    }
    impl ttf_parser::OutlineBuilder for Pen {
        fn move_to(&mut self, x: f32, y: f32) {
            self.at = self.p(x, y);
            self.start = self.at;
        }
        fn line_to(&mut self, x: f32, y: f32) {
            let q = self.p(x, y);
            self.r.draw_line(self.at, q);
            self.at = q;
        }
        fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
            let (c, q) = (self.p(x1, y1), self.p(x, y));
            self.r.draw_quad(self.at, c, q);
            self.at = q;
        }
        fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
            let (c1, c2, q) = (self.p(x1, y1), self.p(x2, y2), self.p(x, y));
            self.r.draw_cubic(self.at, c1, c2, q);
            self.at = q;
        }
        fn close(&mut self) {
            self.r.draw_line(self.at, self.start);
            self.at = self.start;
        }
    }

    /// GDI's letters, fitted to the pixels, are a little heavier than plain
    /// coverage: the edges raised by this give as much ink (measured at 12 to
    /// 60 pixels, 0.91 to 1.08 of it; without, 0.80 to 1.00).
    const INK: f32 = 0.7;

    let k = em as f32 / face.units_per_em() as f32;
    let px = |v: i16| (v as f32 * k).abs().ceil() as u32;
    let pad = 2;
    let (ascent, descent) = (px(face.ascender()), px(face.descender()));
    let mut x = pad;
    let mut glyphs = Vec::new();
    for c in text.chars() {
        let g = face.glyph_index(c).unwrap_or(ttf_parser::GlyphId(0));
        glyphs.push((g, x));
        x += (face.glyph_hor_advance(g).unwrap_or(0) as f32 * k).round() as u32;
    }
    let (w, h) = (x + pad, ascent + descent + 2 * pad);
    let baseline = pad + ascent;
    let zero = point(0.0, 0.0);
    let mut pen = Pen { r: Rasterizer::new(w as usize, h as usize), k, origin: zero, at: zero, start: zero };
    for (g, x) in glyphs {
        pen.origin = point(x as f32, baseline as f32);
        face.outline_glyph(g, &mut pen);
    }
    let mut coverage = vec![0; (w * h) as usize];
    pen.r.for_each_pixel(|i, a| coverage[i] = (a.clamp(0.0, 1.0).powf(INK) * 255.0).round() as u8);
    Some(Line { w, h, coverage, baseline })
}

#[cfg(test)]
mod tests {
    use super::render;

    #[test]
    fn draws_a_line() {
        let l = render("Control scheme changed.", 40, true).unwrap();
        assert!(l.w > 200 && l.h >= 40 && l.baseline < l.h);
        assert!(l.coverage.iter().any(|&c| c > 200));
        // Nothing cut off: the margin is empty.
        let (w, h) = (l.w as usize, l.h as usize);
        assert!((0..w).all(|x| l.coverage[x] == 0 && l.coverage[(h - 1) * w + x] == 0));
    }

    /// The widths labels are laid out with (gfx.rs `label_width`: at 100
    /// pixels, margins included) are Arial Bold's, as GDI gives them, on
    /// every system.
    #[test]
    fn as_wide_as_arial() {
        for (text, w) in [("Control scheme changed.", 1229), ("RETRY", 342), ("Quick turn", 505), ("Reload 0123456789", 926), ("Enter", 260), ("Aim", 190), ("Esc", 183), ("Walk / Run", 517)] {
            let got = render(text, 100, true).unwrap().w;
            assert!(got.abs_diff(w) <= 4, "{text}: {got}, Arial {w}");
        }
    }
}
