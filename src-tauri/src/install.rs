// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 字体安装：原生文件/文件夹选择、候选字体扫描、重复检测、用户/系统字体安装与单次 UAC 提权工作进程。

use std::collections::HashSet;
use std::ffi::c_void;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rayon::prelude::*;
use rfd::FileDialog;
use serde::{Deserialize, Serialize};

use crate::model::Scope;
use crate::parse;
use crate::registry;

/// 提权安装工作子进程的命令行开关。
pub const ELEVATED_INSTALL_FLAG: &str = "--fontfox-elevated-install";
/// 通过临时 JSON 文件传递大量待安装路径的命令行开关。
pub const PATHS_FILE_FLAG: &str = "--paths-file";
/// UAC 取消的统一错误码，供前端区分取消与异常。
pub const ELEVATION_CANCELLED: &str = "ELEVATION_CANCELLED";
/// 拖入多个文件夹或文件与文件夹混合时的统一错误码。
pub const DROP_MIXED_OR_MULTI_FOLDER: &str = "DROP_MIXED_OR_MULTI_FOLDER";
/// 主程序找不到独立安装程序时的统一错误码。
pub const INSTALLER_NOT_FOUND: &str = "INSTALLER_NOT_FOUND";
/// 独立安装程序可执行文件名（与主程序同目录）。
pub const INSTALLER_EXE_NAME: &str = "fontfox-installer.exe";

const SUPPORTED_EXTS: &[&str] = &["ttf", "otf", "ttc", "otc", "fon"];
const MAX_SCAN_DEPTH: usize = 32;
const MAX_SCAN_FILES: usize = 5000;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallPickerLabels {
    pub files_title: String,
    pub folder_title: String,
    pub font_files: String,
    pub all_files: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallCandidate {
    pub path: String,
    pub file_name: String,
    pub family: String,
    pub style: String,
    pub display_name: String,
    pub version: String,
    pub size: u64,
    pub format: String,
    pub value_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateInfo {
    pub existing_name: String,
    pub existing_version: String,
    pub existing_size: u64,
    pub existing_file_name: String,
    pub existing_disabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum InstallItemResult {
    Installed,
    Duplicate {
        #[serde(flatten)]
        info: DuplicateInfo,
    },
    Error {
        message: String,
    },
}

/// 进程级安装会话状态（持有可选的系统作用域提权工作进程、初始 CLI 路径与安装完成标记）。
#[derive(Default)]
pub struct InstallState {
    worker: Mutex<Option<ElevatedWorker>>,
    initial_paths: Mutex<Vec<String>>,
    frontend_ready: AtomicBool,
    installed_any: AtomicBool,
}

impl InstallState {
    pub fn with_initial_paths(paths: Vec<String>) -> Self {
        Self {
            worker: Mutex::new(None),
            initial_paths: Mutex::new(paths),
            frontend_ready: AtomicBool::new(false),
            installed_any: AtomicBool::new(false),
        }
    }

    pub fn take_initial_paths(&self) -> Vec<String> {
        self.frontend_ready.store(true, Ordering::SeqCst);
        self.initial_paths
            .lock()
            .map(|mut guard| std::mem::take(&mut *guard))
            .unwrap_or_default()
    }

    /// 若前端尚未拉取初始路径，先把二次启动转发来的路径暂存进 `initial_paths`，避免事件在监听注册前丢失。
    pub fn enqueue_or_ready(&self, paths: Vec<String>) -> Option<Vec<String>> {
        if self.frontend_ready.load(Ordering::SeqCst) {
            return Some(paths);
        }
        if let Ok(mut guard) = self.initial_paths.lock() {
            if self.frontend_ready.load(Ordering::SeqCst) {
                return Some(paths);
            }
            guard.extend(paths);
            None
        } else {
            Some(paths)
        }
    }

    pub fn mark_installed(&self) {
        self.installed_any.store(true, Ordering::Relaxed);
    }

    pub fn take_installed(&self) -> bool {
        self.installed_any.swap(false, Ordering::Relaxed)
    }
}

/// 独立安装程序的单实例互斥量守卫；释放时关闭句柄。
pub struct SingleInstanceGuard {
    handle: usize,
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        if self.handle != 0 {
            unsafe { CloseHandle(self.handle as *mut c_void) };
            self.handle = 0;
        }
    }
}

fn installer_hwnd_file() -> PathBuf {
    std::env::temp_dir().join("fontfox-installer.hwnd")
}

/// 记录主窗口 PID 与 HWND，供二次启动时安全前置已有实例。
pub fn record_installer_hwnd(hwnd: isize) {
    let _ = fs::write(
        installer_hwnd_file(),
        format!("{}:{}", std::process::id(), hwnd),
    );
}

/// 退出时清理 HWND 记录。
pub fn clear_installer_hwnd() {
    let _ = fs::remove_file(installer_hwnd_file());
}

fn focus_existing_installer() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowThreadProcessId, IsIconic, IsWindow, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };
    let Ok(text) = fs::read_to_string(installer_hwnd_file()) else {
        return;
    };
    let Some((pid_text, hwnd_text)) = text.trim().split_once(':') else {
        return;
    };
    let (Ok(expected_pid), Ok(raw)) = (pid_text.parse::<u32>(), hwnd_text.parse::<isize>()) else {
        return;
    };
    let hwnd = raw as *mut c_void;
    unsafe {
        if IsWindow(hwnd) == 0 {
            return;
        }
        let mut actual_pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut actual_pid);
        if actual_pid != expected_pid {
            return;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        }
        SetForegroundWindow(hwnd);
    }
}

fn installer_handoff_file() -> PathBuf {
    std::env::temp_dir().join("fontfox-installer-handoff.json")
}

/// 跨进程互斥锁，串行化独立安装程序交接文件的读写与删除。
struct HandoffLock(windows_sys::Win32::Foundation::HANDLE);

impl HandoffLock {
    fn acquire() -> Option<Self> {
        use windows_sys::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0};
        use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};

        let name: Vec<u16> = "Local\\FontFoxInstallerHandoffLock\0"
            .encode_utf16()
            .collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return None;
        }
        let status = unsafe { WaitForSingleObject(handle, 3_000) };
        if status == WAIT_OBJECT_0 || status == WAIT_ABANDONED {
            Some(Self(handle))
        } else {
            unsafe { CloseHandle(handle) };
            None
        }
    }
}

