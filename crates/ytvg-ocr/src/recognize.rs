use crate::capture::Frame;
use anyhow::{Context, Result};
use std::cell::RefCell;
use windows::{
    Globalization::Language,
    Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::HSTRING,
};
use ytvg_core::{Config, Rect, TextBlock};

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { RoUninitialize() };
    }
}

struct Worker {
    source: String,
    engine: OcrEngine,
    // Declared last so the engine is released before balancing RoInitialize.
    _apartment: Apartment,
}

impl Worker {
    fn new(source: &str) -> Result<Self> {
        unsafe { RoInitialize(RO_INIT_MULTITHREADED)? };
        let apartment = Apartment;
        let engine = if source.is_empty() || source == "auto" {
            OcrEngine::TryCreateFromUserProfileLanguages()
                .context("Install a Windows OCR language pack for a preferred language")?
        } else {
            let language = Language::CreateLanguage(&HSTRING::from(source))?;
            OcrEngine::TryCreateFromLanguage(&language)
                .with_context(|| format!("Install the Windows OCR language pack for {source}"))?
        };
        Ok(Self {
            source: source.into(),
            engine,
            _apartment: apartment,
        })
    }
}

thread_local! {
    static WORKER: RefCell<Option<Worker>> = const { RefCell::new(None) };
}

fn engine(source: &str) -> Result<OcrEngine> {
    WORKER.with_borrow_mut(|slot| {
        if let Some(worker) = slot
            && worker.source == source
        {
            return Ok(worker.engine.clone());
        }
        let worker = Worker::new(source)?;
        let engine = worker.engine.clone();
        *slot = Some(worker);
        Ok(engine)
    })
}

fn bitmap(frame: &Frame) -> Result<SoftwareBitmap> {
    let max = OcrEngine::MaxImageDimension()? as i32;
    let Rect { w, h, .. } = frame.rect;
    let writer = DataWriter::new()?;
    let (width, height) = if w.max(h) <= max {
        writer.WriteBytes(frame.bytes())?;
        (w, h)
    } else {
        // Wide/8K desktops may exceed the WinRT limit. Preserve aspect ratio.
        let scaled = |n| ((i64::from(n) * i64::from(max) / i64::from(w.max(h))) as i32).max(1);
        let (width, height) = (scaled(w), scaled(h));
        let mut row = Vec::with_capacity(width as usize * 4);
        for y in 0..height {
            row.clear();
            for x in 0..width {
                let [r, g, b] = frame.rgb(
                    (i64::from(x) * i64::from(w) / i64::from(width)) as i32,
                    (i64::from(y) * i64::from(h) / i64::from(height)) as i32,
                );
                row.extend_from_slice(&[b, g, r, 255]);
            }
            writer.WriteBytes(&row)?;
        }
        (width, height)
    };
    Ok(SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        width,
        height,
        BitmapAlphaMode::Ignore,
    )?)
}

