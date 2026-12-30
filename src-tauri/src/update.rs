// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 版本检查、Release 日志读取与拉起 FontFox Elevator 下载更新。

use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

const REPO: &str = "AomiRaku/font-fox";
const GITHUB_API: &str = "https://api.github.com";
const MIRROR1_PREFIX: &str = "https://v4.gh-proxy.org/";
const MIRROR2_PREFIX: &str = "https://gh-proxy.org/";
const MIRROR3_PREFIX: &str = "https://v6.gh-proxy.org/";
const DOWNLOAD_BASE: &str = "https://github.com/AomiRaku/font-fox/releases/download";
const RELEASE_NOT_FOUND: &str = "RELEASE_NOT_FOUND";
const ELEVATOR_WINDOW_CLASS: &str = "FontFoxElevatorWindow";
const ELEVATOR_MUTEX_DOWNLOAD: &str = "Local\\FontFoxElevatorDownload";
const ELEVATOR_MUTEX_INSTALL: &str = "Local\\FontFoxElevatorInstall";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub latest_version: String,
    pub notes: String,
}

#[derive(Deserialize)]
struct ReleaseResponse {
    tag_name: String,
    body: Option<String>,
}

/// 将内部三段 semver 转为对外版本号：去掉末尾的 `.0` 段落（如 `1200.0.0` → `1200`）。
pub(crate) fn display_version(version: &str) -> String {
    let mut parts = version.split('.');
    let major = parts.next().unwrap_or("0");
    let minor = parts.next().unwrap_or("0");
    let patch = parts.next().unwrap_or("0");
    if minor == "0" && patch == "0" {
        major.to_string()
    } else if patch == "0" {
        format!("{major}.{minor}")
    } else {
        version.to_string()
    }
}

fn current_version() -> String {
    display_version(env!("CARGO_PKG_VERSION"))
}

fn parse_version(value: &str) -> Option<Vec<u64>> {
    let text = value.trim().trim_start_matches(['v', 'V']);
    if text.is_empty() || !text.chars().all(|ch| ch.is_ascii_digit() || ch == '.') {
        return None;
    }
    let parts: Option<Vec<u64>> = text
        .split('.')
        .map(|part| part.parse::<u64>().ok())
        .collect();
    if parts.as_ref().map_or(true, Vec::is_empty) {
        return None;
    }
    Some(parts.unwrap())
}

fn is_newer(latest: &str, current: &str) -> bool {
    let (Some(mut latest), Some(mut current)) = (parse_version(latest), parse_version(current))
    else {
        return false;
    };
    while latest.len() < current.len() {
        latest.push(0);
    }
    while current.len() < latest.len() {
        current.push(0);
    }
    latest.cmp(&current) == Ordering::Greater
}

fn normalize_version(raw: &str) -> Result<String, String> {
    let text = raw.trim().trim_start_matches(['v', 'V']);
    if parse_version(text).is_none() {
        return Err(format!("Unable to parse version: {raw}"));
    }
    Ok(text.to_string())
}

fn mirror_prefix(source: &str) -> Option<&'static str> {
    match source {
        "mirror1" => Some(MIRROR1_PREFIX),
        "mirror2" => Some(MIRROR2_PREFIX),
        "mirror3" => Some(MIRROR3_PREFIX),
        _ => None,
    }
}

fn api_url(source: &str, tag: Option<&str>) -> String {
    let base = mirror_prefix(source)
        .map(|prefix| format!("{prefix}{GITHUB_API}"))
        .unwrap_or_else(|| GITHUB_API.to_string());
    match tag {
        Some(tag) => format!("{base}/repos/{REPO}/releases/tags/{tag}"),
        None => format!("{base}/repos/{REPO}/releases/latest"),
    }
}

fn download_url(source: &str, version: &str) -> String {
    let file = format!("FontFox_{version}_x64.exe");
    let url = format!("{DOWNLOAD_BASE}/v{version}/{file}");
    mirror_prefix(source)
        .map(|prefix| format!("{prefix}{url}"))
        .unwrap_or(url)
}

fn client() -> Result<reqwest::blocking::Client, String> {
    reqwest::blocking::Client::builder()
        .user_agent(format!("FontFox/{}", current_version()))
        .connect_timeout(Duration::from_secs(15))
        .build()
        .map_err(|err| format!("Failed to create HTTP client: {err}"))
}

