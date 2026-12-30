// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 应用数据目录与配置读写，数据位于 `%USERPROFILE%\.FontFox\`。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

use crate::model::Settings;

static SAVE_LOCK: Mutex<()> = Mutex::new(());
static TMP_SEQ: AtomicU64 = AtomicU64::new(0);
static SUPPRESS_CONFIG_SAVE: AtomicBool = AtomicBool::new(false);

/// 跨进程命名互斥锁，串行化 `fontfox.exe`、`fontfox-viewer.exe` 与 `fontfox-installer.exe` 对 `config.ini` 的读改写。
struct CrossProcessLock(windows_sys::Win32::Foundation::HANDLE);

impl CrossProcessLock {
    fn acquire() -> Option<Self> {
        use windows_sys::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0};
        use windows_sys::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};

        let name: Vec<u16> = "Local\\FontFoxConfigLock\0".encode_utf16().collect();
        let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
        if handle.is_null() {
            return None;
        }
        let status = unsafe { WaitForSingleObject(handle, 5_000) };
        if status == WAIT_OBJECT_0 || status == WAIT_ABANDONED {
            Some(Self(handle))
        } else {
            unsafe { CloseHandle(handle) };
            None
        }
    }
}

impl Drop for CrossProcessLock {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::ReleaseMutex;

        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

/// 单个可缩放窗口的记忆尺寸（逻辑像素）与最大化状态。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowBounds {
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}

impl WindowBounds {
    pub fn has_size(self) -> bool {
        self.width >= 320 && self.height >= 240
    }
}

/// 主窗口与字体查看器的记忆尺寸集合。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WindowState {
    pub main: WindowBounds,
    pub viewer: WindowBounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    Main,
    Viewer,
}

/// 当前进程是否已因重置数据而抑制配置与库文件写入。
pub fn is_config_save_suppressed() -> bool {
    SUPPRESS_CONFIG_SAVE.load(Ordering::SeqCst)
}

/// 在持有进程内与跨进程配置锁的前提下抑制后续写入并删除 `%USERPROFILE%\.FontFox\`；
/// 若删除失败则恢复允许写入，避免进程剩余生命周期内无法保存设置。
pub fn reset_app_dir() -> Result<(), String> {
    let _guard = SAVE_LOCK
        .lock()
        .map_err(|_| "config save lock poisoned".to_string())?;
    let _xproc = CrossProcessLock::acquire();
    SUPPRESS_CONFIG_SAVE.store(true, Ordering::SeqCst);
    let dir = app_dir();
    if dir.exists() {
        if let Err(err) = std::fs::remove_dir_all(&dir) {
            SUPPRESS_CONFIG_SAVE.store(false, Ordering::SeqCst);
            return Err(format!("Failed to delete config directory: {err}"));
        }
    }
    Ok(())
}

/// 配置目录名。
pub const DIR_NAME: &str = ".FontFox";
const CONFIG_FILE: &str = "config.ini";

/// `%USERPROFILE%\.FontFox`
pub fn app_dir() -> PathBuf {
    let profile = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .unwrap_or_else(|| std::ffi::OsString::from(r"C:\"));
    PathBuf::from(profile).join(DIR_NAME)
}

/// `%USERPROFILE%\.FontFox\config.ini`
pub fn config_file() -> PathBuf {
    app_dir().join(CONFIG_FILE)
}

/// 确保配置目录存在。
pub fn ensure_dir() -> std::io::Result<PathBuf> {
    let dir = app_dir();
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// 极简 INI 读取：忽略 `[section]`、注释与空行，取 `key=value`。
fn parse_ini(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty()
            || line.starts_with('[')
            || line.starts_with('#')
            || line.starts_with(';')
        {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() {
            continue;
        }
        out.push((key.to_string(), value.trim().to_string()));
    }
    out
}

fn entry<'a>(entries: &'a [(String, String)], key: &str) -> Option<&'a str> {
    entries
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.as_str())
}