#[derive(Debug)]
struct Span {
    rect: Rect,
    text: String,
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

fn columns(mut words: Vec<Span>) -> Vec<Span> {
    // Asian vertical text flows down a column, starting at the right.
    words.sort_by_key(|word| word.rect.y);
    let mut groups: Vec<Span> = Vec::new();
    for word in words {
        let b = word.rect;
        let group = groups
            .iter_mut()
            .filter(|g| {
                let a = g.rect;
                let overlap = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
                overlap * 2 >= a.w.min(b.w) && b.y - (a.y + a.h) <= a.w.max(b.w) * 2
            })
            .min_by_key(|g| (g.rect.x + g.rect.w / 2 - (b.x + b.w / 2)).abs());
        if let Some(g) = group {
            g.rect = union(g.rect, b);
            g.text.push_str(&word.text);
        } else {
            groups.push(word);
        }
    }
    groups.sort_by_key(|g| (-(g.rect.x + g.rect.w), g.rect.y));
    groups
}

// Rescue small, faint labels on a missed frame. Bound the extra OCR pass to
// compact regions and skip flat images, including blank dialogue boxes.
fn enhanced(frame: &Frame) -> Result<Option<SoftwareBitmap>> {
    let Rect { w, h, .. } = frame.rect;
    if w * h > 600_000 || w.max(h) > OcrEngine::MaxImageDimension()? as i32 / 2 {
        return Ok(None);
    }
    let mut histogram = [0usize; 256];
    let gray =
        |p: &[u8; 4]| ((u32::from(p[2]) * 3 + u32::from(p[1]) * 6 + u32::from(p[0])) / 10) as usize;
    for p in frame.bytes().as_chunks::<4>().0 {
        histogram[gray(p)] += 1;
    }
    let percentile = |mut n: usize| {
        histogram
            .iter()
            .position(|&count| {
                if n < count {
                    return true;
                }
                n -= count;
                false
            })
            .unwrap_or(255)
    };
    let count = (w * h) as usize;
    let low = percentile(count / 500);
    let high = percentile(count - 1 - count / 500);
    if high - low < 12 {
        return Ok(None);
    }
    let invert = percentile(count / 2) < (high + low) / 2;
    let writer = DataWriter::new()?;
    let mut row = Vec::with_capacity(w as usize * 8);
    for pixels in frame.bytes().chunks_exact(w as usize * 4) {
        row.clear();
        for p in pixels.as_chunks::<4>().0 {
            let value = ((gray(p).clamp(low, high) - low) * 255 / (high - low)) as u8;
            let v = if invert { 255 - value } else { value };
            row.extend_from_slice(&[v, v, v, 255, v, v, v, 255]);
        }
        writer.WriteBytes(&row)?;
        writer.WriteBytes(&row)?;
    }
    Ok(Some(SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        w * 2,
        h * 2,
        BitmapAlphaMode::Ignore,
    )?))
}

pub(crate) fn recognize(frame: &Frame, cfg: &Config) -> Result<Vec<TextBlock>> {
    let engine = engine(cfg.source.trim())?;
    let blocks = read(frame, cfg, &engine, bitmap(frame)?)?;
    if blocks.is_empty()
        && let Some(retry) = enhanced(frame)?
    {
        return read(frame, cfg, &engine, retry);
    }
    Ok(blocks)
}

fn read(
    frame: &Frame,
    cfg: &Config,
    engine: &OcrEngine,
    bitmap: SoftwareBitmap,
) -> Result<Vec<TextBlock>> {
    let sx = frame.rect.w as f32 / bitmap.PixelWidth()? as f32;
    let sy = frame.rect.h as f32 / bitmap.PixelHeight()? as f32;
    let result = engine.RecognizeAsync(&bitmap)?.join()?;
    bitmap.Close()?;
    let mut spans = Vec::new();
    let lines = result.Lines()?;
    for i in 0..lines.Size()? {
        let line = lines.GetAt(i)?;
        let words = line.Words()?;
        let mut bounds = None;
        for j in 0..words.Size()? {
            let word = words.GetAt(j)?;
            let r = word.BoundingRect()?;
            let x = ((r.X * sx).floor() as i32).max(0);
            let y = ((r.Y * sy).floor() as i32).max(0);
            let w = (((r.X + r.Width) * sx).ceil() as i32).min(frame.rect.w) - x;
            let h = (((r.Y + r.Height) * sy).ceil() as i32).min(frame.rect.h) - y;
            if w <= 0 || h <= 0 {
                continue;
            }
            let rect = Rect { x, y, w, h };
            if cfg.vertical {
                spans.push(Span {
                    rect,
                    text: word.Text()?.to_string(),
                });
            } else {
                bounds = Some(bounds.map_or(rect, |a| union(a, rect)));
            }
        }
        if let Some(rect) = bounds {
            // Preserve the recognizer's spacing, punctuation, and RTL order.
            spans.push(Span {
                rect,
                text: line.Text()?.to_string(),
            });
        }
    }
    if cfg.vertical {
        spans = columns(spans);
    }
    let mut blocks = Vec::with_capacity(spans.len());
    for Span { mut rect, text } in spans {
        if text.trim().is_empty() {
            continue;
        }
        let (fg_color, bg_color) = colors(frame, rect);
        rect.x += frame.rect.x;
        rect.y += frame.rect.y;
        blocks.push(TextBlock {
            rect,
            text,
            fg_color,
            bg_color,
        });
    }
    Ok(blocks)
}

