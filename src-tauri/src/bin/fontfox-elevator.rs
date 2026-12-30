// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! FontFox Elevator —— 纯 Win32 原生自动更新程序。
//! 承担普通权限独立下载、下载完成重启提示与单次 UAC 提权静默安装；禁止手动运行。

#![windows_subsystem = "windows"]

#[allow(dead_code)]
#[path = "../elevator.rs"]
mod elevator;

use std::collections::{BTreeMap, HashSet};
use std::ffi::{c_void, OsString};
use std::fs::File;
use std::io::Write;
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use elevator::{ElevatorMode, ElevatorSession};
use sha2::{Digest, Sha256};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, BOOL, ERROR_ALREADY_EXISTS, FALSE, HANDLE, HINSTANCE, HWND, LPARAM,
    LRESULT, RECT, SIZE, TRUE, WAIT_OBJECT_0, WPARAM,
};
use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontIndirectW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect,
    GetDC, GetDeviceCaps, GetTextExtentPoint32W, GetTextMetricsW, InvalidateRect, ReleaseDC,
    SelectObject, SetBkMode, SetTextColor, UpdateWindow, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX,
    DT_SINGLELINE, DT_WORDBREAK, FW_NORMAL, FW_SEMIBOLD, HBRUSH, HDC, HFONT, LOGFONTW, LOGPIXELSX,
    PAINTSTRUCT, TEXTMETRICW, TRANSPARENT,
};
use windows_sys::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, URL_COMPONENTS, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_ACCESS_TYPE_NAMED_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2,
    WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3, WINHTTP_OPTION_SECURE_PROTOCOLS,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};
use windows_sys::Win32::Security::{
    DuplicateTokenEx, SecurityImpersonation, TokenPrimary, TOKEN_ADJUST_DEFAULT,
    TOKEN_ADJUST_SESSIONID, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_QUERY,
};
use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, CreateProcessW, CreateProcessWithTokenW, GetCurrentProcessId, GetExitCodeProcess,
    OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, TerminateProcess,
    WaitForSingleObject, INFINITE, LOGON_WITH_PROFILE, PROCESS_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, STARTUPINFOW,
};
use windows_sys::Win32::UI::Controls::{
    InitCommonControlsEx, BCM_SETSHIELD, ICC_LINK_CLASS, ICC_PROGRESS_CLASS, ICC_STANDARD_CLASSES,
    INITCOMMONCONTROLSEX, LM_GETIDEALSIZE, NMHDR, NM_CLICK, NM_RETURN, PBM_SETMARQUEE, PBM_SETPOS,
    PBM_SETRANGE32, PBM_SETSTATE, PBS_MARQUEE, PBST_ERROR, PBST_NORMAL, PROGRESS_CLASSW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, IsWindowEnabled, SetFocus};
use windows_sys::Win32::UI::Shell::{ShellExecuteExW, ShellExecuteW, SHELLEXECUTEINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyIcon,
    DestroyWindow, DispatchMessageW, DrawIconEx, EnableMenuItem, EnumWindows, FindWindowW,
    FlashWindowEx, GetClientRect, GetForegroundWindow, GetMessageW, GetShellWindow, GetSystemMenu,
    GetWindowLongPtrW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsDialogMessageW,
    IsIconic, IsWindow, LoadCursorW, LoadImageW, MessageBoxW, MoveWindow, PostMessageW,
    PostQuitMessage, RegisterClassExW, SendMessageW, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowPos, SetWindowTextW, ShowWindow, SystemParametersInfoW, TranslateMessage, ASFW_ANY,
    BM_SETSTYLE, BS_DEFPUSHBUTTON, BS_PUSHBUTTON, DI_NORMAL, FLASHWINFO, FLASHW_TIMERNOFG,
    FLASHW_TRAY, GWLP_USERDATA, HICON, IDC_ARROW, IDYES, IMAGE_ICON, LR_DEFAULTSIZE, MB_DEFBUTTON2,
    MB_ICONQUESTION, MB_ICONWARNING, MB_OK, MB_YESNO, MF_BYCOMMAND, MF_ENABLED, MF_GRAYED, MSG,
    NONCLIENTMETRICSW, SC_CLOSE, SPI_GETNONCLIENTMETRICS, SPI_GETWORKAREA, SWP_NOACTIVATE,
    SWP_NOZORDER, SW_HIDE, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL, WM_APP, WM_CLOSE, WM_COMMAND,
    WM_CREATE, WM_CTLCOLORBTN, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND,
    WM_NCDESTROY, WM_NOTIFY, WM_PAINT, WM_SETFONT, WNDCLASSEXW, WS_CAPTION, WS_CHILD,
    WS_CLIPCHILDREN, WS_EX_APPWINDOW, WS_EX_DLGMODALFRAME, WS_MINIMIZEBOX, WS_OVERLAPPED,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

const APP_ICON_ID: usize = 32512;
const WM_APP_STATE: u32 = WM_APP + 1;
const WM_APP_EXIT: u32 = WM_APP + 2;

const ID_PROGRESS: isize = 1001;
const ID_BTN_PRIMARY: isize = 1002;
const ID_BTN_SECONDARY: isize = 1003;
const ID_BTN_TERTIARY: isize = 1004;
const ID_LINK_LEFT: isize = 1005;

const CLIENT_W: i32 = 460;
const CLIENT_H: i32 = 192;

const WINDOW_CLASS: &str = "FontFoxElevatorWindow";
const MUTEX_DOWNLOAD: &str = "Local\\FontFoxElevatorDownload";
const MUTEX_INSTALL: &str = "Local\\FontFoxElevatorInstall";
const GITHUB_RELEASES: &str = "https://github.com/AomiRaku/font-fox/releases/latest";

const WATCHED_EXES: &[&str] = &[
    "fontfox.exe",
    "fontfox-installer.exe",
    "fontfox-viewer.exe",
    "fontfox-elevator.exe",
];

static DOWNLOAD_PART_SEQ: AtomicU64 = AtomicU64::new(0);

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

fn scale(value: i32, dpi: u32) -> i32 {
    ((value as i64 * dpi as i64 + 48) / 96) as i32
}

/// 启用 Per-Monitor V2 DPI 感知（动态查找导出函数以兼容较旧 Windows 10 版本）。
fn enable_dpi_awareness() {
    unsafe {
        let user32_name = wide("user32.dll");
        let user32 = GetModuleHandleW(user32_name.as_ptr());
        if !user32.is_null() {
            type SetDpiCtxFn = unsafe extern "system" fn(isize) -> BOOL;
            if let Some(proc) = GetProcAddress(
                user32,
                c"SetProcessDpiAwarenessContext".as_ptr() as *const u8,
            ) {
                let func: SetDpiCtxFn = std::mem::transmute(proc);
                if func(-4) != 0 {
                    return;
                }
            }
            type SetDpiAwareFn = unsafe extern "system" fn() -> BOOL;
            if let Some(proc) =
                GetProcAddress(user32, c"SetProcessDPIAware".as_ptr() as *const u8)
            {
                let func: SetDpiAwareFn = std::mem::transmute(proc);
                func();
            }
        }
    }
}

fn window_dpi(hwnd: HWND) -> u32 {
    unsafe {
        let user32_name = wide("user32.dll");
        let user32 = GetModuleHandleW(user32_name.as_ptr());
        if !user32.is_null() {
            type GetDpiForWindowFn = unsafe extern "system" fn(HWND) -> u32;
            let dpi = if let Some(proc) =
                GetProcAddress(user32, c"GetDpiForWindow".as_ptr() as *const u8)
            {
                let func: GetDpiForWindowFn = std::mem::transmute(proc);
                func(hwnd)
            } else {
                0
            };
            if dpi >= 72 {
                return dpi;
            }
        }
        let hdc = GetDC(hwnd);
        let dpi = if !hdc.is_null() {
            let v = GetDeviceCaps(hdc, LOGPIXELSX as i32) as u32;
            ReleaseDC(hwnd, hdc);
            v
        } else {
            96
        };
        if dpi >= 72 {
            dpi
        } else {
            96
        }
    }
}

/// 读取指定 DPI 下的系统消息字体（遵循 Windows DPI 与「文本大小」辅助缩放）。
fn system_message_font(dpi: u32) -> LOGFONTW {
    unsafe {
        let mut ncm: NONCLIENTMETRICSW = std::mem::zeroed();
        ncm.cbSize = size_of::<NONCLIENTMETRICSW>() as u32;

        let user32_name = wide("user32.dll");
        let user32 = GetModuleHandleW(user32_name.as_ptr());
        if !user32.is_null() {
            type SpiForDpiFn =
                unsafe extern "system" fn(u32, u32, *mut c_void, u32, u32) -> BOOL;
            if let Some(proc) =
                GetProcAddress(user32, c"SystemParametersInfoForDpi".as_ptr() as *const u8)
            {
                let func: SpiForDpiFn = std::mem::transmute(proc);
                if func(
                    SPI_GETNONCLIENTMETRICS,
                    ncm.cbSize,
                    &mut ncm as *mut _ as *mut c_void,
                    0,
                    dpi,
                ) != 0
                    && ncm.lfMessageFont.lfHeight != 0
                {
                    return ncm.lfMessageFont;
                }
            }
        }

        if SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS,
            ncm.cbSize,
            &mut ncm as *mut _ as *mut c_void,
            0,
        ) != 0
            && ncm.lfMessageFont.lfHeight != 0
        {
            return ncm.lfMessageFont;
        }

        let mut fallback: LOGFONTW = std::mem::zeroed();
        let face = wide("Segoe UI");
        let count = face.len().min(fallback.lfFaceName.len());
        fallback.lfFaceName[..count].copy_from_slice(&face[..count]);
        fallback.lfHeight = -scale(12, dpi);
        fallback.lfWeight = FW_NORMAL as i32;
        fallback
    }
}

/// 依据系统消息字体高度计算与 Windows 原生对话框一致的按钮尺寸与底栏高度。
fn metrics_for_dpi(dpi: u32) -> (i32, i32, i32, i32) {
    let lf = system_message_font(dpi);
    let font_px = lf.lfHeight.unsigned_abs().max(scale(12, dpi) as u32) as i32;
    let btn_h = ((font_px * 21 + 5) / 10).max(scale(25, dpi));
    let btn_min_w = ((btn_h * 33 + 5) / 10).max(scale(84, dpi));
    let footer_h = btn_h + scale(20, dpi);
    (font_px, btn_h, btn_min_w, footer_h)
}

fn init_common_controls() {
    let icc = INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_PROGRESS_CLASS | ICC_STANDARD_CLASSES | ICC_LINK_CLASS,
    };
    unsafe {
        InitCommonControlsEx(&icc);
    }
}

fn system_locale() -> String {
    let mut buffer = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(buffer.as_mut_ptr(), buffer.len() as i32) };
    if len <= 0 {
        return String::new();
    }
    let slice = &buffer[..(len as usize).saturating_sub(1)];
    String::from_utf16_lossy(slice)
}

