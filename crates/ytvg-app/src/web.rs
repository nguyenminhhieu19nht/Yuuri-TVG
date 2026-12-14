use anyhow::Result;
use serde_json::Value;
use std::sync::mpsc;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::{
        Foundation::{HWND, RECT},
        UI::WindowsAndMessaging::GetClientRect,
    },
    core::{HSTRING, PWSTR},
};
use ytvg_core::ipc::Command;

fn html() -> String {
    include_str!("../../../ui/hub.html")
        .replace(
            "__DESIGN_TOKENS__",
            include_str!("../../../ui/design-tokens.css"),
        )
        .replace("__STUDIO_CSS__", include_str!("../../../ui/studio.css"))
        .replace("__STUDIO_JS__", include_str!("../../../ui/studio.js"))
        .replace("__HELP_JS__", include_str!("../../../ui/help.js"))
        .replace("__FILM_HTML__", include_str!("../../../ui/film.html"))
        .replace("__FILM_JS__", include_str!("../../../ui/film.js"))
        .replace("__FILM_CSS__", include_str!("../../../ui/film.css"))
        .replace("__EXTENSIONS__", crate::localize::supported_extensions())
        .replace("__SETTINGS__", include_str!("../../../ui/settings.html"))
        .replace("__I18N__", include_str!("../../../ui/i18n.js"))
        .replace("__EN_JSON__", include_str!("../../../locales/en.json"))
        .replace("__VI_JSON__", include_str!("../../../locales/vi.json"))
        .replace("__ICONS__", include_str!("../../../ui/icons.svg"))
}
pub struct Hub {
    ctrl: ICoreWebView2Controller,
    view: ICoreWebView2,
    hwnd: HWND,
}
impl Hub {
    pub fn open(hwnd: HWND, commands: mpsc::Sender<Command>) -> Result<Self> {
        unsafe {
            let (tx, rx) = mpsc::channel();
            let folder =
                std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default())
                    .join("YuuriTVG/WebView2");
            CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
                Box::new(move |h| {
                    CreateCoreWebView2EnvironmentWithOptions(
                        None,
                        &HSTRING::from(folder.as_path()),
                        None,
                        &h,
                    )
                    .map_err(webview2_com::Error::WindowsError)
                }),
                Box::new(move |hr, env| {
                    hr?;
                    let _ = tx.send(env);
                    Ok(())
                }),
            )?;
            let env = rx
                .recv()?
                .ok_or_else(|| anyhow::anyhow!("WebView2 Runtime unavailable"))?;
            let (tx, rx) = mpsc::channel();
            CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
                Box::new(move |h| {
                    env.CreateCoreWebView2Controller(hwnd, &h)
                        .map_err(webview2_com::Error::WindowsError)
                }),
                Box::new(move |hr, c| {
                    hr?;
                    let _ = tx.send(c);
                    Ok(())
                }),
            )?;
            let ctrl = rx
                .recv()?
                .ok_or_else(|| anyhow::anyhow!("WebView2 controller missing"))?;
            let view = ctrl.CoreWebView2()?;
            let settings = view.Settings()?;
            settings.SetAreDefaultContextMenusEnabled(false)?;
            settings.SetAreDevToolsEnabled(false)?;
            settings.SetAreHostObjectsAllowed(false)?;
            let mut token = 0;
            view.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
                    if let Some(a) = args {
                        a.SetHandled(true)?
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            // NavigateToString reports a data: URI on some runtimes, but the
            // document origin exposed to WebMessageReceived is about:blank.
            let mut initial = true;
            view.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    if let Some(a) = args {
                        let mut url = PWSTR::null();
                        a.Uri(&mut url)?;
                        let uri = CoTaskMemPWSTR::from(url).to_string();
                        if !initial || !(uri == "about:blank" || uri.starts_with("data:text/html"))
                        {
                            a.SetCancel(true)?;
                        }
                        initial = false;
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            view.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    if let Some(a) = args {
                        let mut src = PWSTR::null();
                        a.Source(&mut src)?;
                        if CoTaskMemPWSTR::from(src).to_string() == "about:blank" {
                            let mut p = PWSTR::null();
                            a.WebMessageAsJson(&mut p)?;
                            let data = CoTaskMemPWSTR::from(p).to_string();
                            if let Ok(cmd) = serde_json::from_str(&data) {
                                let _ = commands.send(cmd);
                            }
                        }
                    }
                    Ok(())
                })),
                &mut token,
            )?;
            let hub = Self { ctrl, view, hwnd };
            hub.resize()?;
            hub.ctrl.SetIsVisible(true)?;
            let (tx, rx) = mpsc::channel();
            hub.view.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                    let mut ok = windows::core::BOOL(0);
                    if let Some(a) = args {
                        a.IsSuccess(&mut ok)?;
                    }
                    let _ = tx.send(ok.as_bool());
                    Ok(())
                })),
                &mut token,
            )?;
            hub.view.NavigateToString(&HSTRING::from(html()))?;
            anyhow::ensure!(webview2_com::wait_with_pump(rx)?, "Failed to load Hub");
            hub.view.remove_NavigationCompleted(token)?;
            Ok(hub)
        }
    }
    pub fn resize(&self) -> Result<()> {
        unsafe {
            let mut rect = RECT::default();
            GetClientRect(self.hwnd, &mut rect)?;
            self.ctrl.SetBounds(rect)?;
            self.ctrl.NotifyParentWindowPositionChanged()?;
        }
        Ok(())
    }
    pub fn send(&self, data: Value) {
        unsafe {
            let _ = self
                .view
                .PostWebMessageAsJson(&HSTRING::from(data.to_string()));
        }
    }
    pub fn status(&self, msg: impl ToString) {
        self.send(serde_json::json!({"event":"status","message":msg.to_string()}));
    }
}
impl Drop for Hub {
    fn drop(&mut self) {
        unsafe {
            let _ = self.ctrl.Close();
        }
    }
}