fn fetch_release(source: &str, tag: Option<&str>) -> Result<ReleaseResponse, String> {
    let url = api_url(source, tag);
    let response = client()?
        .get(url)
        .timeout(Duration::from_secs(20))
        .header("Accept", "application/vnd.github+json")
        .send()
        .map_err(|err| format!("Failed to request update information: {err}"))?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(RELEASE_NOT_FOUND.to_string());
    }
    if !response.status().is_success() {
        return Err(format!("Update source returned HTTP {}", response.status()));
    }
    response
        .json::<ReleaseResponse>()
        .map_err(|err| format!("Failed to parse update information: {err}"))
}

fn check_update_sync(source: &str) -> Result<Option<UpdateInfo>, String> {
    let release = fetch_release(source, None)?;
    let latest = normalize_version(&release.tag_name)?;
    let current = current_version();
    if !is_newer(&latest, &current) {
        return Ok(None);
    }
    Ok(Some(UpdateInfo {
        latest_version: latest,
        notes: release.body.unwrap_or_default(),
    }))
}

#[tauri::command]
pub async fn check_update(source: String) -> Result<Option<UpdateInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || check_update_sync(&source))
        .await
        .map_err(|err| format!("Update check failed: {err}"))?
}

fn release_notes_sync(source: &str, version: &str) -> Result<String, String> {
    let prefixed = format!("v{version}");
    fetch_release(source, Some(&prefixed)).map(|release| release.body.unwrap_or_default())
}

#[tauri::command]
pub async fn release_notes(source: String, version: String) -> Result<String, String> {
    let version = normalize_version(&version)?;
    tauri::async_runtime::spawn_blocking(move || release_notes_sync(&source, &version))
        .await
        .map_err(|err| format!("Failed to read release notes: {err}"))?
}

fn is_elevator_running() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, FALSE};
    use windows_sys::Win32::Storage::FileSystem::SYNCHRONIZE;
    use windows_sys::Win32::System::Threading::OpenMutexW;

    for name in [ELEVATOR_MUTEX_DOWNLOAD, ELEVATOR_MUTEX_INSTALL] {
        let w: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let handle = unsafe { OpenMutexW(SYNCHRONIZE, FALSE, w.as_ptr()) };
        if !handle.is_null() {
            unsafe { CloseHandle(handle) };
            return true;
        }
    }
    false
}

fn focus_existing_elevator() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, ASFW_ANY,
        SW_RESTORE,
    };

    let cls: Vec<u16> = ELEVATOR_WINDOW_CLASS
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let hwnd = FindWindowW(cls.as_ptr(), std::ptr::null());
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

fn remove_update_dir_files() {
    let dir = update_dir();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// 删除上次更新遗留的安装包与暂存文件。启动时调用；若刚拉起主程序时更新器尚未退出，短暂等待后再清理。
pub fn cleanup_stale_updates() {
    if !is_elevator_running() {
        remove_update_dir_files();
        return;
    }
    std::thread::spawn(|| {
        for _ in 0..8 {
            std::thread::sleep(Duration::from_millis(250));
            if !is_elevator_running() {
                remove_update_dir_files();
                return;
            }
        }
    });
}

fn update_dir() -> PathBuf {
    crate::config::app_dir().join("update")
}

/// 去除 `canonicalize()` 产生的 `\\?\` verbatim 前缀，避免 Win32 拒绝启动。
fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    crate::elevator::strip_verbatim_prefix(path)
}

fn quote_arg(value: &str) -> String {
    format!("\"{}\"", value.replace('"', ""))
}

