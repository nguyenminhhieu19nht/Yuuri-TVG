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
    File {
        mode: String,
    },
    Folder {
        mode: String,
    },
    Build {
        scan: std::sync::Arc<crate::package::Scan>,
        ids: Vec<usize>,
    },
    ApplyPatch {
        restore: bool,
    },
    Export(Vec<u8>),
    FilmExport(String),
}
pub struct Cancel {
    pub sender: Option<tokio::sync::oneshot::Sender<()>>,
    pub installing: bool,
}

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
    let cancellable = !matches!(&job, Job::ApplyPatch { .. });
    thread::spawn(move || {
        let result = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(anyhow::Error::from)
        {
            Ok(rt) => rt.block_on(async {
                if cancellable {
                    tokio::select! {
                        biased;
                        _ = stopped => Ok((String::new(), None)),
                        reply = run(job, dir, &cfg, &keys, &tx) => reply,
                    }
                } else {
                    run(job, dir, &cfg, &keys, &tx).await
                }
            }),
            Err(error) => Err(error),
        };
        let (msg, entry) = result.unwrap_or_else(|e| (format!("{e:#}"), None));
        let _ = tx.send(Event::Done(msg, entry));
    });
    Cancel {
        sender: cancellable.then_some(cancel),
        installing: !cancellable,
    }
}

async fn run(
    job: Job,
    dir: PathBuf,
    cfg: &Config,
    keys: &Keys,
    tx: &mpsc::Sender<Event>,
) -> Result<(String, Option<Entry>)> {
    let cancelled = || Ok((String::new(), None));
    let lang = &cfg.language;
    match job {
        Job::FilmExport(srt) => {
            ensure!(
                !srt.trim().is_empty() && srt.len() <= 32 * 1024 * 1024,
                "Invalid subtitle size"
            );
            let Some(file) = rfd::AsyncFileDialog::new()
                .set_file_name("YuuriTVG.translated.srt")
                .add_filter("SubRip", &["srt"])
                .save_file()
                .await
            else {
                return cancelled();
            };
            let path = file.path();
            ensure!(
                path.extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|s| s.eq_ignore_ascii_case("srt")),
                ".srt"
            );
            let mut tmp = tempfile::NamedTempFile::new_in(path.parent().context("Folder")?)?;
            tmp.write_all(srt.as_bytes())?;
            tmp.persist_noclobber(path)
                .context("Choose a new SRT file")?;
            Ok((format!("✓ {}", path.display()), None))
        }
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
        Job::File { mode } => {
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
            let review =
                localize::translate_file_mode(input, dest.path(), &mode, cfg, keys, &mut router)
                    .await?;
            let n = review.count;
            let _ = tx.send(Event::Review(vec![(dest.path().to_owned(), review)]));
            Ok((format!("✓ {n} · {}", dest.path().display()), None))
        }
        Job::Folder { mode } => {
            let Some(source) = rfd::AsyncFileDialog::new()
                .set_title(select(
                    lang,
                    "Select one game or language folder",
                    "Chọn thư mục của một game hoặc một ngôn ngữ",
                    "选择单个游戏或语言目录",
                ))
                .pick_folder()
                .await
            else {
                return cancelled();
            };
            // Dropping the receiver on Cancel also stops the directory walk.
            let (guard, stop) = tokio::sync::oneshot::channel::<()>();
            let scan = tokio::task::spawn_blocking(move || {
                crate::package::scan(source.path(), &mode, || guard.is_closed())
            })
            .await??;
            drop(stop);
            let _ = tx.send(Event::Scan(std::sync::Arc::new(scan)));
            cancelled()
        }
        Job::Build { scan, ids } => {
            let Some(parent) = rfd::AsyncFileDialog::new()
                .set_title(select(
                    lang,
                    "Save outside the game folder",
                    "Chọn nơi lưu bên ngoài thư mục game",
                    "在游戏目录外保存",
                ))
                .pick_folder()
                .await
            else {
                return cancelled();
            };
            let mut router = ytvg_llm::Router::new(&dir);
            let (output, strings, reviews) = scan
                .translate(&ids, parent.path(), cfg, keys, &mut router, |done, path| {
                    let _ = tx.send(Event::Progress(done, ids.len(), path.display().to_string()));
                })
                .await?;
            let _ = tx.send(Event::Review(reviews));
            Ok((
                format!(
                    "✓ {} {} · {} {} · {}",
                    ids.len(),
                    select(lang, "files", "tệp", "文件"),
                    strings,
                    select(lang, "strings", "chuỗi", "条"),
                    output.display()
                ),
                None,
            ))
        }
        Job::ApplyPatch { restore } => {
            let title = if restore {
                select(
                    lang,
                    "Choose a YuuriTVG backup folder",
                    "Chọn thư mục YuuriTVG-backup",
                    "选择备份目录",
                )
            } else {
                select(
                    lang,
                    "Choose a YuuriTVG patch folder",
                    "Chọn thư mục gói dịch YuuriTVG",
                    "选择翻译补丁目录",
                )
            };
            let Some(first) = rfd::AsyncFileDialog::new()
                .set_title(title)
                .pick_folder()
                .await
            else {
                return cancelled();
            };
            let Some(second) = rfd::AsyncFileDialog::new()
                .set_title(select(
                    lang,
                    "Choose the original scanned folder",
                    "Chọn đúng thư mục đã quét ban đầu",
                    "选择最初扫描的目录",
                ))
                .set_directory(first.path().parent().unwrap_or(first.path()))
                .pick_folder()
                .await
            else {
                return cancelled();
            };
            let Some((count, path)) = crate::package::install(
                first.path(),
                second.path(),
                restore,
                lang,
                |count, backup| {
                    let action = if restore {
                        select(
                            lang,
                            "Restore originals?",
                            "Khôi phục tệp gốc?",
                            "恢复原始文件？",
                        )
                    } else {
                        select(
                            lang,
                            "Install translation?",
                            "Cài gói dịch vào game?",
                            "安装翻译补丁？",
                        )
                    };
                    let message = format!(
                        "{count} {}\n{}\n→ {}\n\n{}\n{}",
                        select(
                            lang,
                            "files will be replaced. Close the game first.",
                            "tệp sẽ được thay thế. Hãy đóng game trước.",
                            "个文件将被替换，请先关闭游戏。"
                        ),
                        first.path().display(),
                        second.path().display(),
                        select(lang, "Backup", "Bản sao lưu", "备份"),
                        backup.display()
                    );
                    rfd::MessageDialog::new()
                        .set_title(action)
                        .set_description(message)
                        .set_buttons(rfd::MessageButtons::OkCancel)
                        .show()
                        == rfd::MessageDialogResult::Ok
                },
            )?
            else {
                return cancelled();
            };
            Ok((
                format!(
                    "✓ {count} {} · {}",
                    select(lang, "files · Backup", "tệp · Bản sao lưu", "文件 · 备份"),
                    path.display()
                ),
                None,
            ))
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