fn focus_existing_window() -> bool {
    unsafe {
        let cls = wide(WINDOW_CLASS);
        let hwnd = FindWindowW(cls.as_ptr(), null());
        if hwnd.is_null() {
            return false;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        AllowSetForegroundWindow(ASFW_ANY);
        SetForegroundWindow(hwnd);
        true
    }
}

/// 轻量本地化文案表（来自 `lang/*.ini` 的 `[elevator]` 段）。
struct Strings {
    entries: BTreeMap<String, String>,
    loaded: bool,
}

impl Strings {
    fn load(lang_file: Option<&Path>) -> Self {
        let resolved = lang_file
            .filter(|p| p.is_file())
            .map(Path::to_path_buf)
            .or_else(|| {
                let exe = std::env::current_exe().ok()?;
                let lang_dir = exe.parent()?.join("lang");
                let cfg_lang = elevator::read_user_lang();
                let sys = system_locale();
                elevator::resolve_lang_file(&lang_dir, &cfg_lang, &sys)
            });

        if let Some(path) = resolved {
            if let Ok(text) = std::fs::read_to_string(path) {
                let entries = elevator::parse_lang_section(&text, "elevator");
                return Self {
                    entries,
                    loaded: true,
                };
            }
        }
        Self {
            entries: BTreeMap::new(),
            loaded: false,
        }
    }

    fn get(&self, key: &str, fallback_no_pack: &str) -> String {
        if let Some(value) = self.entries.get(key) {
            return elevator::format_template(value, &[]);
        }
        if self.loaded {
            format!("elevator.{key}")
        } else {
            elevator::format_template(fallback_no_pack, &[])
        }
    }

    fn format(&self, key: &str, vars: &[(&str, &str)], fallback_no_pack: &str) -> String {
        if let Some(value) = self.entries.get(key) {
            return elevator::format_template(value, vars);
        }
        if self.loaded {
            format!("elevator.{key}")
        } else {
            elevator::format_template(fallback_no_pack, vars)
        }
    }
}

fn show_warning_dialog(title: &str, instruction: &str, content: &str) {
    let full_text = if instruction.is_empty() {
        content.to_string()
    } else if content.is_empty() {
        instruction.to_string()
    } else {
        format!("{instruction}\r\n\r\n{content}")
    };
    let title_w = wide(title);
    let text_w = wide(&full_text);
    unsafe {
        MessageBoxW(
            null_mut(),
            text_w.as_ptr(),
            title_w.as_ptr(),
            MB_OK | MB_ICONWARNING,
        );
    }
}

/// 取消下载确认框（原生 MessageBoxW，跟随系统字体与按钮尺寸）；返回 `true` 表示确认取消下载。
fn confirm_cancel_download(hwnd: HWND, strings: &Strings) -> bool {
    let title_w = wide(&strings.get("cancelTitle", "Cancel Download"));
    let body_w = wide(&strings.get(
        "cancelBody",
        "Do you want to cancel downloading the update?",
    ));
    let res = unsafe {
        MessageBoxW(
            hwnd,
            body_w.as_ptr(),
            title_w.as_ptr(),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        )
    };
    res == IDYES
}

/// 去除 SysLink 标记 `<a ...>` / `</a>`，仅保留可见文本供测量单行宽度。
fn strip_link_tags(markup: &str) -> String {
    let mut out = String::with_capacity(markup.len());
    let mut in_tag = false;
    for ch in markup.chars() {
        if ch == '<' {
            in_tag = true;
        } else if ch == '>' && in_tag {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }
    }
    out
}

/// 弹出「下载过慢？」纯 Win32 原生模态窗口：直接沿用系统 `lfMessageFont` 与系统按钮尺寸，
/// 内含可点击的「前往发布页面」原生 `SysLink` 与「确定」按钮。
fn show_slow_download_dialog(owner: HWND, strings: &Strings) {
    struct SlowDlgState {
        bg_brush: HBRUSH,
        footer_brush: HBRUSH,
        divider_brush: HBRUSH,
        footer_h: i32,
        link_hwnd: HWND,
        done: bool,
    }

    const SLOW_CLASS: &str = "FontFoxElevatorSlowDialog";
    const ID_SLOW_OK: isize = 2001;
    const ID_SLOW_LINK: isize = 2002;

    unsafe extern "system" fn slow_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SlowDlgState;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        match msg {
            WM_ERASEBKGND => 1,
            WM_CTLCOLORBTN => (*ptr).footer_brush as LRESULT,
            WM_CTLCOLORSTATIC => {
                let brush = (*ptr).bg_brush;
                SetBkMode(wparam as HDC, TRANSPARENT as i32);
                brush as LRESULT
            }
            WM_PAINT => {
                let (footer_h, bg_brush, divider_brush, footer_brush) = {
                    let st = &*ptr;
                    (st.footer_h, st.bg_brush, st.divider_brush, st.footer_brush)
                };
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                if !hdc.is_null() {
                    let mut client: RECT = std::mem::zeroed();
                    GetClientRect(hwnd, &mut client);
                    let footer_top = (client.bottom - footer_h).max(0);
                    let top_rc = RECT {
                        left: client.left,
                        top: client.top,
                        right: client.right,
                        bottom: footer_top,
                    };
                    FillRect(hdc, &top_rc, bg_brush);
                    let div_rc = RECT {
                        left: client.left,
                        top: footer_top,
                        right: client.right,
                        bottom: footer_top + 1,
                    };
                    FillRect(hdc, &div_rc, divider_brush);
                    let footer_rc = RECT {
                        left: client.left,
                        top: footer_top + 1,
                        right: client.right,
                        bottom: client.bottom,
                    };
                    FillRect(hdc, &footer_rc, footer_brush);
                    EndPaint(hwnd, &ps);
                }
                0
            }
            WM_NOTIFY => {
                if lparam != 0 {
                    let nm = &*(lparam as *const NMHDR);
                    let link_hwnd = (*ptr).link_hwnd;
                    if nm.hwndFrom == link_hwnd && (nm.code == NM_CLICK || nm.code == NM_RETURN) {
                        open_external_url(GITHUB_RELEASES);
                        return 0;
                    }
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_COMMAND => {
                let id = (wparam & 0xFFFF) as isize;
                if id == ID_SLOW_OK || id == 1 || id == 2 {
                    (*ptr).done = true;
                    DestroyWindow(hwnd);
                    return 0;
                }
                0
            }
            WM_CLOSE => {
                (*ptr).done = true;
                DestroyWindow(hwnd);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe {
        let dpi = window_dpi(owner);
        let (_, btn_h, btn_min_w, footer_h) = metrics_for_dpi(dpi);
        let base_lf = system_message_font(dpi);
        let font = CreateFontIndirectW(&base_lf);
        let palette = Palette::light();
        let bg_brush = CreateSolidBrush(palette.bg);
        let footer_brush = CreateSolidBrush(palette.footer_bg);
        let divider_brush = CreateSolidBrush(palette.divider);

        let hinst = GetModuleHandleW(null());
        let cls = wide(SLOW_CLASS);
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(slow_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: cls.as_ptr(),
            hIconSm: null_mut(),
        };
        let _ = RegisterClassExW(&wc);

        let title_text = strings.get("slowTitle", "Download Too Slow?");
        let body_text = strings.get(
            "slowBody",
            "Users in Mainland China may experience slow downloads from GitHub due to network conditions. Try one of these three options:\n\n1. Enable a VPN and try again, or use a network accelerator for “GitHub” or “Academic Resources” and try again.\n2. Go to FontFox Settings > Other, switch the update source to a mirror, and try again.\n3. Go to the <a href=\"release\">Release Page</a> to download the new installer manually.",
        );
        let ok_text = strings.get("btnOk", "OK");

        // 按最长一行文字实际像素宽度确定窗口宽度，避免孤字折行
        let pad_x = scale(22, dpi);
        let pad_y = scale(20, dpi);
        let plain = strip_link_tags(&body_text);
        let mut work: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as *mut c_void, 0);
        let max_text_w = (work.right - work.left - pad_x * 2 - scale(80, dpi)).max(scale(420, dpi));

        let mut text_w = scale(380, dpi);
        let hdc = GetDC(owner);
        if !hdc.is_null() {
            let old = SelectObject(hdc, font as _);
            for line in plain.lines() {
                let lw = wide(line);
                let len = lw.len().saturating_sub(1) as i32;
                if len > 0 {
                    let mut sz = SIZE { cx: 0, cy: 0 };
                    if GetTextExtentPoint32W(hdc, lw.as_ptr(), len, &mut sz) != 0 {
                        text_w = text_w.max(sz.cx + scale(12, dpi));
                    }
                }
            }
            SelectObject(hdc, old);
            ReleaseDC(owner, hdc);
        }
        text_w = text_w.min(max_text_w);

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_CLIPCHILDREN;
        let ex_style = WS_EX_DLGMODALFRAME;
        let title_w = wide(&title_text);
        let dlg = CreateWindowExW(
            ex_style,
            cls.as_ptr(),
            title_w.as_ptr(),
            style,
            0,
            0,
            scale(480, dpi),
            scale(240, dpi),
            owner,
            null_mut(),
            hinst,
            null(),
        );
        if dlg.is_null() {
            DeleteObject(font as _);
            DeleteObject(bg_brush as _);
            DeleteObject(footer_brush as _);
            DeleteObject(divider_brush as _);
            return;
        }

        let link_class = wide("SysLink");
        let body_w = wide(&body_text.replace('\n', "\r\n"));
        let link = CreateWindowExW(
            0,
            link_class.as_ptr(),
            body_w.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP,
            pad_x,
            pad_y,
            text_w,
            scale(100, dpi),
            dlg,
            ID_SLOW_LINK as _,
            hinst,
            null(),
        );
        SendMessageW(link, WM_SETFONT, font as WPARAM, TRUE as LPARAM);

        let mut ideal = SIZE { cx: text_w, cy: 0 };
        let measured_h =
            SendMessageW(link, LM_GETIDEALSIZE, text_w as WPARAM, &mut ideal as *mut _ as LPARAM)
                as i32;
        let link_h = ideal.cy.max(measured_h).max(scale(80, dpi)) + scale(4, dpi);
        MoveWindow(link, pad_x, pad_y, text_w, link_h, FALSE);

        let client_w = text_w + pad_x * 2;
        let client_h = pad_y + link_h + pad_y + footer_h;

        let btn_class = wide("BUTTON");
        let ok_w = wide(&ok_text);
        let ok_btn = CreateWindowExW(
            0,
            btn_class.as_ptr(),
            ok_w.as_ptr(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
            client_w - pad_x - btn_min_w,
            client_h - footer_h + (footer_h - btn_h) / 2,
            btn_min_w,
            btn_h,
            dlg,
            ID_SLOW_OK as _,
            hinst,
            null(),
        );
        SendMessageW(ok_btn, WM_SETFONT, font as WPARAM, TRUE as LPARAM);

        let mut wr = RECT {
            left: 0,
            top: 0,
            right: client_w,
            bottom: client_h,
        };
        AdjustWindowRectEx(&mut wr, style, FALSE, ex_style);
        let win_w = wr.right - wr.left;
        let win_h = wr.bottom - wr.top;

        // 相对父窗口居中，且不超出当前工作区
        let mut owner_rc: RECT = std::mem::zeroed();
        GetWindowRect(owner, &mut owner_rc);
        let mut pos_x = owner_rc.left + ((owner_rc.right - owner_rc.left) - win_w) / 2;
        let mut pos_y = owner_rc.top + ((owner_rc.bottom - owner_rc.top) - win_h) / 2;
        pos_x = pos_x.clamp(work.left, (work.right - win_w).max(work.left));
        pos_y = pos_y.clamp(work.top, (work.bottom - win_h).max(work.top));
        SetWindowPos(dlg, null_mut(), pos_x, pos_y, win_w, win_h, SWP_NOZORDER);

        let mut state = SlowDlgState {
            bg_brush,
            footer_brush,
            divider_brush,
            footer_h,
            link_hwnd: link,
            done: false,
        };
        SetWindowLongPtrW(dlg, GWLP_USERDATA, &mut state as *mut _ as isize);

        EnableWindow(owner, FALSE);
        ShowWindow(dlg, SW_SHOW);
        UpdateWindow(dlg);
        SetFocus(ok_btn);

        let mut msg: MSG = std::mem::zeroed();
        while !state.done {
            let ret = GetMessageW(&mut msg, null_mut(), 0, 0);
            if ret == 0 {
                PostQuitMessage(msg.wParam as i32);
                break;
            }
            if ret < 0 {
                break;
            }
            if IsDialogMessageW(dlg, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        if IsWindow(dlg) != 0 {
            SetWindowLongPtrW(dlg, GWLP_USERDATA, 0);
            DestroyWindow(dlg);
        }
        EnableWindow(owner, TRUE);
        if IsWindow(owner) != 0 {
            SetForegroundWindow(owner);
        }
        DeleteObject(font as _);
        DeleteObject(bg_brush as _);
        DeleteObject(footer_brush as _);
        DeleteObject(divider_brush as _);
    }
}

fn open_external_url(url: &str) {
    let verb = wide("open");
    let target = wide(url);
    unsafe {
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}

fn parse_cli_args() -> Option<(PathBuf, String)> {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args.len() != 4 {
        return None;
    }
    let mut session: Option<PathBuf> = None;
    let mut token: Option<String> = None;
    let mut i = 0;
    while i + 1 < args.len() {
        let flag = args[i].to_string_lossy();
        match flag.as_ref() {
            "--session" if session.is_none() => {
                session = Some(PathBuf::from(&args[i + 1]));
            }
            "--token" if token.is_none() => {
                token = Some(args[i + 1].to_string_lossy().into_owned());
            }
            _ => return None,
        }
        i += 2;
    }
    Some((session?, token?))
}

fn normalize_dir_for_cmp(path: &Path) -> String {
    let clean = elevator::strip_verbatim_prefix(path);
    let mut s = clean.to_string_lossy().to_ascii_lowercase();
    while s.ends_with('\\') || s.ends_with('/') {
        s.pop();
    }
    s.push('\\');
    s
}

/// 查找位于目标安装目录内仍在运行的 FontFox 进程（排除自身），按进程名过滤。
fn find_matching_processes(install_dir: &Path, names: &[&str]) -> Vec<u32> {
    let self_pid = unsafe { GetCurrentProcessId() };
    let target_prefix = normalize_dir_for_cmp(install_dir);
    let mut pids = Vec::new();

    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot.is_null() || snapshot == (-1isize as HANDLE) {
            return pids;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        if Process32FirstW(snapshot, &mut entry) != 0 {
            loop {
                let pid = entry.th32ProcessID;
                if pid != 0 && pid != self_pid {
                    let end = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let exe_name = String::from_utf16_lossy(&entry.szExeFile[..end]);
                    let lower_name = exe_name.to_ascii_lowercase();
                    if names.iter().any(|&w| w == lower_name) {
                        if let Some(full_path) = query_process_image(pid) {
                            let lower_full = full_path.to_ascii_lowercase();
                            if lower_full.starts_with(&target_prefix) {
                                pids.push(pid);
                            }
                        }
                    }
                }
                if Process32NextW(snapshot, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snapshot);
    }
    pids
}

fn find_blocking_processes(install_dir: &Path) -> Vec<u32> {
    find_matching_processes(install_dir, WATCHED_EXES)
}

fn query_process_image(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
        if handle.is_null() {
            return None;
        }
        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if ok != 0 && len > 0 {
            Some(String::from_utf16_lossy(&buf[..len as usize]))
        } else {
            None
        }
    }
}

fn post_close_to_pids(pids: &[u32]) {
    if pids.is_empty() {
        return;
    }
    let pid_set: HashSet<u32> = pids.iter().copied().collect();

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let set = &*(lparam as *const HashSet<u32>);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if set.contains(&pid) {
            PostMessageW(hwnd, WM_CLOSE, 0, 0);
        }
        TRUE
    }
    unsafe {
        EnumWindows(Some(enum_proc), &pid_set as *const _ as LPARAM);
    }
}

fn wait_for_pid_exit(pid: u32, max_wait: Duration, cancelled: &AtomicBool) -> bool {
    if pid == 0 {
        return true;
    }
    unsafe {
        let handle = OpenProcess(SYNCHRONIZE, FALSE, pid);
        if handle.is_null() {
            return true;
        }
        let start = Instant::now();
        let mut exited = false;
        while start.elapsed() < max_wait {
            if cancelled.load(Ordering::SeqCst) {
                break;
            }
            let r = WaitForSingleObject(handle, 150);
            if r == WAIT_OBJECT_0 {
                exited = true;
                break;
            }
        }
        CloseHandle(handle);
        exited
    }
}

/// 先向阻塞进程的顶层窗口发送 `WM_CLOSE` 礼貌退出，超时后再终止残留进程。
fn close_blocking_processes(install_dir: &Path) {
    let pids = find_blocking_processes(install_dir);
    if pids.is_empty() {
        return;
    }
    post_close_to_pids(&pids);

    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if find_blocking_processes(install_dir).is_empty() {
            return;
        }
        std::thread::sleep(Duration::from_millis(120));
    }

    for pid in find_blocking_processes(install_dir) {
        unsafe {
            let handle = OpenProcess(PROCESS_TERMINATE | SYNCHRONIZE, FALSE, pid);
            if !handle.is_null() {
                let _ = TerminateProcess(handle, 1);
                WaitForSingleObject(handle, 2000);
                CloseHandle(handle);
            }
        }
    }
}

/// 检查目标主机是否命中 `NO_PROXY` 规则。
fn host_bypassed_by_no_proxy(host: &str) -> bool {
    let no_proxy = std::env::var("NO_PROXY")
        .or_else(|_| std::env::var("no_proxy"))
        .unwrap_or_default();
    if no_proxy.trim().is_empty() {
        return false;
    }
    let host_lower = host.to_ascii_lowercase();
    for raw in no_proxy.split(',') {
        let entry = raw.trim().to_ascii_lowercase();
        if entry.is_empty() {
            continue;
        }
        if entry == "*" {
            return true;
        }
        let suffix = entry.trim_start_matches('.');
        if host_lower == suffix || host_lower.ends_with(&format!(".{suffix}")) {
            return true;
        }
    }
    false
}

/// 解析环境变量代理（`HTTPS_PROXY` / `HTTP_PROXY` / `ALL_PROXY`）为 WinHTTP 可接受格式；
/// 跳过空值，忽略 WinHTTP 不支持的协议（如 `socks5://`）或含凭据的代理地址，自动回退系统代理。
fn env_proxy_for_host(host: &str) -> Option<String> {
    if host_bypassed_by_no_proxy(host) {
        return None;
    }
    const VARS: [&str; 6] = [
        "HTTPS_PROXY",
        "https_proxy",
        "ALL_PROXY",
        "all_proxy",
        "HTTP_PROXY",
        "http_proxy",
    ];
    for name in VARS {
        let Ok(raw) = std::env::var(name) else {
            continue;
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let authority = if let Some((scheme, rest)) = trimmed.split_once("://") {
            if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
                continue;
            }
            rest
        } else {
            trimmed
        };
        let authority = authority.trim_end_matches('/');
        if authority.is_empty()
            || authority.contains('@')
            || authority.contains('/')
            || authority.chars().any(char::is_whitespace)
        {
            continue;
        }
        return Some(authority.to_string());
    }
    None
}

/// 持有当前活跃 WinHTTP 请求句柄，支持取消时单次安全关闭以立即中止阻塞读取。
struct ActiveRequestGuard {
    slot: Arc<Mutex<Option<isize>>>,
}

impl ActiveRequestGuard {
    /// 在互斥锁内原子检查取消标记并登记请求句柄；若已取消则立即关闭句柄并返回 `None`。
    fn try_register(
        slot: Arc<Mutex<Option<isize>>>,
        handle: *mut c_void,
        cancelled: &AtomicBool,
    ) -> Option<Self> {
        let Ok(mut guard) = slot.lock() else {
            unsafe { WinHttpCloseHandle(handle) };
            return None;
        };
        if cancelled.load(Ordering::SeqCst) {
            drop(guard);
            unsafe { WinHttpCloseHandle(handle) };
            return None;
        }
        *guard = Some(handle as isize);
        drop(guard);
        Some(Self { slot })
    }

    fn close_now(&self) {
        if let Ok(mut guard) = self.slot.lock() {
            if let Some(raw) = guard.take() {
                unsafe {
                    WinHttpCloseHandle(raw as *mut c_void);
                }
            }
        }
    }
}

impl Drop for ActiveRequestGuard {
    fn drop(&mut self) {
        self.close_now();
    }
}

enum DownloadOutcome {
    Done(PathBuf, String),
    Cancelled,
    HashMismatch,
    /// 保留已下载且通过长度与 MZ 校验的 `.part` 与其 SHA-256，供点击「重试」时直接复验而不重下。
    HashUnavailable {
        part_path: PathBuf,
        final_path: PathBuf,
        actual_sha256: String,
    },
    Failed(String),
}

enum TextFetchOutcome {
    Ok(String),
    Cancelled,
    Err,
}

enum DigestFetchOutcome {
    Ok(String),
    Cancelled,
    Err,
}

/// 通过 WinHTTP 拉取小型 UTF-8 JSON 响应（带 GitHub API 请求头与体积上限，支持中途取消）。
fn fetch_release_json_winhttp(
    url: &str,
    cancelled: &AtomicBool,
    active_req: Arc<Mutex<Option<isize>>>,
    connect_ms: i32,
    io_ms: i32,
) -> TextFetchOutcome {
    if cancelled.load(Ordering::SeqCst) {
        return TextFetchOutcome::Cancelled;
    }

    let url_w = wide(url);
    let mut host_buf = [0u16; 256];
    let mut path_buf = [0u16; 2048];
    let mut extra_buf = [0u16; 512];
    let mut comps: URL_COMPONENTS = unsafe { std::mem::zeroed() };
    comps.dwStructSize = size_of::<URL_COMPONENTS>() as u32;
    comps.lpszHostName = host_buf.as_mut_ptr();
    comps.dwHostNameLength = host_buf.len() as u32;
    comps.lpszUrlPath = path_buf.as_mut_ptr();
    comps.dwUrlPathLength = path_buf.len() as u32;
    comps.lpszExtraInfo = extra_buf.as_mut_ptr();
    comps.dwExtraInfoLength = extra_buf.len() as u32;

    if unsafe { WinHttpCrackUrl(url_w.as_ptr(), 0, 0, &mut comps) } == 0
        || comps.dwHostNameLength == 0
    {
        return TextFetchOutcome::Err;
    }

    let host = String::from_utf16_lossy(&host_buf[..comps.dwHostNameLength as usize]);
    let mut full_path = String::from_utf16_lossy(&path_buf[..comps.dwUrlPathLength as usize]);
    if comps.dwExtraInfoLength > 0 {
        full_path.push_str(&String::from_utf16_lossy(
            &extra_buf[..comps.dwExtraInfoLength as usize],
        ));
    }
    if full_path.is_empty() {
        full_path.push('/');
    }

    let ua_w = wide(&format!("FontFox/{}", env!("CARGO_PKG_VERSION")));
    let proxy = env_proxy_for_host(&host);
    let proxy_w = proxy.as_deref().map(wide);
    let h_session = unsafe {
        if let Some(ref pw) = proxy_w {
            WinHttpOpen(
                ua_w.as_ptr(),
                WINHTTP_ACCESS_TYPE_NAMED_PROXY,
                pw.as_ptr(),
                null(),
                0,
            )
        } else {
            WinHttpOpen(
                ua_w.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            )
        }
    };
    if h_session.is_null() {
        return TextFetchOutcome::Err;
    }

    unsafe {
        WinHttpSetTimeouts(h_session, connect_ms, connect_ms, io_ms, io_ms);
        let tls12_13: u32 = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3;
        if WinHttpSetOption(
            h_session,
            WINHTTP_OPTION_SECURE_PROTOCOLS,
            &tls12_13 as *const _ as *const c_void,
            size_of::<u32>() as u32,
        ) == 0
        {
            let tls12: u32 = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2;
            let _ = WinHttpSetOption(
                h_session,
                WINHTTP_OPTION_SECURE_PROTOCOLS,
                &tls12 as *const _ as *const c_void,
                size_of::<u32>() as u32,
            );
        }
    }

    let host_w = wide(&host);
    let h_connect = unsafe { WinHttpConnect(h_session, host_w.as_ptr(), comps.nPort, 0) };
    if h_connect.is_null() {
        unsafe { WinHttpCloseHandle(h_session) };
        return TextFetchOutcome::Err;
    }

    let method_w = wide("GET");
    let path_w = wide(&full_path);
    let flags = if comps.nScheme == 2 {
        WINHTTP_FLAG_SECURE
    } else {
        0
    };
    let h_request = unsafe {
        WinHttpOpenRequest(
            h_connect,
            method_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null(),
            flags,
        )
    };
    if h_request.is_null() {
        unsafe {
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
        }
        return TextFetchOutcome::Err;
    }

    let Some(req_guard) = ActiveRequestGuard::try_register(active_req, h_request, cancelled) else {
        unsafe {
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
        }
        return TextFetchOutcome::Cancelled;
    };
    let headers_w = wide("Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n");
    let header_len = (headers_w.len() - 1) as u32;
    let sent = if cancelled.load(Ordering::SeqCst) {
        0
    } else {
        unsafe {
            WinHttpSendRequest(
                h_request,
                headers_w.as_ptr(),
                header_len,
                null(),
                0,
                0,
                0,
            )
        }
    };
    let received = if sent != 0 && !cancelled.load(Ordering::SeqCst) {
        unsafe { WinHttpReceiveResponse(h_request, null_mut()) }
    } else {
        0
    };
    if sent == 0 || received == 0 {
        drop(req_guard);
        unsafe {
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
        }
        return if cancelled.load(Ordering::SeqCst) {
            TextFetchOutcome::Cancelled
        } else {
            TextFetchOutcome::Err
        };
    }

    let mut status_code: u32 = 0;
    let mut status_len = size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            h_request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut status_code as *mut _ as *mut c_void,
            &mut status_len,
            null_mut(),
        );
    }
    if !(200..300).contains(&status_code) {
        drop(req_guard);
        unsafe {
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
        }
        return TextFetchOutcome::Err;
    }

    let mut body = Vec::new();
    let mut chunk = [0u8; 8 * 1024];
    loop {
        if cancelled.load(Ordering::SeqCst) {
            drop(req_guard);
            unsafe {
                WinHttpCloseHandle(h_connect);
                WinHttpCloseHandle(h_session);
            }
            return TextFetchOutcome::Cancelled;
        }
        let mut read: u32 = 0;
        if unsafe {
            WinHttpReadData(
                h_request,
                chunk.as_mut_ptr() as *mut c_void,
                chunk.len() as u32,
                &mut read,
            )
        } == 0
        {
            drop(req_guard);
            unsafe {
                WinHttpCloseHandle(h_connect);
                WinHttpCloseHandle(h_session);
            }
            return if cancelled.load(Ordering::SeqCst) {
                TextFetchOutcome::Cancelled
            } else {
                TextFetchOutcome::Err
            };
        }
        if read == 0 {
            break;
        }
        if body.len().saturating_add(read as usize) > elevator::MAX_RELEASE_JSON_BYTES {
            drop(req_guard);
            unsafe {
                WinHttpCloseHandle(h_connect);
                WinHttpCloseHandle(h_session);
            }
            return TextFetchOutcome::Err;
        }
        body.extend_from_slice(&chunk[..read as usize]);
    }

    drop(req_guard);
    unsafe {
        WinHttpCloseHandle(h_connect);
        WinHttpCloseHandle(h_session);
    }
    match String::from_utf8(body) {
        Ok(text) => TextFetchOutcome::Ok(text),
        Err(_) => TextFetchOutcome::Err,
    }
}

/// 获取指定版本安装包在 GitHub Releases 上的官方 SHA-256：
/// 始终先直连 `api.github.com` 最多 3 次（单次连接与读写超时各 15s）；仅当 3 次直连均超时/失败且当前选用镜像源时才回退走该镜像源。
fn fetch_expected_sha256(
    download_url: &str,
    version: &str,
    asset_name: &str,
    cancelled: &AtomicBool,
    active_req: Arc<Mutex<Option<isize>>>,
) -> DigestFetchOutcome {
    let (direct_url, mirror_url) = elevator::release_api_urls_for_download(download_url, version);

    for _attempt in 0..3 {
        match fetch_release_json_winhttp(&direct_url, cancelled, active_req.clone(), 15_000, 15_000) {
            TextFetchOutcome::Ok(json) => {
                match elevator::extract_asset_sha256_from_release_json(&json, asset_name) {
                    Ok(sha) => return DigestFetchOutcome::Ok(sha),
                    Err(elevator::DigestExtractError::Missing(_)) => return DigestFetchOutcome::Err,
                    Err(elevator::DigestExtractError::Syntax(_)) => {}
                }
            }
            TextFetchOutcome::Cancelled => return DigestFetchOutcome::Cancelled,
            TextFetchOutcome::Err => {}
        }
    }

    if let Some(mirror_api_url) = mirror_url {
        match fetch_release_json_winhttp(&mirror_api_url, cancelled, active_req, 15_000, 15_000) {
            TextFetchOutcome::Ok(json) => {
                return match elevator::extract_asset_sha256_from_release_json(&json, asset_name) {
                    Ok(sha) => DigestFetchOutcome::Ok(sha),
                    Err(_) => DigestFetchOutcome::Err,
                };
            }
            TextFetchOutcome::Cancelled => return DigestFetchOutcome::Cancelled,
            TextFetchOutcome::Err => {}
        }
    }

    DigestFetchOutcome::Err
}

/// 通过 Windows 原生 WinHTTP 下载更新包到 `update_dir`，流式计算 SHA-256 并与 GitHub Release 官方 `digest` 比对校验。
fn download_installer_winhttp<F, V>(
    url: &str,
    update_dir: &Path,
    version: &str,
    cancelled: &AtomicBool,
    active_req: Arc<Mutex<Option<isize>>>,
    mut on_progress: F,
    mut on_verifying: V,
) -> DownloadOutcome
where
    F: FnMut(u64, u64, f64),
    V: FnMut(),
{
    if let Err(err) = std::fs::create_dir_all(update_dir) {
        return DownloadOutcome::Failed(format!("Unable to create download directory: {err}"));
    }

    let url_w = wide(url);
    let mut host_buf = [0u16; 256];
    let mut path_buf = [0u16; 2048];
    let mut extra_buf = [0u16; 512];
    let mut comps: URL_COMPONENTS = unsafe { std::mem::zeroed() };
    comps.dwStructSize = size_of::<URL_COMPONENTS>() as u32;
    comps.lpszHostName = host_buf.as_mut_ptr();
    comps.dwHostNameLength = host_buf.len() as u32;
    comps.lpszUrlPath = path_buf.as_mut_ptr();
    comps.dwUrlPathLength = path_buf.len() as u32;
    comps.lpszExtraInfo = extra_buf.as_mut_ptr();
    comps.dwExtraInfoLength = extra_buf.len() as u32;

    let cracked = unsafe { WinHttpCrackUrl(url_w.as_ptr(), 0, 0, &mut comps) };
    if cracked == 0 || comps.dwHostNameLength == 0 {
        return DownloadOutcome::Failed("Invalid download URL".to_string());
    }

    let host = String::from_utf16_lossy(&host_buf[..comps.dwHostNameLength as usize]);
    let mut full_path = String::from_utf16_lossy(&path_buf[..comps.dwUrlPathLength as usize]);
    if comps.dwExtraInfoLength > 0 {
        full_path.push_str(&String::from_utf16_lossy(
            &extra_buf[..comps.dwExtraInfoLength as usize],
        ));
    }
    if full_path.is_empty() {
        full_path.push('/');
    }

    let ua_w = wide(&format!("FontFox/{}", env!("CARGO_PKG_VERSION")));
    let proxy = env_proxy_for_host(&host);
    let proxy_w = proxy.as_deref().map(wide);
    let h_session = unsafe {
        if let Some(ref pw) = proxy_w {
            WinHttpOpen(
                ua_w.as_ptr(),
                WINHTTP_ACCESS_TYPE_NAMED_PROXY,
                pw.as_ptr(),
                null(),
                0,
            )
        } else {
            WinHttpOpen(
                ua_w.as_ptr(),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            )
        }
    };
    if h_session.is_null() {
        return DownloadOutcome::Failed(format!("WinHttpOpen failed ({})", unsafe {
            GetLastError()
        }));
    }

    unsafe {
        WinHttpSetTimeouts(h_session, 15_000, 15_000, 30_000, 60_000);
        let tls12_13: u32 = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3;
        if WinHttpSetOption(
            h_session,
            WINHTTP_OPTION_SECURE_PROTOCOLS,
            &tls12_13 as *const _ as *const c_void,
            size_of::<u32>() as u32,
        ) == 0
        {
            let tls12: u32 = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2;
            let _ = WinHttpSetOption(
                h_session,
                WINHTTP_OPTION_SECURE_PROTOCOLS,
                &tls12 as *const _ as *const c_void,
                size_of::<u32>() as u32,
            );
        }
    }

    let host_w = wide(&host);
    let h_connect = unsafe { WinHttpConnect(h_session, host_w.as_ptr(), comps.nPort, 0) };
    if h_connect.is_null() {
        let code = unsafe { GetLastError() };
        unsafe { WinHttpCloseHandle(h_session) };
        return DownloadOutcome::Failed(format!("WinHttpConnect failed ({code})"));
    }

    let method_w = wide("GET");
    let path_w = wide(&full_path);
    let flags = if comps.nScheme == 2 {
        // INTERNET_SCHEME_HTTPS = 2
        WINHTTP_FLAG_SECURE
    } else {
        0
    };
    let h_request = unsafe {
        WinHttpOpenRequest(
            h_connect,
            method_w.as_ptr(),
            path_w.as_ptr(),
            null(),
            null(),
            null(),
            flags,
        )
    };
    if h_request.is_null() {
        let code = unsafe { GetLastError() };
        unsafe {
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
        }
        return DownloadOutcome::Failed(format!("WinHttpOpenRequest failed ({code})"));
    }

    let Some(req_guard) =
        ActiveRequestGuard::try_register(active_req.clone(), h_request, cancelled)
    else {
        unsafe {
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
        }
        return DownloadOutcome::Cancelled;
    };

    let sent = if cancelled.load(Ordering::SeqCst) {
        0
    } else {
        unsafe { WinHttpSendRequest(h_request, null(), 0, null(), 0, 0, 0) }
    };
    if sent == 0 {
        let code = unsafe { GetLastError() };
        drop(req_guard);
        unsafe {
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
        }
        return if cancelled.load(Ordering::SeqCst) {
            DownloadOutcome::Cancelled
        } else {
            DownloadOutcome::Failed(format!("Network request failed ({code})"))
        };
    }

    let received = if cancelled.load(Ordering::SeqCst) {
        0
    } else {
        unsafe { WinHttpReceiveResponse(h_request, null_mut()) }
    };
    if received == 0 {
        let code = unsafe { GetLastError() };
        drop(req_guard);
        unsafe {
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
        }
        return if cancelled.load(Ordering::SeqCst) {
            DownloadOutcome::Cancelled
        } else {
            DownloadOutcome::Failed(format!("Unable to receive server response ({code})"))
        };
    }

    let mut status_code: u32 = 0;
    let mut status_len = size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            h_request,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            &mut status_code as *mut _ as *mut c_void,
            &mut status_len,
            null_mut(),
        );
    }
    if !(200..300).contains(&status_code) {
        drop(req_guard);
        unsafe {
            WinHttpCloseHandle(h_connect);
            WinHttpCloseHandle(h_session);
        }
        return DownloadOutcome::Failed(format!("HTTP {status_code}"));
    }

    let mut cl_buf = [0u16; 64];
    let mut cl_bytes = (cl_buf.len() * size_of::<u16>()) as u32;
    let total: u64 = if unsafe {
        WinHttpQueryHeaders(
            h_request,
            WINHTTP_QUERY_CONTENT_LENGTH,
            null(),
            cl_buf.as_mut_ptr() as *mut c_void,
            &mut cl_bytes,
            null_mut(),
        )
    } != 0
    {
        let chars = (cl_bytes as usize) / size_of::<u16>();
        String::from_utf16_lossy(&cl_buf[..chars])
            .trim()
            .parse::<u64>()
            .unwrap_or(0)
    } else {
        0
    };

    let seq = DOWNLOAD_PART_SEQ.fetch_add(1, Ordering::Relaxed);
    let part_path = update_dir.join(format!(
        "FontFox_{version}_x64.{}.{seq}.part",
        std::process::id()
    ));
    let final_path = update_dir.join(format!("FontFox_{version}_x64.exe"));
    let _ = std::fs::remove_file(&part_path);

    let mut file = match File::create(&part_path) {
        Ok(f) => f,
        Err(err) => {
            drop(req_guard);
            unsafe {
                WinHttpCloseHandle(h_connect);
                WinHttpCloseHandle(h_session);
            }
            return DownloadOutcome::Failed(format!("Unable to create file: {err}"));
        }
    };

    let mut buffer = vec![0u8; 64 * 1024];
    let mut hasher = Sha256::new();
    let mut downloaded = 0u64;
    let mut last_bytes = 0u64;
    let mut last_emit = Instant::now();
    on_progress(0, total, 0.0);

    loop {
        if cancelled.load(Ordering::SeqCst) {
            drop(file);
            let _ = std::fs::remove_file(&part_path);
            drop(req_guard);
            unsafe {
                WinHttpCloseHandle(h_connect);
                WinHttpCloseHandle(h_session);
            }
            return DownloadOutcome::Cancelled;
        }

        let mut read: u32 = 0;
        let ok = unsafe {
            WinHttpReadData(
                h_request,
                buffer.as_mut_ptr() as *mut c_void,
                buffer.len() as u32,
                &mut read,
            )
        };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            drop(file);
            let _ = std::fs::remove_file(&part_path);
            drop(req_guard);
            unsafe {
                WinHttpCloseHandle(h_connect);
                WinHttpCloseHandle(h_session);
            }
            return if cancelled.load(Ordering::SeqCst) {
                DownloadOutcome::Cancelled
            } else {
                DownloadOutcome::Failed(format!("Download interrupted ({code})"))
            };
        }
        if read == 0 {
            break;
        }
        let slice = &buffer[..read as usize];
        if let Err(err) = file.write_all(slice) {
            drop(file);
            let _ = std::fs::remove_file(&part_path);
            drop(req_guard);
            unsafe {
                WinHttpCloseHandle(h_connect);
                WinHttpCloseHandle(h_session);
            }
            return DownloadOutcome::Failed(format!("Failed to write file: {err}"));
        }
        hasher.update(slice);
        downloaded += read as u64;

        let elapsed = last_emit.elapsed();
        if elapsed >= Duration::from_millis(120) {
            let speed = (downloaded.saturating_sub(last_bytes)) as f64 / elapsed.as_secs_f64() / 1024.0;
            on_progress(downloaded, total, speed);
            last_bytes = downloaded;
            last_emit = Instant::now();
        }
    }

    drop(req_guard);
    unsafe {
        WinHttpCloseHandle(h_connect);
        WinHttpCloseHandle(h_session);
    }

    if cancelled.load(Ordering::SeqCst) {
        drop(file);
        let _ = std::fs::remove_file(&part_path);
        return DownloadOutcome::Cancelled;
    }

    if let Err(err) = file.flush() {
        drop(file);
        let _ = std::fs::remove_file(&part_path);
        return DownloadOutcome::Failed(format!("Failed to flush file: {err}"));
    }
    drop(file);

    if total > 0 && downloaded != total {
        let _ = std::fs::remove_file(&part_path);
        return DownloadOutcome::Failed("Downloaded installer is incomplete".to_string());
    }
    let valid_mz = File::open(&part_path)
        .and_then(|mut f| {
            use std::io::Read;
            let mut m = [0u8; 2];
            f.read_exact(&mut m).map(|_| &m == b"MZ")
        })
        .unwrap_or(false);
    if !valid_mz {
        let _ = std::fs::remove_file(&part_path);
        return DownloadOutcome::Failed("Downloaded installer format is invalid".to_string());
    }

    on_verifying();
    let asset_name = format!("FontFox_{version}_x64.exe");
    let actual_sha256 = elevator::bytes_to_hex(&hasher.finalize());
    match fetch_expected_sha256(url, version, &asset_name, cancelled, active_req) {
        DigestFetchOutcome::Ok(expected_sha256) => {
            if !actual_sha256.eq_ignore_ascii_case(&expected_sha256) {
                let _ = std::fs::remove_file(&part_path);
                return DownloadOutcome::HashMismatch;
            }
        }
        DigestFetchOutcome::Cancelled => {
            let _ = std::fs::remove_file(&part_path);
            return DownloadOutcome::Cancelled;
        }
        DigestFetchOutcome::Err => {
            return DownloadOutcome::HashUnavailable {
                part_path,
                final_path,
                actual_sha256,
            };
        }
    }

    let _ = std::fs::remove_file(&final_path);
    if let Err(err) = std::fs::rename(&part_path, &final_path) {
        let _ = std::fs::remove_file(&part_path);
        return DownloadOutcome::Failed(format!("Failed to finalize installer: {err}"));
    }
    on_progress(downloaded, total.max(downloaded), 0.0);
    DownloadOutcome::Done(final_path, actual_sha256)
}

fn quote_arg(value: &str) -> String {
    format!("\"{}\"", value.replace('"', ""))
}

/// 从普通权限下载阶段切换到提权安装阶段：暂存自身副本并以 `runas` 拉起单次 UAC。
fn launch_elevated_install_phase(
    session: &ElevatorSession,
    installer_path: &Path,
    installer_sha256: &str,
) -> Result<(), bool> {
    const ERROR_CANCELLED: u32 = 1223;

    let current_exe = std::env::current_exe()
        .map(|p| elevator::strip_verbatim_prefix(&p))
        .map_err(|_| false)?;
    let _ = std::fs::create_dir_all(&session.update_dir);

    let token = elevator::generate_token();
    let short = &token[..8];
    let staged_exe = session
        .update_dir
        .join(format!("fontfox-elevator-{short}.exe"));
    let session_path = session.update_dir.join(format!("elevator-{short}.session"));

    if std::fs::copy(&current_exe, &staged_exe).is_err() {
        return Err(false);
    }

    let install_session = ElevatorSession {
        mode: ElevatorMode::Install,
        token: token.clone(),
        download_url: session.download_url.clone(),
        installer: elevator::strip_verbatim_prefix(installer_path),
        installer_sha256: installer_sha256.to_string(),
        update_dir: session.update_dir.clone(),
        version: session.version.clone(),
        parent_pid: session.parent_pid,
        install_dir: session.install_dir.clone(),
        main_exe: session.main_exe.clone(),
        lang_file: session.lang_file.clone(),
        created_at: elevator::now_unix_secs(),
    };
    if elevator::write_session(&session_path, &install_session).is_err() {
        let _ = std::fs::remove_file(&staged_exe);
        return Err(false);
    }

    let verb = wide("runas");
    let file = wide(&elevator::strip_verbatim_prefix(&staged_exe).to_string_lossy());
    let params = wide(&format!(
        "--session {} --token {}",
        quote_arg(&elevator::strip_verbatim_prefix(&session_path).to_string_lossy()),
        token
    ));
    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = SW_SHOWNORMAL;

    let ok = unsafe { ShellExecuteExW(&mut info) };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        let _ = std::fs::remove_file(&session_path);
        let _ = std::fs::remove_file(&staged_exe);
        return Err(code == ERROR_CANCELLED);
    }
    Ok(())
}

/// 静默执行 NSIS 安装包（继承当前管理员令牌，不再次触发 UAC）。
fn run_nsis_silent(installer: &Path, install_dir: &Path) -> Result<u32, u32> {
    let installer_str = installer.to_string_lossy();
    let dir_str = install_dir.to_string_lossy();
    let cmd = if !dir_str.is_empty() && !dir_str.contains('"') && !dir_str.contains('\n') {
        format!("\"{installer_str}\" /S /UPDATE /D={dir_str}")
    } else {
        format!("\"{installer_str}\" /S /UPDATE")
    };
    let mut cmd_w = wide(&cmd);

    let mut si: STARTUPINFOW = unsafe { std::mem::zeroed() };
    si.cb = size_of::<STARTUPINFOW>() as u32;
    let mut pi: PROCESS_INFORMATION = unsafe { std::mem::zeroed() };

    let ok = unsafe {
        CreateProcessW(
            null(),
            cmd_w.as_mut_ptr(),
            null(),
            null(),
            FALSE,
            0,
            null(),
            null(),
            &si,
            &mut pi,
        )
    };
    if ok == 0 {
        return Err(unsafe { GetLastError() });
    }

    unsafe {
        WaitForSingleObject(pi.hProcess, INFINITE);
        let mut exit_code = 0u32;
        GetExitCodeProcess(pi.hProcess, &mut exit_code);
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
        Ok(exit_code)
    }
}

/// 以交互式向导模式启动安装包（供静默安装失败时「手动安装」兜底）。
fn launch_installer_interactive(installer: &Path) {
    let verb = wide("open");
    let file = wide(&installer.to_string_lossy());
    let params = wide("/UPDATE");
    unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            params.as_ptr(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}

/// 通过资源管理器外壳令牌以普通（非提权）用户权限启动新版 `fontfox.exe`。
fn launch_as_desktop_user(exe: &Path, work_dir: &Path) {
    if !elevator::is_valid_pe_exe(exe) {
        return;
    }
    unsafe {
        AllowSetForegroundWindow(ASFW_ANY);
        if try_launch_via_shell_token(exe, work_dir) {
            return;
        }
        // 外壳令牌不可用时仅在确认可执行文件位于安装目录内且为 fontfox.exe 时兜底启动
        let is_expected_exe = exe
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.eq_ignore_ascii_case("fontfox.exe"))
            .unwrap_or(false);
        if !is_expected_exe {
            return;
        }
        let verb = wide("open");
        let file = wide(&exe.to_string_lossy());
        let dir = wide(&work_dir.to_string_lossy());
        ShellExecuteW(
            null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            null(),
            dir.as_ptr(),
            SW_SHOWNORMAL,
        );
    }
}

unsafe fn try_launch_via_shell_token(exe: &Path, work_dir: &Path) -> bool {
    let shell_hwnd = GetShellWindow();
    if shell_hwnd.is_null() {
        return false;
    }
    let mut shell_pid = 0u32;
    GetWindowThreadProcessId(shell_hwnd, &mut shell_pid);
    if shell_pid == 0 {
        return false;
    }

    let shell_proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, shell_pid);
    if shell_proc.is_null() {
        return false;
    }

    let mut shell_token: HANDLE = null_mut();
    let got_token = OpenProcessToken(shell_proc, TOKEN_DUPLICATE, &mut shell_token) != 0;
    CloseHandle(shell_proc);
    if !got_token || shell_token.is_null() {
        return false;
    }

    let mut primary_token: HANDLE = null_mut();
    let access = TOKEN_QUERY
        | TOKEN_ASSIGN_PRIMARY
        | TOKEN_DUPLICATE
        | TOKEN_ADJUST_DEFAULT
        | TOKEN_ADJUST_SESSIONID;
    let dup_ok = DuplicateTokenEx(
        shell_token,
        access,
        null(),
        SecurityImpersonation,
        TokenPrimary,
        &mut primary_token,
    ) != 0;
    CloseHandle(shell_token);
    if !dup_ok || primary_token.is_null() {
        return false;
    }

    let app_w = wide(&exe.to_string_lossy());
    let mut cmd_w = wide(&format!("\"{}\"", exe.to_string_lossy()));
    let dir_w = wide(&work_dir.to_string_lossy());
    let mut si: STARTUPINFOW = std::mem::zeroed();
    si.cb = size_of::<STARTUPINFOW>() as u32;
    let mut pi: PROCESS_INFORMATION = std::mem::zeroed();

    let created = CreateProcessWithTokenW(
        primary_token,
        LOGON_WITH_PROFILE,
        app_w.as_ptr(),
        cmd_w.as_mut_ptr(),
        0,
        null(),
        dir_w.as_ptr(),
        &si,
        &mut pi,
    ) != 0;

    CloseHandle(primary_token);
    if created {
        CloseHandle(pi.hThread);
        CloseHandle(pi.hProcess);
    }
    created
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Downloading,
    Verifying,
    DownloadReady,
    DownloadFailed,
    DownloadHashMismatch,
    DownloadHashUnavailable,
    Waiting,
    AppsRunning,
    ClosingApps,
    Installing,
    InstallHashFailed,
    Done,
    Failed,
}

