//! Native Windows translation overlay and screen-region picker.
//! Pump messages on the thread owning `Overlay`. Hold Alt and left-drag a
//! subtitle to move it. `select_region` runs its own loop on a dedicated thread.

mod native;
mod render;
mod selector;

use anyhow::{Result, ensure};
use native::{PhysicalPixels, Window, desktop, monitor_work_area};
use render::Renderer;
pub use selector::select_region;
use std::cell::Cell;
use windows::{
    Win32::{
        Foundation::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};
use ytvg_core::{Config, Rect, TextBlock};

pub struct Overlay {
    window: Window<Subtitle>,
    renderer: Renderer,
}

impl Overlay {
    pub fn new() -> Result<Self> {
        let _dpi = PhysicalPixels::enter()?;
        let window = unsafe {
            Window::new(
                w!("YuuriTranslateVG.Overlay"),
                Some(overlay_proc),
                WS_EX_NOACTIVATE | WS_EX_TRANSPARENT,
                IDC_SIZEALL,
            )?
        };
        Ok(Self {
            window,
            renderer: Renderer::new()?,
        })
    }

    /// Replace the current frame. The input has already been translated.
    pub fn show(&mut self, blocks: &[TextBlock], cfg: &Config) -> Result<()> {
        let _dpi = PhysicalPixels::enter()?;
        let mut visible = blocks
            .iter()
            .filter(|b| !b.text.trim().is_empty())
            .peekable();
        let Some(first) = visible.peek().filter(|_| cfg.overlay && cfg.opacity > 0) else {
            self.hide();
            return Ok(());
        };
        let subtitle = cfg.mode == "subtitle";
        let state = self.window.state.get();
        if subtitle && state.drag.is_some() {
            return Ok(());
        }
        let font = self.renderer.font(cfg)?;
        let desktop = desktop();
        let items = if subtitle {
            let source = state
                .anchor
                .map(|p| Rect {
                    x: p.x,
                    y: p.y - 1,
                    w: 1,
                    h: 1,
                })
                .unwrap_or(first.rect);
            let work = monitor_work_area(source)?;
            let text = visible
                .map(|b| b.text.trim())
                .collect::<Vec<_>>()
                .join("\n");
            vec![font.subtitle(&text, work, state.anchor)?]
        } else {
            let blocks: Vec<_> = visible
                .filter_map(|block| clip(block.rect, desktop).map(|rect| (block, rect)))
                .collect();
            let mut items = Vec::with_capacity(blocks.len());
            for (i, &(block, rect)) in blocks.iter().enumerate() {
                let bounds = monitor_work_area(rect)
                    .ok()
                    .filter(|&work| clip(rect, work) == Some(rect))
                    .unwrap_or(rect);
                let label = font.adaptive(block, rect, bounds, |candidate| {
                    // Respect both the previous labels' final footprints and
                    // the original pixels of all lines still to be rendered.
                    items
                        .iter()
                        .all(|item: &render::Label| clip(candidate, item.rect).is_none())
                        && blocks[i + 1..]
                            .iter()
                            .all(|&(_, other)| clip(candidate, other).is_none())
                })?;
                items.push(label);
            }
            items
        };
        let Some(frame) = items.iter().map(|l| l.rect).reduce(union) else {
            self.hide();
            return Ok(());
        };
        let hwnd = self.window.hwnd;
        let surface = self.renderer.draw(frame, &items)?;
        surface.present(hwnd, frame, cfg.opacity)?;
        if subtitle != state.active {
            self.set_subtitle(subtitle)?;
        }
        unsafe {
            SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            )?;
        }
        Ok(())
    }

    pub fn hide(&mut self) {
        let _ = self.set_subtitle(false);
        unsafe {
            let _ = ShowWindow(self.window.hwnd, SW_HIDE);
        }
    }

    fn set_subtitle(&self, active: bool) -> Result<()> {
        let hwnd = self.window.hwnd;
        unsafe {
            if active {
                ensure!(
                    SetTimer(Some(hwnd), DRAG_TIMER, 16, None) != 0,
                    "Cannot start subtitle drag timer"
                );
            } else {
                let _ = KillTimer(Some(hwnd), DRAG_TIMER);
                click_through(hwnd, true);
            }
            self.window.state.set(Subtitle {
                active,
                drag: None,
                anchor: self.window.state.get().anchor,
            });
        }
        Ok(())
    }
}

fn clip(r: Rect, screen: Rect) -> Option<Rect> {
    let x = r.x.max(screen.x);
    let y = r.y.max(screen.y);
    let right = r.x.saturating_add(r.w).min(screen.x + screen.w);
    let bottom = r.y.saturating_add(r.h).min(screen.y + screen.h);
    (x < right && y < bottom).then(|| Rect {
        x,
        y,
        w: right - x,
        h: bottom - y,
    })
}

fn union(a: Rect, b: Rect) -> Rect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    Rect {
        x,
        y,
        w: (a.x + a.w).max(b.x + b.w) - x,
        h: (a.y + a.h).max(b.y + b.h) - y,
    }
}

