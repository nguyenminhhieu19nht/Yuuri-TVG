use anyhow::{Result, ensure};
use std::{mem::size_of, ptr, slice};
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::*,
    UI::{HiDpi::*, WindowsAndMessaging::*},
};
use ytvg_core::Rect;

// Override any inherited DPI virtualization for this operation only.
struct Dpi(DPI_AWARENESS_CONTEXT);

impl Dpi {
    fn physical() -> Self {
        Self(unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) })
    }
}

impl Drop for Dpi {
    fn drop(&mut self) {
        if !self.0.0.is_null() {
            unsafe { SetThreadDpiAwarenessContext(self.0) };
        }
    }
}

/// The primary monitor in physical desktop pixels.
pub fn desktop() -> Rect {
    let _dpi = Dpi::physical();
    unsafe {
        Rect {
            x: 0,
            y: 0,
            w: GetSystemMetrics(SM_CXSCREEN),
            h: GetSystemMetrics(SM_CYSCREEN),
        }
    }
}

/// Re-query on every tick when following a window. Hidden and minimized windows
/// have no visible client region and must not be captured at their last location.
pub fn window_rect(hwnd: isize) -> Result<Rect> {
    let _dpi = Dpi::physical();
    let hwnd = HWND(hwnd as _);
    unsafe {
        ensure!(
            IsWindowVisible(hwnd).as_bool() && !IsIconic(hwnd).as_bool(),
            "Window unavailable"
        );
        let mut bounds = RECT::default();
        GetClientRect(hwnd, &mut bounds)?;
        let mut a = POINT::default();
        let mut b = POINT {
            x: bounds.right,
            y: bounds.bottom,
        };
        ClientToScreen(hwnd, &mut a).ok()?;
        ClientToScreen(hwnd, &mut b).ok()?;
        let (w, h) = ((b.x - a.x).abs(), (b.y - a.y).abs());
        ensure!(w > 0 && h > 0, "Empty client area");
        Ok(Rect {
            x: a.x.min(b.x),
            y: a.y.min(b.y),
            w,
            h,
        })
    }
}

struct Screen(HDC);

impl Drop for Screen {
    fn drop(&mut self) {
        unsafe { ReleaseDC(None, self.0) };
    }
}

/// Top-down, tightly packed 32-bit BGRX DIB. Pixels remain in GDI memory
/// through change detection so static frames need no full-size heap copy.
pub(crate) struct Frame {
    pub rect: Rect,
    dc: HDC,
    bitmap: HBITMAP,
    data: *mut u8,
    byte_len: usize,
}

impl Drop for Frame {
    fn drop(&mut self) {
        unsafe {
            // Releasing the memory DC first deselects the bitmap.
            let _ = DeleteDC(self.dc);
            if !self.bitmap.is_invalid() {
                let _ = DeleteObject(self.bitmap.into());
            }
        }
    }
}

impl Frame {
    fn new(rect: Rect, source: Option<HDC>) -> Result<Self> {
        let Rect { x, y, w, h } = rect;
        ensure!(
            (1..=65_536).contains(&w)
                && (1..=65_536).contains(&h)
                && x.checked_add(w).is_some()
                && y.checked_add(h).is_some()
                && i64::from(w) * i64::from(h) <= 64 * 1024 * 1024,
            "Invalid or oversized capture region"
        );
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as _,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(source);
            ensure!(!dc.is_invalid(), "CreateCompatibleDC failed");
            let mut frame = Frame {
                rect,
                dc,
                bitmap: HBITMAP::default(),
                data: ptr::null_mut(),
                byte_len: (w * h * 4) as usize,
            };
            let mut bits = ptr::null_mut();
            frame.bitmap = CreateDIBSection(source, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            ensure!(
                !bits.is_null() && !SelectObject(dc, frame.bitmap.into()).is_invalid(),
                "SelectObject failed"
            );
            frame.data = bits.cast();
            Ok(frame)
        }
    }

