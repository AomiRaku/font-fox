// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 独立字体查看器后端：支持常见桌面字体与 WOFF / WOFF2 网页字体的解析、
//! 单层目录扫描、原生文件/文件夹选择及进程唤起。

use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use rfd::FileDialog;
use serde::{Deserialize, Serialize};

use crate::model::FontAxis;
use crate::parse;

/// 独立字体查看器可执行文件名（与主程序同目录）。
pub const VIEWER_EXE_NAME: &str = "fontfox-viewer.exe";
/// 找不到独立字体查看器时的统一错误码。
pub const VIEWER_NOT_FOUND: &str = "VIEWER_NOT_FOUND";
/// 主程序可执行文件名（与查看器同目录）。
pub const MAIN_EXE_NAME: &str = "fontfox.exe";
/// 找不到主程序时的统一错误码。
pub const MAIN_APP_NOT_FOUND: &str = "MAIN_APP_NOT_FOUND";
/// 所选目录中没有受支持字体时的统一错误码。
pub const VIEWER_EMPTY_FOLDER: &str = "VIEWER_EMPTY_FOLDER";
/// 所选文件格式不受支持时的统一错误码。
pub const VIEWER_UNSUPPORTED_FILE: &str = "VIEWER_UNSUPPORTED_FILE";

pub const SUPPORTED_EXTS: &[&str] = &["ttf", "otf", "ttc", "otc", "woff", "woff2", "fnt", "fon"];
const INSTALLABLE_EXTS: &[&str] = &["ttf", "otf", "ttc", "otc", "fon"];
/// 单文件模式标志：仅打开指定字体文件，不扫描同层目录。
pub const SINGLE_MODE_FLAG: &str = "--single";
/// 初始打开的 TTC/OTC face 索引标志。
pub const FACE_INDEX_FLAG: &str = "--face";

/// 查看器命令行初始打开参数。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerInitialLaunch {
    pub path: String,
    pub single: bool,
    pub face_index: u32,
}

/// 进程级查看器初始启动状态。
#[derive(Default)]
pub struct ViewerState {
    initial_launch: Mutex<Option<ViewerInitialLaunch>>,
}

impl ViewerState {
    pub fn with_initial_launch(launch: Option<ViewerInitialLaunch>) -> Self {
        Self {
            initial_launch: Mutex::new(launch),
        }
    }

