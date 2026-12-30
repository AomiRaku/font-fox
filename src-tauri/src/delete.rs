// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 删除字体：先清除注册表值，再删除文件；被锁定的文件进入待清理清单。

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::inactive;
use crate::model::{DeleteItem, DeleteReport, FontEntry, PendingDelete, Protection, Scope};
use crate::registry;

static PENDING_LOCK: Mutex<()> = Mutex::new(());
static PENDING_TMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileDeleteOutcome {
    Removed,
    Missing,
    Locked,
    Denied,
}

/// 待清理清单文件：`%USERPROFILE%\.FontFox\pending-delete.json`
pub fn pending_file() -> std::path::PathBuf {
    crate::config::app_dir().join("pending-delete.json")
}

fn load_pending() -> Vec<PendingDelete> {
    let path = pending_file();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save_pending_locked(items: &[PendingDelete]) {
    let path = pending_file();
    if items.is_empty() {
        let _ = std::fs::remove_file(&path);
        return;
    }
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let Ok(text) = serde_json::to_string_pretty(items) else {
        return;
    };
    let seq = PENDING_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(
        "pending-delete.{}.{}.tmp",
        std::process::id(),
        seq
    ));
    if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, &path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
}

fn register_pending(path: &Path, label: &str) {
    let _guard = PENDING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut items = load_pending();
    let key = path.to_string_lossy().to_lowercase();
    if items.iter().any(|i| i.path.to_lowercase() == key) {
        return;
    }
    items.push(PendingDelete {
        path: path.to_string_lossy().to_string(),
        label: label.to_string(),
    });
    save_pending_locked(&items);
}

/// 将被占用而暂时无法删除的冗余字体文件记入待清理清单，供下次启动自动清理。
pub fn enqueue_pending_file(path: &Path, label: &str) {
    register_pending(path, label);
}

/// 待清理清单（供 UI 展示）。
pub fn pending_items() -> Vec<PendingDelete> {
    let _guard = PENDING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    load_pending()
}

/// 返回待清理清单中所有路径的规范化小写集合（供隔离目录对账过滤待删文件）。
pub fn pending_paths() -> HashSet<String> {
    pending_items()
        .into_iter()
        .map(|item| {
            let path = Path::new(&item.path);
            path.canonicalize()
                .unwrap_or_else(|_| path.to_path_buf())
                .to_string_lossy()
                .to_lowercase()
        })
        .collect()
}

fn remove_gdi_font(path: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Graphics::Gdi::RemoveFontResourceW;

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        RemoveFontResourceW(wide.as_ptr());
    }
}

fn schedule_delete_on_reboot(path: &Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT};

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe { MoveFileExW(wide.as_ptr(), std::ptr::null(), MOVEFILE_DELAY_UNTIL_REBOOT) != 0 }
}

/// 检查两个作用域的注册表中是否仍有其他条目指向同一字体文件（例如多 face `.ttc` 集合）。
fn file_still_referenced_in_registry(target: &Path) -> bool {
    let target_norm = target
        .canonicalize()
        .unwrap_or_else(|_| target.to_path_buf())
        .to_string_lossy()
        .to_lowercase();
    for scope in [Scope::System, Scope::User] {
        let Ok(values) = registry::read_font_values(scope) else {
            continue;
        };
        for value in values {
            let resolved = registry::resolve_font_path(scope, &value.data);
            let norm = resolved
                .canonicalize()
                .unwrap_or(resolved)
                .to_string_lossy()
                .to_lowercase();
            if norm == target_norm {
                return true;
            }
        }
    }
    false
}