#[derive(Debug, Clone)]
struct StagedPart {
    part_path: PathBuf,
    final_path: PathBuf,
    actual_sha256: String,
}

#[derive(Debug, Clone)]
struct UiSnapshot {
    phase: Phase,
    heading: String,
    status: String,
    /// `Some(0..=100)` 表示确定进度条；`None` 表示滚动进度条。
    progress: Option<u32>,
}

struct SharedState {
    session: ElevatorSession,
    strings: Strings,
    snapshot: Mutex<UiSnapshot>,
    downloaded_installer: Mutex<Option<(PathBuf, String)>>,
    staged_part: Mutex<Option<StagedPart>>,
    active_request: Arc<Mutex<Option<isize>>>,
    mutex_handle: Mutex<Option<isize>>,
    cancelled: AtomicBool,
    force_close: AtomicBool,
    worker_running: AtomicBool,
    exit_code: Mutex<i32>,
}

impl SharedState {
    fn set_ui(
        &self,
        hwnd: HWND,
        phase: Phase,
        heading: String,
        status: String,
        progress: Option<u32>,
    ) {
        if let Ok(mut snap) = self.snapshot.lock() {
            snap.phase = phase;
            snap.heading = heading;
            snap.status = status;
            snap.progress = progress;
        }
        unsafe {
            PostMessageW(hwnd, WM_APP_STATE, 0, 0);
        }
    }