    pub fn take_initial_launch(&self) -> Option<ViewerInitialLaunch> {
        self.initial_launch
            .lock()
            .ok()
            .and_then(|mut guard| guard.take())
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerPickerLabels {
    pub font_title: String,
    pub folder_title: String,
    pub font_files: String,
    pub all_files: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerDirEntry {
    pub path: String,
    pub file_name: String,
    pub stem: String,
    pub ext: String,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerFaceOption {
    pub index: u32,
    pub label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerFontInfo {
    pub path: String,
    pub file_name: String,
    pub size: u64,
    pub created: u64,
    pub modified: u64,
    pub family: String,
    pub style: String,
    pub full_name: String,
    pub display_name: String,
    pub language: String,
    pub languages: Vec<String>,
    pub variable: bool,
    pub weight_min: u16,
    pub weight_max: u16,
    pub axes: Vec<FontAxis>,
    pub monospace: bool,
    pub ligatures: bool,
    pub hinting: bool,
    pub layout_features: Vec<String>,
    pub format: String,
    pub outline: String,
    pub signed: bool,
    pub version: String,
    pub copyright: String,
    pub face_index: u32,
    pub faces: Vec<ViewerFaceOption>,
    pub installable: bool,
    pub already_installed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerOpenResult {
    pub directory: String,
    pub directory_name: String,
    pub entries: Vec<ViewerDirEntry>,
    pub active_index: usize,
    pub single_mode: bool,
    pub font: ViewerFontInfo,
}

/// 从命令行参数中解析初始打开目标（支持 `--single`、`--face <N>`、`--` 选项终止符与位置路径参数）。
pub fn parse_cli_launch(args: &[String]) -> Option<ViewerInitialLaunch> {
    let mut single = false;
    let mut face_index = 0u32;
    let mut path: Option<String> = None;
    let mut after_double_dash = false;
    let mut iter = args.iter().skip(1);
    while let Some(arg) = iter.next() {
        if !after_double_dash {
            if arg == "--" {
                after_double_dash = true;
                continue;
            }
            if arg == SINGLE_MODE_FLAG {
                single = true;
                continue;
            }
            if arg == FACE_INDEX_FLAG {
                if let Some(val) = iter.next() {
                    if let Ok(parsed) = val.trim().parse::<u32>() {
                        face_index = parsed;
                    }
                }
                continue;
            }
        }
        if !arg.trim().is_empty() && path.is_none() {
            path = Some(arg.clone());
        }
    }
    path.map(|path| ViewerInitialLaunch {
        path,
        single,
        face_index,
    })
}

/// 定位同目录 `fontfox-viewer.exe`；缺失时返回 `VIEWER_NOT_FOUND`。
pub fn viewer_exe_path() -> Result<PathBuf, String> {
    let current = std::env::current_exe()
        .map_err(|err| format!("Unable to locate main executable: {err}"))?;
    let dir = current
        .parent()
        .ok_or_else(|| "Unable to determine executable directory.".to_string())?;
    let viewer = dir.join(VIEWER_EXE_NAME);
    if !viewer.is_file() {
        return Err(VIEWER_NOT_FOUND.to_string());
    }
    Ok(viewer)
}

/// 主程序唤起同目录 `fontfox-viewer.exe`，可选携带初始字体或文件夹路径、单文件模式与 face 索引。
pub fn launch_viewer(
    path: Option<String>,
    single: bool,
    face_index: Option<u32>,
) -> Result<(), String> {
    let viewer = viewer_exe_path()?;

    let mut command = std::process::Command::new(&viewer);
    if single {
        command.arg(SINGLE_MODE_FLAG);
    }
    if let Some(idx) = face_index {
        if idx > 0 {
            command.arg(FACE_INDEX_FLAG).arg(idx.to_string());
        }
    }
    if let Some(target) = path {
        if !target.trim().is_empty() {
            command.arg("--").arg(target);
        }
    }
    let child = command
        .spawn()
        .map_err(|err| format!("Failed to launch font viewer: {err}"))?;
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(child.id());
    }
    Ok(())
}

fn main_hwnd_file() -> PathBuf {
    std::env::temp_dir().join("fontfox-main.hwnd")
}

/// 记录主程序进程 PID 与窗口 HWND，供查看器安全前置已运行的主程序。
pub fn record_main_hwnd(hwnd: isize) {
    let pid = std::process::id();
    let _ = fs::write(main_hwnd_file(), format!("{pid}:{hwnd}"));
}

/// 主程序退出时清理 HWND 记录。
pub fn clear_main_hwnd() {
    let _ = fs::remove_file(main_hwnd_file());
}

fn focus_hwnd_if_pid(hwnd: *mut std::ffi::c_void, expected_pid: u32) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowThreadProcessId, IsIconic, IsWindow, SetForegroundWindow, ShowWindow, SW_RESTORE,
        SW_SHOW,
    };
    if hwnd.is_null() || expected_pid == 0 || expected_pid == std::process::id() {
        return false;
    }
    unsafe {
        if IsWindow(hwnd) == 0 {
            return false;
        }
        let mut actual_pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, &mut actual_pid);
        if actual_pid != expected_pid {
            return false;
        }
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, SW_RESTORE);
        } else {
            ShowWindow(hwnd, SW_SHOW);
        }
        SetForegroundWindow(hwnd);
        true
    }
}

fn focus_existing_main_app() -> bool {
    let Ok(text) = fs::read_to_string(main_hwnd_file()) else {
        return false;
    };
    let Some((pid_str, hwnd_str)) = text.trim().split_once(':') else {
        return false;
    };
    let (Ok(pid), Ok(raw)) = (pid_str.parse::<u32>(), hwnd_str.parse::<isize>()) else {
        return false;
    };
    focus_hwnd_if_pid(raw as *mut std::ffi::c_void, pid)
}

/// 激活已运行的主程序窗口；若主程序未运行则启动同目录 `fontfox.exe`。
pub fn launch_main_app() -> Result<(), String> {
    if focus_existing_main_app() {
        return Ok(());
    }
    let current = std::env::current_exe()
        .map_err(|err| format!("Unable to locate viewer executable: {err}"))?;
    let dir = current
        .parent()
        .ok_or_else(|| "Unable to determine executable directory.".to_string())?;
    let main_exe = dir.join(MAIN_EXE_NAME);
    if !main_exe.is_file() {
        return Err(MAIN_APP_NOT_FOUND.to_string());
    }
    std::process::Command::new(&main_exe)
        .spawn()
        .map_err(|err| format!("Failed to launch FontFox: {err}"))?;
    Ok(())
}