fn parse_settings(entries: &[(String, String)]) -> Settings {
    let mut settings = Settings::default();

    if let Some(v) = entry(entries, "ViewMode") {
        settings.view_mode = v.to_string();
    }
    if let Some(v) = entry(entries, "Theme") {
        settings.theme = v.to_string();
    }
    if let Some(v) = entry(entries, "ViewerFollowTheme") {
        settings.viewer_follow_theme = v.eq_ignore_ascii_case("true");
    }
    if let Some(v) = entry(entries, "ViewerTheme") {
        settings.viewer_theme = v.to_string();
    } else {
        settings.viewer_theme = settings.theme.clone();
    }
    if let Some(v) = entry(entries, "ViewerSidebarOpen") {
        settings.viewer_sidebar_open = v.eq_ignore_ascii_case("true");
    }
    if let Some(v) = entry(entries, "Language") {
        settings.language = v.to_string();
    }
    if let Some(v) = entry(entries, "ShowRasterFonts") {
        settings.show_raster_fonts = v.eq_ignore_ascii_case("true");
    }
    if let Some(v) = entry(entries, "DisableFontThumbnails") {
        settings.disable_font_thumbnails = v.eq_ignore_ascii_case("true");
    }
    if let Some(v) = entry(entries, "AutoCheckUpdates") {
        settings.auto_check_updates = v.eq_ignore_ascii_case("true");
    }
    if let Some(v) = entry(entries, "UpdateSource") {
        settings.update_source = v.to_string();
    }
    if let Some(v) = entry(entries, "UpdateDismissedDate") {
        settings.update_dismissed_date = v.to_string();
    }
    // 预览文字只存在于本次会话，启动时为空。
    settings.preview_text = String::new();
    if let Some(v) = entry(entries, "DetailOpen") {
        settings.detail_open = v.eq_ignore_ascii_case("true");
    }
    if let Some(v) = entry(entries, "AutoDetail") {
        settings.auto_detail = v.eq_ignore_ascii_case("true");
    }
    if let Some(v) = entry(entries, "DblClickShowDetail") {
        settings.dbl_click_show_detail = v.eq_ignore_ascii_case("true");
    }
    if let Some(v) = entry(entries, "DropAction") {
        settings.drop_action = v.to_string();
    }
    if let Some(v) = entry(entries, "DevTools") {
        settings.dev_tools = v.eq_ignore_ascii_case("true");
    }
    if let Some(v) = entry(entries, "RowHover") {
        settings.row_hover = v.eq_ignore_ascii_case("true");
    }
    if let Some(v) = entry(entries, "RowStripes") {
        settings.row_stripes = v.eq_ignore_ascii_case("true");
    }
    if let Some(v) = entry(entries, "MicaMode") {
        settings.mica_mode = v.to_string();
    } else if let Some(v) = entry(entries, "SidebarMica") {
        settings.mica_mode = if v.eq_ignore_ascii_case("true") {
            "sidebar"
        } else {
            "off"
        }
        .to_string();
    }
    if let Some(v) = entry(entries, "DisableMode") {
        settings.disable_mode = v.to_string();
    }
    if let Some(v) = entry(entries, "DisableModeNext") {
        settings.disable_mode_next = v.to_string();
    }
    if let Some(v) = entry(entries, "OnboardingDone") {
        settings.onboarding_done = v.eq_ignore_ascii_case("true");
    }
    settings
}

/// 在已持有配置锁的前提下读取并解析 `config.ini`；仅文件不存在时返回空项，避免短时 I/O 失败覆盖现有配置。
fn read_entries_checked(path: &Path) -> Result<Vec<(String, String)>, String> {
    for attempt in 0..5u32 {
        match std::fs::read_to_string(path) {
            Ok(text) => return Ok(parse_ini(&text)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err)
                if matches!(err.raw_os_error(), Some(5) | Some(32) | Some(33))
                    && attempt + 1 < 5 =>
            {
                std::thread::sleep(std::time::Duration::from_millis(20 * u64::from(attempt + 1)));
            }
            Err(err) => return Err(format!("Unable to read config: {err}")),
        }
    }
    Err("Unable to read config: sharing conflict".to_string())
}

