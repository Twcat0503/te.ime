//! Mode icons drawn at run time: one glyph in white or black with an alpha channel, sized
//! for the system DPI. Drawing them keeps resource files and a resource compiler out of the
//! build.

use std::ffi::c_void;

use windows::Win32::Foundation::{COLORREF, ERROR_SUCCESS, RECT};
use windows::Win32::Graphics::Gdi::{
    ANTIALIASED_QUALITY, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CHINESEBIG5_CHARSET,
    CLIP_DEFAULT_PRECIS, CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW,
    DEFAULT_PITCH, DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DeleteDC,
    DeleteObject, DrawTextW, FF_DONTCARE, FW_SEMIBOLD, GdiFlush, HBITMAP, HDC, HFONT, HGDIOBJ,
    OUT_DEFAULT_PRECIS, SelectObject, SetBkMode, SetTextColor, TRANSPARENT,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};
use windows::core::{BOOL, Error, HSTRING, Result, w};

const PERSONALIZE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize";

pub fn registry_dword(subkey: &str, value: &str) -> Option<u32> {
    let mut data = 0u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: the output buffer and its size are live locals of the right size.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(subkey),
            &HSTRING::from(value),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut data).cast::<c_void>()),
            Some(&mut size),
        )
    };
    (status == ERROR_SUCCESS).then_some(data)
}

/// The taskbar follows the system theme, not the application theme. Windows 10 before the
/// light theme existed has a dark taskbar and no value.
pub fn taskbar_is_dark() -> bool {
    registry_dword(PERSONALIZE, "SystemUsesLightTheme").is_none_or(|light| light == 0)
}

pub fn apps_are_dark() -> bool {
    registry_dword(PERSONALIZE, "AppsUseLightTheme").is_some_and(|light| light == 0)
}

/// The taskbar draws small icons at the system DPI, whatever DPI awareness the application
/// hosting this DLL declared.
fn icon_size() -> i32 {
    let dpi = registry_dword("Control Panel\\Desktop\\WindowMetrics", "AppliedDPI")
        .filter(|dpi| (96..=480).contains(dpi))
        .unwrap_or(96);
    (16 * dpi as i32 + 48) / 96
}

/// Deletes a memory DC when dropped, so no return path leaks it.
struct MemoryDc(HDC);

impl Drop for MemoryDc {
    fn drop(&mut self) {
        // SAFETY: the DC came from `CreateCompatibleDC` and has no objects selected.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

/// Deletes a GDI object when dropped. It must not be selected into a DC by then.
struct GdiObject(HGDIOBJ);

impl Drop for GdiObject {
    fn drop(&mut self) {
        // SAFETY: the object was created by this module and is deleted once.
        let _ = unsafe { DeleteObject(self.0) };
    }
}

/// Draws `text` in white on `bitmap`. The DC's old objects are selected back before
/// returning, because a bitmap or font that is still selected cannot be deleted.
fn draw_glyph(dc: HDC, bitmap: HBITMAP, font: HFONT, text: &mut [u16], size: i32) {
    let mut rect = RECT {
        left: 0,
        top: 0,
        right: size,
        bottom: size,
    };
    // SAFETY: plain GDI calls on handles created by the caller, which outlive this call.
    unsafe {
        let old_bitmap = SelectObject(dc, bitmap.into());
        let old_font = SelectObject(dc, font.into());
        SetTextColor(dc, COLORREF(0x00FF_FFFF));
        SetBkMode(dc, TRANSPARENT);
        DrawTextW(
            dc,
            text,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );
        let _ = GdiFlush();
        SelectObject(dc, old_font);
        SelectObject(dc, old_bitmap);
    }
}

pub fn mode_icon(glyph: char, dark_background: bool) -> Result<HICON> {
    let size = icon_size();
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut text = [0u16; 2];
    let text = glyph.encode_utf16(&mut text);
    let mask_bits = vec![0u8; (size as usize).div_ceil(16) * 2 * size as usize];
    let mut bits: *mut c_void = std::ptr::null_mut();
    // SAFETY: the guards delete every GDI object created here on every return path, in the
    // reverse order of creation and after `draw_glyph` selected them out; `bits` points to
    // the DIB's size * size pixels while the bitmap lives.
    unsafe {
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() {
            return Err(Error::from_thread());
        }
        let dc = MemoryDc(dc);
        let color = CreateDIBSection(Some(dc.0), &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        let _color_guard = GdiObject(color.into());
        let font = CreateFontW(
            -(size * 7 / 8),
            0,
            0,
            0,
            FW_SEMIBOLD.0 as i32,
            0,
            0,
            0,
            CHINESEBIG5_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            ANTIALIASED_QUALITY,
            (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
            w!("Microsoft JhengHei UI"),
        );
        let _font_guard = GdiObject(font.into());
        draw_glyph(dc.0, color, font, text, size);

        // White text on black: the grey level is the coverage. Icons take straight alpha.
        let rgb = if dark_background { 0x00FF_FFFF } else { 0 };
        let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (size * size) as usize);
        for pixel in pixels.iter_mut() {
            let coverage = (*pixel & 0xFF)
                .max((*pixel >> 8) & 0xFF)
                .max((*pixel >> 16) & 0xFF);
            *pixel = (coverage << 24) | rgb;
        }

        let mask = CreateBitmap(size, size, 1, 1, Some(mask_bits.as_ptr().cast()));
        if mask.is_invalid() {
            return Err(Error::from_thread());
        }
        let _mask_guard = GdiObject(mask.into());
        // The icon keeps its own copies of both bitmaps.
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: BOOL::from(true),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask,
            hbmColor: color,
        })?;
        if icon.is_invalid() {
            return Err(Error::from_thread());
        }
        Ok(icon)
    }
}
