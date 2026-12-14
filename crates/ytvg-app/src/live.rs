//! Low-latency screen subtitles. The OCR thread owns the visible revision;
//! translation consumes a one-slot mailbox, never a backlog of old captions.
use crate::pipeline::{Event, Session, relative_regions};
use anyhow::{Context, Result};
use std::{
    path::PathBuf,
    sync::{atomic::Ordering, mpsc},
    thread,
    time::{Duration, Instant},
};
use tokio::sync::watch;
use ytvg_core::{Rect, TextBlock, ipc::Entry};

#[derive(Clone)]
struct Caption {
    revision: usize,
    source: String,
    area: Rect,
    started: Instant,
    ocr: u128,
}

fn band(area: Rect, percent: u8) -> Rect {
    let h = (area.h * i32::from(percent) / 100).max(1);
    Rect {
        y: area.y + area.h - h,
        h,
        ..area
    }
}

fn read_lines(layers: &[Vec<TextBlock>]) -> String {
    layers
        .iter()
        .flatten()
        .map(|b| b.text.trim())
        .filter(|s| s.chars().any(char::is_alphanumeric))
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

async fn until_changed<T>(
    latest: &mut watch::Receiver<Option<Caption>>,
    request: impl Future<Output = T>,
) -> Option<T> {
    tokio::select! {
        biased;
        changed=latest.changed()=>{
            // The loop's next changed() must see the replacement even if
            // there is no further activity (e.g. the video was paused).
            if changed.is_ok(){latest.mark_changed();}
            None
        }
        value=request=>Some(value),
    }
}

pub async fn run(session: &Session, dir: PathBuf, tx: &mpsc::Sender<Event>) -> Result<()> {
    let mut cfg = session.cfg.clone();
    cfg.debounce_ms = 0;
    cfg.vertical = false;
    let epoch = session.epoch;
    let window = session.window;
    let stop = session.stop.clone();
    let notify = tx.clone();
    let (publish, mut latest) = watch::channel(None::<Caption>);
    thread::spawn(move || {
        let mut scanners: Vec<_> = (0..5).map(|_| ytvg_ocr::Scanner::new()).collect();
        let mut layers: [Vec<TextBlock>; 5] = Default::default();
        let mut revision = 0;
        let mut previous = String::new();
        let mut last_error = None;
        let mut blank = None;
        while !stop.load(Ordering::Acquire) && !publish.is_closed() {
            let started = Instant::now();
            let sample = (|| -> Result<_> {
                let bounds = window
                    .map(ytvg_ocr::window_rect)
                    .transpose()?
                    .unwrap_or_else(ytvg_ocr::desktop);
                let areas = if cfg.regions.is_empty() {
                    vec![band(bounds, cfg.live_band)]
                } else if window.is_some() {
                    relative_regions(bounds, &cfg.regions)
                } else {
                    cfg.regions.clone()
                };
                for (i, scanner) in scanners.iter_mut().enumerate() {
                    if let Some(area) = areas.get(i) {
                        if let Some(blocks) = scanner.scan(*area, &cfg)? {
                            layers[i] = blocks;
                        }
                    } else if !layers[i].is_empty() {
                        layers[i].clear();
                        *scanner = Default::default();
                    }
                }
                Ok((
                    read_lines(&layers),
                    areas.first().copied().unwrap_or(bounds),
                ))
            })();
            let failed = sample.is_err();
            let (source, area) = match sample {
                Ok(pair) => {
                    last_error = None;
                    pair
                }
                Err(e) => {
                    let msg = e.to_string();
                    if last_error.as_ref() != Some(&msg) {
                        let _ = notify.send(Event::Status(epoch, msg.clone()));
                        last_error = Some(msg);
                    }
                    scanners.iter_mut().for_each(|s| *s = Default::default());
                    layers = Default::default();
                    (String::new(), Rect::default())
                }
            };
            // A missed frame is common on fades. Never debounce new dialogue.
            if !source.is_empty() {
                blank = None;
            }
            let clear = failed
                || (source.is_empty()
                    && blank.get_or_insert(started).elapsed() >= Duration::from_millis(95));
            if source != previous && (clear || !source.is_empty()) {
                revision += 1;
                previous.clone_from(&source);
                let update = Caption {
                    source,
                    area,
                    revision,
                    started,
                    ocr: started.elapsed().as_millis(),
                };
                publish.send_modify(|slot| {
                    *slot = Some(update);
                    let _ = notify.send(Event::Frame(epoch, vec![], vec![], true));
                });
            }
            let delay = Duration::from_millis(if failed { 750 } else { cfg.live_interval });
            while !stop.load(Ordering::Acquire) && started.elapsed() < delay {
                thread::sleep(
                    delay
                        .saturating_sub(started.elapsed())
                        .min(Duration::from_millis(40)),
                );
            }
        }
    });
    let mut router = ytvg_llm::Router::new(&dir);
    let _ = router.prepare_live(&session.cfg);
    let mut skipped = 0;
    let mut seen = 0;
    while latest.changed().await.is_ok() && !session.stopped() {
        let Some(c) = latest.borrow_and_update().clone() else {
            continue;
        };
        skipped += c.revision - seen - 1;
        seen = c.revision;
        if c.source.is_empty() {
            continue;
        }
        // Abandon a slow HTTP request instead of letting its timeout or retry
        // delay block several subsequent captions. Synchronous local inference
        // still finishes on this worker and is checked again below.
        let request =
            router.translate(&session.cfg, &session.keys, std::slice::from_ref(&c.source));
        let Some(result) = until_changed(&mut latest, request).await else {
            skipped += 1;
            continue;
        };
        if session.stopped() {
            break;
        }
        if latest.has_changed().unwrap_or(true) {
            skipped += 1;
            continue;
        }
        let target = match result {
            Ok(mut lines) => lines.pop().context("Empty translation")?,
            Err(e) => {
                let _ = tx.send(Event::Status(epoch, e.to_string()));
                tokio::time::sleep(Duration::from_millis(800)).await;
                continue;
            }
        };
        let text = if session.cfg.live_bilingual {
            format!("{target}\n{}", c.source)
        } else {
            target.clone()
        };
        let block = TextBlock {
            rect: c.area,
            text,
            fg_color: 0xffffff,
            ..Default::default()
        };
        // Hold a read guard through publication so a new clear cannot race us.
        let current = latest.borrow();
        if current.as_ref().is_some_and(|v| v.revision == c.revision) {
            let _ = tx.send(Event::Frame(
                epoch,
                vec![block],
                vec![Entry {
                    source: c.source,
                    target,
                }],
                true,
            ));
            let _ = tx.send(Event::LiveStats(
                epoch,
                c.ocr,
                c.started.elapsed().as_millis(),
                skipped,
            ));
        } else {
            skipped += 1;
        }
    }
    Ok(())
}

#[tokio::test]
async fn stalled_translation_releases_latest_even_if_movie_pauses() {
    let (tx, mut rx) = watch::channel(None);
    let sender = tx.clone();
    let stalled = async move {
        for revision in 1..=3 {
            sender
                .send(Some(Caption {
                    revision,
                    source: format!("Line {revision}"),
                    area: Rect::default(),
                    started: Instant::now(),
                    ocr: 0,
                }))
                .unwrap();
        }
        std::future::pending::<String>().await
    };
    let check = async {
        assert!(until_changed(&mut rx, stalled).await.is_none());
        rx.changed().await.unwrap();
        assert_eq!(rx.borrow_and_update().as_ref().unwrap().source, "Line 3");
        assert_eq!(until_changed(&mut rx, async { 42 }).await, Some(42));
        drop(tx);
        assert_eq!(until_changed(&mut rx, async { 43 }).await, None);
        assert!(rx.changed().await.is_err());
    };
    tokio::time::timeout(Duration::from_secs(2), check)
        .await
        .unwrap();
}

#[test]
fn crops_bottom_of_negative_monitor_and_joins_wrapped_lines() {
    let r = Rect {
        x: -1024,
        y: -800,
        w: 1024,
        h: 800,
    };
    assert_eq!(
        band(r, 25),
        Rect {
            y: -200,
            h: 200,
            ..r
        }
    );
    let b = |s: &str| TextBlock {
        text: s.into(),
        ..Default::default()
    };
    assert_eq!(
        read_lines(&[vec![b("  Good"), b("..."), b("morning! ")]]),
        "Good morning!"
    );
}