    fn downloading_heading(&self) -> String {
        if self.session.version.is_empty() {
            self.strings.get("downloadHeading", "Downloading update")
        } else {
            self.strings.format(
                "downloadHeadingVersion",
                &[("version", &self.session.version)],
                "Downloading FontFox v{version}",
            )
        }
    }

    fn updating_heading(&self) -> String {
        if self.session.version.is_empty() {
            self.strings.get("heading", "Updating FontFox")
        } else {
            self.strings.format(
                "headingVersion",
                &[("version", &self.session.version)],
                "Updating to FontFox v{version}",
            )
        }
    }

    fn abort_active_download(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Ok(mut guard) = self.active_request.lock() {
            if let Some(raw) = guard.take() {
                unsafe {
                    WinHttpCloseHandle(raw as *mut c_void);
                }
            }
        }
    }

    fn cleanup_staged_part(&self) {
        if let Ok(mut slot) = self.staged_part.lock() {
            if let Some(staged) = slot.take() {
                let _ = std::fs::remove_file(&staged.part_path);
            }
        }
    }

    fn release_instance_mutex(&self) {
        if let Ok(mut slot) = self.mutex_handle.lock() {
            if let Some(raw) = slot.take() {
                unsafe {
                    CloseHandle(raw as HANDLE);
                }
            }
        }
    }
}