impl Drop for HandoffLock {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::ReleaseMutex;

        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

/// 判断路径是否为主程序生成的 `--paths-file` 临时 JSON 文件，防止误删任意外部路径。
fn is_managed_paths_file(path: &Path) -> bool {
    let Ok(temp_dir) = std::env::temp_dir().canonicalize() else {
        return false;
    };
    let Ok(canon) = path.canonicalize() else {
        return false;
    };
    if canon.parent() != Some(temp_dir.as_path()) {
        return false;
    }
    canon
        .file_name()
        .and_then(|n| n.to_str())
        .map(|name| name.starts_with("fontfox-drop-") && name.ends_with(".json"))
        .unwrap_or(false)
}

/// 解析命令行传入的待安装路径（支持 `--paths-file <json>` 与直接拖放到 exe 的位置参数）。
pub fn parse_cli_paths(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut iter = args.iter().skip(1);
    while let Some(arg) = iter.next() {
        if arg == PATHS_FILE_FLAG {
            if let Some(file_path) = iter.next() {
                let path = Path::new(file_path);
                if let Ok(raw) = fs::read_to_string(path) {
                    if let Ok(list) = serde_json::from_str::<Vec<String>>(&raw) {
                        for item in list {
                            if !item.trim().is_empty() {
                                out.push(item);
                            }
                        }
                    }
                }
                if is_managed_paths_file(path) {
                    let _ = fs::remove_file(path);
                }
            }
            continue;
        }
        if !arg.starts_with("--") && !arg.trim().is_empty() {
            out.push(arg.clone());
        }
    }
    out
}

fn write_handoff_paths(paths: &[String]) {
    let _lock = HandoffLock::acquire();
    let target = installer_handoff_file();
    let mut merged: Vec<String> = fs::read_to_string(&target)
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<String>>(&raw).ok())
        .unwrap_or_default();
    merged.extend(paths.iter().cloned());
    let tmp = std::env::temp_dir().join(format!(
        "fontfox-installer-handoff-{}.tmp",
        std::process::id()
    ));
    if let Ok(json) = serde_json::to_string(&merged) {
        if fs::write(&tmp, json).is_ok() {
            let _ = fs::rename(&tmp, &target).or_else(|_| {
                let res = fs::copy(&tmp, &target).map(|_| ());
                let _ = fs::remove_file(&tmp);
                res
            });
        }
    }
}

fn take_handoff_paths() -> Vec<String> {
    let _lock = HandoffLock::acquire();
    let target = installer_handoff_file();
    let Ok(raw) = fs::read_to_string(&target) else {
        return Vec::new();
    };
    let _ = fs::remove_file(&target);
    serde_json::from_str::<Vec<String>>(&raw).unwrap_or_default()
}

/// 独立安装程序二次启动时通知已有实例读取新路径的命名事件。
const INSTALLER_OPEN_PATHS_EVENT: &str = "Local\\FontFoxInstallerOpenPaths\0";

fn signal_open_paths() {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};

    let name: Vec<u16> = INSTALLER_OPEN_PATHS_EVENT.encode_utf16().collect();
    let handle = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr()) };
    if !handle.is_null() {
        unsafe {
            SetEvent(handle);
            CloseHandle(handle);
        }
    }
}

/// 独立安装程序监听外部传入路径事件，转发到前端直接开始扫描。
pub fn spawn_open_paths_watcher(app: tauri::AppHandle) {
    use tauri::{Emitter, Manager};
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};

    let deliver = |app: &tauri::AppHandle, paths: Vec<String>| {
        if paths.is_empty() {
            return;
        }
        if let Some(state) = app.try_state::<std::sync::Arc<InstallState>>() {
            if let Some(emit_paths) = state.enqueue_or_ready(paths) {
                let _ = app.emit("installer-open-paths", emit_paths);
            }
        } else {
            let _ = app.emit("installer-open-paths", paths);
        }
    };

    std::thread::spawn(move || {
        let name: Vec<u16> = INSTALLER_OPEN_PATHS_EVENT.encode_utf16().collect();
        let handle = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
        if handle.is_null() {
            return;
        }
        // 启动窗口期内若已有二次启动写入交接文件，立即取出并按前端就绪态入队或转发
        deliver(&app, take_handoff_paths());
        loop {
            let status = unsafe { WaitForSingleObject(handle, INFINITE) };
            if status != WAIT_OBJECT_0 {
                break;
            }
            deliver(&app, take_handoff_paths());
        }
        unsafe { CloseHandle(handle) };
    });
}

/// 尝试获取独立安装程序单实例锁；若已有实例在运行，转发路径并激活已有窗口后返回 `None`。
pub fn acquire_single_instance(forwarded_paths: &[String]) -> Option<SingleInstanceGuard> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;

    let name: Vec<u16> = "Local\\FontFoxInstallerSingleInstance\0"
        .encode_utf16()
        .collect();
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    if handle.is_null() {
        return Some(SingleInstanceGuard { handle: 0 });
    }
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { CloseHandle(handle) };
        if !forwarded_paths.is_empty() {
            write_handoff_paths(forwarded_paths);
            signal_open_paths();
        }
        focus_existing_installer();
        return None;
    }
    Some(SingleInstanceGuard {
        handle: handle as usize,
    })
}

/// 主程序与独立安装程序之间用于触发字体重扫的命名事件。
const INSTALL_DONE_EVENT: &str = "Local\\FontFoxInstallDone\0";

/// 主程序启动后台监听线程：安装程序每完成一批安装触发事件时立即向主窗口发送刷新通知。
pub fn spawn_install_done_watcher(app: tauri::AppHandle) {
    use tauri::Emitter;
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};

    std::thread::spawn(move || {
        let name: Vec<u16> = INSTALL_DONE_EVENT.encode_utf16().collect();
        let handle = unsafe { CreateEventW(std::ptr::null(), 0, 0, name.as_ptr()) };
        if handle.is_null() {
            return;
        }
        loop {
            let status = unsafe { WaitForSingleObject(handle, INFINITE) };
            if status != WAIT_OBJECT_0 {
                break;
            }
            let _ = app.emit("installer-finished", true);
        }
        unsafe { CloseHandle(handle) };
    });
}

/// 独立安装程序关闭「安装完成」弹窗时触发命名事件，通知正在运行的主程序刷新字体列表。
pub fn notify_install_done() {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};

    let name: Vec<u16> = INSTALL_DONE_EVENT.encode_utf16().collect();
    let handle = unsafe { OpenEventW(EVENT_MODIFY_STATE, 0, name.as_ptr()) };
    if !handle.is_null() {
        unsafe {
            SetEvent(handle);
            CloseHandle(handle);
        }
    }
}

