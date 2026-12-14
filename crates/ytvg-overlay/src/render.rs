use anyhow::{Result, ensure};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectWrite::*,
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
            Gdi::*,
        },
        UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow},
    },
    core::{HSTRING, w},
};
use windows_numerics::Vector2;
use ytvg_core::{Config, Rect, TextBlock};

pub(super) struct Renderer {
    d2d: ID2D1Factory,
    write: IDWriteFactory,
}

impl Renderer {
    pub fn new() -> Result<Self> {
        unsafe {
            Ok(Self {
                d2d: D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?,
                write: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
            })
        }
    }

    pub fn font(&self, cfg: &Config) -> Result<Font> {
        let family = match cfg.font.trim() {
            "" => "Segoe UI",
            name => name,
        };
        let size = cfg.font_size.clamp(1, 512);
        let weight = match cfg.font_weight {
            400 => DWRITE_FONT_WEIGHT_NORMAL,
            500 => DWRITE_FONT_WEIGHT_MEDIUM,
            700 => DWRITE_FONT_WEIGHT_BOLD,
            _ => DWRITE_FONT_WEIGHT_SEMI_BOLD,
        };
        let style = if cfg.font_italic {
            DWRITE_FONT_STYLE_ITALIC
        } else {
            DWRITE_FONT_STYLE_NORMAL
        };
        unsafe {
            let format = self.write.CreateTextFormat(
                &HSTRING::from(family),
                None,
                weight,
                style,
                DWRITE_FONT_STRETCH_NORMAL,
                size as f32,
                w!(""),
            )?;
            format.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
            format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_EMERGENCY_BREAK)?;
            Ok(Font {
                format,
                size,
                write: self.write.clone(),
                config: cfg.clone(),
            })
        }
    }

    // A new DC target per frame keeps device loss local to the failed frame.
    // Explicit 96 DPI makes one Direct2D unit exactly one physical pixel.
    pub fn draw(&self, frame: Rect, items: &[Label]) -> Result<Surface> {
        let surface = Surface::new(frame.w, frame.h)?;
        unsafe {
            let target = self
                .d2d
                .CreateDCRenderTarget(&D2D1_RENDER_TARGET_PROPERTIES {
                    r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                    },
                    dpiX: 96.,
                    dpiY: 96.,
                    ..Default::default()
                })?;
            target.BindDC(
                surface.dc,
                &RECT {
                    left: 0,
                    top: 0,
                    right: frame.w,
                    bottom: frame.h,
                },
            )?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let brush = target.CreateSolidColorBrush(&color(0), None)?;
            target.BeginDraw();
            target.Clear(Some(&D2D1_COLOR_F::default()));
            // Paint all masks before the glyphs. A neighboring OCR box can
            // slightly overlap a line and must not erase its descenders.
            for item in items {
                let left = (item.rect.x - frame.x) as f32;
                let top = (item.rect.y - frame.y) as f32;
                let background = D2D_RECT_F {
                    left,
                    top,
                    right: left + item.rect.w as f32,
                    bottom: top + item.rect.h as f32,
                };
                brush.SetColor(&color_alpha(item.bg, item.bg_alpha));
                target.FillRectangle(&background, &brush);
            }
            for item in items {
                let left = (item.rect.x - frame.x) as f32;
                let top = (item.rect.y - frame.y) as f32;
                if item.outline_width > 0 {
                    brush.SetColor(&color(item.outline));
                    let edge = item.outline_width as f32;
                    for y in -1..=1 {
                        for x in -1..=1 {
                            if x == 0 && y == 0 {
                                continue;
                            }
                            target.DrawTextLayout(
                                Vector2 {
                                    X: left + item.pad as f32 + x as f32 * edge,
                                    Y: top + item.pad as f32 + y as f32 * edge,
                                },
                                &item.layout,
                                &brush,
                                D2D1_DRAW_TEXT_OPTIONS_CLIP,
                            );
                        }
                    }
                }
                brush.SetColor(&color(item.fg));
                target.DrawTextLayout(
                    Vector2 {
                        X: left + item.pad as f32,
                        Y: top + item.pad as f32,
                    },
                    &item.layout,
                    &brush,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
            }
            target.EndDraw(None, None)?;
        }
        Ok(surface)
    }
}

fn color(rgb: u32) -> D2D1_COLOR_F {
    color_alpha(rgb, 100)
}

fn color_alpha(rgb: u32, alpha: u8) -> D2D1_COLOR_F {
    let [_, r, g, b] = rgb.to_be_bytes();
    D2D1_COLOR_F {
        r: r as f32 / 255.,
        g: g as f32 / 255.,
        b: b as f32 / 255.,
        a: alpha.min(100) as f32 / 100.,
    }
}