fn colors(frame: &Frame, rect: Rect) -> (u32, u32) {
    let Rect { x, y, w, h } = rect;
    let mut border = Vec::new();
    let mut sample = |px: i32, py: i32| {
        let rgb = frame.rgb(px.clamp(0, frame.rect.w - 1), py.clamp(0, frame.rect.h - 1));
        border.push(rgb);
    };
    for px in (x..x + w).step_by((w / 64).max(1) as usize) {
        sample(px, y - 2);
        sample(px, y + h + 1);
    }
    for py in (y..y + h).step_by((h / 64).max(1) as usize) {
        sample(x - 2, py);
        sample(x + w + 1, py);
    }
    // A neighboring glyph, outline or bright animation touching one edge
    // should not tint the whole mask. Trim both tails per channel.
    let bg = std::array::from_fn(|i| {
        border.sort_unstable_by_key(|rgb| rgb[i]);
        let trim = border.len() / 4;
        let middle = &border[trim..border.len() - trim];
        (middle.iter().map(|c| u32::from(c[i])).sum::<u32>() / middle.len() as u32) as u8
    });
    // Use a high contrast percentile so a single outlier can't set the ink color.
    let mut samples = Vec::new();
    for py in (y..y + h).step_by((h / 64).max(1) as usize) {
        for px in (x..x + w).step_by((w / 96).max(1) as usize) {
            let rgb = frame.rgb(px, py);
            let distance: u32 = (0..3)
                .map(|i| u32::from(rgb[i].abs_diff(bg[i])).pow(2))
                .sum();
            samples.push((distance, rgb));
        }
    }
    let percentile = samples.len() * 95 / 100;
    let (_, &mut (_, fg), _) = samples.select_nth_unstable(percentile);
    let pack = |[r, g, b]: [u8; 3]| u32::from_be_bytes([0, r, g, b]);
    (pack(fg), pack(bg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faint_light_text_retry_uses_original_physical_coordinates() -> Result<()> {
        let rect = Rect {
            x: -930,
            y: -70,
            w: 500,
            h: 90,
        };
        let cfg = Config {
            source: "en-US".into(),
            ..Default::default()
        };
        let engine = engine(&cfg.source)?;
        let frame = Frame::sample(rect, "HELLO WORLD", 45, 32, 116, 80)?;
        let retry = enhanced(&frame)?.unwrap();
        let blocks = read(&frame, &cfg, &engine, retry)?;
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].text.trim().to_uppercase(), "HELLO WORLD");
        assert!((rect.x + 40..rect.x + 60).contains(&blocks[0].rect.x));
        assert!((15..35).contains(&blocks[0].rect.h));
        assert!(enhanced(&Frame::synthetic(rect, " ")?)?.is_none());
        Ok(())
    }

    #[test]
    fn reads_columns_right_to_left() {
        let word = |x, y, s: &str| Span {
            rect: Rect { x, y, w: 16, h: 16 },
            text: s.into(),
        };
        let grouped = columns(vec![
            word(10, 10, "語"),
            word(50, 30, "本"),
            word(51, 10, "日"),
        ]);
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped[0].text, "日本");
        assert_eq!(grouped[0].rect.h, 36);
        assert_eq!(grouped[1].text, "語");
    }
}
