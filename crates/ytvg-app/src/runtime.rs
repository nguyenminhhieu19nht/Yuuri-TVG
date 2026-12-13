use crate::{
    jobs::{self, Job},
    pipeline::{Event, Session},
    shell, storage,
    web::Hub,
};
use anyhow::{Context, Result, ensure};
use serde_json::json;
use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, LibraryLoader::GetModuleHandleW},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::w,
};
use ytvg_core::{
    Config, Keys,
    i18n::select,
    ipc::{Command, Entry},
};
use ytvg_overlay::Overlay;
const WAKE: u32 = WM_APP + 10;
const RESIZE: u32 = WM_APP + 11;
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match msg {
            WM_CLOSE => {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
            WM_DPICHANGED => {
                let r = *(l.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    r.right - r.left,
                    r.bottom - r.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            WM_SIZE | WM_MOVE => {
                let _ = PostMessageW(Some(hwnd), RESIZE, WPARAM(0), LPARAM(0));
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
        LRESULT(0)
    }
}
fn show(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_RESTORE);
        let _ = SetForegroundWindow(hwnd);
    }
}
fn hide(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_HIDE);
    }
}
fn make_window(smoke: bool) -> Result<Option<HWND>> {
    unsafe {
        let class = if smoke {
            w!("YuuriTVG.Smoke")
        } else {
            w!("YuuriTVG.Hub")
        };
        if let Ok(hwnd) = FindWindowW(class, None) {
            let _ = PostMessageW(Some(hwnd), WAKE, WPARAM(0), LPARAM(0));
            return Ok(None);
        }
        let instance = HINSTANCE(GetModuleHandleW(None)?.0);
        let wc = WNDCLASSW {
            hInstance: instance,
            lpszClassName: class,
            lpfnWndProc: Some(proc),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: shell::icon()?,
            ..Default::default()
        };
        ensure!(RegisterClassW(&wc) != 0, "Could not register Hub");
        let dpi = GetDpiForSystem() as i32;
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let width = (1100 * dpi / 96).min(sw);
        let height = (796 * dpi / 96).min(sh - 60);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            w!("YuuriTVG"),
            WS_OVERLAPPEDWINDOW,
            (sw - width) / 2,
            (sh - height) / 2,
            width,
            height,
            None,
            None,
            Some(instance),
            None,
        )?;
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        show(hwnd);
        Ok(Some(hwnd))
    }
}
enum Write {
    Config(Box<Config>, bool),
    Keys(Keys),
    Shortcut,
}
struct App {
    hwnd: HWND,
    hub: Hub,
    overlay: Overlay,
    cfg: Config,
    dir: PathBuf,
    portable: bool,
    keys: Keys,
    window: Option<(isize, String)>,
    epoch: u64,
    stop: Arc<AtomicBool>,
    running: bool,
    selecting: bool,
    restore: bool,
    events: mpsc::Sender<Event>,
    writes: mpsc::Sender<Write>,
    history: VecDeque<Entry>,
    job: Option<jobs::Cancel>,
    demo_busy: bool,
    demo_until: Option<std::time::Instant>,
}
impl App {
    fn start_job(&mut self, job: Job) -> Result<()> {
        ensure!(self.job.is_none(), "Busy");
        self.job = Some(jobs::start(
            job,
            self.dir.clone(),
            self.cfg.clone(),
            self.keys.clone(),
            self.events.clone(),
        ));
        self.hub.send(json!({"event":"job","busy":true}));
        Ok(())
    }
    fn state(&self) {
        let counts: BTreeMap<_, _> = self.keys.iter().map(|(key, v)| (key, v.len())).collect();
        self.hub.send(json!({"event":"state","config":self.cfg,"running":self.running,"portable":self.portable,"key_counts":counts,"providers":ytvg_llm::providers(),"window":self.window.as_ref().map(|w|w.1.as_str()).unwrap_or(""),"history":self.history}));
    }
    fn page(&self, name: &str) {
        show(self.hwnd);
        self.state();
        self.hub.send(json!({"event":"page","page":name}));
    }
    fn restart(&mut self) {
        self.demo_until = None;
        self.epoch += 1;
        self.stop.store(true, Ordering::Release);
        self.overlay.hide();
        if !self.running || self.selecting {
            return;
        }
        self.stop = Arc::new(AtomicBool::new(false));
        let mut cfg = self.cfg.clone();
        if self.window.is_none()
            && cfg.regions.is_empty()
            && !matches!(cfg.engine.as_str(), "stream" | "luna")
        {
            cfg.regions.push(ytvg_ocr::desktop());
        }
        Session {
            cfg,
            keys: self.keys.clone(),
            window: self.window.as_ref().map(|w| w.0),
            epoch: self.epoch,
            stop: self.stop.clone(),
        }
        .start(self.dir.clone(), self.events.clone());
    }
    fn update(&mut self, startup: bool) {
        let mut stored = self.cfg.clone();
        if self.window.is_some() {
            stored.regions.clear();
        }
        let _ = self.writes.send(Write::Config(Box::new(stored), startup));
        self.restart();
        self.state();
    }
    fn bind(&self) {
        let failed = shell::hotkeys(self.hwnd, &self.cfg.hotkeys);
        if !failed.is_empty() {
            self.hub
                .status(format!("Hotkey unavailable: {}", failed.join(", ")));
        }
    }
    fn cmd(&mut self, c: Command) -> Result<bool> {
        match c {
            Command::Demo => {
                if !self.demo_busy && !self.running && !self.selecting {
                    let tx = self.events.clone();
                    let epoch = self.epoch;
                    self.demo_busy = true;
                    self.hub.status("Windows OCR → OPUS …");
                    thread::spawn(move || {
                        let _ = tx.send(Event::Demo(epoch, jobs::demo()));
                    });
                }
            }
            Command::SmokePassed => {}
            Command::Ready => {
                self.state();
                self.bind();
            }
            Command::Save { patch } => {
                let cfg = self.cfg.patched(&patch)?;
                let changed = cfg.hotkeys != self.cfg.hotkeys;
                let startup = cfg.autostart != self.cfg.autostart;
                self.cfg = cfg;
                if changed {
                    self.bind();
                }
                if self.cfg.engine == "stream" && !(self.cfg.audio || self.cfg.clipboard) {
                    self.running = false;
                }
                self.update(startup);
            }
            Command::Keys { provider, keys } => {
                let keys: Vec<_> = keys
                    .into_iter()
                    .map(|k| k.trim().to_string())
                    .filter(|k| !k.is_empty())
                    .collect();
                if keys.is_empty() {
                    self.keys.remove(&provider);
                } else {
                    self.keys.insert(provider, keys);
                }
                let _ = self.writes.send(Write::Keys(self.keys.clone()));
                self.restart();
                self.state();
            }
            Command::Test => {
                let mut cfg = self.cfg.clone();
                cfg.fallbacks.clear();
                cfg.glossary.clear();
                cfg.persistent_cache = false;
                cfg.context.clear();
                let keys = self.keys.clone();
                let tx = self.events.clone();
                let dir = self.dir.clone();
                self.hub.status("…");
                thread::spawn(move || {
                    let result = tokio::runtime::Runtime::new()
                        .map_err(anyhow::Error::from)
                        .and_then(|rt| {
                            rt.block_on(async {
                                ytvg_llm::Router::new(&dir)
                                    .translate(&cfg, &keys, &["Hello world".into()])
                                    .await
                            })
                        });
                    let _ = tx.send(Event::Notice(match result {
                        Ok(v) => format!("✓ {} · {}", cfg.provider, v.join(" ")),
                        Err(e) => e.to_string(),
                    }));
                });
            }
            Command::LaunchLuna => {
                let tx = self.events.clone();
                thread::spawn(move || {
                    if let Err(e) = jobs::launch_luna() {
                        let _ = tx.send(Event::Notice(e.to_string()));
                    }
                });
            }
            Command::Translate { text } => self.start_job(Job::Text(text))?,
            Command::Localize => self.start_job(Job::File)?,
            Command::Export => {
                self.start_job(Job::Export(serde_json::to_vec_pretty(&self.history)?))?
            }
            Command::CancelJob => {
                if let Some(cancel) = self.job.take() {
                    let _ = cancel.send(());
                }
            }
            Command::Toggle => {
                ensure!(
                    self.running
                        || self.cfg.engine != "stream"
                        || self.cfg.audio
                        || self.cfg.clipboard,
                    "{}",
                    select(
                        &self.cfg.language,
                        "Enable clipboard or audio first",
                        "Bật bộ nhớ tạm hoặc âm thanh trước",
                        "请先启用剪贴板或音频"
                    )
                );
                self.running = !self.running;
                self.restart();
                self.state();
            }
            Command::Select { add } => {
                if !self.selecting {
                    self.selecting = true;
                    self.restore = unsafe { IsWindowVisible(self.hwnd).as_bool() };
                    hide(self.hwnd);
                    self.restart();
                    let tx = self.events.clone();
                    thread::spawn(move || {
                        let _ = tx.send(Event::Selection(ytvg_overlay::select_region(), add));
                    });
                }
            }
            Command::Desktop => {
                self.window = None;
                self.cfg.regions.clear();
                self.update(false);
            }
            Command::Windows => {
                let list: Vec<_> = shell::windows()
                    .into_iter()
                    .map(|(id, title)| json!({"id":id,"title":title}))
                    .collect();
                self.hub.send(json!({"event":"windows","windows":list}));
            }
            Command::Window { id } => {
                let w = shell::windows()
                    .into_iter()
                    .find(|(h, _)| *h == id)
                    .context("Window unavailable")?;
                self.cfg.regions.clear();
                self.window = Some(w);
                self.update(false);
            }
            Command::Shortcut => {
                let _ = self.writes.send(Write::Shortcut);
            }
            Command::Hide => hide(self.hwnd),
            Command::Quit => return Ok(false),
            Command::History => self.page("history"),
            Command::ClearHistory => {
                self.history.clear();
                self.state();
            }
        }
        Ok(true)
    }
    fn event(&mut self, event: Event) -> Result<()> {
        match event {
            Event::Demo(epoch, result) => {
                self.demo_busy = false;
                if self.epoch == epoch && !self.running {
                    let (mut block, ms) = result?;
                    let mut area = RECT::default();
                    unsafe {
                        GetWindowRect(self.hwnd, &mut area)?;
                    }
                    block.rect.x += (area.left + area.right - 330) / 2;
                    block.rect.y += area.bottom - 170;
                    self.hub
                        .status(format!("Start game → {} · {ms} ms", block.text));
                    let cfg = Config {
                        overlay: true,
                        opacity: 100,
                        mode: "inplace".into(),
                        ..self.cfg.clone()
                    };
                    self.overlay.show(&[block], &cfg)?;
                    self.demo_until =
                        Some(std::time::Instant::now() + std::time::Duration::from_secs(4));
                }
            }
            Event::Notice(msg) => self.hub.status(msg),
            Event::Done(msg, entry) => {
                self.job = None;
                self.hub
                    .send(json!({"event":"job","busy":false,"entry":entry}));
                if let Some(entry) = entry {
                    self.history.push_front(entry);
                    self.history.truncate(200);
                    self.state();
                }
                self.hub.status(msg);
            }
            Event::Bridge(epoch, msg) if epoch == self.epoch => {
                self.hub.send(json!({"event":"bridge","message":msg}))
            }
            Event::Timing(epoch, ms) if epoch == self.epoch => {
                self.hub.send(json!({"event":"timing","ms":ms}))
            }
            Event::Status(epoch, msg) if epoch == self.epoch => self.hub.status(msg),
            Event::Selection(result, add) => {
                self.selecting = false;
                if self.restore {
                    show(self.hwnd);
                }
                let outcome = (|| -> Result<()> {
                    if let Some(mut rect) = result? {
                        if let Some((id, _)) = self.window {
                            let area = ytvg_ocr::window_rect(id)?;
                            rect.x -= area.x;
                            rect.y -= area.y;
                            ensure!(
                                !crate::pipeline::relative_regions(area, &[rect]).is_empty(),
                                "Select inside the chosen window"
                            );
                        }
                        if !add {
                            self.cfg.regions.clear();
                        }
                        ensure!(self.cfg.regions.len() < 5, "Maximum 5 regions");
                        self.cfg.regions.push(rect);
                    }
                    Ok(())
                })();
                self.update(false);
                outcome?;
            }
            Event::Frame(epoch, blocks, entries, subtitle) if epoch == self.epoch => {
                for entry in entries {
                    if self
                        .history
                        .front()
                        .is_none_or(|e| e.source != entry.source || e.target != entry.target)
                    {
                        self.history.push_front(entry);
                    }
                }
                self.history.truncate(200);
                if self.cfg.overlay && !blocks.is_empty() {
                    let mut cfg = self.cfg.clone();
                    if subtitle {
                        cfg.mode = "subtitle".into();
                    }
                    self.overlay.show(&blocks, &cfg)?;
                } else {
                    self.overlay.hide();
                }
                if unsafe { IsWindowVisible(self.hwnd).as_bool() } {
                    self.state();
                }
            }
            _ => {}
        }
        Ok(())
    }
}

