//! One router per film run. The WebView owns the playback clock and sends only
//! the next small batch of dialogue. Optional grayscale crops go to local OCR only.
use crate::pipeline::Event;
use anyhow::{Result, ensure};
use serde_json::json;
use std::{path::PathBuf, sync::mpsc, thread, time::Instant};
use ytvg_core::{Config, Keys};

pub struct Crop {
    pub id: u64,
    pub width: i32,
    pub height: i32,
    pub pixels: String,
    pub source: String,
}

pub fn crop_worker(events: mpsc::Sender<Event>) -> mpsc::SyncSender<Crop> {
    let (tx, rx) = mpsc::sync_channel::<Crop>(1);
    thread::spawn(move || {
        for c in rx {
            let mut msg = json!({"event":"film_crop","id":c.id});
            match ytvg_ocr::movie_crop(c.width, c.height, &c.pixels, &c.source) {
                Ok(line) => msg["line"] = json!(line),
                Err(e) => msg["error"] = json!(e.to_string()),
            }
            if events.send(Event::Film(msg)).is_err() {
                break;
            }
        }
    });
    tx
}

pub struct Worker {
    pub session: u64,
    submit: mpsc::SyncSender<(u64, Vec<String>)>,
    _cancel: tokio::sync::oneshot::Sender<()>,
}

impl Worker {
    pub fn start(
        session: u64,
        dir: PathBuf,
        cfg: Config,
        keys: Keys,
        events: mpsc::Sender<Event>,
    ) -> Result<Self> {
        let (submit, requests) = mpsc::sync_channel::<(u64, Vec<String>)>(1);
        let (cancel, mut stop) = tokio::sync::oneshot::channel();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        thread::Builder::new().name("film".into()).spawn(move || {
            let mut router = ytvg_llm::Router::new(&dir);
            while let Ok((batch,lines)) = requests.recv() {
                let start = Instant::now();
                let result = rt.block_on(async {
                        tokio::select! {
                            biased;
                            _=&mut stop=>None,
                            reply=router.translate(&cfg,&keys,&lines)=>Some(reply),
                        }
                });
                let Some(result) = result else { break };
                let mut msg = json!({"event":"film","session":session,"batch":batch,"ms":start.elapsed().as_millis()});
                match result {
                    Ok(out) => msg["lines"] = json!(out),
                    Err(e) => msg["error"] = json!(e.to_string()),
                }
                if events.send(Event::Film(msg)).is_err() { break; }
            }
        })?;
        Ok(Self {
            session,
            submit,
            _cancel: cancel,
        })
    }

    pub fn push(&self, batch: u64, lines: Vec<String>) -> Result<()> {
        ensure!(
            (1..=24).contains(&lines.len())
                && lines
                    .iter()
                    .all(|l| !l.trim().is_empty() && l.len() <= 16384),
            "Invalid subtitle batch"
        );
        self.submit
            .try_send((batch, lines))
            .map_err(|_| anyhow::anyhow!("Film worker busy"))
    }
}

/// Compare both local decoding paths with the same uncached dialogue. Measure
/// wall time, not just inference, and keep warm-up separate from steady state.
pub fn benchmark() -> Result<()> {
    let lines = [
        "Do you know where we are?",
        "This is the last train.",
        "How long have you been here?",
        "I have a question.",
        "Please wait for me.",
        "The sky is getting darker.",
        "I will come back tomorrow.",
        "We have to hurry.",
        "Are you ready to go?",
        "I thought you were asleep.",
        "Let's go home.",
        "What a beautiful day!",
    ];
    let cfg = Config {
        provider: "opus".into(),
        source: "en".into(),
        target: "vi".into(),
        ..Default::default()
    };
    let keys = Keys::new();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let dir = std::env::temp_dir();
    for fast in [false, true] {
        let start = Instant::now();
        let mut router = ytvg_llm::Router::new(&dir);
        if fast {
            router.prepare_live(&Config {
                live_fast: true,
                ..cfg.clone()
            })?;
        }
        let mut scanner = ytvg_ocr::Scanner::new();
        let warm = scanner.demo(&cfg)?;
        ensure!(!warm.is_empty(), "OCR warm-up failed");
        rt.block_on(router.translate(&cfg, &keys, &[warm[0].text.clone()]))?;
        let cold = start.elapsed().as_millis();
        let mut samples = Vec::new();
        for line in lines {
            let start = Instant::now();
            let text = ytvg_ocr::sample_caption(line, &cfg)?;
            ensure!(!text.is_empty(), "OCR sample failed");
            let out = rt.block_on(router.translate(&cfg, &keys, &[text]))?;
            ensure!(out.len() == 1 && !out[0].is_empty(), "Invalid translation");
            samples.push(start.elapsed().as_millis());
        }
        samples.sort_unstable();
        println!(
            "synthetic OCR + OPUS fast={fast}: cold {cold} ms; warm n={} median {} ms, max {} ms",
            samples.len(),
            (samples[5] + samples[6]) / 2,
            samples[11]
        );
    }
    let (tx, rx) = mpsc::channel();
    let start = Instant::now();
    let worker = Worker::start(1, dir, cfg, keys, tx)?;
    worker.push(1, lines.into_iter().map(str::to_owned).collect())?;
    let Event::Film(msg) = rx.recv_timeout(std::time::Duration::from_secs(60))? else {
        anyhow::bail!("Expected film result")
    };
    ensure!(
        msg["lines"]
            .as_array()
            .is_some_and(|a| a.len() == lines.len()),
        "Film batch failed: {}",
        msg["error"]
    );
    println!(
        "film worker, cold OPUS, 12 lines: {} ms",
        start.elapsed().as_millis()
    );
    Ok(())
}

#[test]
fn glossary_batch_round_trip_keeps_order_and_clock_ids() -> Result<()> {
    let (tx, rx) = mpsc::channel();
    let cfg = Config {
        provider: "ollama".into(),
        glossary: [
            ("Hello".into(), "Chào".into()),
            ("Bye".into(), "Tạm biệt".into()),
        ]
        .into(),
        ..Default::default()
    };
    let w = Worker::start(7, std::env::temp_dir(), cfg, Keys::new(), tx)?;
    assert!(w.push(0, vec!["test".into(); 25]).is_err());
    w.push(3, vec!["Bye".into(), "Hello".into(), "Bye".into()])?;
    let Event::Film(data) = rx.recv_timeout(std::time::Duration::from_secs(5))? else {
        panic!()
    };
    assert_eq!(data["session"], 7);
    assert_eq!(data["batch"], 3);
    assert_eq!(data["lines"], json!(["Tạm biệt", "Chào", "Tạm biệt"]));
    Ok(())
}
