// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 字体安装：原生文件/文件夹选择、候选字体扫描、重复检测、用户/系统字体安装与单次 UAC 提权工作进程。

use std::collections::HashSet;
use std::ffi::c_void;
use std::fs;
use std::path::{Component, Path, PathBuf};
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
/// UAC 取消的统一错误码，供前端区分取消与异常。
pub const ELEVATION_CANCELLED: &str = "ELEVATION_CANCELLED";

const SUPPORTED_EXTS: &[&str] = &["ttf", "otf", "ttc", "otc", "fon", "fnt"];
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

/// 进程级安装会话状态（持有可选的系统作用域提权工作进程）。
#[derive(Default)]
pub struct InstallState {
    worker: Mutex<Option<ElevatedWorker>>,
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
        overwrite: bool,
    },
    Quit,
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
        .map(|ext| ext.eq_ignore_ascii_case("fon") || ext.eq_ignore_ascii_case("fnt"))
        .unwrap_or(false)
}

/// 校验目标文件名是单段文件名且扩展名受支持，防止路径穿越。
fn validate_font_file_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() || name.contains('/') || name.contains('\\') || name.contains(':') {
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

/// 构造 Windows 字体注册表值名（带 `(TrueType)` / `(OpenType)` / `(All res)` 后缀）。
fn build_registry_value_name(path: &Path, meta: Option<&parse::FontMeta>, stem: &str) -> String {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    let (base, suffix) = if matches!(ext.as_str(), "fon" | "fnt") {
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
        None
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

struct ExistingMatch {
    info: DuplicateInfo,
    old_value_name: Option<String>,
    quarantine_id: Option<String>,
    quarantine_path: Option<PathBuf>,
}

fn inspect_existing_file(path: &Path, fallback_name: &str) -> DuplicateInfo {
    let size = fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let meta = if !is_raster_ext(path) {
        parse::read_meta(path, fallback_name)
    } else {
        None
    };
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

    DuplicateInfo {
        existing_name: name,
        existing_version: version,
        existing_size: size,
        existing_file_name: file_name,
    }
}

/// 在目标作用域内检查是否存在重复字体（注册表、目标目录文件或用户隔离清单）。
fn find_existing(candidate: &InstallCandidate, scope: Scope) -> Option<ExistingMatch> {
    let target_dir = target_dir_for(scope);
    let target_path = target_dir.join(&candidate.file_name);
    let cand_stripped = registry::strip_type_suffix(&candidate.value_name);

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
                let info = inspect_existing_file(&resolved, &existing_stripped);
                return Some(ExistingMatch {
                    info,
                    old_value_name: Some(value.name),
                    quarantine_id: None,
                    quarantine_path: None,
                });
            }
        }
    }

    // 2. 查目标目录内未登记的同名文件
    if target_path.is_file() {
        let info = inspect_existing_file(&target_path, &candidate.display_name);
        return Some(ExistingMatch {
            info,
            old_value_name: None,
            quarantine_id: None,
            quarantine_path: None,
        });
    }

    // 3. 用户作用域查隔离清单（避免与已停用字体冲突）
    if scope == Scope::User {
        for record in crate::mode::records() {
            let rec_stripped = registry::strip_type_suffix(&record.value_name);
            let rec_file = Path::new(&record.source_path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            let matched = record.value_name.eq_ignore_ascii_case(&candidate.value_name)
                || (!cand_stripped.is_empty() && rec_stripped.eq_ignore_ascii_case(&cand_stripped))
                || rec_file.eq_ignore_ascii_case(&candidate.file_name);
            if !matched {
                continue;
            }
            let qpath = PathBuf::from(&record.quarantine_path);
            if qpath.is_file() {
                let info = inspect_existing_file(&qpath, &record.display_name);
                return Some(ExistingMatch {
                    info,
                    old_value_name: Some(record.value_name),
                    quarantine_id: Some(record.id),
                    quarantine_path: Some(qpath),
                });
            }
        }
    }

    None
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
fn apply_font_install(
    source: &Path,
    file_name: &str,
    value_name: &str,
    old_value_name: Option<&str>,
    scope: Scope,
    overwrite: bool,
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
        if existed_before {
            if !overwrite {
                return Err("Target font file already exists.".to_string());
            }
            remove_font_resource(&target_path);
            if let Ok(meta) = fs::metadata(&target_path) {
                let mut perms = meta.permissions();
                if perms.readonly() {
                    #[allow(clippy::permissions_set_readonly_false)]
                    perms.set_readonly(false);
                    let _ = fs::set_permissions(&target_path, perms);
                }
            }
            if let Err(err) = fs::copy(source, &target_path) {
                add_font_resource(&target_path);
                return Err(format!("Unable to overwrite font file: {}", friendly_io_error(&err)));
            }
        } else {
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
            if let Err(err) = fs::rename(&tmp, &target_path) {
                let _ = fs::remove_file(&tmp);
                return Err(format!("Unable to place font file: {}", friendly_io_error(&err)));
            }
        }
    }

    if let Some(old) = old_value_name {
        if !old.eq_ignore_ascii_case(value_name) {
            let _ = registry::delete_font_value(scope, old);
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

    add_font_resource(&target_path);
    Ok(target_path)
}

fn quote_arg(path: &Path) -> String {
    let text = path.as_os_str().to_string_lossy().to_string();
    if text.contains(' ') {
        format!("\"{text}\"")
    } else {
        text
    }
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
    let quarantine_cleanup = existing.as_ref().and_then(|e| {
        Some((e.quarantine_id.clone()?, e.quarantine_path.clone()?))
    });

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
            overwrite,
        };
        match worker.send(&command) {
            Ok(resp) if resp.ok => {
                let target_path = registry::system_font_dir().join(&candidate.file_name);
                add_font_resource(&target_path);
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
            scope,
            overwrite,
        ) {
            Ok(_) => {
                if let Some((qid, qpath)) = quarantine_cleanup {
                    let _ = crate::mode::drop_missing(&[qid]);
                    let _ = fs::remove_file(qpath);
                }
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
                    overwrite,
                }) => {
                    let outcome = apply_font_install(
                        Path::new(&source),
                        &file_name,
                        &value_name,
                        old_value_name.as_deref(),
                        Scope::System,
                        overwrite,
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
                Some(WorkerCommand::Quit) => {
                    let _ = fs::remove_file(&cmd_path);
                    break;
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
            },
        };
        let val = serde_json::to_value(&dup).expect("serialize duplicate");
        assert_eq!(val["status"], "duplicate");
        assert_eq!(val["existingName"], "Demo Regular");
        assert_eq!(val["existingVersion"], "1.0");
        assert_eq!(val["existingSize"], 2048);
        assert_eq!(val["existingFileName"], "demo.ttf");
    }
}