/// 原生单选字体文件对话框（含 WOFF / WOFF2）。
pub fn pick_font(labels: &ViewerPickerLabels) -> Option<String> {
    FileDialog::new()
        .set_title(&labels.font_title)
        .add_filter(&labels.font_files, SUPPORTED_EXTS)
        .add_filter(&labels.all_files, &["*"])
        .pick_file()
        .map(|path| path.to_string_lossy().to_string())
}

/// 原生单选文件夹对话框。
pub fn pick_folder(labels: &ViewerPickerLabels) -> Option<String> {
    FileDialog::new()
        .set_title(&labels.folder_title)
        .pick_folder()
        .map(|path| path.to_string_lossy().to_string())
}

fn ext_lower(path: &Path) -> String {
    path.extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn is_supported_ext(ext: &str) -> bool {
    SUPPORTED_EXTS.contains(&ext)
}

fn is_installable_ext(ext: &str) -> bool {
    INSTALLABLE_EXTS.contains(&ext)
}

fn normalize_path_key(path: &Path) -> String {
    let resolved = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let raw = resolved.to_string_lossy().replace('/', "\\");
    let stripped = raw
        .strip_prefix(r"\\?\UNC\")
        .map(|rest| format!(r"\\{rest}"))
        .or_else(|| raw.strip_prefix(r"\\?\").map(str::to_string))
        .unwrap_or(raw);
    stripped.to_lowercase()
}

/// 自然排序：忽略大小写，连续数字按数值比较，保证 `Font2 < Font10`。
fn natural_cmp(a: &str, b: &str) -> Ordering {
    let mut ai = a.chars().peekable();
    let mut bi = b.chars().peekable();
    loop {
        match (ai.peek(), bi.peek()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(&ac), Some(&bc)) if ac.is_ascii_digit() && bc.is_ascii_digit() => {
                let mut a_str = String::new();
                while let Some(&c) = ai.peek() {
                    if !c.is_ascii_digit() {
                        break;
                    }
                    a_str.push(c);
                    ai.next();
                }
                let mut b_str = String::new();
                while let Some(&c) = bi.peek() {
                    if !c.is_ascii_digit() {
                        break;
                    }
                    b_str.push(c);
                    bi.next();
                }
                let a_trim = a_str.trim_start_matches('0');
                let b_trim = b_str.trim_start_matches('0');
                let ord = a_trim
                    .len()
                    .cmp(&b_trim.len())
                    .then_with(|| a_trim.cmp(b_trim))
                    .then_with(|| a_str.len().cmp(&b_str.len()));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(&ac), Some(&bc)) => {
                ai.next();
                bi.next();
                let ord = ac.to_lowercase().cmp(bc.to_lowercase());
                if ord != Ordering::Equal {
                    return ord;
                }
            }
        }
    }
}

fn build_dir_entry(path: &Path) -> Option<ViewerDirEntry> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let file_name = path.file_name()?.to_string_lossy().to_string();
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| file_name.clone());
    let ext = ext_lower(path).to_ascii_uppercase();
    Some(ViewerDirEntry {
        path: path.to_string_lossy().to_string(),
        file_name,
        stem,
        ext,
        size: meta.len(),
    })
}

/// 扫描单个目录本层（不递归子目录）的所有受支持字体文件，并按文件名自然排序。
fn scan_dir_fonts(dir: &Path) -> Result<Vec<ViewerDirEntry>, String> {
    let read = fs::read_dir(dir)
        .map_err(|err| format!("Failed to read folder {}: {err}", dir.display()))?;
    let mut entries: Vec<ViewerDirEntry> = Vec::new();
    for item in read.flatten() {
        let path = item.path();
        if !path.is_file() {
            continue;
        }
        let ext = ext_lower(&path);
        if !is_supported_ext(&ext) {
            continue;
        }
        if let Some(entry) = build_dir_entry(&path) {
            entries.push(entry);
        }
    }
    entries.sort_by(|a, b| {
        natural_cmp(&a.file_name, &b.file_name).then_with(|| a.file_name.cmp(&b.file_name))
    });
    Ok(entries)
}

/// 轻量读取单个字体文件的展示名称，供目录悬停提示使用。
pub fn peek_font_name(raw_path: &str) -> Option<String> {
    parse::peek_display_name(Path::new(raw_path))
}

/// 批量轻量读取桌面字体文件的展示名称（跳过 WOFF / WOFF2，并限制单批最多 80 项以避免大型目录 I/O 尖峰）。
pub fn peek_font_names(paths: &[String]) -> Vec<(String, String)> {
    const MAX_BATCH: usize = 80;
    let mut out = Vec::new();
    for raw in paths.iter().take(MAX_BATCH) {
        let path = Path::new(raw);
        let ext = ext_lower(path);
        if ext == "woff" || ext == "woff2" {
            continue;
        }
        if let Some(name) = parse::peek_display_name(path) {
            out.push((raw.clone(), name));
        }
    }
    out
}

/// 判断字体文件是否已位于 Windows 系统字体目录、当前用户字体目录或 FontFox 停用字体目录中。
fn is_in_installed_font_dir(path: &Path) -> bool {
    let file_key = normalize_path_key(path);
    let dirs = [
        crate::registry::system_font_dir(),
        crate::registry::user_font_dir(),
        crate::mode::quarantine_dir(),
    ];
    dirs.into_iter().any(|dir| {
        let mut dir_key = normalize_path_key(&dir);
        if !dir_key.ends_with('\\') && !dir_key.ends_with('/') {
            dir_key.push('\\');
        }
        file_key.starts_with(&dir_key)
    })
}

/// 解析单个字体文件（及其指定 face）的完整详情。
pub fn inspect_font(raw_path: &str, face_index: u32) -> Result<ViewerFontInfo, String> {
    let path = Path::new(raw_path);
    let file_meta =
        fs::metadata(path).map_err(|err| format!("Unable to read font file metadata: {err}"))?;
    if !file_meta.is_file() {
        return Err("Target path is not a file.".to_string());
    }

    let ext = ext_lower(path);
    let (meta, face_names) = parse::read_viewer_meta(path, face_index)?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let created = file_meta
        .created()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let modified = file_meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let display_name = if meta.family.is_empty() {
        file_name.clone()
    } else if meta.variable || meta.style.is_empty() {
        meta.family.clone()
    } else {
        format!("{} {}", meta.family, meta.style)
    };

    let faces = face_names
        .into_iter()
        .map(|(index, label)| ViewerFaceOption { index, label })
        .collect();

    let already_installed = is_in_installed_font_dir(path);
    let installable = !already_installed
        && is_installable_ext(&ext)
        && meta.format != "WOFF"
        && meta.format != "WOFF2"
        && meta.format != "BMFont";

    Ok(ViewerFontInfo {
        path: path.to_string_lossy().to_string(),
        file_name,
        size: file_meta.len(),
        created,
        modified,
        family: meta.family,
        style: meta.style,
        full_name: meta.full_name,
        display_name,
        language: meta.language,
        languages: meta.languages,
        variable: meta.variable,
        weight_min: meta.weight_min,
        weight_max: meta.weight_max,
        axes: meta.axes,
        monospace: meta.monospace,
        ligatures: meta.ligatures,
        hinting: meta.hinting,
        layout_features: meta.layout_features,
        format: meta.format,
        outline: meta.outline,
        signed: meta.signed,
        version: meta.version,
        copyright: meta.copyright,
        face_index: meta.face_index,
        faces,
        installable,
        already_installed,
    })
}

fn dir_display_name(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| dir.to_string_lossy().to_string())
}