fn try_remove_file(path: &Path) -> FileDeleteOutcome {
    if !path.exists() {
        return FileDeleteOutcome::Missing;
    }
    match std::fs::remove_file(path) {
        Ok(()) => FileDeleteOutcome::Removed,
        Err(err) => {
            // 只读属性也常导致失败，清除后再试一次。
            if let Ok(metadata) = std::fs::metadata(path) {
                let mut perms = metadata.permissions();
                if perms.readonly() {
                    #[allow(clippy::permissions_set_readonly_false)]
                    perms.set_readonly(false);
                    let _ = std::fs::set_permissions(path, perms);
                    if std::fs::remove_file(path).is_ok() {
                        return FileDeleteOutcome::Removed;
                    }
                }
            }
            const ERROR_SHARING_VIOLATION: i32 = 32;
            const ERROR_LOCK_VIOLATION: i32 = 33;
            const ERROR_ACCESS_DENIED: i32 = 5;
            // 预览 mmap / 其它进程仍映射着文件；按锁定处理，交给待清理清单
            const ERROR_USER_MAPPED_FILE: i32 = 1224;
            match err.raw_os_error() {
                Some(ERROR_SHARING_VIOLATION)
                | Some(ERROR_LOCK_VIOLATION)
                | Some(ERROR_USER_MAPPED_FILE) => FileDeleteOutcome::Locked,
                Some(ERROR_ACCESS_DENIED) => {
                    // 文件被内存映射时，Windows 对 DeleteFileW 常返回 ERROR_ACCESS_DENIED（STATUS_CANNOT_DELETE）；
                    // 若能以 DELETE 权限打开句柄，说明具备 ACL 删除权限，只是被其他进程/预览映射占用。
                    use std::os::windows::fs::OpenOptionsExt;
                    const DELETE_ACCESS: u32 = 0x0001_0000;
                    const SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
                    if std::fs::OpenOptions::new()
                        .access_mode(DELETE_ACCESS)
                        .share_mode(SHARE_ALL)
                        .open(path)
                        .is_ok()
                    {
                        FileDeleteOutcome::Locked
                    } else {
                        FileDeleteOutcome::Denied
                    }
                }
                _ => FileDeleteOutcome::Denied,
            }
        }
    }
}

/// 删除一批字体；`elevated` 表示当前进程已提权，`subproc` 表示在无窗口提权子进程中执行。
/// 受保护字体与系统目录中的 HKCU 条目一律拒绝。
pub fn delete_entries(entries: &[FontEntry], elevated: bool) -> DeleteReport {
    delete_entries_inner(entries, elevated, false)
}

fn delete_entries_inner(entries: &[FontEntry], elevated: bool, subproc: bool) -> DeleteReport {
    let mut report = DeleteReport::default();
    let mut to_purge: Vec<FontEntry> = Vec::new();

    for entry in entries {
        let mut item = DeleteItem {
            id: entry.id.clone(),
            family: entry.family.clone(),
            registry_removed: false,
            file_removed: false,
            file_locked: false,
            error: None,
        };

        if entry.protection != Protection::None {
            item.error = Some(format!(
                "Skipped protected font “{}” ({}).",
                entry.family,
                crate::system_fonts::describe(entry.protection)
            ));
            report.errors.push(item.error.clone().unwrap_or_default());
            report.items.push(item);
            continue;
        }

        if entry.scope == Scope::System && !elevated {
            report.elevation_required = true;
            item.error = Some(
                "Administrator privileges are required to delete system-scope fonts.".to_string(),
            );
            report.items.push(item);
            continue;
        }

        let path = Path::new(&entry.path);

        // 1. 注册表
        match registry::delete_font_value(entry.scope, &entry.value_name) {
            Ok(removed) => item.registry_removed = removed,
            Err(err) => {
                item.error = Some(err.clone());
                report.errors.push(err);
                report.items.push(item);
                continue;
            }
        }

        // 2. 文件：若无其他注册表条目引用该共享文件，先从 GDI 卸载释放句柄再删除
        if entry.exists && !file_still_referenced_in_registry(path) {
            remove_gdi_font(path);
            match try_remove_file(path) {
                FileDeleteOutcome::Removed | FileDeleteOutcome::Missing => item.file_removed = true,
                FileDeleteOutcome::Locked => {
                    item.file_locked = true;
                    if !subproc && entry.scope == Scope::User {
                        register_pending(path, &entry.family);
                    } else if entry.scope == Scope::System && !schedule_delete_on_reboot(path) {
                        let msg = format!(
                            "Unable to schedule locked file “{}” for deletion on reboot.",
                            entry.family
                        );
                        item.error = Some(msg.clone());
                        report.errors.push(msg);
                    }
                }
                FileDeleteOutcome::Denied => {
                    let msg = format!("Permission denied while deleting file for “{}”.", entry.family);
                    item.error = Some(msg.clone());
                    report.errors.push(msg);
                }
            }
        }

        // 3. 隐藏状态
        to_purge.push(entry.clone());

        if item.registry_removed || item.file_removed {
            report.removed_count += 1;
        }
        if item.file_locked {
            report.locked_count += 1;
        }
        report.items.push(item);
    }

    if !to_purge.is_empty() && !subproc {
        inactive::purge(&to_purge);
        std::thread::spawn(crate::fontchange::broadcast);
    }

    report
}