fn finish_download_outcome(shared: &Arc<SharedState>, hwnd: HWND, outcome: DownloadOutcome) {
    match outcome {
        DownloadOutcome::Done(path, sha256) => {
            if shared.cancelled.load(Ordering::SeqCst) {
                let _ = std::fs::remove_file(&path);
                shared.worker_running.store(false, Ordering::SeqCst);
                unsafe { PostMessageW(hwnd, WM_APP_EXIT, 1, 0) };
                return;
            }
            if let Ok(mut slot) = shared.downloaded_installer.lock() {
                *slot = Some((path, sha256));
            }
            shared.set_ui(
                hwnd,
                Phase::DownloadReady,
                shared
                    .strings
                    .get("downloadDoneHeading", "Update download complete"),
                shared.strings.get(
                    "downloadDoneBody",
                    "Update downloaded. Restart FontFox to install.",
                ),
                Some(100),
            );
            shared.worker_running.store(false, Ordering::SeqCst);
            if shared.cancelled.load(Ordering::SeqCst) {
                unsafe { PostMessageW(hwnd, WM_APP_EXIT, 1, 0) };
            }
        }
        DownloadOutcome::Cancelled => {
            shared.worker_running.store(false, Ordering::SeqCst);
            unsafe { PostMessageW(hwnd, WM_APP_EXIT, 1, 0) };
        }
        DownloadOutcome::HashMismatch => {
            if shared.cancelled.load(Ordering::SeqCst) {
                shared.worker_running.store(false, Ordering::SeqCst);
                unsafe { PostMessageW(hwnd, WM_APP_EXIT, 1, 0) };
                return;
            }
            shared.set_ui(
                hwnd,
                Phase::DownloadHashMismatch,
                shared
                    .strings
                    .get("downloadFailedHeading", "Download failed"),
                shared.strings.get(
                    "downloadHashMismatch",
                    "Installer verification failed. The file may be corrupted or tampered with.",
                ),
                Some(100),
            );
            shared.worker_running.store(false, Ordering::SeqCst);
            if shared.cancelled.load(Ordering::SeqCst) {
                unsafe { PostMessageW(hwnd, WM_APP_EXIT, 1, 0) };
            }
        }
        DownloadOutcome::HashUnavailable {
            part_path,
            final_path,
            actual_sha256,
        } => {
            if shared.cancelled.load(Ordering::SeqCst) {
                let _ = std::fs::remove_file(&part_path);
                shared.worker_running.store(false, Ordering::SeqCst);
                unsafe { PostMessageW(hwnd, WM_APP_EXIT, 1, 0) };
                return;
            }
            if let Ok(mut slot) = shared.staged_part.lock() {
                *slot = Some(StagedPart {
                    part_path,
                    final_path,
                    actual_sha256,
                });
            }
            shared.set_ui(
                hwnd,
                Phase::DownloadHashUnavailable,
                shared
                    .strings
                    .get("downloadFailedHeading", "Download failed"),
                shared.strings.get(
                    "downloadHashUnavailable",
                    "Unable to retrieve the official sha-256 to verify installer integrity. Check your network and try again.",
                ),
                Some(100),
            );
            shared.worker_running.store(false, Ordering::SeqCst);
            if shared.cancelled.load(Ordering::SeqCst) {
                shared.cleanup_staged_part();
                unsafe { PostMessageW(hwnd, WM_APP_EXIT, 1, 0) };
            }
        }
        DownloadOutcome::Failed(_detail) => {
            if shared.cancelled.load(Ordering::SeqCst) {
                shared.worker_running.store(false, Ordering::SeqCst);
                unsafe { PostMessageW(hwnd, WM_APP_EXIT, 1, 0) };
                return;
            }
            let body = if elevator::is_mainland_china_env() {
                shared.strings.get(
                    "downloadFailedBodyCn",
                    "Unable to download update. Check your network, use a VPN, or switch update source in FontFox settings.",
                )
            } else {
                shared.strings.get(
                    "downloadFailedBody",
                    "Unable to download update. Check your network connection.",
                )
            };
            shared.set_ui(
                hwnd,
                Phase::DownloadFailed,
                shared
                    .strings
                    .get("downloadFailedHeading", "Download failed"),
                body,
                Some(100),
            );
            shared.worker_running.store(false, Ordering::SeqCst);
            if shared.cancelled.load(Ordering::SeqCst) {
                unsafe { PostMessageW(hwnd, WM_APP_EXIT, 1, 0) };
            }
        }
    }
}

fn spawn_verify_worker(shared: Arc<SharedState>, hwnd_raw: isize) {
    let staged = shared
        .staged_part
        .lock()
        .ok()
        .and_then(|mut slot| slot.take());
    let Some(staged) = staged else {
        spawn_download_worker(shared, hwnd_raw);
        return;
    };
    if !staged.part_path.is_file() {
        spawn_download_worker(shared, hwnd_raw);
        return;
    }
    if shared.worker_running.swap(true, Ordering::SeqCst) {
        if let Ok(mut slot) = shared.staged_part.lock() {
            *slot = Some(staged);
        }
        return;
    }
    shared.cancelled.store(false, Ordering::SeqCst);

    std::thread::spawn(move || {
        let hwnd = hwnd_raw as HWND;
        let heading = shared.downloading_heading();
        shared.set_ui(
            hwnd,
            Phase::Verifying,
            heading,
            shared
                .strings
                .get("downloadVerifying", "Verifying installer integrity..."),
            Some(100),
        );

        let asset_name = format!("FontFox_{}_x64.exe", shared.session.version);
        let outcome = match fetch_expected_sha256(
            &shared.session.download_url,
            &shared.session.version,
            &asset_name,
            &shared.cancelled,
            shared.active_request.clone(),
        ) {
            DigestFetchOutcome::Ok(expected_sha256) => {
                if !staged.actual_sha256.eq_ignore_ascii_case(&expected_sha256) {
                    let _ = std::fs::remove_file(&staged.part_path);
                    DownloadOutcome::HashMismatch
                } else {
                    let _ = std::fs::remove_file(&staged.final_path);
                    match std::fs::rename(&staged.part_path, &staged.final_path) {
                        Ok(()) => DownloadOutcome::Done(staged.final_path, staged.actual_sha256),
                        Err(err) => {
                            let _ = std::fs::remove_file(&staged.part_path);
                            DownloadOutcome::Failed(format!("Failed to finalize installer: {err}"))
                        }
                    }
                }
            }
            DigestFetchOutcome::Cancelled => {
                let _ = std::fs::remove_file(&staged.part_path);
                DownloadOutcome::Cancelled
            }
            DigestFetchOutcome::Err => DownloadOutcome::HashUnavailable {
                part_path: staged.part_path,
                final_path: staged.final_path,
                actual_sha256: staged.actual_sha256,
            },
        };
        finish_download_outcome(&shared, hwnd, outcome);
    });
}

fn spawn_download_worker(shared: Arc<SharedState>, hwnd_raw: isize) {
    shared.cleanup_staged_part();
    if shared.worker_running.swap(true, Ordering::SeqCst) {
        return;
    }
    shared.cancelled.store(false, Ordering::SeqCst);

    std::thread::spawn(move || {
        let hwnd = hwnd_raw as HWND;
        let heading = shared.downloading_heading();

        shared.set_ui(
            hwnd,
            Phase::Downloading,
            heading.clone(),
            shared
                .strings
                .get("downloadConnecting", "Connecting to update server..."),
            None,
        );

        let outcome = download_installer_winhttp(
            &shared.session.download_url,
            &shared.session.update_dir,
            &shared.session.version,
            &shared.cancelled,
            shared.active_request.clone(),
            |downloaded, total, speed_kbps| {
                let speed = format!("{}", speed_kbps.round() as u64);
                let (pct_opt, status) = if let Some(raw_pct) =
                    downloaded.saturating_mul(100).checked_div(total)
                {
                    let pct = raw_pct.min(100) as u32;
                    let pct_str = pct.to_string();
                    let text = shared.strings.format(
                        "downloadProgress",
                        &[("percent", &pct_str), ("speed", &speed)],
                        "{percent}% ({speed} KB/s)",
                    );
                    (Some(pct), text)
                } else {
                    let mb = format!("{:.1}", downloaded as f64 / (1024.0 * 1024.0));
                    let text = shared.strings.format(
                        "downloadProgressUnknown",
                        &[("mb", &mb), ("speed", &speed)],
                        "{mb} MB ({speed} KB/s)",
                    );
                    (None, text)
                };
                shared.set_ui(hwnd, Phase::Downloading, heading.clone(), status, pct_opt);
            },
            || {
                shared.set_ui(
                    hwnd,
                    Phase::Verifying,
                    heading.clone(),
                    shared
                        .strings
                        .get("downloadVerifying", "Verifying installer integrity..."),
                    Some(100),
                );
            },
        );

        finish_download_outcome(&shared, hwnd, outcome);
    });
}

fn spawn_install_worker(shared: Arc<SharedState>, hwnd_raw: isize) {
    if shared.worker_running.swap(true, Ordering::SeqCst) {
        return;
    }
    shared.cancelled.store(false, Ordering::SeqCst);
    shared.force_close.store(false, Ordering::SeqCst);

    std::thread::spawn(move || {
        let hwnd = hwnd_raw as HWND;
        let heading = shared.updating_heading();

        // 阶段 1：礼貌关闭主程序（触发主程序 onCloseRequested 自动落盘）并等待退出
        shared.set_ui(
            hwnd,
            Phase::Waiting,
            heading.clone(),
            shared
                .strings
                .get("statusWaiting", "Waiting for FontFox to exit..."),
            None,
        );

        let main_pids = find_matching_processes(&shared.session.install_dir, &["fontfox.exe"]);
        post_close_to_pids(&main_pids);

        let _ = wait_for_pid_exit(
            shared.session.parent_pid,
            Duration::from_secs(4),
            &shared.cancelled,
        );
        if shared.cancelled.load(Ordering::SeqCst) {
            shared.worker_running.store(false, Ordering::SeqCst);
            unsafe { PostMessageW(hwnd, WM_APP_EXIT, 1, 0) };
            return;
        }

        // 等待主程序与旧普通权限更新窗口完成清理退出
        let grace_deadline = Instant::now() + Duration::from_millis(1500);
        while Instant::now() < grace_deadline {
            if shared.cancelled.load(Ordering::SeqCst) {
                shared.worker_running.store(false, Ordering::SeqCst);
                unsafe { PostMessageW(hwnd, WM_APP_EXIT, 1, 0) };
                return;
            }
            if find_blocking_processes(&shared.session.install_dir).is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(150));
        }

        // 若仍有安装目录内的 FontFox 窗口在运行，提示关闭并提供「关闭并继续」
        if !find_blocking_processes(&shared.session.install_dir).is_empty() {
            shared.set_ui(
                hwnd,
                Phase::AppsRunning,
                heading.clone(),
                shared.strings.get(
                    "statusRunning",
                    "Please close running FontFox windows to continue.",
                ),
                None,
            );
            loop {
                if shared.cancelled.load(Ordering::SeqCst) {
                    shared.worker_running.store(false, Ordering::SeqCst);
                    unsafe { PostMessageW(hwnd, WM_APP_EXIT, 1, 0) };
                    return;
                }
                if find_blocking_processes(&shared.session.install_dir).is_empty() {
                    break;
                }
                if shared.force_close.swap(false, Ordering::SeqCst) {
                    shared.set_ui(
                        hwnd,
                        Phase::ClosingApps,
                        heading.clone(),
                        shared
                            .strings
                            .get("statusClosing", "Closing running FontFox processes..."),
                        None,
                    );
                    close_blocking_processes(&shared.session.install_dir);
                    if find_blocking_processes(&shared.session.install_dir).is_empty() {
                        break;
                    }
                    shared.set_ui(
                        hwnd,
                        Phase::AppsRunning,
                        heading.clone(),
                        shared.strings.get(
                            "statusRunning",
                            "Please close running FontFox windows to continue.",
                        ),
                        None,
                    );
                }
                std::thread::sleep(Duration::from_millis(250));
            }
        }

        // 阶段 2：提权静默安装前再次核对安装包 SHA-256，防止 UAC 期间文件被篡改
        let (installer_path, expected_sha256) = shared
            .downloaded_installer
            .lock()
            .ok()
            .and_then(|g| g.clone())
            .unwrap_or_else(|| {
                (
                    shared.session.installer.clone(),
                    shared.session.installer_sha256.clone(),
                )
            });
        let hash_ok = elevator::sha256_file_hex(&installer_path)
            .map(|actual| actual.eq_ignore_ascii_case(&expected_sha256))
            .unwrap_or(false);
        if !hash_ok {
            let _ = std::fs::remove_file(&installer_path);
            shared.set_ui(
                hwnd,
                Phase::InstallHashFailed,
                shared.strings.get("headingFailed", "Update failed"),
                shared.strings.get(
                    "downloadHashMismatch",
                    "Installer verification failed. The file may be corrupted or tampered with.",
                ),
                Some(100),
            );
            shared.worker_running.store(false, Ordering::SeqCst);
            return;
        }

        // 阶段 3：静默安装（期间禁止取消或关闭窗口）
        shared.set_ui(
            hwnd,
            Phase::Installing,
            heading.clone(),
            shared
                .strings
                .get("statusInstalling", "Installing update, please wait..."),
            None,
        );

        match run_nsis_silent(&installer_path, &shared.session.install_dir) {
            Ok(0) => {
                let target_exe = if shared.session.main_exe.is_file() {
                    shared.session.main_exe.clone()
                } else {
                    shared.session.install_dir.join("fontfox.exe")
                };
                if !target_exe.is_file() {
                    shared.set_ui(
                        hwnd,
                        Phase::Failed,
                        shared.strings.get("headingFailed", "Update failed"),
                        shared.strings.get(
                            "statusFailedMissing",
                            "Updated FontFox executable was not found. You can retry or install manually.",
                        ),
                        Some(100),
                    );
                    shared.worker_running.store(false, Ordering::SeqCst);
                    return;
                }

                shared.set_ui(
                    hwnd,
                    Phase::Done,
                    shared.strings.get("headingDone", "Update complete"),
                    shared
                        .strings
                        .get("statusLaunching", "Update complete. Starting FontFox..."),
                    Some(100),
                );

                // 启动新版主程序前先释放实例互斥锁，确保主程序启动清理能立即回收更新暂存文件
                shared.release_instance_mutex();
                launch_as_desktop_user(&target_exe, &shared.session.install_dir);
                std::thread::sleep(Duration::from_millis(450));
                shared.worker_running.store(false, Ordering::SeqCst);
                unsafe { PostMessageW(hwnd, WM_APP_EXIT, 0, 0) };
            }
            Ok(code) => {
                let code_str = code.to_string();
                shared.set_ui(
                    hwnd,
                    Phase::Failed,
                    shared.strings.get("headingFailed", "Update failed"),
                    shared.strings.format(
                        "statusFailedCode",
                        &[("code", &code_str)],
                        "Installer failed to complete (exit code {code}). You can retry or install manually.",
                    ),
                    Some(100),
                );
                shared.worker_running.store(false, Ordering::SeqCst);
            }
            Err(err_code) => {
                let code_str = err_code.to_string();
                shared.set_ui(
                    hwnd,
                    Phase::Failed,
                    shared.strings.get("headingFailed", "Update failed"),
                    shared.strings.format(
                        "statusFailedLaunch",
                        &[("code", &code_str)],
                        "Unable to start installer (error code {code}). You can retry or install manually.",
                    ),
                    Some(100),
                );
                shared.worker_running.store(false, Ordering::SeqCst);
            }
        }
    });
}

