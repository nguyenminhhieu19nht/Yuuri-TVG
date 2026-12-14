# YuuriTVG · Windows x64
Browser integration uses the separate YuuriBrowser binary. See docs/BROWSER.md. Register with `python scripts/browser.py` after building release. Run `python scripts/verify-browser.py` and repeat with `--edge` in temporary profiles. Keep the fixed extension ID in sync with the Rust host and installer. Chromium can leave activeCues empty at time zero or after seek, so retain the playback-clock fallback.
Cinema uses local blob URLs and sends grayscale crops only to local OCR. See docs/CINEMA.md. Verify video → OCR → OPUS → SRT on the synthetic scripts/fixture.webm with `python scripts/check-release.py --opus --bench`. In live.rs, watch::Receiver::changed consumes the update. Mark it changed again when cancelling an old translation so a paused movie's last caption is still processed.
Read PROJECT_HANDOFF.md and TASK_BOARD.md when resuming. Read relevant code only.
The lead integrates, owns root files, Cargo.lock, core, packaging and docs. Run cargo fmt -p YOUR_CRATE in lanes.
Use Rust 2024 MSVC. `cargo check --workspace`, `cargo test --workspace`, `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `python scripts/check-locales.py`.
Keep UI thread responsive. Capture, OCR, network, file writes belong on workers. PerMonitorV2, signed physical pixel coordinates across crates.
Prefer typed WebView2 COM bindings. Never set WEBVIEW2_DEFAULT_BACKGROUND_COLOR globally. Hide during navigation before teardown.
PecoFence UI assets from ../../DayuanJiang/PecoFence/ui, retain Apache license/NOTICE. UI en (default), vi, zh-CN source keys. Light/dark, Fluent/glass.
No actual keys in source, logs, tests or Config. Use synthetic content to test. No live user desktop/audio requests in automated tests.
WebView2 NavigateToString may start with a data:text/html URI. Allow only the initial navigation and validate message origin about:blank. Test with the compiled --smoke, not just Playwright.
Read docs/LUNA.md before changing IPC. Keep the stand-alone release and engine under ignored dist/. Never include generated userconfig or keys in packages. Run python scripts/check-release.py --opus with the installed engine.
