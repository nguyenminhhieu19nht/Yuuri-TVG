//! Physical desktop capture and OCR for worker threads.

mod capture;
mod change;
mod recognize;
mod tracking;

use anyhow::Result;
use base64::{Engine, engine::general_purpose::STANDARD};
use capture::Frame;
pub use capture::{desktop, window_rect};
use change::{Gate, Signature};
use std::time::Instant;
use ytvg_core::{Config, Rect, TextBlock};

pub fn sample_caption(line: &str, cfg: &Config) -> Result<String> {
    let frame = Frame::sample(
        Rect {
            x: 0,
            y: 0,
            w: 960,
            h: 120,
        },
        line,
        30,
        44,
        255,
        12,
    )?;
    let pixels = frame
        .bytes()
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| 255 - p[0])
        .collect::<Vec<_>>();
    movie_crop(960, 120, &STANDARD.encode(pixels), &cfg.source)
}

/// Read only a user-selected movie crop, never a desktop capture.
pub fn movie_crop(width: i32, height: i32, data: &str, source: &str) -> Result<String> {
    anyhow::ensure!(data.len() <= 900_000, "Crop too large");
    let frame = Frame::gray(width, height, &STANDARD.decode(data)?)?;
    let cfg = Config {
        source: source.into(),
        ..Default::default()
    };
    Ok(recognize::recognize(&frame, &cfg)?
        .into_iter()
        .map(|b| b.text)
        .collect::<Vec<_>>()
        .join(" "))
}

/// Keep one scanner per region. The first frame and geometry changes are
/// delivered immediately. Subsequent changes honor the configured debounce.
#[derive(Default)]
pub struct Scanner {
    gate: Gate,
    region: Option<(Rect, String, String, bool, bool)>,
    tracker: tracking::Tracker,
}

impl Scanner {
    pub fn new() -> Self {
        Self::default()
    }

    /// Recognize an in-memory GDI sample. Never acquires a desktop DC.
    pub fn demo(&mut self, cfg: &Config) -> Result<Vec<TextBlock>> {
        let frame = Frame::synthetic(
            Rect {
                x: 0,
                y: 0,
                w: 640,
                h: 130,
            },
            "Start game",
        )?;
        Ok(self.scan_frame(frame, cfg)?.unwrap_or_default())
    }

    /// Local Windows OCR.
    /// None keeps the overlay, Some(empty) clears it. Call from an MTA worker.
    pub fn scan(&mut self, rect: Rect, cfg: &Config) -> Result<Option<Vec<TextBlock>>> {
        self.scan_frame(Frame::capture(rect)?, cfg)
    }

    fn scan_frame(&mut self, mut frame: Frame, cfg: &Config) -> Result<Option<Vec<TextBlock>>> {
        if cfg.engine == "live" {
            frame.subtitle_mask(&cfg.live_filter);
        }
        let Some(blocks) =
            self.process(frame, cfg, false, |frame| recognize::recognize(frame, cfg))?
        else {
            return Ok(None);
        };
        let update = self.tracker.update(blocks, cfg.debounce_ms > 0);
        if self.tracker.confirming() {
            // A dropout may also be a real removal on an otherwise static
            // screen. Recheck on the very next tick even for identical pixels.
            self.gate = Gate::default();
        }
        Ok(update)
    }

    /// For the vision engine. Returns standard base64 PNG without a URL prefix.
    pub fn changed_png(&mut self, rect: Rect, cfg: &Config) -> Result<Option<String>> {
        self.process(Frame::capture(rect)?, cfg, true, encode_png)
    }

    fn process<T>(
        &mut self,
        frame: Frame,
        cfg: &Config,
        vision: bool,
        run: impl FnOnce(&Frame) -> Result<T>,
    ) -> Result<Option<T>> {
        let region = (
            frame.rect,
            cfg.engine.clone(),
            cfg.source.clone(),
            cfg.vertical,
            vision,
        );
        if self.region.as_ref() != Some(&region) {
            self.gate = Gate::default();
            self.tracker = tracking::Tracker::default();
            self.region = Some(region);
        }
        let Some(signature) = self
            .gate
            .ready(Signature::sample(&frame), cfg, Instant::now())
        else {
            return Ok(None);
        };
        let value = run(&frame).inspect_err(|_| self.gate = Gate::default())?;
        self.gate.commit(signature);
        Ok(Some(value))
    }
}

fn encode_png(frame: &Frame) -> Result<String> {
    let mut output = Vec::new();
    let mut encoder = png::Encoder::new(&mut output, frame.rect.w as u32, frame.rect.h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header()?;
    let rgb: Vec<_> = frame
        .bytes()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[2], p[1], p[0]])
        .collect();
    writer.write_image_data(&rgb)?;
    writer.finish()?;
    Ok(STANDARD.encode(output))
}