const DRAG_TIMER: usize = 1;

#[derive(Default, Clone, Copy)]
struct Subtitle {
    active: bool,
    anchor: Option<POINT>,
    drag: Option<POINT>,
}

// HTTRANSPARENT alone only forwards clicks within a thread. A transparent
// layered window also passes clicks to games owned by other processes.
unsafe fn click_through(hwnd: HWND, enabled: bool) {
    unsafe {
        let old = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let mask = WS_EX_TRANSPARENT.0 as isize;
        let new = if enabled { old | mask } else { old & !mask };
        if old != new {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new);
        }
    }
}

unsafe extern "system" fn overlay_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Cell<Subtitle>;
        let Some(cell) = ptr.as_ref() else {
            return DefWindowProcW(hwnd, msg, wp, lp);
        };
        let mut state = cell.get();
        match msg {
            WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
            WM_NCHITTEST if !state.active || GetAsyncKeyState(VK_MENU.0 as i32) >= 0 => {
                return LRESULT(HTTRANSPARENT as isize);
            }
            WM_LBUTTONDOWN if state.active && GetAsyncKeyState(VK_MENU.0 as i32) < 0 => {
                let mut p = POINT::default();
                let mut r = RECT::default();
                if GetCursorPos(&mut p).is_ok() && GetWindowRect(hwnd, &mut r).is_ok() {
                    state.drag = Some(POINT {
                        x: p.x - r.left,
                        y: p.y - r.top,
                    });
                    cell.set(state);
                }
            }
            WM_LBUTTONUP | WM_CANCELMODE => {
                state.drag = None;
                cell.set(state);
            }
            WM_TIMER if wp.0 == DRAG_TIMER && state.active => {
                let alt = GetAsyncKeyState(VK_MENU.0 as i32) < 0;
                click_through(hwnd, !alt);
                // A non-activating window cannot rely on foreground mouse capture.
                if let Some(offset) = state.drag {
                    let mut p = POINT::default();
                    let mut r = RECT::default();
                    if !alt || GetAsyncKeyState(VK_LBUTTON.0 as i32) >= 0 {
                        state.drag = None;
                    } else if GetCursorPos(&mut p).is_ok() && GetWindowRect(hwnd, &mut r).is_ok() {
                        let (x, y) = (p.x - offset.x, p.y - offset.y);
                        if SetWindowPos(
                            hwnd,
                            None,
                            x,
                            y,
                            0,
                            0,
                            SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
                        )
                        .is_ok()
                        {
                            state.anchor = Some(POINT {
                                x: x + (r.right - r.left) / 2,
                                y: y + r.bottom - r.top,
                            });
                        }
                    }
                    cell.set(state);
                }
            }
            WM_CLOSE => {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            _ => return DefWindowProcW(hwnd, msg, wp, lp),
        }
        LRESULT(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipped_blocks_span_monitors_and_reject_invalid_extents() {
        let screen = Rect {
            x: -1920,
            y: -100,
            w: 3840,
            h: 1180,
        };
        let left = clip(
            Rect {
                x: -2000,
                y: -120,
                w: 180,
                h: 80,
            },
            screen,
        )
        .unwrap();
        let right = clip(
            Rect {
                x: 1900,
                y: 980,
                w: i32::MAX,
                h: 150,
            },
            screen,
        )
        .unwrap();
        assert_eq!(
            left,
            Rect {
                x: -1920,
                y: -100,
                w: 100,
                h: 60
            }
        );
        assert_eq!(union(left, right), screen);
        assert!(clip(Rect { w: -1, ..screen }, screen).is_none());
        assert!(
            clip(
                Rect {
                    x: i32::MAX,
                    ..screen
                },
                screen
            )
            .is_none()
        );
    }

    #[test]
    fn hidden_window_has_overlay_styles_and_capture_exclusion() -> Result<()> {
        let mut overlay = Overlay::new()?;
        let hwnd = overlay.window.hwnd;
        let frame = Rect {
            x: 0,
            y: 0,
            w: 48,
            h: 32,
        };
        overlay
            .renderer
            .draw(frame, &[])?
            .present(hwnd, frame, 50)?;
        unsafe {
            let styles = WINDOW_EX_STYLE(GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32);
            assert!(styles.contains(
                WS_EX_TOPMOST
                    | WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
            ));
            assert_eq!(
                SendMessageW(hwnd, WM_MOUSEACTIVATE, None, None).0,
                MA_NOACTIVATE as isize
            );
            assert_eq!(
                SendMessageW(hwnd, WM_NCHITTEST, None, None).0,
                HTTRANSPARENT as isize
            );
            let mut affinity = 0;
            GetWindowDisplayAffinity(hwnd, &mut affinity)?;
            assert_eq!(affinity, WDA_EXCLUDEFROMCAPTURE.0);
            overlay.set_subtitle(true)?;
            click_through(hwnd, false);
            overlay.hide();
            assert_ne!(
                GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0,
                0
            );
            assert!(!IsWindowVisible(hwnd).as_bool());
        }
        Ok(())
    }
}
