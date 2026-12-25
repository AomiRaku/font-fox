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
/// 所选目录中没有受支持字体时的统一错误码。
pub const VIEWER_EMPTY_FOLDER: &str = "VIEWER_EMPTY_FOLDER";
/// 所选文件格式不受支持时的统一错误码。
pub const VIEWER_UNSUPPORTED_FILE: &str = "VIEWER_UNSUPPORTED_FILE";

const SUPPORTED_EXTS: &[&str] = &["ttf", "otf", "ttc", "otc", "woff", "woff2", "fon", "fnt"];
const INSTALLABLE_EXTS: &[&str] = &["ttf", "otf", "ttc", "otc", "fon", "fnt"];

/// 进程级查看器初始路径状态。
#[derive(Default)]
pub struct ViewerState {
    initial_path: Mutex<Option<String>>,
}

impl ViewerState {
    pub fn with_initial_path(path: Option<String>) -> Self {
        Self {
            initial_path: Mutex::new(path),
        }
    }

    pub fn take_initial_path(&self) -> Option<String> {
        self.initial_path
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
    pub format: String,
    pub version: String,
    pub copyright: String,
    pub face_index: u32,
    pub faces: Vec<ViewerFaceOption>,
    pub installable: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewerOpenResult {
    pub directory: String,
    pub directory_name: String,
    pub entries: Vec<ViewerDirEntry>,
    pub active_index: usize,
    pub font: ViewerFontInfo,
}

/// 从命令行参数中提取第一个待打开的文件或文件夹路径。
pub fn parse_cli_path(args: &[String]) -> Option<String> {
    args.iter()
        .skip(1)
        .find(|arg| !arg.starts_with("--") && !arg.trim().is_empty())
        .cloned()
}

/// 主程序唤起同目录 `fontfox-viewer.exe`，可选携带初始字体或文件夹路径。
pub fn launch_viewer(path: Option<String>) -> Result<(), String> {
    let current = std::env::current_exe()
        .map_err(|err| format!("Unable to locate main executable: {err}"))?;
    let dir = current
        .parent()
        .ok_or_else(|| "Unable to determine executable directory.".to_string())?;
    let viewer = dir.join(VIEWER_EXE_NAME);
    if !viewer.is_file() {
        return Err(VIEWER_NOT_FOUND.to_string());
    }

    let mut command = std::process::Command::new(&viewer);
    if let Some(target) = path {
        if !target.trim().is_empty() {
            command.arg(target);
        }
    }
    command
        .spawn()
        .map_err(|err| format!("Failed to launch font viewer: {err}"))?;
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
    resolved.to_string_lossy().to_lowercase()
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

/// 批量轻量读取桌面字体文件的展示名称（跳过 WOFF / WOFF2 以避免后台解压耗时）。
pub fn peek_font_names(paths: &[String]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for raw in paths {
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
        .enumerate()
        .map(|(index, label)| ViewerFaceOption {
            index: index as u32,
            label,
        })
        .collect();

    let installable = is_installable_ext(&ext) && meta.format != "WOFF" && meta.format != "WOFF2";

    Ok(ViewerFontInfo {
        path: path.to_string_lossy().to_string(),
        file_name,
        size: file_meta.len(),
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
        format: meta.format,
        version: meta.version,
        copyright: meta.copyright,
        face_index: meta.face_index,
        faces,
        installable,
    })
}

fn dir_display_name(dir: &Path) -> String {
    dir.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| dir.to_string_lossy().to_string())
}

/// 打开单个字体文件或文件夹：
/// - 文件夹：扫描本层受支持字体并打开第一个；
/// - 文件：解析该字体并加载其所在目录本层的全部受支持字体。
pub fn open_target(raw_path: &str) -> Result<ViewerOpenResult, String> {
    let target = PathBuf::from(raw_path.trim());
    if !target.exists() {
        return Err(format!("Path does not exist: {}", target.display()));
    }

    if target.is_dir() {
        let entries = scan_dir_fonts(&target)?;
        if entries.is_empty() {
            return Err(VIEWER_EMPTY_FOLDER.to_string());
        }
        let font = inspect_font(&entries[0].path, 0)?;
        return Ok(ViewerOpenResult {
            directory: target.to_string_lossy().to_string(),
            directory_name: dir_display_name(&target),
            entries,
            active_index: 0,
            font,
        });
    }

    if !target.is_file() {
        return Err(VIEWER_UNSUPPORTED_FILE.to_string());
    }

    let ext = ext_lower(&target);
    let font = inspect_font(&target.to_string_lossy(), 0).map_err(|err| {
        if !is_supported_ext(&ext) {
            VIEWER_UNSUPPORTED_FILE.to_string()
        } else {
            err
        }
    })?;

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
}
