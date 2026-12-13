use anyhow::{Context, Result, ensure};
use std::cell::Cell;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::{Error, PCWSTR},
};
use ytvg_core::Rect;

// Do not change the process default or the caller's DPI context permanently.
pub(super) struct PhysicalPixels(DPI_AWARENESS_CONTEXT);

impl PhysicalPixels {
    pub fn enter() -> Result<Self> {
        let previous =
            unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        ensure!(
            !previous.0.is_null(),
            "Cannot enter PerMonitorV2 DPI context"
        );
        Ok(Self(previous))
    }
}

impl Drop for PhysicalPixels {
    fn drop(&mut self) {
        unsafe {
            SetThreadDpiAwarenessContext(self.0);
        }
    }
}

pub(super) fn desktop() -> Rect {
    unsafe {
        Rect {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            w: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            h: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}

pub(super) fn monitor_work_area(source: Rect) -> Result<Rect> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    let bounds = RECT {
        left: source.x,
        top: source.y,
        right: source.x.saturating_add(source.w),
        bottom: source.y.saturating_add(source.h),
    };
    unsafe {
        let monitor = MonitorFromRect(&bounds, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info).ok()?;
    }
    let r = info.rcWork;
    Ok(Rect {
        x: r.left,
        y: r.top,
        w: r.right - r.left,
        h: r.bottom - r.top,
    })
}

// The Cell has a stable address, survives nested window messages, and is detached
// before destruction. HWND confines the owner and the callback to one thread.
pub(super) struct Window<T> {
    pub hwnd: HWND,
    pub state: Box<Cell<T>>,
}

impl<T: Default> Window<T> {
    /// The class must be private to the callback, which reads only a Cell<T>.
    pub unsafe fn new(
        name: PCWSTR,
        proc: WNDPROC,
        styles: WINDOW_EX_STYLE,
        cursor: PCWSTR,
    ) -> Result<Self> {
        unsafe {
            let instance = HINSTANCE(GetModuleHandleW(None)?.0);
            let class = WNDCLASSW {
                lpfnWndProc: proc,
                lpszClassName: name,
                hInstance: instance,
                hCursor: LoadCursorW(None, cursor)?,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(Error::from_thread().into());
            }
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | styles,
                name,
                PCWSTR::null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                Some(instance),
                None,
            )?;
            let window = Self {
                hwnd,
                state: Box::default(),
            };
            SetWindowLongPtrW(
                hwnd,
                GWLP_USERDATA,
                std::ptr::from_ref(&*window.state) as isize,
            );
            SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)
                .context("Windows could not exclude the layered window from capture")?;
            Ok(window)
        }
    }
}

impl<T> Drop for Window<T> {
    fn drop(&mut self) {
        unsafe {
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}
