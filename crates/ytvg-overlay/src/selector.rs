use super::native::{PhysicalPixels, Window, desktop};
use anyhow::{Result, ensure};
use std::cell::Cell;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{Error, w},
};
use ytvg_core::Rect;

#[derive(Clone, Copy, Default)]
struct Selection {
    start: Option<POINT>,
    current: POINT,
    done: bool,
}

impl Selection {
    fn bounds(self) -> Option<RECT> {
        let a = self.start?;
        let b = self.current;
        (a.x != b.x && a.y != b.y).then_some(RECT {
            left: a.x.min(b.x),
            top: a.y.min(b.y),
            right: a.x.max(b.x),
            bottom: a.y.max(b.y),
        })
    }

    fn result(self, screen: Rect) -> Option<Rect> {
        let r = self.bounds()?;
        super::clip(
            Rect {
                x: r.left + screen.x,
                y: r.top + screen.y,
                w: r.right - r.left,
                h: r.bottom - r.top,
            },
            screen,
        )
    }
}

const CUTOUT: COLORREF = COLORREF(0x00ff00ff);

/// Block the calling thread until a drag completes or the user cancels with
/// Escape or right-click. Invoke on a dedicated thread with its own queue.
pub fn select_region() -> Result<Option<Rect>> {
    let _dpi = PhysicalPixels::enter()?;
    let screen = desktop();
    unsafe {
        let window: Window<Selection> = Window::new(
            w!("YuuriTranslateVG.Selector"),
            Some(picker_proc),
            WINDOW_EX_STYLE::default(),
            IDC_CROSS,
        )?;
        let hwnd = window.hwnd;
        SetLayeredWindowAttributes(hwnd, CUTOUT, 110, LWA_ALPHA | LWA_COLORKEY)?;
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            screen.x,
            screen.y,
            screen.w,
            screen.h,
            SWP_SHOWWINDOW,
        )?;
        let _ = SetForegroundWindow(hwnd);
        let _ = SetFocus(Some(hwnd));
        // Some games prevent foreground activation. Keep Escape usable then too.
        ensure!(
            SetTimer(Some(hwnd), 1, 32, None) != 0,
            "Cannot start region picker timer"
        );
        let mut msg = MSG::default();
        while !window.state.get().done {
            match GetMessageW(&mut msg, None, 0, 0).0 {
                -1 => return Err(Error::from_thread().into()),
                0 => {
                    PostQuitMessage(msg.wParam.0 as i32);
                    return Ok(None);
                }
                _ => {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        let result = window.state.get().result(screen);
        if GetCapture() == hwnd {
            let _ = ReleaseCapture();
        }
        Ok(result)
    }
}

fn mouse(lp: LPARAM) -> POINT {
    POINT {
        x: lp.0 as i16 as i32,
        y: (lp.0 >> 16) as i16 as i32,
    }
}

unsafe extern "system" fn picker_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Cell<Selection>;
        let Some(cell) = ptr.as_ref() else {
            return DefWindowProcW(hwnd, msg, wp, lp);
        };
        let mut selection = cell.get();
        match msg {
            WM_LBUTTONDOWN => {
                let p = mouse(lp);
                cell.set(Selection {
                    start: Some(p),
                    current: p,
                    done: false,
                });
                SetCapture(hwnd);
            }
            WM_MOUSEMOVE | WM_LBUTTONUP if selection.start.is_some() => {
                selection.current = mouse(lp);
                selection.done = msg == WM_LBUTTONUP;
                cell.set(selection);
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let dc = BeginPaint(hwnd, &mut ps);
                let brush = HBRUSH(GetStockObject(DC_BRUSH).0);
                SetDCBrushColor(dc, COLORREF(0x00190f0b));
                FillRect(dc, &ps.rcPaint, brush);
                if let Some(mut r) = selection.bounds() {
                    SetDCBrushColor(dc, CUTOUT);
                    FillRect(dc, &r, brush);
                    SetDCBrushColor(dc, COLORREF(0x00ffdf36));
                    for _ in 0..3 {
                        FrameRect(dc, &r, brush);
                        r.left -= 1;
                        r.top -= 1;
                        r.right += 1;
                        r.bottom += 1;
                    }
                }
                let _ = EndPaint(hwnd, &ps);
            }
            WM_KEYDOWN | WM_SYSKEYDOWN if wp.0 == VK_ESCAPE.0 as usize => selection.cancel(cell),
            WM_TIMER if GetAsyncKeyState(VK_ESCAPE.0 as i32) < 0 => selection.cancel(cell),
            WM_RBUTTONDOWN | WM_CANCELMODE | WM_CAPTURECHANGED | WM_CLOSE | WM_DISPLAYCHANGE
            | WM_KILLFOCUS => selection.cancel(cell),
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        LRESULT(0)
    }
}

impl Selection {
    fn cancel(self, cell: &Cell<Self>) {
        if !self.done {
            cell.set(Self {
                done: true,
                ..Default::default()
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverse_drag_returns_signed_desktop_coordinates() {
        let screen = Rect {
            x: -1280,
            y: -720,
            w: 3200,
            h: 1800,
        };
        let drag = Selection {
            start: Some(POINT { x: 1400, y: 800 }),
            current: POINT { x: 100, y: 20 },
            done: true,
        };
        assert_eq!(
            drag.result(screen),
            Some(Rect {
                x: -1180,
                y: -700,
                w: 1300,
                h: 780
            })
        );
        assert_eq!(
            Selection {
                current: POINT { x: 1400, y: 500 },
                ..drag
            }
            .result(screen),
            None
        );
    }

    #[test]
    fn escape_cancels_partial_drag_in_hidden_picker() -> Result<()> {
        unsafe {
            let window = Window::new(
                w!("YuuriTranslateVG.Selector"),
                Some(picker_proc),
                WINDOW_EX_STYLE::default(),
                IDC_CROSS,
            )?;
            window.state.set(Selection {
                start: Some(POINT { x: 10, y: 10 }),
                current: POINT { x: 140, y: 100 },
                done: false,
            });
            SendMessageW(
                window.hwnd,
                WM_KEYDOWN,
                Some(WPARAM(VK_ESCAPE.0 as usize)),
                None,
            );
            let selection = window.state.get();
            assert!(selection.done && selection.bounds().is_none());
        }
        Ok(())
    }
}