struct Palette {
    bg: u32,
    footer_bg: u32,
    divider: u32,
    ink: u32,
    muted: u32,
}

impl Palette {
    fn light() -> Self {
        Self {
            bg: rgb(255, 255, 255),
            footer_bg: rgb(240, 240, 240),
            divider: rgb(223, 223, 223),
            ink: rgb(26, 26, 26),
            muted: rgb(92, 92, 92),
        }
    }
}

struct WindowData {
    shared: Arc<SharedState>,
    palette: Palette,
    dpi: u32,
    font_px: i32,
    heading_h: i32,
    btn_h: i32,
    btn_min_w: i32,
    footer_h: i32,
    icon_large: HICON,
    font_heading: HFONT,
    font_body: HFONT,
    font_btn: HFONT,
    bg_brush: HBRUSH,
    footer_brush: HBRUSH,
    divider_brush: HBRUSH,
    progress_hwnd: HWND,
    link_hwnd: HWND,
    btn_primary: HWND,
    btn_secondary: HWND,
    btn_tertiary: HWND,
    is_mainland_cn: bool,
    marquee_on: bool,
    primary_has_shield: bool,
    phase: Phase,
    prev_phase: Option<Phase>,
    confirming_cancel: bool,
}

impl WindowData {
    /// 按当前 DPI 重建字体并分发给子控件；在调用 `SendMessageW` 前释放对 `WindowData` 的可变借用。
    unsafe fn rebuild_fonts_ptr(ptr: *mut WindowData) {
        let (font_btn, ctrls) = {
            let data = &mut *ptr;
            if !data.font_heading.is_null() {
                DeleteObject(data.font_heading as _);
            }
            if !data.font_body.is_null() {
                DeleteObject(data.font_body as _);
            }
            if !data.font_btn.is_null() {
                DeleteObject(data.font_btn as _);
            }

            let base_lf = system_message_font(data.dpi);
            let (font_px, btn_h, btn_min_w, footer_h) = metrics_for_dpi(data.dpi);
            data.font_px = font_px;
            data.btn_h = btn_h;
            data.btn_min_w = btn_min_w;
            data.footer_h = footer_h;

            let mut heading_lf = base_lf;
            heading_lf.lfHeight = -((font_px * 4 + 1) / 3);
            heading_lf.lfWeight = FW_SEMIBOLD as i32;
            data.font_heading = CreateFontIndirectW(&heading_lf);

            // 读取标题字体的真实行高（含上下行距与字形降部），防止高字号下底部被裁切
            let mut measured_heading_h = font_px * 2;
            let hdc = GetDC(null_mut());
            if !hdc.is_null() {
                let old = SelectObject(hdc, data.font_heading as _);
                let mut tm: TEXTMETRICW = std::mem::zeroed();
                if GetTextMetricsW(hdc, &mut tm) != 0 && tm.tmHeight > 0 {
                    measured_heading_h = tm.tmHeight + scale(2, data.dpi);
                }
                SelectObject(hdc, old);
                ReleaseDC(null_mut(), hdc);
            }
            data.heading_h = measured_heading_h;

            // 直接沿用系统 NONCLIENTMETRICSW::lfMessageFont，与系统对话框及 MessageBoxW 字号完全一致
            data.font_body = CreateFontIndirectW(&base_lf);
            data.font_btn = CreateFontIndirectW(&base_lf);

            (
                data.font_btn,
                [
                    data.link_hwnd,
                    data.btn_primary,
                    data.btn_secondary,
                    data.btn_tertiary,
                ],
            )
        };

        for ctrl in ctrls {
            if !ctrl.is_null() {
                SendMessageW(ctrl, WM_SETFONT, font_btn as WPARAM, TRUE as LPARAM);
            }
        }
    }

    fn left_link_label(&self) -> String {
        if self.is_mainland_cn {
            self.shared.strings.get("linkSlowDownload", "Download too slow?")
        } else {
            self.shared.strings.get("linkReleasePage", "Go to Release Page")
        }
    }

    unsafe fn measure_text_size(dpi: u32, font_btn: HFONT, hwnd: HWND, text: &str) -> (i32, i32) {
        let w = wide(text);
        let len = (w.len().saturating_sub(1)) as i32;
        if len <= 0 {
            return (scale(80, dpi), scale(16, dpi));
        }
        let hdc = GetDC(hwnd);
        if hdc.is_null() {
            return (scale(80, dpi), scale(16, dpi));
        }
        let old = SelectObject(hdc, font_btn as _);
        let mut sz = SIZE { cx: 0, cy: 0 };
        let ok = GetTextExtentPoint32W(hdc, w.as_ptr(), len, &mut sz);
        SelectObject(hdc, old);
        ReleaseDC(hwnd, hdc);
        if ok != 0 {
            (sz.cx + scale(4, dpi), sz.cy + scale(2, dpi))
        } else {
            (scale(80, dpi), scale(16, dpi))
        }
    }

    unsafe fn measure_btn_width(
        dpi: u32,
        font_btn: HFONT,
        btn_min_w: i32,
        hwnd: HWND,
        btn: HWND,
        extra_logical: i32,
    ) -> i32 {
        let mut text_buf = [0u16; 128];
        let len = GetWindowTextW(btn, text_buf.as_mut_ptr(), text_buf.len() as i32);
        if len <= 0 {
            return btn_min_w;
        }
        let hdc = GetDC(hwnd);
        if hdc.is_null() {
            return btn_min_w;
        }
        let old = SelectObject(hdc, font_btn as _);
        let mut sz = SIZE { cx: 0, cy: 0 };
        let ok = GetTextExtentPoint32W(hdc, text_buf.as_ptr(), len, &mut sz);
        SelectObject(hdc, old);
        ReleaseDC(hwnd, hdc);
        if ok != 0 {
            (sz.cx + scale(26 + extra_logical, dpi)).max(btn_min_w)
        } else {
            btn_min_w
        }
    }

    unsafe fn layout_ptr(ptr: *mut WindowData, hwnd: HWND) {
        let (
            dpi,
            footer_h,
            btn_h,
            btn_min_w,
            font_btn,
            progress_hwnd,
            link_hwnd,
            btn_primary,
            btn_secondary,
            btn_tertiary,
            phase,
            primary_has_shield,
            left_link_label,
        ) = {
            let data = &*ptr;
            (
                data.dpi,
                data.footer_h,
                data.btn_h,
                data.btn_min_w,
                data.font_btn,
                data.progress_hwnd,
                data.link_hwnd,
                data.btn_primary,
                data.btn_secondary,
                data.btn_tertiary,
                data.phase,
                data.primary_has_shield,
                data.left_link_label(),
            )
        };

        let mut rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut rc);
        let cw = rc.right - rc.left;
        let ch = rc.bottom - rc.top;
        let pad_x = scale(20, dpi);
        let footer_top = ch - footer_h;

        let prog_h = scale(15, dpi);
        let prog_y = footer_top - scale(18, dpi) - prog_h;
        if !progress_hwnd.is_null() {
            MoveWindow(progress_hwnd, pad_x, prog_y, cw - pad_x * 2, prog_h, TRUE);
        }

        // 与系统对话框一致的按钮高度与间距（跟随系统消息字体与 DPI 缩放）
        let btn_y = footer_top + (footer_h - btn_h) / 2;
        let gap = scale(8, dpi);

        // 底部左侧文字链接（下载中 / 校验中 / 下载失败显示）
        if matches!(
            phase,
            Phase::Downloading
                | Phase::Verifying
                | Phase::DownloadFailed
                | Phase::DownloadHashMismatch
                | Phase::DownloadHashUnavailable
        ) && !link_hwnd.is_null()
        {
            let (lw, lh) = Self::measure_text_size(dpi, font_btn, hwnd, &left_link_label);
            let link_y = footer_top + (footer_h - lh) / 2;
            MoveWindow(link_hwnd, pad_x, link_y, lw, lh, TRUE);
        }

        // 底部右侧按钮：从右向左排布可见按钮
        let mut right = cw - pad_x;
        let buttons: &[HWND] = match phase {
            Phase::Downloading | Phase::Waiting | Phase::Installing | Phase::ClosingApps => {
                &[btn_secondary]
            }
            Phase::DownloadReady => &[btn_primary],
            Phase::DownloadFailed
            | Phase::DownloadHashMismatch
            | Phase::DownloadHashUnavailable
            | Phase::InstallHashFailed
            | Phase::AppsRunning => &[btn_secondary, btn_primary],
            Phase::Failed => &[btn_tertiary, btn_secondary, btn_primary],
            Phase::Verifying | Phase::Done => &[],
        };