fn luminance(rgb: u32) -> f32 {
    let linear = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let c = color(rgb);
    linear(c.r) * 0.2126 + linear(c.g) * 0.7152 + linear(c.b) * 0.0722
}

// Preserve the sampled hue when possible. For a fixed sRGB background,
// either black or white always provides at least 4.5:1 before compositing.
fn readable_ink(fg: u32, bg: u32) -> u32 {
    let paper = luminance(bg) + 0.05;
    let passes = |rgb| {
        let ink = luminance(rgb) + 0.05;
        ink.max(paper) >= 4.5 * ink.min(paper)
    };
    if passes(fg) {
        return fg;
    }
    let end = if paper * paper > 0.05 * 1.05 { 0 } else { 255 };
    let [_, r, g, b] = fg.to_be_bytes();
    for step in 1..=8 {
        let shift = |c: u8| ((u16::from(c) * (8 - step) + end * step) / 8) as u8;
        let candidate = u32::from_be_bytes([0, shift(r), shift(g), shift(b)]);
        if passes(candidate) {
            return candidate;
        }
    }
    unreachable!("one of black or white passes")
}

pub(super) struct Font {
    format: IDWriteTextFormat,
    size: u32,
    write: IDWriteFactory,
    config: Config,
}

pub(super) struct Label {
    pub rect: Rect,
    layout: IDWriteTextLayout,
    fg: u32,
    bg: u32,
    bg_alpha: u8,
    outline: u32,
    outline_width: u8,
    pad: i32,
}

impl Font {
    // Use actual glyph metrics, including font fallback and hard line breaks.
    fn fit(
        &self,
        text: &str,
        width: i32,
        height: i32,
    ) -> Result<(IDWriteTextLayout, DWRITE_TEXT_METRICS)> {
        let text: Vec<u16> = text.encode_utf16().collect();
        let range = DWRITE_TEXT_RANGE {
            startPosition: 0,
            length: text.len().try_into()?,
        };
        let (width, height) = (width as f32, height as f32);
        unsafe {
            let layout = self
                .write
                .CreateTextLayout(&text, &self.format, width, height)?;
            let mut metrics = DWRITE_TEXT_METRICS::default();
            let (mut low, mut high) = (1, self.size);
            let mut size = high;
            loop {
                layout.GetMetrics(&mut metrics)?;
                if metrics.width <= width && metrics.height <= height {
                    low = size;
                } else {
                    high = size.saturating_sub(1).max(1);
                }
                let next = (low + high).div_ceil(2);
                if next == size {
                    return Ok((layout, metrics));
                }
                layout.SetFontSize(next as f32, range)?;
                size = next;
            }
        }
    }

    pub fn inplace(&self, block: &TextBlock, rect: Rect) -> Result<Label> {
        let pad = (rect.w.min(rect.h) / 12).min(3);
        let (layout, _) = self.fit(block.text.trim(), rect.w - 2 * pad, rect.h - 2 * pad)?;
        unsafe {
            layout.SetTextAlignment(match self.config.inplace_align.as_str() {
                "left" => DWRITE_TEXT_ALIGNMENT_LEADING,
                "right" => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_CENTER,
            })?;
        }
        let bg = if self.config.inplace_background_mode == "solid" {
            self.config.inplace_background_color
        } else {
            block.bg_color
        };
        let fg = match self.config.inplace_color_mode.as_str() {
            "light" => 0xffffff,
            "dark" => 0x111318,
            "custom" => self.config.inplace_text_color,
            _ => readable_ink(block.fg_color, bg),
        };
        Ok(Label {
            rect,
            layout,
            fg,
            bg,
            bg_alpha: match self.config.inplace_background_mode.as_str() {
                "transparent" => 0,
                _ => self.config.inplace_background_opacity,
            },
            outline: self.config.outline_color,
            outline_width: if self.config.text_outline {
                self.config.outline_width
            } else {
                0
            },
            pad,
        })
    }

    /// Use the original box when readable. Test progressively larger boxes
    /// only for cramped translations, keeping expansion local to the source.
    pub fn adaptive(
        &self,
        block: &TextBlock,
        rect: Rect,
        bounds: Rect,
        free: impl Fn(Rect) -> bool,
    ) -> Result<Label> {
        let mut best = self.inplace(block, rect)?;
        if !self.config.inplace_expand {
            return Ok(best);
        }
        let goal = self.size.min(16) as f32;
        let mut fitted = best.size()?;
        if fitted >= goal {
            return Ok(best);
        }
        let dx = (rect.w / 2).clamp(24, 100);
        let dy = (rect.h / 2).clamp(6, 22);
        for (grow_x, grow_y) in [(dx / 2, 0), (dx, 0), (0, dy), (dx, dy)] {
            let w = (rect.w + 2 * grow_x).min(bounds.w);
            let h = (rect.h + 2 * grow_y).min(bounds.h);
            let candidate = Rect {
                x: (rect.x - (w - rect.w) / 2).clamp(bounds.x, bounds.x + bounds.w - w),
                y: (rect.y - (h - rect.h) / 2).clamp(bounds.y, bounds.y + bounds.h - h),
                w,
                h,
            };
            if candidate == rect || !free(candidate) {
                continue;
            }
            let label = self.inplace(block, candidate)?;
            let size = label.size()?;
            if size > fitted {
                best = label;
                fitted = size;
                if fitted >= goal {
                    break;
                }
            }
        }
        Ok(best)
    }