#[cfg(test)]
mod tests {
    use super::*;

    const REGION: Rect = Rect {
        x: -820,
        y: -200,
        w: 740,
        h: 140,
    };

    #[test]
    fn windows_ocr_synthetic_text_then_clear() -> Result<()> {
        let mut scanner = Scanner::new();
        let cfg = Config {
            source: "en-US".into(),
            debounce_ms: 0,
            ..Config::default()
        };
        let mut scan = |text| {
            scanner.process(Frame::synthetic(REGION, text)?, &cfg, false, |frame| {
                recognize::recognize(frame, &cfg)
            })
        };
        let blocks = scan("HELLO WORLD")?.unwrap();
        assert_eq!(blocks.len(), 1);
        let block = &blocks[0];
        assert_eq!(block.text.trim().to_uppercase(), "HELLO WORLD");
        assert!((REGION.x..REGION.x + 70).contains(&block.rect.x));
        assert!((REGION.y..REGION.y + 90).contains(&block.rect.y));
        assert!(block.rect.w > 200 && block.rect.h > 25);
        assert!(block.fg_color < 0x202020 && block.bg_color > 0xeeeeee);
        assert!(scan("HELLO WORLD")?.is_none());
        assert_eq!(scan(" ")?, Some(vec![]));
        Ok(())
    }

    #[test]
    fn failure_retries_and_window_motion_refreshes_identical_text() -> Result<()> {
        let mut scanner = Scanner::new();
        let cfg = Config::default();
        let frame = |rect| Frame::synthetic(rect, "HELLO WORLD");
        let failed = scanner.process::<()>(frame(REGION)?, &cfg, false, |_| {
            anyhow::bail!("test failure")
        });
        assert!(failed.is_err());
        let mut scan = |rect| scanner.process(frame(rect)?, &cfg, false, |f| Ok(f.rect));
        assert_eq!(scan(REGION)?, Some(REGION));
        assert_eq!(scan(REGION)?, None);
        let moved = Rect { x: 200, ..REGION };
        assert_eq!(scan(moved)?, Some(moved));
        Ok(())
    }

    #[test]
    fn scanner_follows_motion_and_rechecks_a_static_blank() -> Result<()> {
        let mut scanner = Scanner::new();
        let mut cfg = Config {
            source: "en-US".into(),
            debounce_ms: 0,
            ..Default::default()
        };
        let sample = |x, paper| Frame::sample(REGION, "HELLO WORLD", x, 56, 0, paper);
        let first = scanner.scan_frame(sample(30, 255)?, &cfg)?.unwrap();
        assert!(scanner.scan_frame(sample(30, 230)?, &cfg)?.is_none());
        let moved = scanner.scan_frame(sample(80, 230)?, &cfg)?.unwrap();
        assert!((45..=55).contains(&(moved[0].rect.x - first[0].rect.x)));
        cfg.debounce_ms = 1;
        let blank = || Frame::synthetic(REGION, " ");
        assert!(scanner.scan_frame(blank()?, &cfg)?.is_none());
        std::thread::sleep(std::time::Duration::from_millis(2));
        assert!(scanner.scan_frame(blank()?, &cfg)?.is_none());
        assert_eq!(scanner.scan_frame(blank()?, &cfg)?, Some(vec![]));
        Ok(())
    }

    #[test]
    fn subtitle_filter_ignores_dark_scene_change() -> Result<()> {
        let mut s = Scanner::new();
        let cfg = Config {
            engine: "live".into(),
            live_filter: "white".into(),
            source: "en".into(),
            debounce_ms: 0,
            ..Default::default()
        };
        let frame = |paper| Frame::sample(REGION, "HELLO WORLD", 20, 50, 255, paper);
        assert_eq!(
            s.scan_frame(frame(10)?, &cfg)?.unwrap()[0]
                .text
                .to_uppercase(),
            "HELLO WORLD"
        );
        assert!(s.scan_frame(frame(60)?, &cfg)?.is_none());
        Ok(())
    }

    #[test]
    fn png_round_trip() -> Result<()> {
        let frame = Frame::synthetic(REGION, "HELLO WORLD")?;
        let bytes = STANDARD.decode(encode_png(&frame)?)?;
        let mut reader = png::Decoder::new(std::io::Cursor::new(bytes)).read_info()?;
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut pixels)?;
        assert_eq!(
            (info.width, info.height),
            (REGION.w as u32, REGION.h as u32)
        );
        assert_eq!(info.color_type, png::ColorType::Rgb);
        assert!(pixels.contains(&0) && pixels.contains(&255));
        Ok(())
    }
}
