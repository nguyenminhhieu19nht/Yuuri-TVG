//! A package contains only the selected loose resources. A backup reverses its hashes.
use crate::localize::{self, IGNORED_DIRS, MAX_TEXT_FILE_BYTES};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    fs,
    io::Write,
    os::windows::fs::MetadataExt,
    path::{Component, Path, PathBuf},
};
use tempfile::NamedTempFile;
use ytvg_core::{Config, Keys, i18n::select};

const MANIFEST: &str = "YuuriTVG-package.json";
const REPARSE: u32 = 0x400;
const MAX_FILES: usize = 20_000;
fn hash(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut result = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(result, "{byte:02x}").unwrap();
    }
    result
}
fn ignored(name: &str) -> bool {
    name.starts_with('.') || IGNORED_DIRS.iter().any(|s| name.eq_ignore_ascii_case(s))
}
fn checked(root: &Path, rel: &Path) -> Result<PathBuf> {
    ensure!(
        localize::supported_file(rel) && rel.components().count() <= 65,
        "Invalid text path"
    );
    let mut path = root.to_owned();
    for part in rel.components() {
        let Component::Normal(name) = part else {
            bail!("Invalid path")
        };
        let name = name.to_str().context("Unicode path required")?;
        ensure!(
            !ignored(name) && !name.contains([':', '/', '\\']) && !name.ends_with(['.', ' ']),
            "Invalid path"
        );
        path.push(name);
        ensure!(
            fs::symlink_metadata(&path)?.file_attributes() & REPARSE == 0,
            "Linked path: {}",
            path.display()
        );
    }
    let meta = path.metadata()?;
    ensure!(
        meta.is_file()
            && meta.len() <= MAX_TEXT_FILE_BYTES
            && path.canonicalize()?.starts_with(root),
        "Invalid resource: {}",
        path.display()
    );
    Ok(path)
}

#[derive(Serialize)]
pub struct Candidate {
    relative: PathBuf,
    count: usize,
    preview: String,
    #[serde(skip)]
    original: String,
}
#[derive(Serialize)]
pub struct Scan {
    pub root: PathBuf,
    pub files: Vec<Candidate>,
    pub skipped: usize,
    pub issues: Vec<String>,
    mode: String,
    engines: Vec<&'static str>,
}
fn classify(path: &Path, mode: &str) -> bool {
    let ext = path
        .extension()
        .unwrap()
        .to_string_lossy()
        .to_ascii_lowercase();
    match mode {
        "auto" => {}
        "rpg" | "dictionary" => return ext == "json",
        "subtitles" => return matches!(ext.as_str(), "vtt" | "srt" | "ass" | "ssa"),
        "tables" => return matches!(ext.as_str(), "po" | "tsv" | "csv"),
        "text" => return matches!(ext.as_str(), "txt" | "po"),
        _ => return false,
    }
    if !matches!(ext.as_str(), "json" | "txt") {
        return true;
    }
    let stem = path
        .file_stem()
        .unwrap()
        .to_string_lossy()
        .to_ascii_lowercase();
    if ext == "json"
        && (matches!(stem.as_str(), "commonevents" | "troops")
            || stem
                .strip_prefix("map")
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())))
    {
        return true;
    }
    let folders = [
        "locale",
        "locales",
        "lang",
        "language",
        "languages",
        "i18n",
        "l10n",
        "translation",
        "translations",
        "localization",
        "localizations",
        "strings",
        "dialogue",
        "dialogues",
        "text",
        "texts",
        "subtitles",
        "tl",
    ];
    path.parent().is_some_and(|p| {
        p.iter()
            .any(|c| folders.contains(&c.to_string_lossy().to_ascii_lowercase().as_str()))
    }) || stem.split(['.', '_', '-']).any(|part| {
        folders.contains(&part)
            || matches!(part, "menu" | "dialog" | "en" | "ja" | "zh" | "vi" | "ko")
    })
}