pub fn load() -> Settings {
    let Ok(entries) = read_entries_checked(&config_file()) else {
        return Settings::default();
    };
    parse_settings(&entries)
}

fn parse_u32(entries: &[(String, String)], key: &str) -> u32 {
    entry(entries, key)
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(0)
}

fn parse_window_state(entries: &[(String, String)]) -> WindowState {
    WindowState {
        main: WindowBounds {
            width: parse_u32(entries, "MainWindowWidth"),
            height: parse_u32(entries, "MainWindowHeight"),
            maximized: entry(entries, "MainWindowMaximized")
                .map(|v| v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
        },
        viewer: WindowBounds {
            width: parse_u32(entries, "ViewerWindowWidth"),
            height: parse_u32(entries, "ViewerWindowHeight"),
            maximized: entry(entries, "ViewerWindowMaximized")
                .map(|v| v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
        },
    }
}

pub fn load_window_state() -> WindowState {
    let Ok(entries) = read_entries_checked(&config_file()) else {
        return WindowState::default();
    };
    parse_window_state(&entries)
}

/// 单行化：INI 是逐行解析的，预览文字里的换行会破坏文件结构。
fn one_line(value: &str) -> String {
    value.replace(['\r', '\n'], " ")
}

fn format_config(settings: &Settings, window: &WindowState, viewer_launch_count: u32) -> String {
    format!(
        "; FontFox 配置\r\n\
         ; 卸载或迁移时直接删除本目录即可\r\n\
         \r\n\
         [general]\r\n\
         ViewMode={}\r\n\
         Theme={}\r\n\
         ViewerFollowTheme={}\r\n\
         ViewerTheme={}\r\n\
         ViewerSidebarOpen={}\r\n\
         Language={}\r\n\
         ShowRasterFonts={}\r\n\
         DisableFontThumbnails={}\r\n\
         DetailOpen={}\r\n\
         AutoDetail={}\r\n\
         DblClickShowDetail={}\r\n\
         DropAction={}\r\n\
         DevTools={}\r\n\
         RowHover={}\r\n\
         RowStripes={}\r\n\
         MicaMode={}\r\n\
         DisableMode={}\r\n\
         DisableModeNext={}\r\n\
         AutoCheckUpdates={}\r\n\
         UpdateSource={}\r\n\
         UpdateDismissedDate={}\r\n\
         OnboardingDone={}\r\n\
         ViewerLaunchCount={}\r\n\
         \r\n\
         [window]\r\n\
         MainWindowWidth={}\r\n\
         MainWindowHeight={}\r\n\
         MainWindowMaximized={}\r\n\
         ViewerWindowWidth={}\r\n\
         ViewerWindowHeight={}\r\n\
         ViewerWindowMaximized={}\r\n",
        one_line(&settings.view_mode),
        one_line(&settings.theme),
        settings.viewer_follow_theme,
        one_line(&settings.viewer_theme),
        settings.viewer_sidebar_open,
        one_line(&settings.language),
        settings.show_raster_fonts,
        settings.disable_font_thumbnails,
        settings.detail_open,
        settings.auto_detail,
        settings.dbl_click_show_detail,
        one_line(&settings.drop_action),
        settings.dev_tools,
        settings.row_hover,
        settings.row_stripes,
        one_line(&settings.mica_mode),
        one_line(&settings.disable_mode),
        one_line(&settings.disable_mode_next),
        settings.auto_check_updates,
        one_line(&settings.update_source),
        one_line(&settings.update_dismissed_date),
        settings.onboarding_done,
        viewer_launch_count,
        window.main.width,
        window.main.height,
        window.main.maximized,
        window.viewer.width,
        window.viewer.height,
        window.viewer.maximized,
    )
}

pub fn save(settings: &Settings) -> Result<(), String> {
    if SUPPRESS_CONFIG_SAVE.load(Ordering::SeqCst) {
        return Ok(());
    }
    let _guard = SAVE_LOCK
        .lock()
        .map_err(|_| "config save lock poisoned".to_string())?;
    let _xproc = CrossProcessLock::acquire()
        .ok_or_else(|| "Unable to acquire config lock".to_string())?;
    if SUPPRESS_CONFIG_SAVE.load(Ordering::SeqCst) {
        return Ok(());
    }
    let dir = ensure_dir().map_err(|e| format!("Unable to create config directory: {}", e))?;
    let path = dir.join(CONFIG_FILE);
    let entries = read_entries_checked(&path)?;
    let window = parse_window_state(&entries);
    let viewer_launch_count = parse_u32(&entries, "ViewerLaunchCount");
    let text = format_config(settings, &window, viewer_launch_count);
    write_atomic_unlocked(&path, &text).map_err(|e| format!("Unable to write config: {}", e))
}

/// 在进程内与跨进程配置锁保护下执行读-改-写，避免多窗口并发修改相互覆盖。
pub fn update_settings<F>(mutate: F) -> Result<(), String>
where
    F: FnOnce(&mut Settings),
{
    if SUPPRESS_CONFIG_SAVE.load(Ordering::SeqCst) {
        return Ok(());
    }
    let _guard = SAVE_LOCK
        .lock()
        .map_err(|_| "config save lock poisoned".to_string())?;
    let _xproc = CrossProcessLock::acquire()
        .ok_or_else(|| "Unable to acquire config lock".to_string())?;
    if SUPPRESS_CONFIG_SAVE.load(Ordering::SeqCst) {
        return Ok(());
    }
    let dir = ensure_dir().map_err(|e| format!("Unable to create config directory: {}", e))?;
    let path = dir.join(CONFIG_FILE);
    let entries = read_entries_checked(&path)?;
    let mut settings = parse_settings(&entries);
    mutate(&mut settings);
    let window = parse_window_state(&entries);
    let viewer_launch_count = parse_u32(&entries, "ViewerLaunchCount");
    let text = format_config(&settings, &window, viewer_launch_count);
    write_atomic_unlocked(&path, &text).map_err(|e| format!("Unable to write config: {}", e))
}

/// 仅更新 `[window]` 段落中对应窗口的记忆尺寸与最大化状态，保留现有 `[general]` 设置与启动计数。
pub fn save_window_bounds(kind: WindowKind, bounds: WindowBounds) -> Result<(), String> {
    if SUPPRESS_CONFIG_SAVE.load(Ordering::SeqCst) {
        return Ok(());
    }
    let _guard = SAVE_LOCK
        .lock()
        .map_err(|_| "config save lock poisoned".to_string())?;
    let _xproc = CrossProcessLock::acquire()
        .ok_or_else(|| "Unable to acquire config lock".to_string())?;
    if SUPPRESS_CONFIG_SAVE.load(Ordering::SeqCst) {
        return Ok(());
    }
    let dir = ensure_dir().map_err(|e| format!("Unable to create config directory: {}", e))?;
    let path = dir.join(CONFIG_FILE);
    let entries = read_entries_checked(&path)?;
    let settings = parse_settings(&entries);
    let mut window = parse_window_state(&entries);
    let viewer_launch_count = parse_u32(&entries, "ViewerLaunchCount");
    match kind {
        WindowKind::Main => window.main = bounds,
        WindowKind::Viewer => window.viewer = bounds,
    }
    let text = format_config(&settings, &window, viewer_launch_count);
    write_atomic_unlocked(&path, &text).map_err(|e| format!("Unable to write config: {}", e))
}

/// 原子递增字体查看器启动次数并写回 `config.ini`，返回递增后的计数。
pub fn increment_viewer_launch_count() -> Result<u32, String> {
    if SUPPRESS_CONFIG_SAVE.load(Ordering::SeqCst) {
        return Ok(0);
    }
    let _guard = SAVE_LOCK
        .lock()
        .map_err(|_| "config save lock poisoned".to_string())?;
    let _xproc = CrossProcessLock::acquire()
        .ok_or_else(|| "Unable to acquire config lock".to_string())?;
    if SUPPRESS_CONFIG_SAVE.load(Ordering::SeqCst) {
        return Ok(0);
    }
    let dir = ensure_dir().map_err(|e| format!("Unable to create config directory: {}", e))?;
    let path = dir.join(CONFIG_FILE);
    let entries = read_entries_checked(&path)?;
    let settings = parse_settings(&entries);
    let window = parse_window_state(&entries);
    let current = parse_u32(&entries, "ViewerLaunchCount");
    let next = current.saturating_add(1);
    let text = format_config(&settings, &window, next);
    write_atomic_unlocked(&path, &text).map_err(|e| format!("Unable to write config: {}", e))?;
    Ok(next)
}

/// 将字体查看器启动次数清零并写回 `config.ini`。
pub fn reset_viewer_launch_count() -> Result<(), String> {
    if SUPPRESS_CONFIG_SAVE.load(Ordering::SeqCst) {
        return Ok(());
    }
    let _guard = SAVE_LOCK
        .lock()
        .map_err(|_| "config save lock poisoned".to_string())?;
    let _xproc = CrossProcessLock::acquire()
        .ok_or_else(|| "Unable to acquire config lock".to_string())?;
    if SUPPRESS_CONFIG_SAVE.load(Ordering::SeqCst) {
        return Ok(());
    }
    let dir = ensure_dir().map_err(|e| format!("Unable to create config directory: {}", e))?;
    let path = dir.join(CONFIG_FILE);
    let entries = read_entries_checked(&path)?;
    let settings = parse_settings(&entries);
    let window = parse_window_state(&entries);
    let text = format_config(&settings, &window, 0);
    write_atomic_unlocked(&path, &text).map_err(|e| format!("Unable to write config: {}", e))
}

/// 先写唯一临时文件再替换，调用方已持有进程内与跨进程锁；遇到短时共享冲突时重试，避免轮询读取干扰写回。
fn write_atomic_unlocked(path: &Path, text: &str) -> std::io::Result<()> {
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!("config.{}.{seq}.ini.tmp", std::process::id()));
    if let Err(err) = std::fs::write(&tmp, text.as_bytes()) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err);
    }
    for attempt in 0..6u32 {
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(err)
                if matches!(err.raw_os_error(), Some(5) | Some(32) | Some(33))
                    && attempt + 1 < 6 =>
            {
                std::thread::sleep(std::time::Duration::from_millis(20 * u64::from(attempt + 1)));
            }
            Err(err) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(err);
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err(std::io::Error::other("unable to replace config.ini"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ini_lines() {
        let entries = parse_ini(
            "; comment\r\n[general]\r\nViewMode=preview\r\nTheme = dark\r\nEmpty=\r\nNoEquals\r\n",
        );
        assert_eq!(entry(&entries, "ViewMode"), Some("preview"));
        assert_eq!(entry(&entries, "theme"), Some("dark"));
        assert_eq!(entry(&entries, "Empty"), Some(""));
        assert_eq!(entry(&entries, "NoEquals"), None);
    }

    #[test]
    fn config_path_is_under_user_profile() {
        let dir = app_dir();
        assert!(dir.ends_with(DIR_NAME));
        assert!(config_file().ends_with(CONFIG_FILE));
    }

    #[test]
    fn parses_window_bounds_from_ini() {
        let entries = parse_ini(
            "[general]\r\nTheme=dark\r\n[window]\r\nMainWindowWidth=1440\r\nMainWindowHeight=900\r\nMainWindowMaximized=true\r\nViewerWindowWidth=1100\r\nViewerWindowHeight=720\r\nViewerWindowMaximized=false\r\n",
        );
        let state = parse_window_state(&entries);
        assert_eq!(
            state.main,
            WindowBounds {
                width: 1440,
                height: 900,
                maximized: true,
            }
        );
        assert_eq!(
            state.viewer,
            WindowBounds {
                width: 1100,
                height: 720,
                maximized: false,
            }
        );
    }

    #[test]
    fn formats_and_parses_viewer_launch_count() {
        let text = format_config(&Settings::default(), &WindowState::default(), 3);
        let entries = parse_ini(&text);
        assert_eq!(parse_u32(&entries, "ViewerLaunchCount"), 3);
    }
}