    pub fn subtitle(&self, text: &str, work: Rect, anchor: Option<POINT>) -> Result<Label> {
        let pad = (self.size as i32 / 2)
            .clamp(4, 24)
            .min(work.w.min(work.h) / 12);
        let width = (work.w * self.config.subtitle_width as i32 / 100 - 2 * pad).max(1);
        let height = (work.h / 3 - 2 * pad).max(1);
        let (layout, metrics) = self.fit(text, width, height)?;
        let h = (metrics.height.ceil() as i32).clamp(1, height);
        let width = (metrics.width.ceil() as i32 + 2).clamp(1, width);
        unsafe {
            layout.SetTextAlignment(match self.config.subtitle_align.as_str() {
                "left" => DWRITE_TEXT_ALIGNMENT_LEADING,
                "right" => DWRITE_TEXT_ALIGNMENT_TRAILING,
                _ => DWRITE_TEXT_ALIGNMENT_CENTER,
            })?;
            layout.SetMaxWidth(width as f32)?;
            layout.SetMaxHeight(h as f32)?;
        }
        let rect = subtitle_rect(work, width + 2 * pad, h + 2 * pad, anchor, &self.config);
        Ok(Label {
            rect,
            layout,
            fg: self.config.subtitle_color,
            bg: self.config.subtitle_background,
            bg_alpha: self.config.subtitle_background_opacity,
            outline: self.config.outline_color,
            outline_width: if self.config.text_outline {
                self.config.outline_width
            } else {
                0
            },
            pad,
        })
    }
}

impl Label {
    fn size(&self) -> Result<f32> {
        let mut size = 0.;
        unsafe {
            self.layout.GetFontSize(0, &mut size, None)?;
        }
        Ok(size)
    }
}

// Keep the bottom center fixed as the subtitle grows and shrinks between frames.
fn subtitle_rect(work: Rect, w: i32, h: i32, anchor: Option<POINT>, config: &Config) -> Rect {
    let (x, y) = if let Some(anchor) = anchor {
        (anchor.x - w / 2, anchor.y - h)
    } else {
        let x = match config.subtitle_align.as_str() {
            "left" => work.x + work.w / 10,
            "right" => work.x + work.w * 9 / 10 - w,
            _ => work.x + (work.w - w) / 2,
        };
        let margin = work.h * config.subtitle_margin_bottom as i32 / 100;
        (x, work.y + work.h - margin - h)
    };
    Rect {
        x: x.clamp(work.x, work.x + work.w - w),
        y: y.clamp(work.y, work.y + work.h - h),
        w,
        h,
    }
}

pub(super) struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
}