pub fn scan(root: &Path, mode: &str, cancelled: impl Fn() -> bool) -> Result<Scan> {
    let root = root.canonicalize()?;
    ensure!(
        root.file_name()
            .is_some_and(|name| !ignored(&name.to_string_lossy()))
            && !root.join(MANIFEST).exists(),
        "Select a single game folder"
    );
    let mut report = Scan {
        root: root.clone(),
        files: vec![],
        mode: mode.into(),
        skipped: 0,
        issues: vec![],
        engines: vec![],
    };
    let mut dirs = vec![root.clone()];
    let mut visited = 0;
    let mut total = 0;
    while let Some(dir) = dirs.pop() {
        if dir.join(MANIFEST).exists() {
            continue;
        }
        for item in fs::read_dir(&dir)? {
            ensure!(!cancelled(), "Cancelled");
            let item = item?;
            visited += 1;
            ensure!(visited <= 500_000, "Select a smaller folder");
            let name = item.file_name().to_string_lossy().to_ascii_lowercase();
            if ignored(&name) || item.metadata()?.file_attributes() & REPARSE != 0 {
                continue;
            }
            let path = item.path();
            let rel = path.strip_prefix(&root)?;
            let engine = if name.ends_with("_data") || name == "unityplayer.dll" {
                Some("Unity")
            } else if name.ends_with(".pak") || name.ends_with(".utoc") {
                Some("Unreal?")
            } else if name.ends_with(".pck") || name == "project.godot" {
                Some("Godot")
            } else if name.ends_with(".rpa") || name.ends_with(".rpyc") {
                Some("Ren’Py")
            } else if matches!(
                name.as_str(),
                "rpg_core.js" | "rmmz_core.js" | "commonevents.json" | "map001.json"
            ) {
                Some("RPG Maker MV/MZ")
            } else {
                None
            };
            if let Some(e) = engine
                && !report.engines.contains(&e)
            {
                report.engines.push(e);
            }
            if item.file_type()?.is_dir() {
                if rel.components().count() <= 64 {
                    dirs.push(path);
                }
                continue;
            }
            if !localize::supported_file(rel)
                || name.contains(".translated.")
                || !classify(path.strip_prefix(root.parent().unwrap())?, mode)
            {
                continue;
            }
            ensure!(
                report.files.len() + report.skipped < MAX_FILES,
                "Select a smaller folder"
            );
            let actual = if mode == "auto"
                && (name.starts_with("map")
                    || matches!(name.as_str(), "commonevents.json" | "troops.json"))
                && name.ends_with(".json")
            {
                "rpg"
            } else {
                mode
            };
            match checked(&root, rel).and_then(|p| localize::inspect(&p, actual)) {
                Ok((source, count, preview)) if count > 0 => {
                    total += source.len();
                    ensure!(
                        total <= 512 * 1024 * 1024,
                        "Select a smaller folder (512 MiB)"
                    );
                    report.files.push(Candidate {
                        relative: rel.into(),
                        count,
                        preview,
                        original: hash(source.as_bytes()),
                    });
                }
                other => {
                    report.skipped += 1;
                    if let Err(err) = other
                        && report.issues.len() < 10
                    {
                        report.issues.push(format!("{} · {err}", rel.display()));
                    }
                }
            }
        }
    }
    report.files.sort_by(|a, b| a.relative.cmp(&b.relative));
    Ok(report)
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    relative: PathBuf,
    before: String,
    after: String,
}
#[derive(Serialize, Deserialize)]
struct Manifest {
    version: u8,
    root: PathBuf,
    restore: bool,
    entries: Vec<Entry>,
}
fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().context("Parent folder")?)?;
    let mut out = fs::File::create_new(path)?;
    out.write_all(bytes)?;
    out.sync_all()?;
    Ok(())
}
fn publish(stage: tempfile::TempDir, out: &Path, manifest: &Manifest) -> Result<()> {
    let index = serde_json::to_vec_pretty(manifest)?;
    ensure!(
        index.len() as u64 <= MAX_TEXT_FILE_BYTES,
        "Package index exceeds 16 MiB"
    );
    write_new(&stage.path().join(MANIFEST), &index)?;
    ensure!(
        !out.try_exists()?,
        "Folder already exists: {}",
        out.display()
    );
    fs::rename(stage.path(), out)?;
    Ok(())
}
fn available(parent: &Path, base: &str) -> Result<PathBuf> {
    for i in 1..=9999 {
        let dir = if i == 1 {
            parent.join(base)
        } else {
            parent.join(format!("{base}-{i}"))
        };
        if !dir.try_exists()? {
            return Ok(dir);
        }
    }
    bail!("Choose another destination")
}
impl Scan {
    pub async fn translate(
        &self,
        ids: &[usize],
        parent: &Path,
        cfg: &Config,
        keys: &Keys,
        router: &mut ytvg_llm::Router,
        mut progress: impl FnMut(usize, &Path),
    ) -> Result<(PathBuf, usize, Vec<(PathBuf, localize::Review)>)> {
        let parent = parent.canonicalize()?;
        ensure!(
            !parent.starts_with(&self.root),
            "{}",
            select(
                &cfg.language,
                "Choose a folder outside the game",
                "Chọn nơi lưu bên ngoài thư mục game",
                "请在游戏目录外保存"
            )
        );
        let lang: String = cfg
            .target
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .take(24)
            .collect();
        let output = available(
            &parent,
            &format!(
                "{}-YuuriTVG-{lang}",
                self.root
                    .file_name()
                    .context("Game folder")?
                    .to_string_lossy()
            ),
        )?;
        ensure!(
            !ids.is_empty()
                && ids.len() <= self.files.len()
                && ids.iter().all(|id| *id < self.files.len())
                && ids.iter().collect::<HashSet<_>>().len() == ids.len(),
            "Selection"
        );
        let stage = tempfile::tempdir_in(&parent)?;
        let mut manifest = Manifest {
            version: 1,
            root: self.root.clone(),
            restore: false,
            entries: vec![],
        };
        let mut strings = 0;
        let mut reviews = Vec::new();
        // Translate the exact bytes previewed. A game update cannot substitute new text.
        for (i, id) in ids.iter().enumerate() {
            let file = self.files.get(*id).context("Invalid selection")?;
            let rel = &file.relative;
            let src = checked(&self.root, rel)?;
            let bytes = fs::read(&src)?;
            ensure!(
                hash(&bytes) == file.original,
                "{} · {}",
                select(
                    &cfg.language,
                    "File changed. Scan again",
                    "Tệp đã đổi. Hãy quét lại",
                    "文件已变更，请重新扫描"
                ),
                rel.display()
            );
            let dest = stage.path().join(rel);
            fs::create_dir_all(dest.parent().unwrap())?;
            progress(i, rel);
            let snapshot = tempfile::Builder::new()
                .suffix(&format!(".{}", src.extension().unwrap().to_string_lossy()))
                .tempfile_in(stage.path())?;
            snapshot.as_file().write_all(&bytes)?;
            let review = localize::translate_file_mode(
                snapshot.path(),
                &dest,
                &self.mode,
                cfg,
                keys,
                router,
            )
            .await
            .with_context(|| rel.display().to_string())?;
            strings += review.count;
            if reviews.len() < 50 {
                reviews.push((rel.clone(), review));
            }
            snapshot.close()?;
            ensure!(
                dest.metadata()?.len() <= MAX_TEXT_FILE_BYTES,
                "{} exceeds 16 MiB",
                rel.display()
            );
            let after = hash(&fs::read(&dest)?);
            manifest.entries.push(Entry {
                relative: rel.clone(),
                before: file.original.clone(),
                after,
            });
        }
        publish(stage, &output, &manifest)?;
        Ok((output, strings, reviews))
    }
}