/// 只清理注册表残留（文件已经不存在的条目）。
pub fn clean_missing(entries: &[FontEntry]) -> DeleteReport {
    clean_missing_inner(entries, false)
}

fn clean_missing_inner(entries: &[FontEntry], subproc: bool) -> DeleteReport {
    let mut report = DeleteReport::default();
    let mut to_purge: Vec<FontEntry> = Vec::new();

    for entry in entries {
        if entry.exists {
            continue;
        }
        let mut item = DeleteItem {
            id: entry.id.clone(),
            family: entry.family.clone(),
            registry_removed: false,
            file_removed: false,
            file_locked: false,
            error: None,
        };
        match registry::delete_font_value(entry.scope, &entry.value_name) {
            Ok(removed) => {
                item.registry_removed = removed;
                if removed {
                    report.removed_count += 1;
                }
                to_purge.push(entry.clone());
            }
            Err(err) => {
                item.error = Some(err.clone());
                report.errors.push(err);
            }
        }
        report.items.push(item);
    }

    if !to_purge.is_empty() && !subproc {
        inactive::purge(&to_purge);
    }
    report
}

/// 启动时Retry待清理清单，返回成功删除的数量。
pub fn retry_pending() -> usize {
    let items = {
        let _guard = PENDING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        load_pending()
    };
    if items.is_empty() {
        return 0;
    }
    let mut resolved = HashSet::new();
    let mut removed = 0usize;
    for item in items {
        let path = Path::new(&item.path);
        match try_remove_file(path) {
            FileDeleteOutcome::Removed => {
                removed += 1;
                resolved.insert(item.path.to_lowercase());
            }
            FileDeleteOutcome::Missing => {
                resolved.insert(item.path.to_lowercase());
            }
            _ => {}
        }
    }
    if !resolved.is_empty() {
        let _guard = PENDING_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let remaining: Vec<PendingDelete> = load_pending()
            .into_iter()
            .filter(|item| !resolved.contains(&item.path.to_lowercase()))
            .collect();
        save_pending_locked(&remaining);
    }
    if removed > 0 {
        std::thread::spawn(crate::fontchange::broadcast);
    }
    removed
}

/// 提权删除的请求体（由主进程写入临时文件，提权子进程读取）。
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElevationRequest {
    pub ids: Vec<String>,
    /// true 表示仅清理文件已缺失的注册表残留。
    #[serde(default)]
    pub registry_only: bool,
}

/// 提权删除的结果体。
#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ElevationResponse {
    pub report: Option<DeleteReport>,
    pub error: Option<String>,
}

/// 提权子进程入口：读取请求文件、执行删除、把结果写回同名 `.report.json`。
pub fn run_elevated_request(request_path: &Path) -> i32 {
    let response_path = elevation_response_path(request_path);
    let result = (|| -> Result<DeleteReport, String> {
        let text = std::fs::read_to_string(request_path)
            .map_err(|e| format!("Failed to read elevation request: {}", e))?;
        let request: ElevationRequest = serde_json::from_str(&text)
            .map_err(|e| format!("Invalid elevation request format: {}", e))?;
        let payload = crate::enumerate::scan();
        let wanted: std::collections::HashSet<String> = request.ids.into_iter().collect();
        let entries: Vec<FontEntry> = payload
            .fonts
            .into_iter()
            .filter(|f| wanted.contains(&f.id))
            .collect();
        if entries.is_empty() {
            return Err("No font entries to delete were found.".to_string());
        }
        if request.registry_only {
            Ok(clean_missing_inner(&entries, true))
        } else {
            Ok(delete_entries_inner(&entries, true, true))
        }
    })();

    let payload = match result {
        Ok(report) => ElevationResponse {
            report: Some(report),
            error: None,
        },
        Err(err) => ElevationResponse {
            report: None,
            error: Some(err),
        },
    };
    let _ = std::fs::write(
        &response_path,
        serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string()),
    );
    0
}

pub fn elevation_response_path(request_path: &Path) -> std::path::PathBuf {
    request_path.with_extension("report.json")
}

pub fn read_elevation_response(path: &Path) -> Result<DeleteReport, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("Elevated process returned no result: {}", e))?;
    let parsed: ElevationResponse = serde_json::from_str(&text)
        .map_err(|e| format!("Invalid elevation result format: {}", e))?;
    match (parsed.report, parsed.error) {
        (Some(report), _) => Ok(report),
        (None, Some(err)) => Err(err),
        _ => Err("Elevated process returned an empty result.".to_string()),
    }
}