    pub fn capture(rect: Rect) -> Result<Self> {
        let _dpi = Dpi::physical();
        unsafe {
            let screen = GetDC(None);
            ensure!(!screen.is_invalid(), "Desktop DC unavailable");
            let screen = Screen(screen);
            let frame = Self::new(rect, Some(screen.0))?;
            let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let x = rect.x.max(vx);
            let y = rect.y.max(vy);
            let right = (rect.x + rect.w).min(vx + GetSystemMetrics(SM_CXVIRTUALSCREEN));
            let bottom = (rect.y + rect.h).min(vy + GetSystemMetrics(SM_CYVIRTUALSCREEN));
            ensure!(right > x && bottom > y, "Region outside desktop");
            if right - x != rect.w || bottom - y != rect.h {
                PatBlt(frame.dc, 0, 0, rect.w, rect.h, BLACKNESS).ok()?;
            }
            BitBlt(
                frame.dc,
                x - rect.x,
                y - rect.y,
                right - x,
                bottom - y,
                Some(screen.0),
                x,
                y,
                SRCCOPY | CAPTUREBLT,
            )?;
            GdiFlush().ok()?;
            Ok(frame)
        }
    }

    pub fn bytes(&self) -> &[u8] {
        // The DIB outlives the borrow. All drawing is private and flushed
        // before the first read. Every 32bpp row is already DWORD aligned.
        unsafe { slice::from_raw_parts(self.data, self.byte_len) }
    }

    /// Isolate light subtitle ink before change detection and OCR. Windows
    /// OCR gets dark ink on white; moving dark backgrounds become identical.
    pub fn subtitle_mask(&mut self, filter: &str) {
        if !matches!(filter, "white" | "yellow") {
            return;
        }
        // Exclusive borrow, no outstanding GDI drawing (capture flushed it).
        let bytes = unsafe { slice::from_raw_parts_mut(self.data, self.byte_len) };
        for p in bytes.as_chunks_mut::<4>().0 {
            let (b, g, r) = (p[0], p[1], p[2]);
            let white = r.min(g).min(b) >= 185 && r.max(g).max(b) - r.min(g).min(b) <= 48;
            let yellow = r >= 180 && g >= 145 && b.saturating_add(55) < g.min(r);
            p[..3].fill(if white || (filter == "yellow" && yellow) {
                0
            } else {
                255
            });
        }
    }

    pub fn gray(w: i32, h: i32, pixels: &[u8]) -> Result<Self> {
        ensure!(
            (1..=1280).contains(&w) && (1..=512).contains(&h) && pixels.len() == (w * h) as usize,
            "Invalid movie crop"
        );
        let frame = Self::new(Rect { x: 0, y: 0, w, h }, None)?;
        // Fresh DIB, not yet borrowed or drawn into by GDI.
        let dst = unsafe { slice::from_raw_parts_mut(frame.data, frame.byte_len) };
        for (p, v) in dst.as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
            *p = [*v, *v, *v, 255];
        }
        Ok(frame)
    }

    pub fn rgb(&self, x: i32, y: i32) -> [u8; 3] {
        let i = ((y * self.rect.w + x) * 4) as usize;
        let pixels = self.bytes();
        [pixels[i + 2], pixels[i + 1], pixels[i]]
    }

    pub fn synthetic(rect: Rect, text: &str) -> Result<Self> {
        Self::sample(rect, text, 30, 56, 0, 255)
    }

    pub fn sample(rect: Rect, text: &str, x: i32, size: i32, ink: u8, paper: u8) -> Result<Self> {
        use windows::Win32::Foundation::COLORREF;
        let frame = Self::new(rect, None)?;
        unsafe {
            let gray = |v| COLORREF(u32::from(v) * 0x010101);
            SetBkColor(frame.dc, gray(paper));
            SetTextColor(frame.dc, gray(ink));
            SetDCBrushColor(frame.dc, gray(paper));
            let brush = HBRUSH(GetStockObject(DC_BRUSH).0);
            let bounds = RECT {
                left: 0,
                top: 0,
                right: rect.w,
                bottom: rect.h,
            };
            ensure!(FillRect(frame.dc, &bounds, brush) != 0, "FillRect failed");
            let font = CreateFontW(
                -size,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                0,
                windows::core::w!("Arial"),
            );
            ensure!(!font.is_invalid(), "Font unavailable");
            let old = SelectObject(frame.dc, font.into());
            let drawn = TextOutW(frame.dc, x, 30, &text.encode_utf16().collect::<Vec<_>>());
            let _ = SelectObject(frame.dc, old);
            let _ = DeleteObject(font.into());
            drawn.ok()?;
            GdiFlush().ok()?;
        }
        Ok(frame)
    }
}