/// 主程序唤起同目录 `fontfox-installer.exe`；携带路径时通过临时 JSON 文件传递。
pub fn launch_installer(_app: tauri::AppHandle, paths: Vec<String>) -> Result<(), String> {
    let current = std::env::current_exe()
        .map_err(|err| format!("Unable to locate main executable: {err}"))?;
    let dir = current
        .parent()
        .ok_or_else(|| "Unable to determine executable directory.".to_string())?;
    let installer = dir.join(INSTALLER_EXE_NAME);
    if !installer.is_file() {
        return Err(INSTALLER_NOT_FOUND.to_string());
    }

    let mut command = std::process::Command::new(&installer);
    command.arg("--from-fontfox");

    let mut temp_paths_file: Option<PathBuf> = None;
    if !paths.is_empty() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let file = std::env::temp_dir()
            .join(format!("fontfox-drop-{}-{stamp}.json", std::process::id()));
        let json = serde_json::to_string(&paths)
            .map_err(|err| format!("Failed to serialize dropped paths: {err}"))?;
        fs::write(&file, json)
            .map_err(|err| format!("Failed to write dropped paths file: {err}"))?;
        command.arg(PATHS_FILE_FLAG).arg(&file);
        temp_paths_file = Some(file);
    }

    if let Err(err) = command.spawn() {
        if let Some(file) = temp_paths_file {
            let _ = fs::remove_file(file);
        }
        return Err(format!("Failed to launch installer: {err}"));
    }
    Ok(())
}

struct ElevatedWorker {
    session_dir: PathBuf,
    process: usize,
    seq: u64,
}

impl ElevatedWorker {
    fn is_exited(&self) -> bool {
        use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
        use windows_sys::Win32::System::Threading::WaitForSingleObject;
        if self.process == 0 {
            return true;
        }
        unsafe { WaitForSingleObject(self.process as *mut c_void, 0) == WAIT_OBJECT_0 }
    }

    fn send(&mut self, command: &WorkerCommand) -> Result<WorkerResponse, String> {
        if self.is_exited() {
            return Err("Elevated installer process exited unexpectedly.".to_string());
        }
        self.seq += 1;
        let seq = self.seq;
        let cmd_tmp = self.session_dir.join(format!("cmd-{seq}.tmp"));
        let cmd_path = self.session_dir.join(format!("cmd-{seq}.json"));
        let res_path = self.session_dir.join(format!("res-{seq}.json"));

        let text = serde_json::to_string(command)
            .map_err(|err| format!("Failed to serialize install command: {err}"))?;
        fs::write(&cmd_tmp, text)
            .map_err(|err| format!("Failed to write install command: {err}"))?;
        fs::rename(&cmd_tmp, &cmd_path).map_err(|err| {
            let _ = fs::remove_file(&cmd_tmp);
            format!("Failed to dispatch install command: {err}")
        })?;

        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            if res_path.is_file() {
                let raw = fs::read_to_string(&res_path)
                    .map_err(|err| format!("Failed to read install response: {err}"))?;
                let _ = fs::remove_file(&res_path);
                return serde_json::from_str(&raw)
                    .map_err(|err| format!("Invalid install response: {err}"));
            }
            if self.is_exited() {
                return Err("Elevated installer process exited unexpectedly.".to_string());
            }
            if Instant::now() >= deadline {
                return Err("Timed out waiting for elevated installer.".to_string());
            }
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    fn shutdown(self) {
        drop(self);
    }
}

impl Drop for ElevatedWorker {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::WaitForSingleObject;

        let _ = fs::write(self.session_dir.join("quit"), b"1");
        if self.process != 0 {
            unsafe {
                WaitForSingleObject(self.process as *mut c_void, 2000);
                CloseHandle(self.process as *mut c_void);
            }
            self.process = 0;
        }
        let _ = fs::remove_dir_all(&self.session_dir);
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkerInit {
    parent_pid: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
enum WorkerCommand {
    Install {
        source: String,
        file_name: String,
        value_name: String,
        old_value_name: Option<String>,
        old_file_name: Option<String>,
        overwrite: bool,
    },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkerResponse {
    ok: bool,
    error: Option<String>,
}

fn is_supported_font_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| SUPPORTED_EXTS.iter().any(|k| ext.eq_ignore_ascii_case(k)))
        .unwrap_or(false)
}

fn is_raster_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("fon"))
        .unwrap_or(false)
}

/// 校验目标文件名是单段文件名、非 Windows 保留设备名且扩展名受支持，防止路径穿越。
fn validate_font_file_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty()
        || name.ends_with(' ')
        || name.ends_with('.')
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'))
    {
        return Err("Invalid font file name.".to_string());
    }
    let stem = name.split('.').next().unwrap_or("").trim();
    if is_reserved_windows_name(stem) {
        return Err("Invalid font file name.".to_string());
    }
    let path = Path::new(name);
    let mut comps = path.components();
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(_)), None) => {}
        _ => return Err("Invalid font file name.".to_string()),
    }
    if !is_supported_font_ext(path) {
        return Err("Unsupported font file extension.".to_string());
    }
    Ok(())
}

