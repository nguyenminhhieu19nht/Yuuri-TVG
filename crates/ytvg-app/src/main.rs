#![windows_subsystem = "windows"]
mod audio;
mod film;
mod jobs;
mod live;
mod localize;
mod luna;
mod package;
mod pipeline;
mod runtime;
mod shell;
mod storage;
mod web;
use anyhow::{Context, Result};
use windows::{
    Win32::{
        System::Com::*,
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::{HSTRING, w},
};
fn main() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    if let Err(e) = run() {
        if std::env::args_os().any(|a| {
            a == "--smoke"
                || a == "--translate-file"
                || a == "--demo"
                || a == "--bench-film"
                || a == "--smoke-film"
        }) {
            eprintln!("{e:#}");
            std::process::exit(1);
        }
        unsafe {
            MessageBoxW(
                None,
                &HSTRING::from(format!("{e:#}")),
                w!("YuuriTVG"),
                MB_ICONERROR,
            );
        }
        std::process::exit(1);
    }
}
fn run() -> Result<()> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let flag = |name: &str| args.iter().any(|a| a == name);
    if flag("--bench-film") {
        return std::thread::spawn(film::benchmark)
            .join()
            .map_err(|_| anyhow::anyhow!("Benchmark failed"))?;
    }
    if flag("--demo") {
        let (block, ms) = std::thread::spawn(jobs::demo)
            .join()
            .map_err(|_| anyhow::anyhow!("Demo failed"))??;
        let mut overlay = ytvg_overlay::Overlay::new()?;
        overlay.show(std::slice::from_ref(&block), &ytvg_core::Config::default())?;
        overlay.hide();
        println!("Windows OCR → OPUS → DirectWrite: {} ({ms} ms)", block.text);
        return Ok(());
    }
    if flag("--smoke") || flag("--smoke-film") {
        return runtime::smoke(flag("--smoke-film"));
    }
    let portable = flag("--portable");
    let dir = storage::dir(portable)?;
    let cfg = storage::config(&dir)?;
    if flag("--create-shortcut") {
        return shell::shortcut(portable);
    }
    if let Some(i) = args.iter().position(|a| a == "--translate-file") {
        let paths = args
            .get(i + 1..i + 3)
            .context("--translate-file INPUT OUTPUT")?;
        let mut router = ytvg_llm::Router::new(&dir);
        let keys = storage::keys(&dir)?;
        tokio::runtime::Runtime::new()?.block_on(localize::translate_file(
            paths[0].as_ref(),
            paths[1].as_ref(),
            &cfg,
            &keys,
            &mut router,
        ))?;
        return Ok(());
    }
    runtime::run(cfg, dir, portable)
}
