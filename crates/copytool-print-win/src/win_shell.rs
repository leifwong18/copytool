use anyhow::{anyhow, Result};
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use crate::printers::to_wide_null;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
};
use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows::Win32::System::DataExchange::{
    CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ,
};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentProcess, GetCurrentThreadId, OpenProcessToken,
};
use windows::Win32::UI::Shell::{DragQueryFileW, ShellExecuteW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, ChangeWindowMessageFilterEx, GetForegroundWindow, GetWindowThreadProcessId,
    IsIconic, SetForegroundWindow, SetWindowPos, ShowWindow, HWND_NOTOPMOST, HWND_TOPMOST,
    MSGFLT_ALLOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_RESTORE, SW_SHOW,
    SW_SHOWNORMAL, WM_COPYDATA, WM_DROPFILES,
};

const CF_HDROP: u32 = 15;

const WM_COPYGLOBALDATA: u32 = 0x0049;
const CONTEXT_MENU_SUBKEY: &str = r"Software\Classes\*\shell\CopyToolPrint";
const CONTEXT_MENU_CMD_SUBKEY: &str = r"Software\Classes\*\shell\CopyToolPrint\command";
const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE_NAME: &str = "CopyTool";

/// Ensures Windows Explorer drag-and-drop works reliably across UIPI boundaries.
pub fn allow_uipi_drag_drop(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        let _ = ChangeWindowMessageFilterEx(hwnd, WM_DROPFILES, MSGFLT_ALLOW, None);
        let _ = ChangeWindowMessageFilterEx(hwnd, WM_COPYDATA, MSGFLT_ALLOW, None);
        let _ = ChangeWindowMessageFilterEx(hwnd, WM_COPYGLOBALDATA, MSGFLT_ALLOW, None);
    }
}

/// Removes Windows 11 DWM rounded-corner clipping frame and 1px rectangular border outline
/// from Tauri's frameless transparent overlay windows (`.decorations(false).transparent(true).shadow(false)`),
/// without touching `GWL_STYLE` or disabling DWM (which would break Tauri's WM_NCCALCSIZE frameless hook).
pub fn remove_window_dwm_frame_and_shadow(hwnd_raw: isize) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        let corner_pref: u32 = DWMWCP_DONOTROUND.0 as u32;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner_pref as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );

        let border_none: u32 = 0xFFFFFFFE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&border_none as *const u32).cast(),
            std::mem::size_of::<u32>() as u32,
        );
    }
}

/// Checks whether the current CopyTool process is running with elevated Administrator privileges.
pub fn is_running_as_admin() -> bool {
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
            return false;
        }
        let mut elevation = TOKEN_ELEVATION::default();
        let mut ret_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            Some((&mut elevation as *mut TOKEN_ELEVATION).cast()),
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret_len,
        )
        .is_ok();
        let _ = CloseHandle(token);
        ok && elevation.TokenIsElevated != 0
    }
}

/// Relaunches CopyTool with Windows UAC elevation (`runas`). Returns Ok(()) if UAC accepted and process spawned.
pub fn relaunch_as_admin(exe_path: &Path, args: &[String]) -> Result<()> {
    let verb = to_wide_null("runas");
    let file = to_wide_null(&exe_path.to_string_lossy());
    let params_str = args
        .iter()
        .map(|a| {
            if a.contains(' ') {
                format!("\"{}\"", a.replace('"', "\\\""))
            } else {
                a.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    let params_wide = to_wide_null(&params_str);
    let params_ptr = if params_str.is_empty() {
        PCWSTR::null()
    } else {
        PCWSTR(params_wide.as_ptr())
    };

    let hinst = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(verb.as_ptr()),
            PCWSTR(file.as_ptr()),
            params_ptr,
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (hinst.0 as isize) <= 32 {
        return Err(anyhow!(
            "未能获取管理员权限（可能已取消 UAC 授权确认）"
        ));
    }
    Ok(())
}

/// Reliably sets or clears Win32 `HWND_TOPMOST` (强制前台置顶) on the given window.
pub fn set_window_topmost(hwnd_raw: isize, topmost: bool) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut _);
    let insert_after = if topmost {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    };
    unsafe {
        // Never pass SWP_SHOWWINDOW here: updating Z-order must not force a hidden/closing window back on screen.
        let _ = SetWindowPos(
            hwnd,
            insert_after,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// Force-activates the window into the foreground even when triggered from background apps
/// (Hot Folder, right-click menu, single-instance CLI). Uses `AttachThreadInput` + `SetWindowPos`
/// + `SetForegroundWindow` to reliably bypass Windows focus-stealing lockouts for user-triggered events.
pub fn force_window_foreground(hwnd_raw: isize, keep_topmost: bool) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        } else {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }

        let fg_hwnd = GetForegroundWindow();
        let cur_tid = GetCurrentThreadId();
        let fg_tid = if !fg_hwnd.is_invalid() {
            GetWindowThreadProcessId(fg_hwnd, None)
        } else {
            0
        };

        let attached = fg_tid != 0 && fg_tid != cur_tid && AttachThreadInput(fg_tid, cur_tid, true).as_bool();

        let _ = SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
        );
        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);

        if !keep_topmost {
            let _ = SetWindowPos(
                hwnd,
                HWND_NOTOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
            );
        }

        if attached {
            let _ = AttachThreadInput(fg_tid, cur_tid, false);
        }
    }
}