        for &btn in buttons {
            let shield_extra = if btn == btn_primary && primary_has_shield {
                20
            } else {
                0
            };
            let w = Self::measure_btn_width(dpi, font_btn, btn_min_w, hwnd, btn, shield_extra);
            right -= w;
            MoveWindow(btn, right, btn_y, w, btn_h, TRUE);
            right -= gap;
        }
    }

    unsafe fn sync_ui_ptr(ptr: *mut WindowData, hwnd: HWND) {
        let (
            shared,
            snap,
            phase_changed,
            progress_hwnd,
            link_hwnd,
            btn_primary,
            btn_secondary,
            btn_tertiary,
            prev_marquee,
            prev_shield,
            left_link_label,
            dpi,
            footer_h,
        ) = {
            let data = &mut *ptr;
            let snap = data
                .shared
                .snapshot
                .lock()
                .map(|s| s.clone())
                .unwrap_or_else(|_| UiSnapshot {
                    phase: data.phase,
                    heading: String::new(),
                    status: String::new(),
                    progress: None,
                });
            let phase_changed = data.prev_phase != Some(snap.phase);
            data.phase = snap.phase;
            data.prev_phase = Some(snap.phase);
            (
                data.shared.clone(),
                snap,
                phase_changed,
                data.progress_hwnd,
                data.link_hwnd,
                data.btn_primary,
                data.btn_secondary,
                data.btn_tertiary,
                data.marquee_on,
                data.primary_has_shield,
                data.left_link_label(),
                data.dpi,
                data.footer_h,
            )
        };

        let is_error = matches!(
            snap.phase,
            Phase::Failed
                | Phase::DownloadFailed
                | Phase::DownloadHashMismatch
                | Phase::DownloadHashUnavailable
                | Phase::InstallHashFailed
        );

        // 进度条模式与数值
        let mut marquee_on = prev_marquee;
        match snap.progress {
            None => {
                let style = GetWindowLongPtrW(progress_hwnd, -16);
                if (style & PBS_MARQUEE as isize) == 0 {
                    SetWindowLongPtrW(progress_hwnd, -16, style | PBS_MARQUEE as isize);
                }
                SendMessageW(progress_hwnd, PBM_SETSTATE, PBST_NORMAL as WPARAM, 0);
                if !marquee_on {
                    SendMessageW(progress_hwnd, PBM_SETMARQUEE, 1, 30);
                    marquee_on = true;
                }
            }
            Some(pct) => {
                if marquee_on {
                    SendMessageW(progress_hwnd, PBM_SETMARQUEE, 0, 0);
                    marquee_on = false;
                }
                let style = GetWindowLongPtrW(progress_hwnd, -16);
                if (style & PBS_MARQUEE as isize) != 0 {
                    SetWindowLongPtrW(progress_hwnd, -16, style & !(PBS_MARQUEE as isize));
                }
                SendMessageW(progress_hwnd, PBM_SETRANGE32, 0, 100);
                SendMessageW(progress_hwnd, PBM_SETPOS, pct.min(100) as WPARAM, 0);
                SendMessageW(
                    progress_hwnd,
                    PBM_SETSTATE,
                    if is_error { PBST_ERROR } else { PBST_NORMAL } as WPARAM,
                    0,
                );
            }
        }
        (*ptr).marquee_on = marquee_on;

        // 仅在阶段切换时重配按钮、系统关闭键与焦点，避免下载进度刷新造成按钮闪烁
        if phase_changed {
            let close_allowed = matches!(
                snap.phase,
                Phase::Downloading
                    | Phase::DownloadReady
                    | Phase::DownloadFailed
                    | Phase::DownloadHashMismatch
                    | Phase::DownloadHashUnavailable
                    | Phase::Waiting
                    | Phase::AppsRunning
                    | Phase::InstallHashFailed
                    | Phase::Failed
            );
            let sys_menu = GetSystemMenu(hwnd, FALSE);
            if !sys_menu.is_null() {
                EnableMenuItem(
                    sys_menu,
                    SC_CLOSE,
                    MF_BYCOMMAND | if close_allowed { MF_ENABLED } else { MF_GRAYED },
                );
            }

            let want_shield =
                snap.phase == Phase::DownloadReady && shared.session.mode != ElevatorMode::Install;
            if prev_shield != want_shield {
                (*ptr).primary_has_shield = want_shield;
                SendMessageW(
                    btn_primary,
                    BCM_SETSHIELD,
                    0,
                    if want_shield { 1 } else { 0 },
                );
            }

            let s = &shared.strings;
            let set_default_btn = |target: HWND| {
                for btn in [btn_primary, btn_secondary, btn_tertiary] {
                    let style = if btn == target {
                        BS_DEFPUSHBUTTON
                    } else {
                        BS_PUSHBUTTON
                    };
                    SendMessageW(btn, BM_SETSTYLE, style as WPARAM, TRUE as LPARAM);
                }
                if !target.is_null() && IsWindowEnabled(hwnd) != 0 {
                    SetFocus(target);
                }
            };
            let show_link = matches!(
                snap.phase,
                Phase::Downloading
                    | Phase::Verifying
                    | Phase::DownloadFailed
                    | Phase::DownloadHashMismatch
                    | Phase::DownloadHashUnavailable
            );
            if show_link {
                let markup = format!("<a>{left_link_label}</a>");
                set_btn_text(link_hwnd, &markup);
                ShowWindow(link_hwnd, SW_SHOW);
            } else {
                ShowWindow(link_hwnd, SW_HIDE);
            }

            match snap.phase {
                Phase::Downloading => {
                    ShowWindow(btn_primary, SW_HIDE);
                    ShowWindow(btn_tertiary, SW_HIDE);
                    set_btn_text(btn_secondary, &s.get("btnCancel", "Cancel"));
                    EnableWindow(btn_secondary, TRUE);
                    ShowWindow(btn_secondary, SW_SHOW);
                    set_default_btn(null_mut());
                }
                Phase::Verifying => {
                    ShowWindow(btn_primary, SW_HIDE);
                    ShowWindow(btn_secondary, SW_HIDE);
                    ShowWindow(btn_tertiary, SW_HIDE);
                    set_default_btn(null_mut());
                }
                Phase::DownloadReady => {
                    set_btn_text(btn_primary, &s.get("btnRestart", "Restart"));
                    EnableWindow(btn_primary, TRUE);
                    ShowWindow(btn_primary, SW_SHOW);
                    ShowWindow(btn_secondary, SW_HIDE);
                    ShowWindow(btn_tertiary, SW_HIDE);
                    set_default_btn(btn_primary);
                    if GetForegroundWindow() != hwnd {
                        let fw = FLASHWINFO {
                            cbSize: size_of::<FLASHWINFO>() as u32,
                            hwnd,
                            dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
                            uCount: 3,
                            dwTimeout: 0,
                        };
                        FlashWindowEx(&fw);
                    }
                }
                Phase::DownloadFailed => {
                    set_btn_text(btn_primary, &s.get("btnRetry", "Retry"));
                    set_btn_text(btn_secondary, &s.get("btnClose", "Close"));
                    EnableWindow(btn_primary, TRUE);
                    EnableWindow(btn_secondary, TRUE);
                    ShowWindow(btn_primary, SW_SHOW);
                    ShowWindow(btn_secondary, SW_SHOW);
                    ShowWindow(btn_tertiary, SW_HIDE);
                    set_default_btn(btn_primary);
                }
                Phase::DownloadHashMismatch | Phase::InstallHashFailed => {
                    set_btn_text(btn_primary, &s.get("btnRedownload", "Redownload"));
                    set_btn_text(btn_secondary, &s.get("btnCancel", "Cancel"));
                    let has_url = !shared.session.download_url.is_empty();
                    EnableWindow(btn_primary, if has_url { TRUE } else { FALSE });
                    EnableWindow(btn_secondary, TRUE);
                    ShowWindow(btn_primary, SW_SHOW);
                    ShowWindow(btn_secondary, SW_SHOW);
                    ShowWindow(btn_tertiary, SW_HIDE);
                    set_default_btn(if has_url { btn_primary } else { btn_secondary });
                }
                Phase::DownloadHashUnavailable => {
                    set_btn_text(btn_primary, &s.get("btnRetry", "Retry"));
                    set_btn_text(btn_secondary, &s.get("btnCancel", "Cancel"));
                    EnableWindow(btn_primary, TRUE);
                    EnableWindow(btn_secondary, TRUE);
                    ShowWindow(btn_primary, SW_SHOW);
                    ShowWindow(btn_secondary, SW_SHOW);
                    ShowWindow(btn_tertiary, SW_HIDE);
                    set_default_btn(btn_primary);
                }
                Phase::Waiting => {
                    ShowWindow(btn_primary, SW_HIDE);
                    ShowWindow(btn_tertiary, SW_HIDE);
                    set_btn_text(btn_secondary, &s.get("btnCancel", "Cancel"));
                    EnableWindow(btn_secondary, TRUE);
                    ShowWindow(btn_secondary, SW_SHOW);
                    set_default_btn(null_mut());
                }
                Phase::AppsRunning => {
                    set_btn_text(
                        btn_primary,
                        &s.get("btnCloseAndContinue", "Close & Continue"),
                    );
                    set_btn_text(btn_secondary, &s.get("btnCancel", "Cancel"));
                    EnableWindow(btn_primary, TRUE);
                    EnableWindow(btn_secondary, TRUE);
                    ShowWindow(btn_primary, SW_SHOW);
                    ShowWindow(btn_secondary, SW_SHOW);
                    ShowWindow(btn_tertiary, SW_HIDE);
                    set_default_btn(btn_primary);
                }
                Phase::ClosingApps | Phase::Installing => {
                    ShowWindow(btn_primary, SW_HIDE);
                    ShowWindow(btn_tertiary, SW_HIDE);
                    set_btn_text(btn_secondary, &s.get("btnCancel", "Cancel"));
                    EnableWindow(btn_secondary, FALSE);
                    ShowWindow(btn_secondary, SW_SHOW);
                    set_default_btn(null_mut());
                }
                Phase::Done => {
                    ShowWindow(btn_primary, SW_HIDE);
                    ShowWindow(btn_secondary, SW_HIDE);
                    ShowWindow(btn_tertiary, SW_HIDE);
                    set_default_btn(null_mut());
                }
                Phase::Failed => {
                    set_btn_text(btn_primary, &s.get("btnRetry", "Retry"));
                    set_btn_text(btn_secondary, &s.get("btnManual", "Install Manually"));
                    set_btn_text(btn_tertiary, &s.get("btnClose", "Close"));
                    EnableWindow(btn_primary, TRUE);
                    EnableWindow(btn_secondary, TRUE);
                    EnableWindow(btn_tertiary, TRUE);
                    ShowWindow(btn_primary, SW_SHOW);
                    ShowWindow(btn_secondary, SW_SHOW);
                    ShowWindow(btn_tertiary, SW_SHOW);
                    set_default_btn(btn_primary);
                }
            }

            Self::layout_ptr(ptr, hwnd);
            InvalidateRect(btn_primary, null(), TRUE);
            InvalidateRect(btn_secondary, null(), TRUE);
            InvalidateRect(btn_tertiary, null(), TRUE);
        }

        // 重绘顶部文字区（不擦除子控件，避免闪烁）
        let mut text_rc: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut text_rc);
        text_rc.bottom = (text_rc.bottom - footer_h - scale(36, dpi)).max(0);
        InvalidateRect(hwnd, &text_rc, FALSE);
    }

    unsafe fn paint(&self, hwnd: HWND) {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        if hdc.is_null() {
            return;
        }
        let mut client: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut client);
        let footer_h = self.footer_h;
        let footer_top = (client.bottom - footer_h).max(0);

        let top_rc = RECT {
            left: client.left,
            top: client.top,
            right: client.right,
            bottom: footer_top,
        };
        FillRect(hdc, &top_rc, self.bg_brush);

        let div_rc = RECT {
            left: client.left,
            top: footer_top,
            right: client.right,
            bottom: footer_top + 1,
        };
        FillRect(hdc, &div_rc, self.divider_brush);

        let footer_rc = RECT {
            left: client.left,
            top: footer_top + 1,
            right: client.right,
            bottom: client.bottom,
        };
        FillRect(hdc, &footer_rc, self.footer_brush);

        let pad_x = scale(20, self.dpi);
        let top_y = scale(18, self.dpi);
        let icon_size = scale(40, self.dpi);

        if !self.icon_large.is_null() {
            DrawIconEx(
                hdc,
                pad_x,
                top_y + scale(2, self.dpi),
                self.icon_large,
                icon_size,
                icon_size,
                0,
                null_mut(),
                DI_NORMAL,
            );
        }

        let snap = self
            .shared
            .snapshot
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| UiSnapshot {
                phase: self.phase,
                heading: String::new(),
                status: String::new(),
                progress: None,
            });

        let text_left = pad_x + icon_size + scale(14, self.dpi);
        let text_right = client.right - pad_x;
        let heading_h = self.heading_h;

        SetBkMode(hdc, TRANSPARENT as i32);

        let old_font = SelectObject(hdc, self.font_heading as _);
        SetTextColor(hdc, self.palette.ink);
        let mut heading_rc = RECT {
            left: text_left,
            top: top_y,
            right: text_right,
            bottom: top_y + heading_h,
        };
        let heading_w = wide(&snap.heading);
        DrawTextW(
            hdc,
            heading_w.as_ptr(),
            -1,
            &mut heading_rc,
            DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );

        SelectObject(hdc, self.font_body as _);
        SetTextColor(hdc, self.palette.muted);
        let status_top = top_y + heading_h + scale(4, self.dpi);
        let mut status_rc = RECT {
            left: text_left,
            top: status_top,
            right: text_right,
            bottom: footer_top - scale(42, self.dpi),
        };
        let status_w = wide(&snap.status);
        DrawTextW(
            hdc,
            status_w.as_ptr(),
            -1,
            &mut status_rc,
            DT_LEFT | DT_WORDBREAK | DT_NOPREFIX,
        );

        SelectObject(hdc, old_font);
        EndPaint(hwnd, &ps);
    }
}

struct CreatePayload {
    data: *mut WindowData,
    adopted: *mut bool,
}