fn matching(path: &Path, expected: &str, lang: &str) -> Result<Vec<u8>> {
    let bytes = fs::read(path)?;
    ensure!(
        hash(&bytes) == expected,
        "{} · {}",
        select(
            lang,
            "File changed. Check the game version and scan again",
            "Tệp đã thay đổi. Kiểm tra phiên bản game và quét lại",
            "文件已变更，请检查版本后重新扫描"
        ),
        path.display()
    );
    Ok(bytes)
}
fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut tmp = NamedTempFile::new_in(path.parent().context("Parent")?)?;
    tmp.write_all(bytes)?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

pub fn install(
    folder: &Path,
    game: &Path,
    restore: bool,
    lang: &str,
    confirm: impl FnOnce(usize, &Path) -> bool,
) -> Result<Option<(usize, PathBuf)>> {
    let folder = folder.canonicalize()?;
    let game = game.canonicalize()?;
    ensure!(
        !folder.starts_with(&game) && !game.starts_with(&folder),
        "{}",
        select(
            lang,
            "Keep the package outside the game",
            "Đặt gói dịch và sao lưu ngoài thư mục game",
            "请将补丁和备份放在游戏目录外"
        )
    );
    let index = checked(&folder, Path::new(MANIFEST)).context(select(
        lang,
        "Select the folder containing YuuriTVG-package.json",
        "Chọn thư mục chứa YuuriTVG-package.json",
        "请选择含 YuuriTVG-package.json 的文件夹",
    ))?;
    let pack: Manifest = serde_json::from_slice(&fs::read(index)?)?;
    ensure!(
        pack.version == 1
            && pack.restore == restore
            && pack.root == game
            && (1..=MAX_FILES).contains(&pack.entries.len()),
        "{}",
        select(
            lang,
            "Check package type and original game folder",
            "Kiểm tra loại gói và chọn đúng thư mục đã quét",
            "请核对补丁类型和原游戏目录"
        )
    );
    let parent = folder.parent().context("Parent")?;
    let backup = available(
        parent,
        if restore {
            "YuuriTVG-redo"
        } else {
            "YuuriTVG-backup"
        },
    )?;
    let stage = tempfile::tempdir_in(parent)?;
    let mut reverse = Manifest {
        version: 1,
        root: game.clone(),
        restore: !restore,
        entries: vec![],
    };
    let mut unique = HashSet::new();
    for e in &pack.entries {
        let rel = &e.relative;
        let target = checked(&game, rel)?;
        ensure!(
            unique.insert(target.canonicalize()?.to_string_lossy().to_lowercase())
                && !target.metadata()?.permissions().readonly(),
            "{}",
            rel.display()
        );
        let source = checked(&folder, rel)?;
        matching(&source, &e.after, lang)?;
        let current = matching(&target, &e.before, lang)?;
        write_new(&stage.path().join(rel), &current)?;
        reverse.entries.push(Entry {
            relative: rel.clone(),
            before: e.after.clone(),
            after: e.before.clone(),
        });
    }
    if !confirm(pack.entries.len(), &backup) {
        return Ok(None);
    }
    publish(stage, &backup, &reverse)?;
    let swap = |dir: &Path, e: &Entry| -> Result<()> {
        let bytes = matching(&checked(dir, &e.relative)?, &e.after, lang)?;
        let target = checked(&game, &e.relative)?;
        matching(&target, &e.before, lang)?;
        replace(&target, &bytes)
    };
    for (i, e) in pack.entries.iter().enumerate() {
        if let Err(error) = swap(&folder, e) {
            let mut failed = vec![];
            for prev in reverse.entries[..i].iter().rev() {
                if swap(&backup, prev).is_err() {
                    failed.push(&prev.relative);
                }
            }
            bail!(
                "{error:#} · {} · rollback errors: {failed:?}",
                backup.display()
            );
        }
    }
    Ok(Some((pack.entries.len(), backup)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn install(folder: &Path, game: &Path, restore: bool, lang: &str) -> Result<(usize, PathBuf)> {
        super::install(folder, game, restore, lang, |_, _| true)?.context("Expected install")
    }
    #[tokio::test]
    async fn scan_preview_select_install_and_restore() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("Thị trấn");
        let menu = root.join("Locales/en.json");
        let map = root.join("www/data/Map001.json");
        let original = r#"{"events":[{"code":401,"parameters":["Hello"]}]}"#;
        write_new(&menu, br#"{"menu":"Hello"}"#)?;
        write_new(&map, original.as_bytes())?;
        write_new(&root.join("saves/en.json"), br#"{"private":"skip"}"#)?;
        write_new(&root.join("intro.srt"), b"bad")?;
        let scan = scan(&root, "auto", || false)?;
        assert_eq!((scan.files.len(), scan.skipped), (2, 1));
        let i = scan
            .files
            .iter()
            .position(|f| f.relative.ends_with("Map001.json"))
            .unwrap();
        assert_eq!(scan.files[i].preview, "Hello");
        let mut cfg = Config {
            provider: "ollama".into(),
            ..Default::default()
        };
        cfg.glossary.insert("Hello".into(), "Chào".into());
        let mut router = ytvg_llm::Router::new(tmp.path());
        let keys = Keys::new();
        let (patch, count, _) = scan
            .translate(&[i], tmp.path(), &cfg, &keys, &mut router, |_, _| {})
            .await?;
        assert_eq!(count, 1);
        assert!(!patch.join("Locales/en.json").exists());
        assert_eq!(fs::read_to_string(&map)?, original);
        assert!(install(&patch, &root.join("www"), false, "en").is_err());
        assert!(
            super::install(&patch, &root, false, "vi", |count, path| {
                assert_eq!(count, 1);
                assert!(!path.exists());
                false
            })?
            .is_none()
        );
        assert!(!tmp.path().join("YuuriTVG-backup").exists());
        assert_eq!(fs::read_to_string(&map)?, original);
        let (_, backup) = install(&patch, &root, false, "en")?;
        let changed = original.replace("Hello", "Chào");
        assert_eq!(fs::read_to_string(&map)?, changed);
        fs::write(&map, "game updated")?;
        assert!(install(&backup, &root, true, "en").is_err());
        assert_eq!(fs::read_to_string(&map)?, "game updated");
        fs::write(&map, changed)?;
        install(&backup, &root, true, "en")?;
        assert_eq!(fs::read_to_string(map)?, original);
        Ok(())
    }
    #[tokio::test]
    async fn selection_and_version_checks_precede_replacement() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let game = temp.path().join("Languages");
        let first = game.join("part1.txt");
        let last = game.join("part2.txt");
        write_new(&first, b"Hello")?;
        write_new(&last, b"Hello")?;
        assert!(scan(&game, "auto", || true).is_err());
        let report = scan(&game, "auto", || false)?;
        assert_eq!(report.files.len(), 2);
        let mut cfg = Config {
            provider: "ollama".into(),
            ..Default::default()
        };
        cfg.glossary.insert("Hello".into(), "Chào".into());
        let keys = Keys::new();
        let mut router = ytvg_llm::Router::new(temp.path());
        for (ids, parent) in [([0, 0], temp.path()), ([0, 1], game.as_path())] {
            assert!(
                report
                    .translate(&ids, parent, &cfg, &keys, &mut router, |_, _| panic!())
                    .await
                    .is_err()
            );
        }
        let (pack, _, _) = report
            .translate(&[0, 1], temp.path(), &cfg, &keys, &mut router, |_, _| {})
            .await?;
        fs::write(&last, b"Changed")?;
        assert!(
            report
                .translate(&[1], temp.path(), &cfg, &keys, &mut router, |_, _| panic!())
                .await
                .is_err()
        );
        assert!(install(&pack, &game, false, "vi").is_err());
        assert_eq!(fs::read(&first)?, b"Hello");
        fs::write(&last, b"Hello")?;
        fs::write(pack.join("part2.txt"), b"Changed")?;
        assert!(install(&pack, &game, false, "en").is_err());
        assert_eq!(fs::read(&first)?, b"Hello");
        Ok(())
    }
    #[test]
    fn invalid_paths_are_rejected() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        for rel in [
            "../menu.json",
            "C:/menu.json",
            "game.exe",
            "data:menu.json",
            "saves/menu.json",
        ] {
            assert!(checked(&root, Path::new(rel)).is_err());
        }
    }
}