fn launch_elevator_download(source: &str, version: &str) -> Result<(), String> {
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SHELLEXECUTEINFOW};

    const SW_SHOWNORMAL: i32 = 1;

    if focus_existing_elevator() {
        return Ok(());
    }

    let version = normalize_version(version)?;
    let url = download_url(source, &version);

    let current_exe = std::env::current_exe()
        .map(|p| strip_verbatim_prefix(&p))
        .map_err(|err| format!("Unable to locate current executable: {err}"))?;
    let install_dir = current_exe
        .parent()
        .ok_or_else(|| "Unable to locate application directory".to_string())?
        .to_path_buf();
    let main_exe = install_dir.join("fontfox.exe");
    let elevator_exe = install_dir.join("fontfox-elevator.exe");
    if !elevator_exe.is_file() {
        return Err("ELEVATOR_NOT_FOUND".to_string());
    }

    let dir = update_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("Unable to create update directory: {err}"))?;

    let token = crate::elevator::generate_token();
    let short = &token[..8];
    let session_path = dir.join(format!("elevator-dl-{short}.session"));

    let cfg = crate::settings::load();
    let locale = crate::commands::system_locale();
    let lang_file =
        crate::elevator::resolve_lang_file(&install_dir.join("lang"), &cfg.language, &locale);

    let session = crate::elevator::ElevatorSession {
        mode: crate::elevator::ElevatorMode::Download,
        token: token.clone(),
        download_url: url,
        installer: PathBuf::new(),
        installer_sha256: String::new(),
        update_dir: strip_verbatim_prefix(&dir),
        version,
        parent_pid: std::process::id(),
        install_dir,
        main_exe,
        lang_file,
        created_at: crate::elevator::now_unix_secs(),
    };
    crate::elevator::write_session(&session_path, &session)?;

    let clean_exe = strip_verbatim_prefix(&elevator_exe);
    let clean_session = strip_verbatim_prefix(&session_path);
    let verb: Vec<u16> = "open\0".encode_utf16().collect();
    let file: Vec<u16> = clean_exe
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let params_str = format!(
        "--session {} --token {}",
        quote_arg(&clean_session.to_string_lossy()),
        token
    );
    let params: Vec<u16> = params_str
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = SW_SHOWNORMAL;

    let ok = unsafe { ShellExecuteExW(&mut info) };
    if ok == 0 {
        let code = unsafe { GetLastError() };
        let _ = std::fs::remove_file(&session_path);
        return Err(format!("Unable to start FontFox Elevator (error code {code})."));
    }
    Ok(())
}

#[tauri::command]
pub async fn start_update_download(source: String, version: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || launch_elevator_download(&source, &version))
        .await
        .map_err(|err| format!("Unable to start FontFox Elevator: {err}"))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_release_versions() {
        assert!(is_newer("1200", "1100.0"));
        assert!(is_newer("1201", "1200"));
        assert!(is_newer("1100.0", "1000.0"));
        assert!(is_newer("1000.1", "1000.0"));
        assert!(!is_newer("1200", "1200"));
        assert!(!is_newer("1200", "1200.0"));
        assert!(!is_newer("1000.0", "1000.0"));
        assert!(!is_newer("0999.9", "1000.0"));
    }

    #[test]
    fn strips_tag_prefix() {
        assert_eq!(normalize_version("v1200").as_deref(), Ok("1200"));
        assert_eq!(normalize_version("v1100.0").as_deref(), Ok("1100.0"));
        assert!(normalize_version("vnext").is_err());
    }

    #[test]
    fn builds_mirror_urls() {
        assert_eq!(
            download_url("mirror1", "1000.3"),
            "https://v4.gh-proxy.org/https://github.com/AomiRaku/font-fox/releases/download/v1000.3/FontFox_1000.3_x64.exe"
        );
        assert_eq!(
            download_url("mirror2", "1000.3"),
            "https://gh-proxy.org/https://github.com/AomiRaku/font-fox/releases/download/v1000.3/FontFox_1000.3_x64.exe"
        );
        assert_eq!(
            download_url("mirror3", "1000.3"),
            "https://v6.gh-proxy.org/https://github.com/AomiRaku/font-fox/releases/download/v1000.3/FontFox_1000.3_x64.exe"
        );
        assert_eq!(
            api_url("mirror1", None),
            "https://v4.gh-proxy.org/https://api.github.com/repos/AomiRaku/font-fox/releases/latest"
        );
        assert_eq!(
            api_url("mirror2", None),
            "https://gh-proxy.org/https://api.github.com/repos/AomiRaku/font-fox/releases/latest"
        );
        assert_eq!(
            api_url("mirror3", None),
            "https://v6.gh-proxy.org/https://api.github.com/repos/AomiRaku/font-fox/releases/latest"
        );
        assert_eq!(
            api_url("github", Some("v1000.3")),
            "https://api.github.com/repos/AomiRaku/font-fox/releases/tags/v1000.3"
        );
    }

    #[test]
    fn strips_windows_verbatim_prefix() {
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"\\?\C:\Users\Demo\app.exe")),
            PathBuf::from(r"C:\Users\Demo\app.exe")
        );
        assert_eq!(
            strip_verbatim_prefix(Path::new(r"\\?\UNC\server\share\app.exe")),
            PathBuf::from(r"\\server\share\app.exe")
        );
    }
}