/// Register "使用 CopyTool 极速打印" in current user's Windows Explorer right-click menu (no admin needed).
pub fn register_context_menu(exe_path: &Path) -> Result<()> {
    let exe_str = exe_path.to_string_lossy();
    let label = "使用 CopyTool 极速打印";
    let command = format!("\"{}\" \"%1\"", exe_str);

    unsafe {
        set_hkcu_sz(CONTEXT_MENU_SUBKEY, None, label)?;
        set_hkcu_sz(CONTEXT_MENU_SUBKEY, Some("Icon"), &format!("\"{}\",0", exe_str))?;
        set_hkcu_sz(CONTEXT_MENU_CMD_SUBKEY, None, &command)?;
    }
    Ok(())
}

pub fn unregister_context_menu() -> Result<()> {
    let subkey = to_wide_null(CONTEXT_MENU_SUBKEY);
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(subkey.as_ptr()));
    }
    Ok(())
}

pub fn is_context_menu_registered() -> bool {
    let subkey = to_wide_null(CONTEXT_MENU_SUBKEY);
    unsafe {
        let mut hkey = HKEY::default();
        let ok = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_ok();
        if ok {
            let _ = RegCloseKey(hkey);
        }
        ok
    }
}

/// Enable or disable Windows startup auto-launch via HKCU\...\Run (zero admin needed).
pub fn set_launch_on_startup(exe_path: &Path, enabled: bool) -> Result<()> {
    if enabled {
        let cmd = format!("\"{}\"", exe_path.to_string_lossy());
        unsafe { set_hkcu_sz(RUN_SUBKEY, Some(RUN_VALUE_NAME), &cmd) }
    } else {
        let sub_w = to_wide_null(RUN_SUBKEY);
        let val_w = to_wide_null(RUN_VALUE_NAME);
        unsafe {
            let mut hkey = HKEY::default();
            if RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(sub_w.as_ptr()),
                0,
                KEY_WRITE,
                &mut hkey,
            )
            .is_ok()
            {
                let _ = RegDeleteValueW(hkey, PCWSTR(val_w.as_ptr()));
                let _ = RegCloseKey(hkey);
            }
        }
        Ok(())
    }
}

pub fn is_launch_on_startup() -> bool {
    let sub_w = to_wide_null(RUN_SUBKEY);
    let val_w = to_wide_null(RUN_VALUE_NAME);
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let exists = RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            None,
            None,
            None,
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        exists
    }
}

/// Reads Windows `CF_HDROP` copied files from the clipboard (e.g. right-click -> Copy on a file in WeChat PC or Explorer).
pub fn read_clipboard_files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP).is_err() {
            return out;
        }
        if OpenClipboard(HWND::default()).is_err() {
            return out;
        }
        if let Ok(handle) = GetClipboardData(CF_HDROP) {
            let hglobal = windows::Win32::Foundation::HGLOBAL(handle.0);
            let locked = GlobalLock(hglobal);
            if !locked.is_null() {
                let hdrop = HDROP(locked);
                let count = DragQueryFileW(hdrop, u32::MAX, None);
                for i in 0..count {
                    let len = DragQueryFileW(hdrop, i, None);
                    if len > 0 {
                        let mut buf = vec![0u16; (len + 1) as usize];
                        let copied = DragQueryFileW(hdrop, i, Some(&mut buf));
                        if copied > 0 {
                            let s = OsString::from_wide(&buf[..copied as usize]);
                            let p = PathBuf::from(s);
                            if p.exists() {
                                out.push(p);
                            }
                        }
                    }
                }
                let _ = GlobalUnlock(hglobal);
            }
        }
        let _ = CloseClipboard();
    }
    out
}

/// Reads custom WeChat `FileSavePath` from HKCU\Software\Tencent\WeChat if configured.
pub fn read_wechat_registry_path() -> Option<PathBuf> {
    let sub_w = to_wide_null(r"Software\Tencent\WeChat");
    let val_w = to_wide_null("FileSavePath");
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return None;
        }
        let mut size_bytes: u32 = 0;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            None,
            None,
            Some(&mut size_bytes),
        )
        .is_ok();
        if !ok || size_bytes < 4 {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u8; size_bytes as usize];
        let ok2 = RegQueryValueExW(
            hkey,
            PCWSTR(val_w.as_ptr()),
            None,
            None,
            Some(buf.as_mut_ptr()),
            Some(&mut size_bytes),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        if !ok2 {
            return None;
        }
        let u16s: Vec<u16> = buf
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let end = u16s.iter().position(|&c| c == 0).unwrap_or(u16s.len());
        let raw = OsString::from_wide(&u16s[..end])
            .to_string_lossy()
            .trim()
            .to_string();
        if raw.is_empty() || raw.eq_ignore_ascii_case("MyDocument:") {
            return None;
        }
        let p = PathBuf::from(raw);
        if p.exists() {
            Some(p)
        } else {
            None
        }
    }
}

unsafe fn set_hkcu_sz(subkey: &str, value_name: Option<&str>, value: &str) -> Result<()> {
    let sub_w = to_wide_null(subkey);
    let mut hkey = HKEY::default();
    RegCreateKeyExW(
        HKEY_CURRENT_USER,
        PCWSTR(sub_w.as_ptr()),
        0,
        PCWSTR::null(),
        REG_OPTION_NON_VOLATILE,
        KEY_WRITE,
        None,
        &mut hkey,
        None,
    )
    .ok()
    .map_err(|e| anyhow!("写入注册表项失败: {}", e))?;

    let val_w = to_wide_null(value);
    let bytes = std::slice::from_raw_parts(val_w.as_ptr() as *const u8, val_w.len() * 2);
    let name_w = value_name.map(to_wide_null);
    let name_ptr = name_w
        .as_ref()
        .map(|w| PCWSTR(w.as_ptr()))
        .unwrap_or(PCWSTR::null());

    let res = RegSetValueExW(hkey, name_ptr, 0, REG_SZ, Some(bytes));
    let _ = RegCloseKey(hkey);
    res.ok().map_err(|e| anyhow!("写入注册表值失败: {}", e))
}