fn is_reserved_windows_name(stem: &str) -> bool {
    let upper = stem.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

/// 构造 Windows 字体注册表值名（带 `(TrueType)` / `(OpenType)` / `(All res)` 后缀）。
fn build_registry_value_name(path: &Path, meta: Option<&parse::FontMeta>, stem: &str) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    let (base, suffix) = if ext == "fon" {
        (stem.trim().to_string(), " (All res)")
    } else if matches!(ext.as_str(), "ttc" | "otc") {
        let base = meta
            .map(|m| {
                if m.families.len() > 1 {
                    m.families.join(" & ")
                } else if !m.full_name.trim().is_empty() {
                    m.full_name.trim().to_string()
                } else {
                    m.family.trim().to_string()
                }
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| stem.trim().to_string());
        (base, " (TrueType)")
    } else {
        let base = meta
            .map(|m| {
                if !m.full_name.trim().is_empty() {
                    m.full_name.trim().to_string()
                } else if !m.family.trim().is_empty() {
                    if !m.style.trim().is_empty() && !m.style.eq_ignore_ascii_case("regular") {
                        format!("{} {}", m.family.trim(), m.style.trim())
                    } else {
                        m.family.trim().to_string()
                    }
                } else {
                    String::new()
                }
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| stem.trim().to_string());
        let suffix = if ext == "otf"
            || meta
                .map(|m| m.format.eq_ignore_ascii_case("OpenType"))
                .unwrap_or(false)
        {
            " (OpenType)"
        } else {
            " (TrueType)"
        };
        (base, suffix)
    };

    let clean = registry::strip_type_suffix(&base);
    let final_base = if clean.is_empty() {
        stem.trim()
    } else {
        clean.as_str()
    };
    format!("{final_base}{suffix}")
}

/// 弹出原生多选文件对话框。
pub fn pick_files(labels: &InstallPickerLabels) -> Option<Vec<String>> {
    let picked = FileDialog::new()
        .set_title(&labels.files_title)
        .add_filter(&labels.font_files, SUPPORTED_EXTS)
        .add_filter(&labels.all_files, &["*"])
        .pick_files()?;
    let paths: Vec<String> = picked
        .into_iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect();
    if paths.is_empty() {
        None
    } else {
        Some(paths)
    }
}

/// 弹出原生单选文件夹对话框。
pub fn pick_folder(labels: &InstallPickerLabels) -> Option<String> {
    FileDialog::new()
        .set_title(&labels.folder_title)
        .pick_folder()
        .map(|p| p.to_string_lossy().to_string())
}

fn walk_folder_fonts(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > MAX_SCAN_DEPTH || out.len() >= MAX_SCAN_FILES {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= MAX_SCAN_FILES {
            break;
        }
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_symlink() {
            continue;
        }
        let path = entry.path();
        if ft.is_dir() {
            walk_folder_fonts(&path, depth + 1, out);
        } else if ft.is_file() && is_supported_font_ext(&path) {
            out.push(path);
        }
    }
}

fn parse_candidate(path: &Path) -> Option<InstallCandidate> {
    if !path.is_file() || !is_supported_font_ext(path) {
        return None;
    }
    let metadata = fs::metadata(path).ok()?;
    let size = metadata.len();
    if size == 0 {
        return None;
    }
    let file_name = path.file_name()?.to_string_lossy().to_string();
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| file_name.clone());

    let raster = is_raster_ext(path);
    let meta = if raster {
        Some(crate::raster::read_meta(path, 0).ok()?.0)
    } else {
        Some(parse::read_meta(path, &stem)?)
    };

    let value_name = build_registry_value_name(path, meta.as_ref(), &stem);
    let display_name = registry::strip_type_suffix(&value_name);
    let family = meta
        .as_ref()
        .map(|m| m.family.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| display_name.clone());
    let style = meta
        .as_ref()
        .map(|m| m.style.trim().to_string())
        .unwrap_or_default();
    let version = meta
        .as_ref()
        .map(|m| m.version.trim().to_string())
        .unwrap_or_default();
    let format = if raster {
        "Raster".to_string()
    } else {
        meta.as_ref()
            .map(|m| m.format.clone())
            .unwrap_or_else(|| "Unknown".to_string())
    };

    Some(InstallCandidate {
        path: path.to_string_lossy().to_string(),
        file_name,
        family,
        style,
        display_name,
        version,
        size,
        format,
        value_name,
    })
}

/// 扫描文件列表或文件夹并解析全部有效候选字体。
pub fn scan_sources(paths: Vec<String>, is_folder: bool) -> Vec<InstallCandidate> {
    let mut raw_files: Vec<PathBuf> = Vec::new();
    if is_folder {
        for raw in paths {
            let root = PathBuf::from(raw);
            if root.is_dir() {
                walk_folder_fonts(&root, 0, &mut raw_files);
            }
        }
    } else {
        for raw in paths {
            let p = PathBuf::from(raw);
            if p.is_file() && is_supported_font_ext(&p) {
                raw_files.push(p);
            }
        }
    }

    // 去重（按规范化小写路径）
    let mut seen = HashSet::new();
    let unique_files: Vec<PathBuf> = raw_files
        .into_iter()
        .filter(|p| {
            let key = p
                .canonicalize()
                .unwrap_or_else(|_| p.clone())
                .to_string_lossy()
                .to_lowercase();
            seen.insert(key)
        })
        .collect();

    let mut candidates: Vec<InstallCandidate> = unique_files
        .par_iter()
        .filter_map(|p| parse_candidate(p))
        .collect();

    candidates.sort_by(|a, b| {
        a.family
            .to_lowercase()
            .cmp(&b.family.to_lowercase())
            .then_with(|| a.style.to_lowercase().cmp(&b.style.to_lowercase()))
            .then_with(|| a.file_name.to_lowercase().cmp(&b.file_name.to_lowercase()))
    });
    candidates
}

/// 校验拖入路径（只接受多个文件或单个文件夹），并扫描解析候选字体。
pub fn scan_dropped_paths(paths: Vec<String>) -> Result<Vec<InstallCandidate>, String> {
    let mut dirs: Vec<String> = Vec::new();
    let mut files: Vec<String> = Vec::new();
    for raw in paths {
        let path = Path::new(&raw);
        if path.is_dir() {
            dirs.push(raw);
        } else if path.is_file() {
            files.push(raw);
        }
    }
    if dirs.len() > 1 || (!dirs.is_empty() && !files.is_empty()) {
        return Err(DROP_MIXED_OR_MULTI_FOLDER.to_string());
    }
    if dirs.len() == 1 {
        return Ok(scan_sources(dirs, true));
    }
    if !files.is_empty() {
        return Ok(scan_sources(files, false));
    }
    Ok(Vec::new())
}

fn target_dir_for(scope: Scope) -> PathBuf {
    match scope {
        Scope::User => registry::user_font_dir(),
        Scope::System => registry::system_font_dir(),
    }
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a
            .to_string_lossy()
            .replace('/', "\\")
            .eq_ignore_ascii_case(&b.to_string_lossy().replace('/', "\\")),
    }
}

fn add_font_resource(path: &Path) {
    use windows_sys::Win32::Graphics::Gdi::AddFontResourceW;
    let wide: Vec<u16> = path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        AddFontResourceW(wide.as_ptr());
    }
}

fn remove_font_resource(path: &Path) {
    use windows_sys::Win32::Graphics::Gdi::RemoveFontResourceW;
    let wide: Vec<u16> = path
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        RemoveFontResourceW(wide.as_ptr());
    }
}

#[derive(Debug, Clone)]
struct InactiveTarget {
    family: String,
    display_name: String,
    full_name: String,
    file_name: String,
}

struct ExistingMatch {
    info: DuplicateInfo,
    old_value_name: Option<String>,
    old_file_name: Option<String>,
    old_inactive_target: Option<InactiveTarget>,
    quarantine_cleanup: Vec<(String, PathBuf)>,
}

fn inspect_existing_file(path: &Path, fallback_name: &str) -> (DuplicateInfo, InactiveTarget) {
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let meta = if is_raster_ext(path) {
        crate::raster::read_meta(path, 0).ok().map(|(m, _)| m)
    } else {
        parse::read_meta(path, fallback_name)
    };
    let family = meta
        .as_ref()
        .map(|m| m.family.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback_name.to_string());
    let full_name = meta
        .as_ref()
        .map(|m| m.full_name.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback_name.to_string());
    let name = meta
        .as_ref()
        .map(|m| {
            if !m.family.trim().is_empty() && !m.style.trim().is_empty() {
                format!("{} {}", m.family.trim(), m.style.trim())
            } else if !m.full_name.trim().is_empty() {
                m.full_name.trim().to_string()
            } else {
                m.family.trim().to_string()
            }
        })
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| fallback_name.to_string());
    let version = meta
        .as_ref()
        .map(|m| m.version.trim().to_string())
        .unwrap_or_default();

    let info = DuplicateInfo {
        existing_name: name,
        existing_version: version,
        existing_size: size,
        existing_file_name: file_name.clone(),
        existing_disabled: false,
    };
    let target = InactiveTarget {
        family,
        display_name: fallback_name.to_string(),
        full_name,
        file_name,
    };
    (info, target)
}