/// 打开单个字体文件或文件夹：
/// - `single == true` 且目标为文件：仅解析该单文件与指定 face，不扫描同层目录；
/// - 文件夹：扫描本层受支持字体并打开第一个；
/// - 文件：解析该字体并加载其所在目录本层的全部受支持字体。
pub fn open_target(raw_path: &str, single: bool, face_index: u32) -> Result<ViewerOpenResult, String> {
    let target = PathBuf::from(raw_path.trim());
    if !target.exists() {
        return Err(format!("Path does not exist: {}", target.display()));
    }

    if target.is_dir() {
        let entries = scan_dir_fonts(&target)?;
        if entries.is_empty() {
            return Err(VIEWER_EMPTY_FOLDER.to_string());
        }
        let mut first_err = None;
        for (idx, entry) in entries.iter().enumerate() {
            match inspect_font(&entry.path, 0) {
                Ok(font) => {
                    return Ok(ViewerOpenResult {
                        directory: target.to_string_lossy().to_string(),
                        directory_name: dir_display_name(&target),
                        entries,
                        active_index: idx,
                        single_mode: false,
                        font,
                    });
                }
                Err(err) => {
                    if first_err.is_none() {
                        first_err = Some(err);
                    }
                }
            }
        }
        return Err(first_err.unwrap_or_else(|| VIEWER_EMPTY_FOLDER.to_string()));
    }

    if !target.is_file() {
        return Err(VIEWER_UNSUPPORTED_FILE.to_string());
    }

    let ext = ext_lower(&target);
    let font = inspect_font(&target.to_string_lossy(), face_index).map_err(|err| {
        if !is_supported_ext(&ext) {
            VIEWER_UNSUPPORTED_FILE.to_string()
        } else {
            err
        }
    })?;

    if single {
        return Ok(ViewerOpenResult {
            directory: String::new(),
            directory_name: String::new(),
            entries: Vec::new(),
            active_index: 0,
            single_mode: true,
            font,
        });
    }

    let dir = target
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let mut entries = scan_dir_fonts(&dir).unwrap_or_default();
    let target_key = normalize_path_key(&target);
    let active_index = match entries
        .iter()
        .position(|entry| normalize_path_key(Path::new(&entry.path)) == target_key)
    {
        Some(idx) => idx,
        None => {
            if let Some(entry) = build_dir_entry(&target) {
                entries.push(entry);
                entries.sort_by(|a, b| {
                    natural_cmp(&a.file_name, &b.file_name)
                        .then_with(|| a.file_name.cmp(&b.file_name))
                });
                entries
                    .iter()
                    .position(|e| normalize_path_key(Path::new(&e.path)) == target_key)
                    .unwrap_or(0)
            } else {
                0
            }
        }
    };

    Ok(ViewerOpenResult {
        directory: dir.to_string_lossy().to_string(),
        directory_name: dir_display_name(&dir),
        entries,
        active_index,
        single_mode: false,
        font,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_sort_orders_numbers_numerically() {
        let mut names = vec!["font10.ttf", "font2.ttf", "Font1.ttf", "font20.otf"];
        names.sort_by(|a, b| natural_cmp(a, b));
        assert_eq!(names, vec!["Font1.ttf", "font2.ttf", "font10.ttf", "font20.otf"]);
    }

    #[test]
    fn parses_cli_single_and_face_flags() {
        let args = vec![
            "fontfox-viewer.exe".to_string(),
            "--single".to_string(),
            "--face".to_string(),
            "2".to_string(),
            r"C:\Windows\Fonts\msyh.ttc".to_string(),
        ];
        assert_eq!(
            parse_cli_launch(&args),
            Some(ViewerInitialLaunch {
                path: r"C:\Windows\Fonts\msyh.ttc".to_string(),
                single: true,
                face_index: 2,
            })
        );

        let dashed = vec![
            "fontfox-viewer.exe".to_string(),
            "--single".to_string(),
            "--".to_string(),
            "--weird-font.ttf".to_string(),
        ];
        assert_eq!(
            parse_cli_launch(&dashed),
            Some(ViewerInitialLaunch {
                path: "--weird-font.ttf".to_string(),
                single: true,
                face_index: 0,
            })
        );
    }

    #[test]
    fn detects_installed_system_font_dir() {
        let sys_font = crate::registry::system_font_dir().join("arial.ttf");
        assert!(is_in_installed_font_dir(&sys_font));
        let disabled_font = crate::mode::quarantine_dir().join("demo.ttf");
        assert!(is_in_installed_font_dir(&disabled_font));
        let external = std::env::temp_dir().join("fontfox-external-test.ttf");
        assert!(!is_in_installed_font_dir(&external));
    }

    #[test]
    fn open_folder_skips_corrupted_first_font() {
        let sys_arial = crate::registry::system_font_dir().join("arial.ttf");
        if !sys_arial.is_file() {
            return;
        }
        let dir = std::env::temp_dir().join(format!(
            "fontfox-viewer-corrupt-test-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        fs::write(dir.join("000_broken.ttf"), b"").expect("write empty broken font");
        fs::copy(&sys_arial, dir.join("001_valid.ttf")).expect("copy valid font");

        let opened = open_target(&dir.to_string_lossy(), false, 0)
            .expect("folder should skip broken first file and open valid second file");
        assert_eq!(opened.entries.len(), 2);
        assert_eq!(opened.active_index, 1);
        assert_eq!(opened.font.file_name, "001_valid.ttf");
        assert!(opened.font.installable);
        assert!(!opened.font.already_installed);

        let _ = fs::remove_dir_all(&dir);
    }
}
