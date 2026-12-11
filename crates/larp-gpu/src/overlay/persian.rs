//! Windows text shaping for the Persian overlay.  The bitmap font used by the
//! English overlay cannot join Arabic letters or lay out bidirectional text.
//! GDI's DrawTextW handles an entire run with the Windows Arabic-script font;
//! we draw a grayscale mask and composite it into the existing RGB picture.

use std::ffi::c_void;
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, ARABIC_CHARSET, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC,
    CreateDIBSection, CreateFontW, DIB_RGB_COLORS, DT_END_ELLIPSIS, DT_NOPREFIX, DT_RIGHT,
    DT_RTLREADING, DT_SINGLELINE, DT_VCENTER, DeleteDC, DeleteObject, DrawTextW, GdiFlush, HBITMAP,
    HDC, HFONT, HGDIOBJ, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};

/// A temporary, top-down 32-bit bitmap; one instance is used for one panel.
pub(super) struct TextMask {
    dc: HDC,
    bitmap: HBITMAP,
    old_bitmap: HGDIOBJ,
    fonts: [HFONT; 2],
    bits: *mut u8,
    width: u32,
    height: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_persian_and_clips_to_its_slot() {
        let mut renderer = TextMask::new(240, 40, 20).expect("Windows GDI text mask");
        let mut pixels = vec![[0, 0, 0]; 240 * 40];
        renderer.draw(
            &mut pixels,
            240,
            40,
            200,
            0,
            30,
            false,
            "تنظیمات DLSS 2x",
            [255; 3],
        );
        assert!(pixels.iter().any(|p| p[0] != 0), "the text must be visible");
        for row in pixels.chunks_exact(240) {
            assert!(row[..40].iter().chain(&row[200..]).all(|p| *p == [0; 3]));
        }
        let mut separated = vec![[0, 0, 0]; 240 * 40];
        renderer.draw(
            &mut separated,
            240,
            40,
            200,
            0,
            30,
            false,
            "ت\u{200c}ن\u{200c}ظ\u{200c}ی\u{200c}م\u{200c}ا\u{200c}ت DLSS 2x",
            [255; 3],
        );
        assert_ne!(
            pixels, separated,
            "a joined run must differ from separate letters"
        );
    }

    #[test]
    fn keeps_numbers_in_source_order_in_a_mirrored_slot() {
        let mut renderer = TextMask::new(240, 30, 20).expect("Windows GDI text mask");
        let mut progress = vec![[0, 0, 0]; 240 * 30];
        let mut total_only = progress.clone();
        renderer.draw(
            &mut progress,
            240,
            0,
            200,
            0,
            30,
            false,
            "90 / 12",
            [255; 3],
        );
        renderer.draw(&mut total_only, 240, 0, 200, 0, 30, false, "12", [255; 3]);
        // The text is aligned to the slot's right. Its final two digits are
        // the total in both bitmaps, even in a Persian panel.
        assert!(total_only.iter().any(|pixel| *pixel != [0; 3]));
        for (row, total) in progress.chunks_exact(240).zip(total_only.chunks_exact(240)) {
            assert_eq!(row[182..200], total[182..200]);
        }
    }
}

impl TextMask {
    pub(super) fn new(width: u32, height: u32, font_height: u32) -> Option<Self> {
        if width == 0 || height == 0 || width > i32::MAX as u32 || height > i32::MAX as u32 {
            return None;
        }
        // All selected GDI objects are restored before they are deleted in Drop.
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: width as i32,
                    biHeight: -(height as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                DeleteDC(dc);
                return None;
            }
            let old_bitmap = SelectObject(dc, bitmap);
            if old_bitmap.is_null() || old_bitmap as isize == -1 {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return None;
            }
            let mut mask = Self {
                dc,
                bitmap,
                old_bitmap,
                fonts: [null_mut(); 2],
                bits: bits.cast(),
                width,
                height,
            };
            let face: Vec<u16> = "Segoe UI\0".encode_utf16().collect();
            for (i, font) in mask.fonts.iter_mut().enumerate() {
                let size = font_height
                    .saturating_mul(i as u32 + 1)
                    .clamp(1, i32::MAX as u32);
                *font = CreateFontW(
                    -(size as i32),
                    0,
                    0,
                    0,
                    400,
                    0,
                    0,
                    0,
                    ARABIC_CHARSET.into(),
                    0,
                    0,
                    ANTIALIASED_QUALITY.into(),
                    0,
                    face.as_ptr(),
                );
                if font.is_null() {
                    return None;
                }
            }
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0x00ff_ffff);
            Some(mask)
        }
    }

    /// Blend one shaped span into the panel. `left..right` is its clipped slot.
    pub(super) fn draw(
        &mut self,
        pixels: &mut [[u8; 3]],
        picture_width: u32,
        left: u32,
        right: u32,
        top: u32,
        height: u32,
        big: bool,
        text: &str,
        colour: [u8; 3],
    ) {
        let slot_width = right.saturating_sub(left).min(self.width);
        let height = height.min(self.height);
        if slot_width == 0 || height == 0 || text.is_empty() || picture_width == 0 {
            return;
        }
        let utf16: Vec<u16> = text.encode_utf16().collect();
        if utf16.len() > i32::MAX as usize {
            return;
        }
        // The DIB is private to this function's panel and DrawTextW is flushed
        // before its bits are accessed by the CPU.
        unsafe {
            std::ptr::write_bytes(self.bits, 0, self.width as usize * self.height as usize * 4);
            let old_font = SelectObject(self.dc, self.fonts[usize::from(big)]);
            if old_font.is_null() || old_font as isize == -1 {
                return;
            }
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: slot_width as i32,
                bottom: height as i32,
            };
            // A localized panel also contains pure Latin/numeric runs, e.g.
            // "817 / 1632" and "16.6 ms". An RTL base direction would turn
            // "817 / 1632" into "1632 / 817" even though it has no RTL letters.
            let reading = if text
                .chars()
                .any(|ch| ch.is_alphabetic() && ('\u{0600}'..='\u{08ff}').contains(&ch))
            {
                DT_RTLREADING
            } else {
                0
            };
            DrawTextW(
                self.dc,
                utf16.as_ptr(),
                utf16.len() as i32,
                &mut rect,
                DT_END_ELLIPSIS | DT_NOPREFIX | DT_RIGHT | reading | DT_SINGLELINE | DT_VCENTER,
            );
            GdiFlush();
            SelectObject(self.dc, old_font);
            let bits = std::slice::from_raw_parts(
                self.bits,
                self.width as usize * self.height as usize * 4,
            );
            for y in 0..height {
                for x in 0..slot_width {
                    let coverage = u32::from(bits[((y * self.width + x) * 4) as usize]);
                    if coverage == 0 {
                        continue;
                    }
                    let at = (u64::from(top + y) * u64::from(picture_width) + u64::from(left + x))
                        as usize;
                    if let Some(pixel) = pixels.get_mut(at) {
                        for channel in 0..3 {
                            pixel[channel] = ((u32::from(pixel[channel]) * (255 - coverage)
                                + u32::from(colour[channel]) * coverage
                                + 127)
                                / 255) as u8;
                        }
                    }
                }
            }
        }
    }
}

impl Drop for TextMask {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old_bitmap);
            for &font in &self.fonts {
                if !font.is_null() {
                    DeleteObject(font);
                }
            }
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
