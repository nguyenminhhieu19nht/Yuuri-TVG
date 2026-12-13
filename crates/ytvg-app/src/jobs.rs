use crate::{localize, pipeline::Event};
use anyhow::{Context, Result, ensure};
use std::{io::Write, path::PathBuf, sync::mpsc, thread};
use ytvg_core::{Config, Keys, i18n::select, ipc::Entry};

pub fn demo() -> Result<(ytvg_core::TextBlock, u128)> {
    let start = std::time::Instant::now();
    let cfg = Config {
        source: "en".into(),
        target: "vi".into(),
        provider: "opus".into(),
        ..Default::default()
    };
    let mut block = ytvg_ocr::Scanner::new()
        .demo(&cfg)?
        .into_iter()
        .next()
        .context("Windows OCR: no text")?;
    ensure!(
        block.text.trim().eq_ignore_ascii_case("Start game"),
        "Windows OCR: unexpected text"
    );
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let mut router = ytvg_llm::Router::new(&std::env::temp_dir());
    let out =
        rt.block_on(router.translate(&cfg, &Keys::new(), std::slice::from_ref(&block.text)))?;
    block.text = out.into_iter().next().context("OPUS: no text")?;
    ensure!(
        block.text.to_lowercase().contains("trò chơi"),
        "OPUS: unexpected output"
    );
    Ok((block, start.elapsed().as_millis()))
}

pub enum Job {
    Text(String),
    File,
    Export(Vec<u8>),
}
pub type Cancel = tokio::sync::oneshot::Sender<()>;

pub fn launch_luna() -> Result<()> {
    let folder = std::env::current_exe()?.with_file_name("LunaTranslator_x64");
    std::process::Command::new(folder.join("LunaTranslator.exe"))
        .current_dir(folder)
        .spawn()
        .context("LunaTranslator_x64/LunaTranslator.exe")?;
    Ok(())
}

pub fn start(job: Job, dir: PathBuf, cfg: Config, keys: Keys, tx: mpsc::Sender<Event>) -> Cancel {
    let (cancel, stopped) = tokio::sync::oneshot::channel();
    thread::spawn(move || {
        let result = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(anyhow::Error::from)
            .and_then(|rt| {
                rt.block_on(async {
                    tokio::select! {
                        biased;
                        _=stopped=>Ok((String::new(),None)),
                        reply=run(job,dir,&cfg,&keys)=>reply,
                    }
                })
            });
        let (msg, entry) = result.unwrap_or_else(|e| (format!("{e:#}"), None));
        let _ = tx.send(Event::Done(msg, entry));
    });
    cancel
}

async fn run(job: Job, dir: PathBuf, cfg: &Config, keys: &Keys) -> Result<(String, Option<Entry>)> {
    let cancelled = || Ok((String::new(), None));
    match job {
        Job::Text(source) => {
            ensure!(
                !source.trim().is_empty() && source.len() <= 16384,
                "Invalid text length"
            );
            let mut router = ytvg_llm::Router::new(&dir);
            let target = router
                .translate(cfg, keys, std::slice::from_ref(&source))
                .await?
                .pop()
                .context("Empty translation")?;
            Ok((String::new(), Some(Entry { source, target })))
        }
        Job::File => {
            let extensions: Vec<_> = localize::supported_extensions()
                .split(';')
                .map(|ext| ext.trim_start_matches("*."))
                .collect();
            let Some(file) = rfd::AsyncFileDialog::new()
                .add_filter("YuuriTVG", &extensions)
                .pick_file()
                .await
            else {
                return cancelled();
            };
            let input = file.path();
            let ext = input
                .extension()
                .and_then(|s| s.to_str())
                .context("Extension")?;
            let name = format!(
                "{}.translated.{ext}",
                input.file_stem().unwrap_or_default().to_string_lossy()
            );
            let Some(dest) = rfd::AsyncFileDialog::new()
                .set_directory(input.parent().context("Folder")?)
                .set_file_name(name)
                .add_filter("YuuriTVG", &[ext])
                .save_file()
                .await
            else {
                return cancelled();
            };
            let mut router = ytvg_llm::Router::new(&dir);
            let n = localize::translate_file(input, dest.path(), cfg, keys, &mut router).await?;
            Ok((format!("✓ {n} · {}", dest.path().display()), None))
        }
        Job::Export(bytes) => {
            let Some(dest) = rfd::AsyncFileDialog::new()
                .set_file_name("YuuriTVG.json")
                .add_filter("JSON", &["json"])
                .save_file()
                .await
            else {
                return cancelled();
            };
            std::fs::File::create_new(dest.path())
                .context(select(
                    &cfg.language,
                    "Choose a new file",
                    "Chọn tên tệp mới",
                    "请选择新文件",
                ))?
                .write_all(&bytes)?;
            Ok((format!("✓ {}", dest.path().display()), None))
        }
    }
}
