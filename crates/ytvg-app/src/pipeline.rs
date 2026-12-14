use crate::{audio, shell};
use anyhow::{Context, Result, ensure};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use ytvg_core::{Config, Keys, Rect, TextBlock, ipc::Entry};
use ytvg_llm::Router;
use ytvg_ocr::Scanner;

pub enum Event {
    Demo(u64, Result<(TextBlock, u128)>),
    Frame(u64, Vec<TextBlock>, Vec<Entry>, bool),
    Status(u64, String),
    Selection(Result<Option<Rect>>, bool),
    Notice(String),
    Done(String, Option<Entry>),
    Scan(Arc<crate::package::Scan>),
    Progress(usize, usize, String),
    Review(Vec<(std::path::PathBuf, crate::localize::Review)>),
    Timing(u64, u128),
    LiveStats(u64, u128, u128, usize),
    Film(serde_json::Value),
    Bridge(u64, String),
}
pub struct Session {
    pub cfg: Config,
    pub keys: Keys,
    pub epoch: u64,
    pub window: Option<isize>,
    pub stop: Arc<AtomicBool>,
}
impl Session {
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    pub fn start(self, dir: PathBuf, tx: mpsc::Sender<Event>) {
        thread::spawn(move || {
            let epoch = self.epoch;
            if let Err(e) = self.run(dir, &tx) {
                let _ = tx.send(Event::Status(epoch, e.to_string()));
            }
        });
    }
    fn run(&self, dir: PathBuf, tx: &mpsc::Sender<Event>) -> Result<()> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let cfg = &self.cfg;
        if cfg.engine == "live" {
            return rt.block_on(crate::live::run(self, dir, tx));
        }
        let mut router = Router::new(&dir);
        if cfg.provider == "opus" {
            let _ = router.prepare_live(&Config {
                live_fast: false,
                ..cfg.clone()
            });
        }
        let mut scanners: Vec<_> = (0..5).map(|_| Scanner::new()).collect();
        let mut regions = cfg.regions.clone();
        let mut layers: [Vec<TextBlock>; 5] = Default::default();
        let mut clip = shell::clipboard_seq();
        let (send, sound) = mpsc::sync_channel(2);
        let epoch = self.epoch;
        let (dialog, dialogue) = mpsc::sync_channel(16);
        let luna = cfg.engine == "luna";
        let stream = cfg.engine == "stream";
        if luna {
            let stop = self.stop.clone();
            let report = tx.clone();
            let port = cfg.luna_port;
            thread::spawn(move || {
                let status = |msg| {
                    let _ = report.send(Event::Bridge(epoch, msg));
                };
                if let Err(e) = crate::luna::listen(
                    port,
                    stop,
                    |line| {
                        let _ = dialog.try_send(line);
                    },
                    status,
                ) {
                    status(e.to_string());
                }
            });
        }
        if cfg.audio && !luna {
            if self.keys.get("groq").is_some_and(|k| !k.is_empty()) {
                let stop = self.stop.clone();
                let report = tx.clone();
                let turbo = cfg.audio_turbo;
                thread::spawn(move || {
                    if let Err(e) = audio::listen(stop, turbo, |wav| {
                        let _ = send.try_send(wav);
                    }) {
                        let _ = report.send(Event::Status(epoch, e.to_string()));
                    }
                });
            } else {
                let _ = tx.send(Event::Status(
                    epoch,
                    "Groq API key required for audio".into(),
                ));
            }
        }
        let mut subtitle_until = None;
        let mut last_error = None;
        while !self.stopped() {
            let start = Instant::now();
            let result: Result<()> = rt.block_on(async {
                let mut entries = vec![];
                let mut dirty = subtitle_until.is_some_and(|t| start >= t);
                if dirty {
                    subtitle_until = None;
                }
                let next = shell::clipboard_seq();
                let mut text = dialogue.try_recv().ok();
                if !luna && cfg.clipboard && clip != next {
                    clip = next;
                    text = shell::clipboard();
                }
                if text.is_none()
                    && let Ok(wav) = sound.try_recv()
                {
                    text =
                        Some(audio::transcribe(&self.keys["groq"][0], wav, cfg.audio_turbo).await?);
                }
                if self.stopped() {
                    return Ok(());
                }
                if let Some(line) = text.filter(|s| !s.trim().is_empty()) {
                    let out = router
                        .translate(cfg, &self.keys, std::slice::from_ref(&line))
                        .await?
                        .into_iter()
                        .next()
                        .context("Empty translation")?;
                    entries.push(Entry {
                        source: line,
                        target: out.clone(),
                    });
                    subtitle_until =
                        Some(Instant::now() + Duration::from_secs(cfg.subtitle_seconds.into()));
                    let _ = tx.send(Event::Timing(epoch, start.elapsed().as_millis()));
                    let _ = tx.send(Event::Frame(
                        epoch,
                        vec![TextBlock {
                            text: out,
                            rect: ytvg_ocr::desktop(),
                            fg_color: 0xffffff,
                            ..Default::default()
                        }],
                        entries,
                        true,
                    ));
                    return Ok(());
                }
                if subtitle_until.is_some() {
                    return Ok(());
                }
                if luna || stream {
                    if dirty {
                        let _ = tx.send(Event::Frame(epoch, vec![], entries, true));
                    }
                    return Ok(());
                }
                if let Some(hwnd) = self.window {
                    let area = ytvg_ocr::window_rect(hwnd)?;
                    regions = relative_regions(area, &cfg.regions);
                    for idx in regions.len()..layers.len() {
                        if !layers[idx].is_empty() {
                            layers[idx].clear();
                            scanners[idx] = Scanner::new();
                            dirty = true;
                        }
                    }
                }
                for (idx, rect) in regions.iter().copied().enumerate() {
                    if self.stopped() {
                        return Ok(());
                    }
                    let next = if cfg.engine == "vision" {
                        let Some(png) = scanners[idx].changed_png(rect, cfg)? else {
                            continue;
                        };
                        if self.stopped() {
                            return Ok(());
                        }
                        let text = router.vision(cfg, &self.keys, &png).await?;
                        if text.trim().is_empty() {
                            vec![]
                        } else {
                            entries.push(Entry {
                                source: "Vision".into(),
                                target: text.clone(),
                            });
                            vec![TextBlock {
                                rect,
                                text,
                                fg_color: 0xffffff,
                                bg_color: 0x191919,
                            }]
                        }
                    } else {
                        let Some(mut blocks) = scanners[idx].scan(rect, cfg)? else {
                            continue;
                        };
                        if self.stopped() {
                            return Ok(());
                        }
                        let source: Vec<_> = blocks.iter().map(|b| b.text.clone()).collect();
                        if !source.is_empty() {
                            let out = router.translate(cfg, &self.keys, &source).await?;
                            ensure!(out.len() == blocks.len(), "Incomplete translation");
                            for (b, t) in blocks.iter_mut().zip(out) {
                                entries.push(Entry {
                                    source: std::mem::replace(&mut b.text, t.clone()),
                                    target: t,
                                });
                            }
                        }
                        blocks
                    };
                    dirty |= layers[idx] != next;
                    layers[idx] = next;
                }
                if dirty {
                    if !entries.is_empty() {
                        let _ = tx.send(Event::Timing(epoch, start.elapsed().as_millis()));
                    }
                    let _ = tx.send(Event::Frame(
                        epoch,
                        layers.concat(),
                        entries,
                        cfg.engine == "vision",
                    ));
                }
                Ok(())
            });
            let delay = if let Err(e) = result {
                let err = e.to_string();
                if last_error.as_ref() != Some(&err) {
                    let _ = tx.send(Event::Status(epoch, err.clone()));
                    last_error = Some(err);
                }
                let _ = tx.send(Event::Frame(epoch, vec![], vec![], false));
                layers = Default::default();
                scanners.iter_mut().for_each(|s| *s = Scanner::new());
                Duration::from_secs(3)
            } else {
                last_error = None;
                Duration::from_millis(if luna || stream { 40 } else { cfg.interval_ms })
            };
            while !self.stopped() && start.elapsed() < delay {
                thread::sleep(Duration::from_millis(20));
            }
        }
        Ok(())
    }
}

pub fn relative_regions(area: Rect, offsets: &[Rect]) -> Vec<Rect> {
    if offsets.is_empty() {
        return vec![area];
    }
    offsets
        .iter()
        .filter_map(|r| {
            let x = r.x.max(0);
            let y = r.y.max(0);
            let w = (r.x + r.w).min(area.w) - x;
            let h = (r.y + r.h).min(area.h) - y;
            (w > 0 && h > 0).then_some(Rect {
                x: area.x + x,
                y: area.y + y,
                w,
                h,
            })
        })
        .collect()
}

#[test]
fn follows_window_and_clips_on_negative_monitor() {
    let area = Rect {
        x: -1000,
        y: 12,
        w: 800,
        h: 600,
    };
    assert_eq!(
        relative_regions(
            area,
            &[Rect {
                x: 150,
                y: 500,
                w: 500,
                h: 200
            }]
        ),
        vec![Rect {
            x: -850,
            y: 512,
            w: 500,
            h: 100
        }]
    );
}