impl Surface {
    fn new(width: i32, height: i32) -> Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let mut bits = std::ptr::null_mut();
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
            let mut surface = Self {
                dc: CreateCompatibleDC(None),
                bitmap,
                old: HGDIOBJ::default(),
            };
            ensure!(
                !surface.dc.is_invalid(),
                "Could not create overlay memory DC"
            );
            surface.old = SelectObject(surface.dc, bitmap.into());
            ensure!(!surface.old.is_invalid(), "Could not select overlay bitmap");
            Ok(surface)
        }
    }

    pub fn present(&self, hwnd: HWND, frame: Rect, opacity: u8) -> Result<()> {
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: ((opacity.min(100) as u16 * 255 + 50) / 100) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            UpdateLayeredWindow(
                hwnd,
                None,
                Some(&POINT {
                    x: frame.x,
                    y: frame.y,
                }),
                Some(&SIZE {
                    cx: frame.w,
                    cy: frame.h,
                }),
                Some(self.dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )?;
        }
        Ok(())
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            if !self.old.is_invalid() {
                SelectObject(self.dc, self.old);
            }
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_readable_color_and_repairs_low_contrast() {
        assert_eq!(readable_ink(0xffcf32, 0x152d48), 0xffcf32);
        for bg in (0..=255).map(|v| v * 0x010101).chain([0x16b2a9, 0x9e4015]) {
            for fg in [bg, 0xff00ff, 0x777777, 0x4480ca] {
                let a = luminance(readable_ink(fg, bg)) + 0.05;
                let b = luminance(bg) + 0.05;
                assert!(a.max(b) / a.min(b) >= 4.5);
            }
        }
    }

    #[test]
    fn cramped_translation_uses_available_room_without_covering_neighbor() -> Result<()> {
        let font = Renderer::new()?.font(&Config::default())?;
        let bounds = Rect {
            x: -800,
            y: -100,
            w: 800,
            h: 600,
        };
        let rect = Rect {
            x: -800,
            y: -75,
            w: 84,
            h: 20,
        };
        let block = TextBlock {
            rect,
            text: "Bắt đầu cuộc hành trình".into(),
            ..Default::default()
        };
        let neighbor = Rect { x: -712, ..rect };
        let blocked = font.adaptive(&block, rect, bounds, |_| false)?;
        let grown = font.adaptive(&block, rect, bounds, |r| crate::clip(r, neighbor).is_none())?;
        assert_eq!(blocked.rect, rect);
        assert!(grown.size()? > blocked.size()?);
        assert_eq!(crate::clip(grown.rect, bounds), Some(grown.rect));
        assert_eq!(crate::clip(grown.rect, rect), Some(rect));
        assert!(crate::clip(grown.rect, neighbor).is_none());
        let short = font.subtitle("Xin chào", bounds, None)?;
        assert!(short.rect.w < bounds.w / 2);
        assert_eq!(short.rect.x + short.rect.w / 2, -400);
        Ok(())
    }

    #[test]
    fn directwrite_wraps_and_fits_unicode_to_the_box() -> Result<()> {
        let font = Renderer::new()?.font(&Config {
            font_size: 80,
            ..Default::default()
        })?;
        let (layout, metrics) = font.fit(
            "Xin chào thế giới こんにちは\nAverylongunbrokenword",
            130,
            60,
        )?;
        let mut fitted = 0.;
        unsafe {
            layout.GetFontSize(0, &mut fitted, None)?;
        }
        assert!(fitted > 0. && fitted < 80.);
        assert!(metrics.lineCount >= 2);
        assert!(metrics.width <= 130. && metrics.height <= 60.);
        let (_, wrapped) = font.fit(&"LongUnbrokenWord".repeat(6), 120, 240)?;
        assert!(wrapped.lineCount > 1 && wrapped.width <= 120. && wrapped.height <= 240.);
        let (_, tiny) = font.fit("A", 1, 1)?;
        assert!(tiny.width > 0.);
        Ok(())
    }

    #[test]
    fn dib_contains_transparent_gaps_and_opaque_rgb_pixels() -> Result<()> {
        let renderer = Renderer::new()?;
        let font = renderer.font(&Config::default())?;
        let rect = Rect {
            x: -130,
            y: -50,
            w: 120,
            h: 44,
        };
        let frame = Rect {
            x: -140,
            w: 140,
            ..rect
        };
        let block = TextBlock {
            rect,
            text: "Test".into(),
            fg_color: 0xffffff,
            bg_color: 0x154caa,
        };
        let surface = renderer.draw(frame, &[font.inplace(&block, rect)?])?;
        let mut info = BITMAP::default();
        unsafe {
            GdiFlush().ok()?;
            let bytes = size_of::<BITMAP>() as i32;
            assert_eq!(
                GetObjectW(
                    surface.bitmap.into(),
                    bytes,
                    Some(std::ptr::from_mut(&mut info).cast())
                ),
                bytes
            );
            assert!(!info.bmBits.is_null());
            let pixels =
                std::slice::from_raw_parts(info.bmBits.cast::<u32>(), (frame.w * frame.h) as usize);
            assert_eq!(pixels[0], 0);
            assert_eq!(pixels[10], 0xff154caa);
            assert!(pixels.contains(&0xffffffff));
            assert_eq!(pixels[130], 0);
        }
        Ok(())
    }

    #[test]
    fn subtitle_keeps_dragged_anchor_and_clamps_to_work_area() {
        let work = Rect {
            x: -1920,
            y: -1080,
            w: 1920,
            h: 1040,
        };
        let anchor = Some(POINT { x: -900, y: -100 });
        let config = Config::default();
        let short = subtitle_rect(work, 800, 80, anchor, &config);
        let tall = subtitle_rect(work, 800, 200, anchor, &config);
        assert_eq!(short.x, -1300);
        assert_eq!(short.y + short.h, tall.y + tall.h);
        let clamped = subtitle_rect(work, 800, 200, Some(POINT { x: 10, y: 10 }), &config);
        assert_eq!((clamped.x, clamped.y), (-800, -240));
    }
}