fn matching_quarantine_records(candidate: &InstallCandidate) -> Vec<crate::mode::DisabledRecord> {
    let cand_stripped = registry::strip_type_suffix(&candidate.value_name);
    crate::mode::records()
        .into_iter()
        .filter(|record| {
            let rec_stripped = registry::strip_type_suffix(&record.value_name);
            let rec_file = Path::new(&record.source_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            record.value_name.eq_ignore_ascii_case(&candidate.value_name)
                || (!cand_stripped.is_empty() && rec_stripped.eq_ignore_ascii_case(&cand_stripped))
                || rec_file.eq_ignore_ascii_case(&candidate.file_name)
        })
        .collect()
}

/// 在目标作用域内检查是否存在重复字体（注册表、目标目录文件或用户隔离清单）。
fn find_existing(candidate: &InstallCandidate, scope: Scope) -> Option<ExistingMatch> {
    let target_dir = target_dir_for(scope);
    let target_path = target_dir.join(&candidate.file_name);
    let cand_stripped = registry::strip_type_suffix(&candidate.value_name);
    let inactive_set = crate::inactive::InactiveSet::load();

    // 1. 查注册表（只读，无需提权）
    if let Ok(values) = registry::read_font_values(scope) {
        for value in values {
            let resolved = registry::resolve_font_path(scope, &value.data);
            let existing_stripped = registry::strip_type_suffix(&value.name);
            let matched = value.name.eq_ignore_ascii_case(&candidate.value_name)
                || (!cand_stripped.is_empty()
                    && existing_stripped.eq_ignore_ascii_case(&cand_stripped))
                || resolved
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.eq_ignore_ascii_case(&candidate.file_name))
                    .unwrap_or(false);
            if !matched {
                continue;
            }
            if resolved.is_file() {
                let (mut info, target) = inspect_existing_file(&resolved, &existing_stripped);
                info.existing_disabled = inactive_set.contains_meta(
                    &target.family,
                    &target.display_name,
                    &target.full_name,
                    &target.file_name,
                );
                let old_file_name = resolved
                    .parent()
                    .filter(|p| paths_equal(p, &target_dir))
                    .and_then(|_| resolved.file_name())
                    .map(|n| n.to_string_lossy().to_string())
                    .filter(|n| !n.eq_ignore_ascii_case(&candidate.file_name));
                let quarantine_cleanup = if scope == Scope::User {
                    matching_quarantine_records(candidate)
                        .into_iter()
                        .filter_map(|record| {
                            let qpath = PathBuf::from(&record.quarantine_path);
                            if !qpath.is_file() || crate::mode::files_identical(&qpath, &resolved) {
                                Some((record.id, qpath))
                            } else {
                                None
                            }
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                return Some(ExistingMatch {
                    info,
                    old_value_name: Some(value.name),
                    old_file_name,
                    old_inactive_target: Some(target),
                    quarantine_cleanup,
                });
            }
        }
    }

    // 2. 查目标目录内未登记的同名文件
    if target_path.is_file() {
        let (mut info, target) = inspect_existing_file(&target_path, &candidate.display_name);
        let mut disabled = inactive_set.contains_meta(
            &target.family,
            &target.display_name,
            &target.full_name,
            &target.file_name,
        );
        let mut quarantine_cleanup = Vec::new();
        if scope == Scope::User {
            for record in matching_quarantine_records(candidate) {
                let qpath = PathBuf::from(&record.quarantine_path);
                if qpath.is_file() {
                    disabled = true;
                }
                quarantine_cleanup.push((record.id, qpath));
            }
        }
        info.existing_disabled = disabled;
        return Some(ExistingMatch {
            info,
            old_value_name: None,
            old_file_name: None,
            old_inactive_target: Some(target),
            quarantine_cleanup,
        });
    }

    // 3. 用户作用域查隔离清单（避免与已停用字体冲突）
    if scope == Scope::User {
        let matched = matching_quarantine_records(candidate);
        if let Some(first) = matched
            .iter()
            .find(|record| Path::new(&record.quarantine_path).is_file())
            .cloned()
        {
            let qpath = PathBuf::from(&first.quarantine_path);
            let (mut info, target) = inspect_existing_file(&qpath, &first.display_name);
            info.existing_disabled = true;
            let quarantine_cleanup = matched
                .into_iter()
                .map(|record| (record.id, PathBuf::from(record.quarantine_path)))
                .collect();
            return Some(ExistingMatch {
                info,
                old_value_name: Some(first.value_name),
                old_file_name: None,
                old_inactive_target: Some(target),
                quarantine_cleanup,
            });
        }
    }

    None
}

/// 覆盖或安装完成后清理对应隔离副本、失效隔离记录与 `Inactive Fonts` 条目，确保字体处于启用状态。
fn cleanup_disabled_state_after_install(
    target_path: &Path,
    quarantine_cleanup: &[(String, PathBuf)],
    dangling_ids: &[String],
    old_inactive: Option<&InactiveTarget>,
    candidate_inactive: &InactiveTarget,
) {
    let mut ids_to_drop: Vec<String> = Vec::with_capacity(quarantine_cleanup.len() + dangling_ids.len());
    for (qid, qpath) in quarantine_cleanup {
        if !paths_equal(qpath, target_path) && qpath.exists() && fs::remove_file(qpath).is_err() {
            crate::delete::enqueue_pending_file(qpath, &candidate_inactive.display_name);
        }
        ids_to_drop.push(qid.clone());
    }
    ids_to_drop.extend(dangling_ids.iter().cloned());
    if !ids_to_drop.is_empty() {
        let _ = crate::mode::drop_missing(&ids_to_drop);
    }

    let mut inactive_targets: Vec<(&str, &str, &str, &str)> = Vec::with_capacity(2);
    if let Some(old) = old_inactive {
        inactive_targets.push((
            &old.family,
            &old.display_name,
            &old.full_name,
            &old.file_name,
        ));
    }
    inactive_targets.push((
        &candidate_inactive.family,
        &candidate_inactive.display_name,
        &candidate_inactive.full_name,
        &candidate_inactive.file_name,
    ));
    let _ = crate::inactive::show_meta(&inactive_targets);
}

fn friendly_io_error(err: &std::io::Error) -> String {
    match err.raw_os_error() {
        Some(5) => format!("Access denied ({err})"),
        Some(32) | Some(33) | Some(1224) => format!("File is in use by another program ({err})"),
        Some(2) | Some(3) => format!("Font file does not exist ({err})"),
        Some(112) => format!("Not enough disk space ({err})"),
        _ => err.to_string(),
    }
}

/// 实际执行单文件复制与注册表写入（供普通用户模式、已提权系统模式及提权工作子进程共用）。
#[allow(clippy::too_many_arguments)]
fn apply_font_install(
    source: &Path,
    file_name: &str,
    value_name: &str,
    old_value_name: Option<&str>,
    old_file_name: Option<&str>,
    scope: Scope,
    overwrite: bool,
    register_gdi: bool,
) -> Result<PathBuf, String> {
    validate_font_file_name(file_name)?;
    if !source.is_file() {
        return Err(format!("Font file does not exist: {}", source.display()));
    }

    let target_dir = target_dir_for(scope);
    fs::create_dir_all(&target_dir)
        .map_err(|err| format!("Unable to create font directory: {}", friendly_io_error(&err)))?;
    let target_path = target_dir.join(file_name);
    let same_file = target_path.exists() && paths_equal(source, &target_path);
    let existed_before = target_path.exists();

    if !same_file {
        if existed_before && !overwrite {
            return Err("Target font file already exists.".to_string());
        }
        if scope == Scope::System && existed_before {
            let raster = target_path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("fon"))
                .unwrap_or(false);
            let existing_meta = if raster {
                None
            } else {
                parse::read_meta(&target_path, value_name)
            };
            let mut family_names: Vec<String> = Vec::new();
            if let Some(meta) = existing_meta.as_ref() {
                if !meta.family.is_empty() {
                    family_names.push(meta.family.clone());
                }
                for name in &meta.families {
                    if !name.is_empty() {
                        family_names.push(name.clone());
                    }
                }
            }
            let system_owned = crate::ownership::is_system_owned(&target_path);
            let protection = crate::system_fonts::evaluate(
                Scope::System,
                system_owned,
                file_name,
                &family_names,
                raster,
            );
            if protection.is_protected() {
                return Err(format!(
                    "Cannot overwrite protected system font “{}” ({}).",
                    file_name,
                    crate::system_fonts::describe(protection)
                ));
            }
        }
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let tmp = target_dir.join(format!(
            ".fontfox-install-{}-{stamp}.tmp",
            std::process::id()
        ));
        if let Err(err) = fs::copy(source, &tmp) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Unable to copy font file: {}", friendly_io_error(&err)));
        }
        if existed_before {
            remove_font_resource(&target_path);
            if let Ok(meta) = fs::metadata(&target_path) {
                let mut perms = meta.permissions();
                if perms.readonly() {
                    #[allow(clippy::permissions_set_readonly_false)]
                    perms.set_readonly(false);
                    let _ = fs::set_permissions(&target_path, perms);
                }
            }
            if let Err(err) = fs::rename(&tmp, &target_path) {
                let _ = fs::remove_file(&tmp);
                add_font_resource(&target_path);
                return Err(format!(
                    "Unable to overwrite font file: {}",
                    friendly_io_error(&err)
                ));
            }
        } else if let Err(err) = fs::rename(&tmp, &target_path) {
            let _ = fs::remove_file(&tmp);
            return Err(format!(
                "Unable to place font file: {}",
                friendly_io_error(&err)
            ));
        }
    }

    let reg_data = match scope {
        Scope::User => target_path.to_string_lossy().to_string(),
        Scope::System => file_name.to_string(),
    };
    if let Err(err) = registry::write_font_value(scope, value_name, &reg_data) {
        if !existed_before && !same_file {
            let _ = fs::remove_file(&target_path);
        }
        return Err(err);
    }

    // 先写入新注册表值再清理旧值，避免新值写入失败时丢失原注册项
    if let Some(old) = old_value_name {
        if !old.eq_ignore_ascii_case(value_name) {
            let _ = registry::delete_font_value(scope, old);
        }
    }

    if register_gdi {
        add_font_resource(&target_path);
    }

    // 覆盖同名注册项且新旧文件名不同时，若旧文件已不再被其他注册表项引用则顺手清理，避免孤儿文件
    if let Some(old_name) = old_file_name {
        if !old_name.eq_ignore_ascii_case(file_name) && validate_font_file_name(old_name).is_ok() {
            let old_path = target_dir.join(old_name);
            let still_referenced = registry::read_font_values(scope)
                .map(|values| {
                    values.iter().any(|v| {
                        let resolved = registry::resolve_font_path(scope, &v.data);
                        paths_equal(&resolved, &old_path)
                    })
                })
                .unwrap_or(true);
            if !still_referenced && old_path.is_file() {
                remove_font_resource(&old_path);
                let _ = fs::remove_file(&old_path);
            }
        }
    }

    Ok(target_path)
}

fn quote_arg(path: &Path) -> String {
    crate::elevation::quote_win_arg(&path.as_os_str().to_string_lossy())
}

fn spawn_elevated_worker() -> Result<ElevatedWorker, String> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::WaitForSingleObject;
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };

    const ERROR_CANCELLED: u32 = 1223;
    const SW_HIDE: i32 = 0;

    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let session_dir = std::env::temp_dir().join(format!(
        "fontfox-inst-{}-{stamp}",
        std::process::id()
    ));
    fs::create_dir_all(&session_dir)
        .map_err(|err| format!("Failed to prepare elevation session: {err}"))?;

    let init = WorkerInit {
        parent_pid: std::process::id(),
    };
    let init_text = serde_json::to_string(&init)
        .map_err(|err| format!("Failed to serialize elevation init: {err}"))?;
    if let Err(err) = fs::write(session_dir.join("init.json"), init_text) {
        let _ = fs::remove_dir_all(&session_dir);
        return Err(format!("Failed to write elevation init: {err}"));
    }

    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(err) => {
            let _ = fs::remove_dir_all(&session_dir);
            return Err(format!("Unable to locate executable path: {err}"));
        }
    };

    let parameters = format!("{ELEVATED_INSTALL_FLAG} {}", quote_arg(&session_dir));
    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = exe
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let params: Vec<u16> = parameters
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = SW_HIDE;

    let ok = unsafe { ShellExecuteExW(&mut info) };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        let _ = fs::remove_dir_all(&session_dir);
        return Err(if code == ERROR_CANCELLED {
            ELEVATION_CANCELLED.to_string()
        } else {
            format!("Unable to start elevated installer (error code {code}).")
        });
    }

    let process = info.hProcess as usize;
    let ready_path = session_dir.join("ready");
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if ready_path.is_file() {
            return Ok(ElevatedWorker {
                session_dir,
                process,
                seq: 0,
            });
        }
        if process != 0
            && unsafe { WaitForSingleObject(process as *mut c_void, 0) == WAIT_OBJECT_0 }
        {
            unsafe { CloseHandle(process as *mut c_void) };
            let _ = fs::remove_dir_all(&session_dir);
            return Err("Elevated installer exited before initialization completed.".to_string());
        }
        if Instant::now() >= deadline {
            let _ = fs::write(session_dir.join("quit"), b"1");
            if process != 0 {
                unsafe { CloseHandle(process as *mut c_void) };
            }
            let _ = fs::remove_dir_all(&session_dir);
            return Err("Timed out starting elevated installer.".to_string());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// 开始一次安装会话；若目标为系统字体且当前未提权，拉起单个提权工作子进程。
pub fn begin_session(state: &InstallState, as_system: bool) -> Result<(), String> {
    let mut guard = state
        .worker
        .lock()
        .map_err(|_| "Install session lock is unavailable.".to_string())?;
    if let Some(old) = guard.take() {
        old.shutdown();
    }
    if as_system && !registry::is_elevated() {
        let worker = spawn_elevated_worker()?;
        *guard = Some(worker);
    }
    Ok(())
}

/// 结束安装会话，关闭提权子进程并按需在后台广播 `WM_FONTCHANGE`。
pub fn end_session(state: &InstallState, installed_count: usize) {
    if let Ok(mut guard) = state.worker.lock() {
        if let Some(worker) = guard.take() {
            worker.shutdown();
        }
    }
    if installed_count > 0 {
        std::thread::spawn(crate::fontchange::broadcast);
    }
}

/// 安装单个字体候选条目；遇到重复或异常返回结构化状态以便前端暂停询问。
pub fn install_item(
    state: &InstallState,
    candidate: &InstallCandidate,
    as_system: bool,
    overwrite: bool,
) -> InstallItemResult {
    let scope = if as_system { Scope::System } else { Scope::User };
    if let Err(err) = validate_font_file_name(&candidate.file_name) {
        return InstallItemResult::Error { message: err };
    }
    let source = Path::new(&candidate.path);
    if !source.is_file() {
        return InstallItemResult::Error {
            message: format!("Font file does not exist or cannot be accessed: {}", candidate.file_name),
        };
    }

    // 释放本进程预览 mmap，避免覆盖已安装字体时自我占用
    crate::preview::clear_caches();

    let _state_guard = match crate::mode::lock_state() {
        Ok(guard) => guard,
        Err(err) => return InstallItemResult::Error { message: err },
    };

    let existing = find_existing(candidate, scope);
    if !overwrite {
        if let Some(hit) = existing {
            return InstallItemResult::Duplicate { info: hit.info };
        }
    }

    let old_value_name = existing.as_ref().and_then(|e| e.old_value_name.clone());
    let old_file_name = existing.as_ref().and_then(|e| e.old_file_name.clone());
    let old_inactive_target = existing.as_ref().and_then(|e| e.old_inactive_target.clone());
    let quarantine_cleanup = existing
        .as_ref()
        .map(|e| e.quarantine_cleanup.clone())
        .unwrap_or_default();
    let dangling_ids: Vec<String> = if existing.is_none() && scope == Scope::User {
        matching_quarantine_records(candidate)
            .into_iter()
            .filter(|record| !Path::new(&record.quarantine_path).is_file())
            .map(|record| record.id)
            .collect()
    } else {
        Vec::new()
    };
    let candidate_inactive = InactiveTarget {
        family: candidate.family.clone(),
        display_name: candidate.display_name.clone(),
        full_name: candidate.display_name.clone(),
        file_name: candidate.file_name.clone(),
    };

    if scope == Scope::System && !registry::is_elevated() {
        let mut guard = match state.worker.lock() {
            Ok(g) => g,
            Err(_) => {
                return InstallItemResult::Error {
                    message: "Install session lock is unavailable.".to_string(),
                }
            }
        };
        let Some(worker) = guard.as_mut() else {
            return InstallItemResult::Error {
                message: "Elevated installer session is not active.".to_string(),
            };
        };
        let command = WorkerCommand::Install {
            source: candidate.path.clone(),
            file_name: candidate.file_name.clone(),
            value_name: candidate.value_name.clone(),
            old_value_name,
            old_file_name,
            overwrite,
        };
        match worker.send(&command) {
            Ok(resp) if resp.ok => {
                let target_path = registry::system_font_dir().join(&candidate.file_name);
                add_font_resource(&target_path);
                cleanup_disabled_state_after_install(
                    &target_path,
                    &quarantine_cleanup,
                    &dangling_ids,
                    old_inactive_target.as_ref(),
                    &candidate_inactive,
                );
                state.mark_installed();
                InstallItemResult::Installed
            }
            Ok(resp) => InstallItemResult::Error {
                message: resp
                    .error
                    .unwrap_or_else(|| "Failed to install system font.".to_string()),
            },
            Err(err) => InstallItemResult::Error { message: err },
        }
    } else {
        match apply_font_install(
            source,
            &candidate.file_name,
            &candidate.value_name,
            old_value_name.as_deref(),
            old_file_name.as_deref(),
            scope,
            overwrite,
            true,
        ) {
            Ok(target_path) => {
                cleanup_disabled_state_after_install(
                    &target_path,
                    &quarantine_cleanup,
                    &dangling_ids,
                    old_inactive_target.as_ref(),
                    &candidate_inactive,
                );
                state.mark_installed();
                InstallItemResult::Installed
            }
            Err(err) => InstallItemResult::Error { message: err },
        }
    }
}

/// 提权安装工作子进程主循环：仅接受系统字体安装指令，父进程退出时自动终止。
pub fn run_elevated_worker(session_dir: &Path) -> i32 {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE,
    };

    let init_path = session_dir.join("init.json");
    let parent_pid = fs::read_to_string(&init_path)
        .ok()
        .and_then(|t| serde_json::from_str::<WorkerInit>(&t).ok())
        .map(|i| i.parent_pid)
        .unwrap_or(0);

    let parent_handle = if parent_pid != 0 {
        unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, parent_pid) }
    } else {
        std::ptr::null_mut()
    };
    if parent_pid == 0 || parent_handle.is_null() {
        let _ = fs::remove_dir_all(session_dir);
        return 1;
    }

    if fs::write(session_dir.join("ready"), b"1").is_err() {
        if !parent_handle.is_null() {
            unsafe { CloseHandle(parent_handle) };
        }
        return 1;
    }

    let quit_path = session_dir.join("quit");
    let mut seq = 1u64;
    loop {
        if quit_path.exists() || !session_dir.is_dir() {
            break;
        }
        let cmd_path = session_dir.join(format!("cmd-{seq}.json"));
        if cmd_path.is_file() {
            let response = match fs::read_to_string(&cmd_path)
                .ok()
                .and_then(|t| serde_json::from_str::<WorkerCommand>(&t).ok())
            {
                Some(WorkerCommand::Install {
                    source,
                    file_name,
                    value_name,
                    old_value_name,
                    old_file_name,
                    overwrite,
                }) => {
                    let outcome = apply_font_install(
                        Path::new(&source),
                        &file_name,
                        &value_name,
                        old_value_name.as_deref(),
                        old_file_name.as_deref(),
                        Scope::System,
                        overwrite,
                        false,
                    );
                    match outcome {
                        Ok(_) => WorkerResponse {
                            ok: true,
                            error: None,
                        },
                        Err(err) => WorkerResponse {
                            ok: false,
                            error: Some(err),
                        },
                    }
                }
                None => WorkerResponse {
                    ok: false,
                    error: Some("Invalid install command payload.".to_string()),
                },
            };
            let _ = fs::remove_file(&cmd_path);
            let res_tmp = session_dir.join(format!("res-{seq}.tmp"));
            let res_path = session_dir.join(format!("res-{seq}.json"));
            if let Ok(text) = serde_json::to_string(&response) {
                if fs::write(&res_tmp, text).is_ok() {
                    let _ = fs::rename(&res_tmp, &res_path);
                }
            }
            seq += 1;
            continue;
        }

        if !parent_handle.is_null() {
            let status = unsafe { WaitForSingleObject(parent_handle, 15) };
            if status == WAIT_OBJECT_0 {
                let _ = fs::remove_dir_all(session_dir);
                break;
            }
        } else {
            std::thread::sleep(Duration::from_millis(15));
        }
    }

    if !parent_handle.is_null() {
        unsafe { CloseHandle(parent_handle) };
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_single_segment_font_file_names() {
        assert!(validate_font_file_name("Roboto-Regular.ttf").is_ok());
        assert!(validate_font_file_name("Noto.OTF").is_ok());
        assert!(validate_font_file_name("..\\evil.ttf").is_err());
        assert!(validate_font_file_name("sub/font.ttf").is_err());
        assert!(validate_font_file_name("notes.txt").is_err());
        assert!(validate_font_file_name("").is_err());
    }

    #[test]
    fn builds_registry_value_names_without_double_suffix() {
        let meta = parse::FontMeta {
            family: "Inter".to_string(),
            style: "Bold".to_string(),
            full_name: "Inter Bold".to_string(),
            format: "TrueType".to_string(),
            ..Default::default()
        };
        assert_eq!(
            build_registry_value_name(Path::new("inter.ttf"), Some(&meta), "inter"),
            "Inter Bold (TrueType)"
        );

        let otf_meta = parse::FontMeta {
            family: "Source Han Sans".to_string(),
            style: "Regular".to_string(),
            full_name: "Source Han Sans (OpenType)".to_string(),
            format: "OpenType".to_string(),
            ..Default::default()
        };
        assert_eq!(
            build_registry_value_name(Path::new("shs.otf"), Some(&otf_meta), "shs"),
            "Source Han Sans (OpenType)"
        );

        let ttc_meta = parse::FontMeta {
            family: "Microsoft YaHei".to_string(),
            families: vec!["Microsoft YaHei".to_string(), "Microsoft YaHei UI".to_string()],
            format: "TrueType Collection".to_string(),
            ..Default::default()
        };
        assert_eq!(
            build_registry_value_name(Path::new("msyh.ttc"), Some(&ttc_meta), "msyh"),
            "Microsoft YaHei & Microsoft YaHei UI (TrueType)"
        );
    }

    #[test]
    fn serializes_install_item_result_tagged_camel_case() {
        let dup = InstallItemResult::Duplicate {
            info: DuplicateInfo {
                existing_name: "Demo Regular".to_string(),
                existing_version: "1.0".to_string(),
                existing_size: 2048,
                existing_file_name: "demo.ttf".to_string(),
                existing_disabled: true,
            },
        };
        let val = serde_json::to_value(&dup).expect("serialize duplicate");
        assert_eq!(val["status"], "duplicate");
        assert_eq!(val["existingName"], "Demo Regular");
        assert_eq!(val["existingVersion"], "1.0");
        assert_eq!(val["existingSize"], 2048);
        assert_eq!(val["existingFileName"], "demo.ttf");
        assert_eq!(val["existingDisabled"], true);
    }

    #[test]
    fn rejects_mixed_or_multiple_dropped_folders() {
        let base = std::env::temp_dir().join(format!(
            "fontfox-drop-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let dir_a = base.join("a");
        let dir_b = base.join("b");
        let file_a = base.join("demo.ttf");
        fs::create_dir_all(&dir_a).expect("create dir_a");
        fs::create_dir_all(&dir_b).expect("create dir_b");
        fs::write(&file_a, b"not-a-font").expect("write file_a");

        let multi_dir = scan_dropped_paths(vec![
            dir_a.to_string_lossy().to_string(),
            dir_b.to_string_lossy().to_string(),
        ]);
        assert_eq!(multi_dir.err().as_deref(), Some(DROP_MIXED_OR_MULTI_FOLDER));

        let mixed = scan_dropped_paths(vec![
            dir_a.to_string_lossy().to_string(),
            file_a.to_string_lossy().to_string(),
        ]);
        assert_eq!(mixed.err().as_deref(), Some(DROP_MIXED_OR_MULTI_FOLDER));

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn parses_cli_paths_from_file_and_bare_args() {
        let file = std::env::temp_dir().join(format!(
            "fontfox-drop-test-{}.json",
            std::process::id()
        ));
        fs::write(&file, r#"["C:\\Fonts\\a.ttf","C:\\Fonts\\b.otf"]"#).expect("write json");
        let args = vec![
            "fontfox-installer.exe".to_string(),
            "--from-fontfox".to_string(),
            PATHS_FILE_FLAG.to_string(),
            file.to_string_lossy().to_string(),
            "C:\\Fonts\\c.ttf".to_string(),
        ];
        let parsed = parse_cli_paths(&args);
        assert_eq!(
            parsed,
            vec![
                "C:\\Fonts\\a.ttf".to_string(),
                "C:\\Fonts\\b.otf".to_string(),
                "C:\\Fonts\\c.ttf".to_string(),
            ]
        );
        assert!(!file.exists());

        // 非托管的外部 JSON 文件仅读取不删除
        let external = std::env::temp_dir().join(format!(
            "user-other-file-{}.json",
            std::process::id()
        ));
        fs::write(&external, r#"["C:\\Fonts\\d.ttf"]"#).expect("write external");
        let parsed_ext = parse_cli_paths(&[
            "fontfox-installer.exe".to_string(),
            PATHS_FILE_FLAG.to_string(),
            external.to_string_lossy().to_string(),
        ]);
        assert_eq!(parsed_ext, vec!["C:\\Fonts\\d.ttf".to_string()]);
        assert!(external.exists());
        let _ = fs::remove_file(&external);
    }
}
