//! Text in a system font (Arial): the port's own labels (actions bar, keys,
//! notices). RE:D draws its text from pre-made pictures, with no font the
//! port could reuse. Drawn by Windows (GDI) into a bitmap at the exact pixel
//! size; other systems fall back to a 5 x 7 dot font (gfx.rs).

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

#[cfg(not(windows))]
pub fn render(_text: &str, _em: i32, _bold: bool) -> Option<Line> {
    None
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn draws_a_line() {
        let l = super::render("Control scheme changed.", 40, false).unwrap();
        assert!(l.w > 200 && l.h >= 40 && l.baseline < l.h);
        assert!(l.coverage.iter().any(|&c| c > 200));
    }
}