pub fn run(cfg: Config, dir: PathBuf, portable: bool) -> Result<()> {
    let Some(hwnd) = make_window(false)? else {
        return Ok(());
    };
    let (commands, rx) = mpsc::channel();
    let (events, results) = mpsc::channel();
    let (writes, queue) = mpsc::channel();
    let hub = Hub::open(hwnd, commands.clone())?;
    let keys = storage::keys(&dir).unwrap_or_else(|_| {
        hub.status("DPAPI · Re-enter keys on this Windows account");
        Keys::new()
    });
    let mut app = App {
        hwnd,
        hub,
        overlay: Overlay::new()?,
        cfg,
        dir: dir.clone(),
        portable,
        keys,
        window: None,
        epoch: 0,
        stop: Arc::default(),
        running: false,
        selecting: false,
        restore: false,
        events: events.clone(),
        writes,
        history: VecDeque::new(),
        job: None,
        demo_busy: false,
        demo_until: None,
    };
    let writer = thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        for job in queue {
            let result = match job {
                Write::Config(cfg, autostart) => storage::save(&dir, &cfg).and_then(|_| {
                    if autostart {
                        shell::startup(cfg.autostart, portable)
                    } else {
                        Ok(())
                    }
                }),
                Write::Keys(keys) => storage::save_keys(&dir, &keys),
                Write::Shortcut => shell::shortcut(portable).map(|_| {
                    let _ = events.send(Event::Notice("✓ YuuriTVG.lnk".into()));
                }),
            };
            if let Err(e) = result {
                let _ = events.send(Event::Notice(e.to_string()));
            }
        }
        unsafe {
            CoUninitialize();
        }
    });
    if let Err(e) = shell::tray(hwnd, true) {
        app.hub.status(e);
    }
    app.state();
    unsafe {
        SetTimer(Some(hwnd), 1, 32, None);
        let mut msg = MSG::default();
        'pump: while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            if msg.hwnd == hwnd {
                match msg.message {
                    WM_TIMER
                        if app
                            .demo_until
                            .is_some_and(|until| std::time::Instant::now() >= until) =>
                    {
                        app.demo_until = None;
                        app.overlay.hide();
                    }
                    WAKE => app.page("hub"),
                    RESIZE => {
                        let _ = app.hub.resize();
                    }
                    WM_HOTKEY => match msg.wParam.0 {
                        1 => app.page("hub"),
                        2 => {
                            let _ = commands.send(Command::Toggle);
                        }
                        3 => {
                            let _ = commands.send(Command::Select { add: false });
                        }
                        4 => {
                            app.cfg.overlay = !app.cfg.overlay;
                            app.update(false);
                        }
                        5 => app.page("history"),
                        _ => {}
                    },
                    shell::TRAY if matches!(msg.lParam.0 as u32, WM_LBUTTONUP | WM_RBUTTONUP) => {
                        app.page("hub")
                    }
                    _ => {}
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            for cmd in rx.try_iter() {
                match app.cmd(cmd) {
                    Ok(true) => {}
                    Ok(false) => break 'pump,
                    Err(e) => app.hub.status(e),
                }
            }
            for event in results.try_iter() {
                if let Err(e) = app.event(event) {
                    app.hub.status(e);
                }
            }
        }
        let _ = KillTimer(Some(hwnd), 1);
        let _ = shell::tray(hwnd, false);
        app.stop.store(true, Ordering::Release);
        hide(hwnd);
        drop(app);
        let _ = DestroyWindow(hwnd);
    }
    let _ = writer.join();
    Ok(())
}

/// Exercise the embedded UI with synthetic state. Do not start a capture session or read user settings.
pub fn smoke() -> Result<()> {
    let hwnd = make_window(true)?.context("Smoke window in use")?;
    let (commands, rx) = mpsc::channel();
    let hub = Hub::open(hwnd, commands)?;
    let cfg = Config {
        language: "vi".into(),
        ..Default::default()
    };
    hub.send(json!({"event":"state","config":cfg,"running":false,"portable":false,"key_counts":{},"providers":ytvg_llm::providers(),"window":"","history":[]}));
    hub.send(json!({"event":"smoke"}));
    let start = std::time::Instant::now();
    let mut success = false;
    unsafe {
        SetTimer(Some(hwnd), 1, 32, None);
        let mut msg = MSG::default();
        while start.elapsed().as_secs() < 8 && GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if rx.try_iter().any(|cmd| matches!(cmd, Command::SmokePassed)) {
                success = true;
                break;
            }
        }
        let _ = KillTimer(Some(hwnd), 1);
        hide(hwnd);
        drop(hub);
        let _ = DestroyWindow(hwnd);
    }
    ensure!(success, "WebView2 smoke test failed");
    Ok(())
}
