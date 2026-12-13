use anyhow::{Result, ensure};
use std::{collections::BTreeMap, env, path::PathBuf};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, DataExchange::*, Memory::*, Ole::CF_UNICODETEXT, Registry::*},
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{BOOL, HSTRING, Interface, w},
};

pub fn shortcut(portable: bool) -> Result<()> {
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)?;
        let home = PathBuf::from(path.to_string()?);
        CoTaskMemFree(Some(path.0.cast()));
        let exe = env::current_exe()?;
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe.as_path()))?;
        link.SetArguments(if portable {
            w!("--portable --hub")
        } else {
            w!("--hub")
        })?;
        link.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap()))?;
        link.cast::<IPersistFile>()?
            .Save(&HSTRING::from(home.join("YuuriTVG.lnk").as_path()), true)?;
        Ok(())
    }
}
pub fn startup(enabled: bool, portable: bool) -> Result<()> {
    let command = format!(
        "\"{}\" --hub{}",
        env::current_exe()?.display(),
        if portable { " --portable" } else { "" }
    );
    unsafe {
        let mut key = HKEY::default();
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run"),
            None,
            KEY_SET_VALUE,
            &mut key,
        )
        .ok()?;
        let name = w!("YuuriTVG");
        let result = if enabled {
            let data: Vec<u8> = command
                .encode_utf16()
                .chain([0])
                .flat_map(u16::to_le_bytes)
                .collect();
            RegSetValueExW(key, name, None, REG_SZ, Some(&data))
        } else {
            RegDeleteValueW(key, name)
        };
        let _ = RegCloseKey(key);
        if result != ERROR_FILE_NOT_FOUND {
            result.ok()?;
        }
        Ok(())
    }
}
pub const TRAY: u32 = WM_APP + 3;
pub fn icon() -> Result<HICON> {
    unsafe {
        let h = windows::Win32::System::LibraryLoader::GetModuleHandleW(None)?;
        Ok(LoadIconW(
            Some(h.into()),
            windows::core::PCWSTR(std::ptr::without_provenance(1)),
        )
        .or_else(|_| LoadIconW(None, IDI_APPLICATION))?)
    }
}
pub fn tray(hwnd: HWND, add: bool) -> Result<()> {
    unsafe {
        let mut data = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: icon()?,
            ..Default::default()
        };
        for (dst, c) in data.szTip.iter_mut().zip("YuuriTVG".encode_utf16()) {
            *dst = c;
        }
        ensure!(
            Shell_NotifyIconW(if add { NIM_ADD } else { NIM_DELETE }, &data).as_bool(),
            "Tray unavailable"
        );
        Ok(())
    }
}
pub const ACTIONS: [&str; 5] = ["hub", "toggle", "select", "overlay", "history"];
pub fn hotkeys(hwnd: HWND, map: &BTreeMap<String, String>) -> Vec<String> {
    let mut failed = vec![];
    unsafe {
        for id in 1..=5 {
            let _ = UnregisterHotKey(Some(hwnd), id);
        }
    }
    for (id, name) in ACTIONS.iter().enumerate() {
        let Some(s) = map.get(*name) else { continue };
        let mut mods = MOD_NOREPEAT;
        let mut vk = 0;
        for p in s.to_ascii_uppercase().split('+').map(str::trim) {
            match p {
                "CTRL" | "CONTROL" => mods |= MOD_CONTROL,
                "ALT" => mods |= MOD_ALT,
                "SHIFT" => mods |= MOD_SHIFT,
                "WIN" => mods |= MOD_WIN,
                _ if p.len() == 1 && p.as_bytes()[0].is_ascii_alphanumeric() => {
                    vk = p.as_bytes()[0] as u32
                }
                _ => {
                    if let Some(f) = p
                        .strip_prefix('F')
                        .and_then(|x| x.parse::<u32>().ok())
                        .filter(|n| (1..=24).contains(n))
                    {
                        vk = 111 + f
                    } else {
                        vk = 0;
                        break;
                    }
                }
            }
        }
        if vk == 0 || unsafe { RegisterHotKey(Some(hwnd), id as i32 + 1, mods, vk) }.is_err() {
            failed.push(s.clone());
        }
    }
    failed
}
pub fn windows() -> Vec<(isize, String)> {
    unsafe extern "system" fn visit(hwnd: HWND, param: LPARAM) -> BOOL {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid != std::process::id()
                && IsWindowVisible(hwnd).as_bool()
                && GetWindow(hwnd, GW_OWNER).is_err()
            {
                let mut title = [0u16; 512];
                let len = GetWindowTextW(hwnd, &mut title);
                if len > 0 {
                    (*(param.0 as *mut Vec<(isize, String)>)).push((
                        hwnd.0 as isize,
                        String::from_utf16_lossy(&title[..len as usize]),
                    ));
                }
            }
            BOOL(1)
        }
    }
    let mut list = vec![];
    unsafe {
        let _ = EnumWindows(
            Some(visit),
            LPARAM((&mut list as *mut Vec<(isize, String)>) as isize),
        );
    }
    list
}
pub fn clipboard_seq() -> u32 {
    unsafe { GetClipboardSequenceNumber() }
}
pub fn clipboard() -> Option<String> {
    unsafe {
        OpenClipboard(None).ok()?;
        let text = (|| {
            let h = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0 as u32).ok()?.0);
            let n = (GlobalSize(h) / 2).min(4097);
            let p = GlobalLock(h);
            if p.is_null() {
                return None;
            }
            let slice = std::slice::from_raw_parts(p.cast::<u16>(), n);
            let result = slice
                .iter()
                .position(|v| *v == 0)
                .map(|i| String::from_utf16_lossy(&slice[..i]));
            let _ = GlobalUnlock(h);
            result
        })();
        let _ = CloseClipboard();
        text.filter(|s| !s.trim().is_empty())
    }
}