/// 取消下载确认：在进入模态消息循环前释放对 `WindowData` 的可变借用，避免重入别名 UB 与销毁后悬垂引用。
unsafe fn request_cancel_download(hwnd: HWND) {
    let shared = {
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowData;
        if ptr.is_null() {
            return;
        }
        let data = &mut *ptr;
        if data.confirming_cancel || data.phase != Phase::Downloading {
            return;
        }
        data.confirming_cancel = true;
        data.shared.clone()
    };

    let confirmed = confirm_cancel_download(hwnd, &shared.strings);

    if IsWindow(hwnd) == 0 {
        return;
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowData;
    if ptr.is_null() {
        return;
    }
    let (phase, btn_primary, btn_secondary) = {
        let data = &mut *ptr;
        data.confirming_cancel = false;
        (data.phase, data.btn_primary, data.btn_secondary)
    };

    // 确认框打开期间下载可能已经完成或失败
    if confirmed && phase == Phase::Downloading {
        if let Ok(mut code) = shared.exit_code.lock() {
            *code = 1;
        }
        EnableWindow(btn_secondary, FALSE);
        shared.abort_active_download();
        // 下载线程仍在运行时由其关闭文件、清理 .part 并投递 WM_APP_EXIT；若已结束则直接销毁窗口
        if !shared.worker_running.load(Ordering::SeqCst) {
            DestroyWindow(hwnd);
        }
    } else if matches!(
        phase,
        Phase::DownloadReady
            | Phase::DownloadFailed
            | Phase::DownloadHashMismatch
            | Phase::DownloadHashUnavailable
    ) {
        SetFocus(btn_primary);
    }
}

unsafe fn set_btn_text(hwnd: HWND, text: &str) {
    let w = wide(text);
    SetWindowTextW(hwnd, w.as_ptr());
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_CREATE {
        let cs = &*(lparam
            as *const windows_sys::Win32::UI::WindowsAndMessaging::CREATESTRUCTW);
        let payload = &*(cs.lpCreateParams as *const CreatePayload);
        let data_ptr = payload.data;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, data_ptr as isize);
        *payload.adopted = true;
        let dpi = window_dpi(hwnd);
        (*data_ptr).dpi = dpi;
        WindowData::rebuild_fonts_ptr(data_ptr);

        let hinst = GetModuleHandleW(null());
        let icon_px = scale(40, dpi);
        let icon_large = LoadImageW(
            hinst,
            APP_ICON_ID as *const u16,
            IMAGE_ICON,
            icon_px,
            icon_px,
            0,
        ) as HICON;
        (*data_ptr).icon_large = icon_large;

        let progress_hwnd = CreateWindowExW(
            0,
            PROGRESS_CLASSW,
            null(),
            WS_CHILD | WS_VISIBLE | PBS_MARQUEE,
            0,
            0,
            0,
            0,
            hwnd,
            ID_PROGRESS as _,
            hinst,
            null(),
        );

        let link_class = wide("SysLink");
        let link_hwnd = CreateWindowExW(
            0,
            link_class.as_ptr(),
            null(),
            WS_CHILD | WS_TABSTOP,
            0,
            0,
            0,
            0,
            hwnd,
            ID_LINK_LEFT as _,
            hinst,
            null(),
        );

        let btn_class = wide("BUTTON");
        let make_btn = |id: isize, btn_style: u32| -> HWND {
            CreateWindowExW(
                0,
                btn_class.as_ptr(),
                null(),
                WS_CHILD | WS_TABSTOP | btn_style,
                0,
                0,
                0,
                0,
                hwnd,
                id as _,
                hinst,
                null(),
            )
        };
        let btn_primary = make_btn(ID_BTN_PRIMARY, BS_DEFPUSHBUTTON as u32);
        let btn_secondary = make_btn(ID_BTN_SECONDARY, BS_PUSHBUTTON as u32);
        let btn_tertiary = make_btn(ID_BTN_TERTIARY, BS_PUSHBUTTON as u32);
        let font_btn = {
            let data = &mut *data_ptr;
            data.progress_hwnd = progress_hwnd;
            data.link_hwnd = link_hwnd;
            data.btn_primary = btn_primary;
            data.btn_secondary = btn_secondary;
            data.btn_tertiary = btn_tertiary;
            data.font_btn
        };
        for ctrl in [link_hwnd, btn_primary, btn_secondary, btn_tertiary] {
            SendMessageW(ctrl, WM_SETFONT, font_btn as WPARAM, TRUE as LPARAM);
        }

        WindowData::sync_ui_ptr(data_ptr, hwnd);
        let shared = (*data_ptr).shared.clone();
        match shared.session.mode {
            ElevatorMode::Download => spawn_download_worker(shared, hwnd as isize),
            ElevatorMode::Install => spawn_install_worker(shared, hwnd as isize),
        }
        return 0;
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowData;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    match msg {
        WM_ERASEBKGND => 1,
        WM_CTLCOLORBTN => (*ptr).footer_brush as LRESULT,
        WM_CTLCOLORSTATIC => {
            SetBkMode(wparam as HDC, TRANSPARENT as i32);
            (*ptr).footer_brush as LRESULT
        }
        WM_NOTIFY => {
            if lparam != 0 {
                let nm = &*(lparam as *const NMHDR);
                let (link_hwnd, is_mainland_cn, shared) = {
                    let data = &*ptr;
                    (data.link_hwnd, data.is_mainland_cn, data.shared.clone())
                };
                if nm.hwndFrom == link_hwnd && (nm.code == NM_CLICK || nm.code == NM_RETURN) {
                    if is_mainland_cn {
                        show_slow_download_dialog(hwnd, &shared.strings);
                        if IsWindow(hwnd) != 0 {
                            let cur = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const WindowData;
                            if !cur.is_null() {
                                let (phase, btn_primary) = ((*cur).phase, (*cur).btn_primary);
                                if matches!(
                                    phase,
                                    Phase::DownloadReady
                                        | Phase::DownloadFailed
                                        | Phase::DownloadHashMismatch
                                        | Phase::DownloadHashUnavailable
                                ) {
                                    SetFocus(btn_primary);
                                }
                            }
                        }
                    } else {
                        open_external_url(GITHUB_RELEASES);
                    }
                    return 0;
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_PAINT => {
            (&*ptr).paint(hwnd);
            0
        }
        WM_DPICHANGED => {
            let new_dpi = (wparam & 0xFFFF) as u32;
            if new_dpi >= 72 {
                let suggested = *(lparam as *const RECT);
                (*ptr).dpi = new_dpi;
                WindowData::rebuild_fonts_ptr(ptr);
                let old_icon = (*ptr).icon_large;
                if !old_icon.is_null() {
                    DestroyIcon(old_icon);
                }
                let hinst = GetModuleHandleW(null());
                let icon_px = scale(40, new_dpi);
                (*ptr).icon_large = LoadImageW(
                    hinst,
                    APP_ICON_ID as *const u16,
                    IMAGE_ICON,
                    icon_px,
                    icon_px,
                    0,
                ) as HICON;
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                WindowData::layout_ptr(ptr, hwnd);
                InvalidateRect(hwnd, null(), TRUE);
            }
            0
        }
        WM_APP_STATE => {
            WindowData::sync_ui_ptr(ptr, hwnd);
            0
        }
        WM_APP_EXIT => {
            let shared = (*ptr).shared.clone();
            if let Ok(mut code) = shared.exit_code.lock() {
                *code = wparam as i32;
            }
            DestroyWindow(hwnd);
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as isize;
            if id == 2 {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
                return 0;
            }
            let btn_hwnd = lparam as HWND;
            if !btn_hwnd.is_null() && IsWindowEnabled(btn_hwnd) == 0 {
                return 0;
            }
            let (phase, shared) = {
                let data = &*ptr;
                (data.phase, data.shared.clone())
            };
            match (phase, id) {
                (Phase::Downloading, ID_BTN_SECONDARY) => {
                    request_cancel_download(hwnd);
                }
                (Phase::DownloadReady, ID_BTN_PRIMARY) => {
                    if shared.session.mode == ElevatorMode::Install {
                        // 已处于提权安装进程（如安装前校验失败后点击「重新下载」完成）：直接安装，无需二次 UAC
                        spawn_install_worker(shared, hwnd as isize);
                    } else {
                        let installer = shared
                            .downloaded_installer
                            .lock()
                            .ok()
                            .and_then(|g| g.clone());
                        if let Some((path, sha256)) = installer {
                            match launch_elevated_install_phase(&shared.session, &path, &sha256) {
                                Ok(()) => {
                                    if let Ok(mut code) = shared.exit_code.lock() {
                                        *code = 0;
                                    }
                                    DestroyWindow(hwnd);
                                }
                                Err(true) => {
                                    // 用户取消 UAC：保留完成页面以便再次点击「重新启动」
                                }
                                Err(false) => {
                                    show_warning_dialog(
                                        &shared.strings.get("title", "FontFox Elevator"),
                                        &shared.strings.get("headingFailed", "Update failed"),
                                        &shared.strings.get(
                                            "elevationFailed",
                                            "Unable to start the elevated installer. Please try again.",
                                        ),
                                    );
                                }
                            }
                        }
                    }
                }
                (Phase::DownloadFailed, ID_BTN_PRIMARY)
                | (Phase::DownloadHashMismatch, ID_BTN_PRIMARY)
                | (Phase::InstallHashFailed, ID_BTN_PRIMARY) => {
                    if !shared.session.download_url.is_empty() {
                        spawn_download_worker(shared, hwnd as isize);
                    }
                }
                (Phase::DownloadHashUnavailable, ID_BTN_PRIMARY) => {
                    spawn_verify_worker(shared, hwnd as isize);
                }
                (Phase::DownloadFailed, ID_BTN_SECONDARY)
                | (Phase::DownloadHashMismatch, ID_BTN_SECONDARY)
                | (Phase::DownloadHashUnavailable, ID_BTN_SECONDARY)
                | (Phase::InstallHashFailed, ID_BTN_SECONDARY) => {
                    shared.cleanup_staged_part();
                    if let Ok(mut code) = shared.exit_code.lock() {
                        *code = 1;
                    }
                    DestroyWindow(hwnd);
                }
                (Phase::Waiting, ID_BTN_SECONDARY) | (Phase::AppsRunning, ID_BTN_SECONDARY) => {
                    shared.cancelled.store(true, Ordering::SeqCst);
                    if let Ok(mut code) = shared.exit_code.lock() {
                        *code = 1;
                    }
                    DestroyWindow(hwnd);
                }
                (Phase::AppsRunning, ID_BTN_PRIMARY) => {
                    shared.force_close.store(true, Ordering::SeqCst);
                }
                (Phase::Failed, ID_BTN_PRIMARY) => {
                    spawn_install_worker(shared, hwnd as isize);
                }
                (Phase::Failed, ID_BTN_SECONDARY) => {
                    let installer_path = shared
                        .downloaded_installer
                        .lock()
                        .ok()
                        .and_then(|g| g.as_ref().map(|(p, _)| p.clone()))
                        .unwrap_or_else(|| shared.session.installer.clone());
                    launch_installer_interactive(&installer_path);
                    if let Ok(mut code) = shared.exit_code.lock() {
                        *code = 0;
                    }
                    DestroyWindow(hwnd);
                }
                (Phase::Failed, ID_BTN_TERTIARY) => {
                    if let Ok(mut code) = shared.exit_code.lock() {
                        *code = 1;
                    }
                    DestroyWindow(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            let (phase, shared) = {
                let data = &*ptr;
                (data.phase, data.shared.clone())
            };
            match phase {
                Phase::Downloading => {
                    request_cancel_download(hwnd);
                }
                Phase::DownloadReady => {
                    if let Ok(mut code) = shared.exit_code.lock() {
                        *code = 0;
                    }
                    DestroyWindow(hwnd);
                }
                Phase::Waiting | Phase::AppsRunning => {
                    shared.cancelled.store(true, Ordering::SeqCst);
                    if let Ok(mut code) = shared.exit_code.lock() {
                        *code = 1;
                    }
                    DestroyWindow(hwnd);
                }
                Phase::DownloadFailed
                | Phase::DownloadHashMismatch
                | Phase::DownloadHashUnavailable
                | Phase::InstallHashFailed
                | Phase::Failed => {
                    shared.cleanup_staged_part();
                    if let Ok(mut code) = shared.exit_code.lock() {
                        *code = 1;
                    }
                    DestroyWindow(hwnd);
                }
                Phase::Verifying | Phase::ClosingApps | Phase::Installing | Phase::Done => {}
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        WM_NCDESTROY => {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let boxed = Box::from_raw(ptr);
            boxed.shared.cleanup_staged_part();
            if !boxed.icon_large.is_null() {
                DestroyIcon(boxed.icon_large);
            }
            if !boxed.font_heading.is_null() {
                DeleteObject(boxed.font_heading as _);
            }
            if !boxed.font_body.is_null() {
                DeleteObject(boxed.font_body as _);
            }
            if !boxed.font_btn.is_null() {
                DeleteObject(boxed.font_btn as _);
            }
            if !boxed.bg_brush.is_null() {
                DeleteObject(boxed.bg_brush as _);
            }
            if !boxed.footer_brush.is_null() {
                DeleteObject(boxed.footer_brush as _);
            }
            if !boxed.divider_brush.is_null() {
                DeleteObject(boxed.divider_brush as _);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn run_window(shared: Arc<SharedState>) -> i32 {
    unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(null());
        let class_name = wide(WINDOW_CLASS);
        let app_icon = LoadImageW(
            hinst,
            APP_ICON_ID as *const u16,
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE,
        ) as HICON;

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: app_icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: app_icon,
        };
        if RegisterClassExW(&wc) == 0 {
            if !app_icon.is_null() {
                DestroyIcon(app_icon);
            }
            return 1;
        }

        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let ex_style = WS_EX_APPWINDOW;

        let screen_dc = GetDC(null_mut());
        let init_dpi = if !screen_dc.is_null() {
            let d = GetDeviceCaps(screen_dc, LOGPIXELSX as i32) as u32;
            ReleaseDC(null_mut(), screen_dc);
            if d >= 72 { d } else { 96 }
        } else {
            96
        };

        let (init_font_px, init_btn_h, init_btn_min_w, init_footer_h) = metrics_for_dpi(init_dpi);
        let content_min_h = scale(18, init_dpi)
            + init_font_px * 2
            + scale(6, init_dpi)
            + init_font_px * 3
            + scale(48, init_dpi);
        let client_h = (content_min_h + init_footer_h).max(scale(CLIENT_H, init_dpi));
        let client_w = ((init_btn_min_w * 37) / 10).max(scale(CLIENT_W, init_dpi));

        let mut wr = RECT {
            left: 0,
            top: 0,
            right: client_w,
            bottom: client_h,
        };
        AdjustWindowRectEx(&mut wr, style, FALSE, ex_style);
        let win_w = wr.right - wr.left;
        let win_h = wr.bottom - wr.top;

        let mut work: RECT = std::mem::zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut _ as *mut c_void, 0);
        let pos_x = work.left + ((work.right - work.left - win_w) / 2).max(0);
        let pos_y = work.top + ((work.bottom - work.top - win_h) / 2).max(0);

        let palette = Palette::light();
        let bg_brush = CreateSolidBrush(palette.bg);
        let footer_brush = CreateSolidBrush(palette.footer_bg);
        let divider_brush = CreateSolidBrush(palette.divider);
        let init_phase = match shared.session.mode {
            ElevatorMode::Download => Phase::Downloading,
            ElevatorMode::Install => Phase::Waiting,
        };
        let data = Box::new(WindowData {
            shared: shared.clone(),
            palette,
            dpi: init_dpi,
            font_px: init_font_px,
            heading_h: init_font_px * 2,
            btn_h: init_btn_h,
            btn_min_w: init_btn_min_w,
            footer_h: init_footer_h,
            icon_large: null_mut(),
            font_heading: null_mut(),
            font_body: null_mut(),
            font_btn: null_mut(),
            bg_brush,
            footer_brush,
            divider_brush,
            progress_hwnd: null_mut(),
            link_hwnd: null_mut(),
            btn_primary: null_mut(),
            btn_secondary: null_mut(),
            btn_tertiary: null_mut(),
            is_mainland_cn: elevator::is_mainland_china_env(),
            marquee_on: false,
            primary_has_shield: false,
            phase: init_phase,
            prev_phase: None,
            confirming_cancel: false,
        });
        let raw_data = Box::into_raw(data);

        let title = wide(&shared.strings.get("title", "FontFox Elevator"));
        let mut adopted = false;
        let create_payload = CreatePayload {
            data: raw_data,
            adopted: &mut adopted,
        };
        let hwnd = CreateWindowExW(
            ex_style,
            class_name.as_ptr(),
            title.as_ptr(),
            style,
            pos_x,
            pos_y,
            win_w,
            win_h,
            null_mut(),
            null_mut(),
            hinst,
            &create_payload as *const CreatePayload as *const c_void,
        );
        if hwnd.is_null() {
            if !adopted {
                let boxed = Box::from_raw(raw_data);
                DeleteObject(boxed.bg_brush as _);
                DeleteObject(boxed.footer_brush as _);
                DeleteObject(boxed.divider_brush as _);
            }
            if !app_icon.is_null() {
                DestroyIcon(app_icon);
            }
            return 1;
        }

        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if !app_icon.is_null() {
            DestroyIcon(app_icon);
        }
        shared.exit_code.lock().map(|c| *c).unwrap_or(0)
    }
}

fn main() {
    enable_dpi_awareness();
    init_common_controls();

    // 严格校验一次性会话参数：禁止任何形式的手动直接运行。
    let session = match parse_cli_args()
        .and_then(|(path, token)| elevator::read_and_consume_session(&path, &token).ok())
    {
        Some(session) => session,
        None => {
            let strings = Strings::load(None);
            show_warning_dialog(
                &strings.get("title", "FontFox Elevator"),
                &strings.get("manualTitle", "FontFox Elevator cannot be run manually"),
                &strings.get(
                    "manualBody",
                    "Please check for and install updates from inside FontFox.",
                ),
            );
            std::process::exit(2);
        }
    };

    // 分阶段单实例互斥锁：下载与安装各自独立，避免提权交接冲突；重复触发时直接激活已有窗口。
    let mutex_name = wide(match session.mode {
        ElevatorMode::Download => MUTEX_DOWNLOAD,
        ElevatorMode::Install => MUTEX_INSTALL,
    });
    let mutex_handle = unsafe { CreateMutexW(null(), FALSE, mutex_name.as_ptr()) };
    if !mutex_handle.is_null() && unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { CloseHandle(mutex_handle) };
        if focus_existing_window() {
            std::process::exit(0);
        }
        let strings = Strings::load(session.lang_file.as_deref());
        show_warning_dialog(
            &strings.get("title", "FontFox Elevator"),
            &strings.get("alreadyRunningTitle", "Update already in progress"),
            &strings.get(
                "alreadyRunningBody",
                "Another FontFox Elevator instance is already running. Please wait for the current update to finish.",
            ),
        );
        std::process::exit(3);
    }

    let strings = Strings::load(session.lang_file.as_deref());
    let (init_phase, initial_heading, initial_status) = match session.mode {
        ElevatorMode::Download => {
            let heading = if session.version.is_empty() {
                strings.get("downloadHeading", "Downloading update")
            } else {
                strings.format(
                    "downloadHeadingVersion",
                    &[("version", &session.version)],
                    "Downloading FontFox v{version}",
                )
            };
            let status = strings.get("downloadConnecting", "Connecting to update server...");
            (Phase::Downloading, heading, status)
        }
        ElevatorMode::Install => {
            let heading = if session.version.is_empty() {
                strings.get("heading", "Updating FontFox")
            } else {
                strings.format(
                    "headingVersion",
                    &[("version", &session.version)],
                    "Updating to FontFox v{version}",
                )
            };
            let status = strings.get("statusWaiting", "Waiting for FontFox to exit...");
            (Phase::Waiting, heading, status)
        }
    };

    let shared = Arc::new(SharedState {
        session,
        strings,
        snapshot: Mutex::new(UiSnapshot {
            phase: init_phase,
            heading: initial_heading,
            status: initial_status,
            progress: None,
        }),
        downloaded_installer: Mutex::new(None),
        staged_part: Mutex::new(None),
        active_request: Arc::new(Mutex::new(None)),
        mutex_handle: Mutex::new(if mutex_handle.is_null() {
            None
        } else {
            Some(mutex_handle as isize)
        }),
        cancelled: AtomicBool::new(false),
        force_close: AtomicBool::new(false),
        worker_running: AtomicBool::new(false),
        exit_code: Mutex::new(0),
    });

    let code = run_window(shared.clone());
    shared.release_instance_mutex();
    std::process::exit(code);
}
