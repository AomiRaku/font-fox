// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 暴露给前端的 Tauri 命令；文件系统与注册表操作放入阻塞线程。

use std::collections::HashMap;
use std::sync::Mutex;

use serde::Serialize;
use tauri::Manager;

use crate::delete;
use crate::elevation;
use crate::enumerate;
use crate::inactive;
use crate::library;
use crate::model::{
    DeleteReport, FontEntry, FontListPayload, HiddenPath, HiddenReport, PendingDelete, Scope,
    Settings,
};
use crate::registry;
use crate::settings as settings_store;
use crate::system_fonts;

/// 缓存的字体表，让删除 / 隐藏命令不必重新扫描。
#[derive(Default)]
pub struct AppState {
    pub fonts: Mutex<Vec<FontEntry>>,
}

impl AppState {
    fn cached(&self, ids: &[String]) -> Vec<FontEntry> {
        let Ok(cache) = self.fonts.lock() else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(ids.len());
        for id in ids {
            if let Some(entry) = cache.iter().find(|f| &f.id == id) {
                out.push(entry.clone());
            }
        }
        out
    }

    fn replace(&self, fonts: Vec<FontEntry>) {
        if let Ok(mut cache) = self.fonts.lock() {
            *cache = fonts;
        }
    }

    fn set_hidden_flags(&self, ids: &[String], hidden: bool) {
        if let Ok(mut cache) = self.fonts.lock() {
            for entry in cache.iter_mut() {
                if ids.iter().any(|id| id == &entry.id) {
                    entry.hidden = hidden;
                }
            }
        }
    }

    fn set_paths(&self, paths: &[HiddenPath]) {
        if let Ok(mut cache) = self.fonts.lock() {
            for entry in cache.iter_mut() {
                if let Some(change) = paths.iter().find(|change| change.id == entry.id) {
                    entry.path = change.path.clone();
                    entry.file_name = change.file_name.clone();
                    entry.exists = change.exists;
                    entry.size = change.size;
                }
            }
        }
    }
}

fn merge(into: &mut DeleteReport, from: DeleteReport) {
    into.items.extend(from.items);
    into.removed_count += from.removed_count;
    into.locked_count += from.locked_count;
    into.elevation_required |= from.elevation_required;
    into.cancelled |= from.cancelled;
    into.errors.extend(from.errors);
}

fn hidden_path(id: String, path: String) -> HiddenPath {
    let file = std::path::PathBuf::from(&path);
    HiddenPath {
        id,
        file_name: file
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default(),
        exists: file.is_file(),
        size: std::fs::metadata(&file).map(|meta| meta.len()).unwrap_or(0),
        path,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub version: String,
    pub elevated: bool,
    pub pending: Vec<PendingDelete>,
    pub system_count: usize,
    pub core_count: usize,
    pub system_font_dir: String,
    pub user_font_dir: String,
    /// 配置目录：`%USERPROFILE%\.FontFox`
    pub config_path: String,
    /// 待清理清单所在目录（与配置同目录）
    pub pending_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AboutPayload {
    pub version: String,
    pub license_name: String,
    pub license_text: String,
    pub notice_text: String,
    pub third_party_text: String,
}

fn scan_with_merged() -> FontListPayload {
    let mut payload = enumerate::scan();
    crate::mode::merged_entries(&mut payload.fonts);
    payload
}

#[tauri::command]
pub async fn list_fonts(app: tauri::AppHandle) -> Result<FontListPayload, String> {
    let mut payload = tauri::async_runtime::spawn_blocking(scan_with_merged)
        .await
        .map_err(|e| format!("Failed to scan fonts: {}", e))?;
    let state = app.state::<AppState>();
    state.replace(payload.fonts.clone());

    // 列表阶段不需要版权 / 版本 / TTC 家族名，按需走 font_extras
    for font in &mut payload.fonts {
        font.families.clear();
        font.version.clear();
        font.copyright.clear();
    }
    Ok(payload)
}

#[tauri::command]
pub async fn set_fonts_hidden(
    app: tauri::AppHandle,
    ids: Vec<String>,
    hidden: bool,
) -> Result<HiddenReport, String> {
    let state = app.state::<AppState>();
    let mut entries = state.cached(&ids);
    if entries.len() != ids.len() {
        let payload = tauri::async_runtime::spawn_blocking(scan_with_merged)
            .await
            .map_err(|e| format!("Failed to scan fonts: {}", e))?;
        state.replace(payload.fonts.clone());
        entries = payload
            .fonts
            .into_iter()
            .filter(|f| ids.iter().any(|id| id == &f.id))
            .collect();
    }
    if entries.is_empty() {
        return Err("Font not found.".to_string());
    }

    // 释放预览 mmap，避免应用自身占用字体文件导致动态停用 / 启用误判为被外部程序锁定。
    crate::preview::clear_caches();

    let dynamic = crate::settings::load().disable_mode == "dynamic";
    if dynamic {
        let entries_clone = entries.clone();
        let (report, succeeded_ids) =
            tauri::async_runtime::spawn_blocking(move || -> Result<(HiddenReport, Vec<String>), String> {
                let _guard = crate::mode::lock_state()?;
                let mut report = HiddenReport::default();
                let mut succeeded_ids = Vec::new();

                // 启用时兼容从 Windows 基础模式带入的 Inactive Fonts 系统字体
                if !hidden {
                    let records = crate::mode::read_records_checked()?;
                    let (isolated, legacy_inactive): (Vec<FontEntry>, Vec<FontEntry>) = entries_clone
                        .into_iter()
                        .partition(|entry| records.iter().any(|r| r.id == entry.id));

                    if !isolated.is_empty() {
                        let isolated_ids: Vec<String> = isolated.iter().map(|e| e.id.clone()).collect();
                        match crate::mode::enable(&isolated_ids) {
                            Ok(count) => {
                                report.changed += count;
                                for id in &isolated_ids {
                                    succeeded_ids.push(id.clone());
                                    if let Some(record) = records.iter().find(|r| &r.id == id) {
                                        report.paths.push(hidden_path(
                                            id.clone(),
                                            record.source_path.clone(),
                                        ));
                                    }
                                }
                            }
                            Err(err) => {
                                report.errors.push(err);
                                return Ok((report, succeeded_ids));
                            }
                        }
                    }
                    if !legacy_inactive.is_empty() {
                        let inactive_report = inactive::set_hidden(&legacy_inactive, false);
                        report.changed += inactive_report.changed;
                        if inactive_report.errors.is_empty() {
                            succeeded_ids.extend(legacy_inactive.into_iter().map(|e| e.id));
                        } else {
                            report.errors.extend(inactive_report.errors);
                        }
                    }
                    return Ok((report, succeeded_ids));
                }

                match crate::mode::disable(&entries_clone) {
                    Ok(count) => {
                        report.changed = count;
                        let processed_ids: Vec<String> =
                            entries_clone.iter().map(|entry| entry.id.clone()).collect();
                        succeeded_ids.extend(processed_ids.iter().cloned());
                        let after_records = crate::mode::read_records_checked()?;
                        report.paths = processed_ids
                            .iter()
                            .filter_map(|id| {
                                let path = after_records
                                    .iter()
                                    .find(|record| &record.id == id)
                                    .map(|record| record.quarantine_path.clone())?;
                                Some(hidden_path(id.clone(), path))
                            })
                            .collect();
                    }
                    Err(err) => report.errors.push(err),
                }
                Ok((report, succeeded_ids))
            })
            .await
            .map_err(|e| format!("Font file operation failed: {}", e))??;

        if !report.paths.is_empty() {
            state.set_paths(&report.paths);
        }
        if !succeeded_ids.is_empty() {
            state.set_hidden_flags(&succeeded_ids, hidden);
        }
        if report.changed > 0 || (report.errors.is_empty() && !succeeded_ids.is_empty()) {
            std::thread::spawn(crate::fontchange::broadcast);
        }
        return Ok(report);
    }

    let report = tauri::async_runtime::spawn_blocking(move || {
        let _guard = match crate::mode::lock_state() {
            Ok(guard) => guard,
            Err(err) => {
                let mut report = HiddenReport::default();
                report.errors.push(err);
                return report;
            }
        };
        inactive::set_hidden(&entries, hidden)
    })
    .await
    .map_err(|e| format!("Failed to write hidden state: {}", e))?;
    if report.errors.is_empty() {
        state.set_hidden_flags(&ids, hidden);
        // 广播要等所有顶层窗口应答（最长 1s），放到后台线程，别拖住这次 IPC
        std::thread::spawn(crate::fontchange::broadcast);
    }
    Ok(report)
}

#[tauri::command]
pub async fn delete_fonts(app: tauri::AppHandle, ids: Vec<String>) -> Result<DeleteReport, String> {
    let state = app.state::<AppState>();
    let mut entries = state.cached(&ids);
    if entries.len() != ids.len() {
        return Err("Font list is out of date. Refresh and try again.".to_string());
    }
    // 动态模式下请求删除的可能是隔离中的字体：用隔离目录里的真实路径
    let quarantine = crate::mode::quarantine_paths(&ids);
    let quarantined_ids: std::collections::HashSet<String> = quarantine.keys().cloned().collect();
    for entry in entries.iter_mut() {
        if let Some(path) = quarantine.get(&entry.id) {
            entry.path = path.clone();
            entry.exists = std::path::Path::new(path).is_file();
        }
    }
    // 释放预览 mmap，否则 Windows 可能拒绝删除仍被映射的字体文件
    crate::preview::clear_caches();

    let elevated = registry::is_elevated();
    let (user_entries, system_entries): (Vec<_>, Vec<_>) =
        entries.into_iter().partition(|e| e.scope == Scope::User);

    let mut report = DeleteReport::default();

    if !user_entries.is_empty() {
        let result = tauri::async_runtime::spawn_blocking(move || {
            let _guard = crate::mode::lock_state().ok();
            delete::delete_entries(&user_entries, elevated)
        })
        .await
        .map_err(|e| format!("Failed to delete: {}", e))?;
        merge(&mut report, result);
    }

    if !system_entries.is_empty() {
        if elevated {
            let result = tauri::async_runtime::spawn_blocking(move || {
                let _guard = crate::mode::lock_state().ok();
                delete::delete_entries(&system_entries, true)
            })
            .await
            .map_err(|e| format!("Failed to delete: {}", e))?;
            merge(&mut report, result);
        } else {
            let system_ids: Vec<String> = system_entries.iter().map(|e| e.id.clone()).collect();
            let system_for_purge = system_entries.clone();
            match tauri::async_runtime::spawn_blocking(move || {
                elevation::delete_with_elevation(system_ids, false)
            })
            .await
            {
                Ok(Ok(result)) => {
                    let purged_ids: std::collections::HashSet<String> = result
                        .items
                        .iter()
                        .filter(|item| item.registry_removed || item.file_removed)
                        .map(|item| item.id.clone())
                        .collect();
                    if !purged_ids.is_empty() {
                        let to_purge: Vec<FontEntry> = system_for_purge
                            .into_iter()
                            .filter(|e| purged_ids.contains(&e.id))
                            .collect();
                        let _ = tauri::async_runtime::spawn_blocking(move || {
                            let _guard = crate::mode::lock_state().ok();
                            inactive::purge(&to_purge);
                        })
                        .await;
                        std::thread::spawn(crate::fontchange::broadcast);
                    }
                    merge(&mut report, result);
                }
                Ok(Err(elevation::ElevationError::Cancelled(err))) => {
                    report.cancelled = true;
                    report.errors.push(err);
                }
                Ok(Err(elevation::ElevationError::Failed(err))) => {
                    report.errors.push(err);
                }
                Err(err) => {
                    report
                        .errors
                        .push(format!("Failed to start elevated process: {}", err));
                }
            }
        }
    }

    // 清理隔离记录：已成功删除、已登记待清理（重启即删）、或文件已缺失的隔离字体都应移除记录
    let removed_ids: Vec<String> = report
        .items
        .iter()
        .filter(|item| {
            item.registry_removed
                || item.file_removed
                || item.file_locked
                || (quarantined_ids.contains(&item.id) && item.error.is_none())
        })
        .map(|item| item.id.clone())
        .collect();
    if !removed_ids.is_empty() {
        let dropped = tauri::async_runtime::spawn_blocking(move || {
            let _guard = crate::mode::lock_state().ok();
            crate::mode::drop_missing(&removed_ids)
        })
        .await
        .unwrap_or(0);
        if dropped > 0 && report.removed_count == 0 {
            report.removed_count = dropped;
        }
    }

    // 删除后重新扫描（含隔离记录），保证列表、隐藏状态、残留标记都是最新的。
    if report.removed_count > 0 || report.locked_count > 0 {
        if let Ok(payload) = tauri::async_runtime::spawn_blocking(scan_with_merged).await {
            state.replace(payload.fonts);
        }
    }

    Ok(report)
}

/// 仅清理注册表残留（文件已经不存在的条目）；系统作用域按需提权。
#[tauri::command]
pub async fn clean_missing(
    app: tauri::AppHandle,
    ids: Vec<String>,
) -> Result<DeleteReport, String> {
    let state = app.state::<AppState>();
    let entries = state.cached(&ids);
    if entries.is_empty() {
        return Err("Font not found.".to_string());
    }

    let elevated = registry::is_elevated();
    let (user_entries, system_entries): (Vec<_>, Vec<_>) =
        entries.into_iter().partition(|e| e.scope == Scope::User);

    let mut report = DeleteReport::default();

    if !user_entries.is_empty() {
        let user_ids: Vec<String> = user_entries.iter().map(|e| e.id.clone()).collect();
        let result = tauri::async_runtime::spawn_blocking(move || {
            let _guard = crate::mode::lock_state().ok();
            let mut r = delete::clean_missing(&user_entries);
            let dropped = crate::mode::drop_missing(&user_ids);
            if dropped > 0 && r.removed_count == 0 {
                r.removed_count = dropped;
            }
            r
        })
        .await
        .map_err(|e| format!("Cleanup failed: {}", e))?;
        merge(&mut report, result);
    }

    if !system_entries.is_empty() {
        if elevated {
            let result = tauri::async_runtime::spawn_blocking(move || {
                let _guard = crate::mode::lock_state().ok();
                delete::clean_missing(&system_entries)
            })
            .await
            .map_err(|e| format!("Cleanup failed: {}", e))?;
            merge(&mut report, result);
        } else {
            let system_ids: Vec<String> = system_entries.iter().map(|e| e.id.clone()).collect();
            let system_for_purge = system_entries.clone();
            match tauri::async_runtime::spawn_blocking(move || {
                elevation::delete_with_elevation(system_ids, true)
            })
            .await
            {
                Ok(Ok(result)) => {
                    let purged_ids: std::collections::HashSet<String> = result
                        .items
                        .iter()
                        .filter(|item| item.registry_removed)
                        .map(|item| item.id.clone())
                        .collect();
                    if !purged_ids.is_empty() {
                        let to_purge: Vec<FontEntry> = system_for_purge
                            .into_iter()
                            .filter(|e| purged_ids.contains(&e.id))
                            .collect();
                        let _ = tauri::async_runtime::spawn_blocking(move || {
                            let _guard = crate::mode::lock_state().ok();
                            inactive::purge(&to_purge);
                        })
                        .await;
                    }
                    merge(&mut report, result);
                }
                Ok(Err(elevation::ElevationError::Cancelled(err))) => {
                    report.cancelled = true;
                    report.errors.push(err);
                }
                Ok(Err(elevation::ElevationError::Failed(err))) => {
                    report.errors.push(err);
                }
                Err(err) => {
                    report
                        .errors
                        .push(format!("Failed to start elevated process: {}", err));
                }
            }
        }
    }

    if let Ok(payload) = tauri::async_runtime::spawn_blocking(scan_with_merged).await {
        state.replace(payload.fonts);
    }
    Ok(report)
}

#[tauri::command]
pub fn get_settings() -> Settings {
    settings_store::load()
}

#[tauri::command]
pub fn save_settings(settings: Settings) -> Result<(), String> {
    settings_store::save(&settings)
}

/// 更新字体查看器的主题模式：跟随主程序时同步更新 `Theme`，否则仅写入 `ViewerTheme`。
#[tauri::command]
pub fn set_theme(theme: String) -> Result<(), String> {
    let normalized = match theme.as_str() {
        "system" | "light" | "dark" => theme,
        _ => return Err(format!("Unsupported theme mode: {theme}")),
    };
    settings_store::update(|current| {
        if current.viewer_follow_theme {
            current.theme = normalized.clone();
        }
        current.viewer_theme = normalized;
    })
}

#[tauri::command]
pub fn set_viewer_sidebar_open(open: bool) -> Result<(), String> {
    settings_store::update(|current| {
        current.viewer_sidebar_open = open;
    })
}

#[tauri::command]
pub fn load_library() -> library::Library {
    library::load()
}

#[tauri::command]
pub fn save_library(library: library::Library) -> Result<(), String> {
    crate::library::save(&library)
}
#[tauri::command]
pub async fn export_fonts(
    items: Vec<crate::export::ExportItem>,
    labels: crate::export::ExportLabels,
) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || crate::export::export(items, &labels))
        .await
        .map_err(|e| format!("Export failed: {}", e))?
}

#[tauri::command]
pub fn launch_installer(
    app: tauri::AppHandle,
    paths: Option<Vec<String>>,
) -> Result<(), String> {
    // 释放主程序预览 mmap，避免安装程序覆盖字体或清理旧隔离副本时受本进程映射占用
    crate::preview::clear_caches();
    crate::install::launch_installer(app, paths.unwrap_or_default())
}

#[tauri::command]
pub fn launch_viewer(
    path: Option<String>,
    single: Option<bool>,
    face_index: Option<u32>,
) -> Result<(), String> {
    crate::viewer::launch_viewer(path, single.unwrap_or(false), face_index)
}

#[tauri::command]
pub fn set_main_drop_enabled(app: tauri::AppHandle, enabled: bool) {
    let state = app.state::<crate::file_drop::MainDropState>();
    state.set_enabled(enabled);
    state.ensure_hooked(&app);
}

#[tauri::command]
pub fn viewer_association_status() -> crate::file_assoc::FileAssociationStatus {
    crate::file_assoc::status()
}

#[tauri::command]
pub fn set_viewer_associations(
    app_name: String,
) -> Result<crate::file_assoc::FileAssociationStatus, String> {
    crate::file_assoc::set_viewer_associations(&app_name)
}

#[tauri::command]
pub fn set_viewer_association(
    ext: String,
    app_name: String,
) -> Result<crate::file_assoc::FileAssociationStatus, String> {
    crate::file_assoc::set_viewer_association(&ext, &app_name)
}

#[tauri::command]
pub fn clear_viewer_associations() -> Result<crate::file_assoc::FileAssociationStatus, String> {
    crate::file_assoc::clear_viewer_associations()
}

#[tauri::command]
pub fn clear_viewer_association(
    ext: String,
) -> Result<crate::file_assoc::FileAssociationStatus, String> {
    crate::file_assoc::clear_viewer_association(&ext)
}

#[tauri::command]
pub fn set_font_thumbnails_disabled(disabled: bool) -> Result<(), String> {
    crate::file_assoc::set_font_thumbnails_disabled(disabled)?;
    settings_store::update(|current| {
        current.disable_font_thumbnails = disabled;
    })
}

#[tauri::command]
pub fn open_default_apps_settings() -> Result<(), String> {
    crate::file_assoc::open_default_apps_settings()
}

#[tauri::command]
pub fn launch_main_app() -> Result<(), String> {
    crate::viewer::launch_main_app()
}

#[tauri::command]
pub fn take_initial_viewer_launch(
    app: tauri::AppHandle,
) -> Option<crate::viewer::ViewerInitialLaunch> {
    let state = app.state::<std::sync::Arc<crate::viewer::ViewerState>>();
    state.take_initial_launch()
}

#[tauri::command]
pub async fn pick_viewer_font(
    labels: crate::viewer::ViewerPickerLabels,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::viewer::pick_font(&labels))
        .await
        .map_err(|e| format!("Failed to open file dialog: {e}"))
}

#[tauri::command]
pub async fn pick_viewer_folder(
    labels: crate::viewer::ViewerPickerLabels,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::viewer::pick_folder(&labels))
        .await
        .map_err(|e| format!("Failed to open folder dialog: {e}"))
}

#[tauri::command]
pub async fn open_viewer_target(
    path: String,
    single: Option<bool>,
    face_index: Option<u32>,
) -> Result<crate::viewer::ViewerOpenResult, String> {
    let single = single.unwrap_or(false);
    let face_index = face_index.unwrap_or(0);
    tauri::async_runtime::spawn_blocking(move || {
        crate::viewer::open_target(&path, single, face_index)
    })
    .await
    .map_err(|e| format!("Failed to open font target: {e}"))?
}

#[tauri::command]
pub async fn inspect_viewer_font(
    path: String,
    face_index: Option<u32>,
) -> Result<crate::viewer::ViewerFontInfo, String> {
    let face_index = face_index.unwrap_or(0);
    tauri::async_runtime::spawn_blocking(move || crate::viewer::inspect_font(&path, face_index))
        .await
        .map_err(|e| format!("Failed to inspect font: {e}"))?
}

#[tauri::command]
pub async fn peek_viewer_font_name(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || crate::viewer::peek_font_name(&path))
        .await
        .ok()
        .flatten()
}

#[tauri::command]
pub async fn peek_viewer_font_names(paths: Vec<String>) -> Vec<(String, String)> {
    tauri::async_runtime::spawn_blocking(move || crate::viewer::peek_font_names(&paths))
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub fn notify_install_done(app: tauri::AppHandle) {
    let state = app.state::<std::sync::Arc<crate::install::InstallState>>();
    if state.take_installed() {
        crate::install::notify_install_done();
    }
}

#[tauri::command]
pub fn take_initial_install_paths(app: tauri::AppHandle) -> Vec<String> {
    let state = app.state::<std::sync::Arc<crate::install::InstallState>>();
    state.take_initial_paths()
}

#[tauri::command]
pub async fn pick_install_files(
    labels: crate::install::InstallPickerLabels,
) -> Result<Option<Vec<String>>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::install::pick_files(&labels))
        .await
        .map_err(|e| format!("Failed to open file dialog: {e}"))
}

#[tauri::command]
pub async fn pick_install_folder(
    labels: crate::install::InstallPickerLabels,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::install::pick_folder(&labels))
        .await
        .map_err(|e| format!("Failed to open folder dialog: {e}"))
}

#[tauri::command]
pub async fn scan_install_sources(
    paths: Vec<String>,
    is_folder: bool,
) -> Result<Vec<crate::install::InstallCandidate>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::install::scan_sources(paths, is_folder))
        .await
        .map_err(|e| format!("Failed to scan font sources: {e}"))
}

#[tauri::command]
pub async fn scan_dropped_paths(
    paths: Vec<String>,
) -> Result<Vec<crate::install::InstallCandidate>, String> {
    tauri::async_runtime::spawn_blocking(move || crate::install::scan_dropped_paths(paths))
        .await
        .map_err(|e| format!("Failed to scan dropped paths: {e}"))?
}

#[tauri::command]
pub async fn begin_install_session(app: tauri::AppHandle, as_system: bool) -> Result<(), String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<std::sync::Arc<crate::install::InstallState>>();
        crate::install::begin_session(&state, as_system)
    })
    .await
    .map_err(|e| format!("Failed to start install session: {e}"))?
}

#[tauri::command]
pub async fn install_font_item(
    app: tauri::AppHandle,
    candidate: crate::install::InstallCandidate,
    as_system: bool,
    overwrite: bool,
) -> Result<crate::install::InstallItemResult, String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<std::sync::Arc<crate::install::InstallState>>();
        crate::install::install_item(&state, &candidate, as_system, overwrite)
    })
    .await
    .map_err(|e| format!("Failed to install font: {e}"))
}

#[tauri::command]
pub async fn end_install_session(
    app: tauri::AppHandle,
    installed_count: usize,
) -> Result<(), String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<std::sync::Arc<crate::install::InstallState>>();
        crate::install::end_session(&state, installed_count);
    })
    .await
    .map_err(|e| format!("Failed to finish install session: {e}"))
}

/// 对外版本号：复用 `update::display_version`，去掉末尾 `.0` 段落。
fn display_version(version: &str) -> String {
    crate::update::display_version(version)
}
/// 诊断接口：版本、提权状态、待清理文件与受保护字体统计。
#[tauri::command]
pub fn app_info(app: tauri::AppHandle) -> AppInfo {
    let (system_count, core_count) = system_fonts::index().counts();
    AppInfo {
        version: display_version(&app.package_info().version.to_string()),
        elevated: registry::is_elevated(),
        pending: delete::pending_items(),
        system_count,
        core_count,
        system_font_dir: registry::system_font_dir().to_string_lossy().to_string(),
        user_font_dir: registry::user_font_dir().to_string_lossy().to_string(),
        config_path: crate::config::app_dir().to_string_lossy().to_string(),
        pending_path: delete::pending_file().to_string_lossy().to_string(),
    }
}

#[tauri::command]
pub fn about(app: tauri::AppHandle) -> AboutPayload {
    AboutPayload {
        version: display_version(&app.package_info().version.to_string()),
        license_name: "Apache License 2.0".to_string(),
        license_text: include_str!("../../LICENSE").to_string(),
        notice_text: include_str!("../../NOTICE").to_string(),
        third_party_text: include_str!("../../THIRD_PARTY_LICENSES.txt").to_string(),
    }
}

#[tauri::command]
pub async fn reveal_path(path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || reveal_path_sync(&path))
        .await
        .map_err(|e| format!("Unable to open File Explorer: {}", e))?
}

fn reveal_path_sync(path: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;

    let target = std::path::Path::new(path);
    if !target.exists() {
        return Err(format!("Path does not exist: {}", path));
    }

    if target.is_dir() {
        std::process::Command::new("explorer")
            .arg(target)
            .spawn()
            .map_err(|e| format!("Unable to open File Explorer: {}", e))?;
        return Ok(());
    }

    // C:\Windows\Fonts 是 Shell 虚拟文件夹：
    // 路径无法用 ILCreateFromPathW 解析，`explorer /select` 也会落到默认位置，
    // 所以系统字体直接打开「字体」文件夹。
    if crate::registry::is_in_system_font_dir(target) {
        std::process::Command::new("explorer")
            .arg("shell:Fonts")
            .spawn()
            .map_err(|e| format!("Unable to open the Fonts folder: {}", e))?;
        return Ok(());
    }

    // 其余位置（含用户字体目录）用 Shell 接口选中文件
    if select_in_explorer(path).is_ok() {
        return Ok(());
    }

    // 退路：用 raw_arg 传递 `/select,"path"`，避免路径含空格被整体加引号导致解析失败
    let escaped = path.replace('"', "");
    if std::process::Command::new("explorer")
        .raw_arg(format!("/select,\"{escaped}\""))
        .spawn()
        .is_err()
    {
        if let Some(parent) = target.parent() {
            std::process::Command::new("explorer")
                .arg(parent)
                .spawn()
                .map_err(|e| format!("Unable to open File Explorer: {}", e))?;
        }
    }
    Ok(())
}

/// 在资源管理器中选中文件；使用独立 STA 线程调用 Shell 接口。
fn select_in_explorer(path: &str) -> Result<(), String> {
    let path = path.to_owned();
    std::thread::spawn(move || unsafe { select_in_explorer_sta(&path) })
        .join()
        .map_err(|_| "Thread error".to_string())?
}

unsafe fn select_in_explorer_sta(path: &str) -> Result<(), String> {
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows_sys::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems};

    // 新线程里第一次初始化必定返回 S_OK；S_FALSE 表示已初始化过
    let hr = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);
    if hr < 0 {
        return Err(format!("COM initialization failed: {hr:#x}"));
    }
    let own_com = hr == 0;

    let wide: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let pidl = ILCreateFromPathW(wide.as_ptr());
    if pidl.is_null() {
        if own_com {
            CoUninitialize();
        }
        return Err("Unable to resolve path".to_string());
    }

    let result = SHOpenFolderAndSelectItems(pidl, 0, std::ptr::null(), 0);
    ILFree(pidl);
    if own_com {
        CoUninitialize();
    }
    if result >= 0 {
        Ok(())
    } else {
        Err(format!("Failed to open: {result:#x}"))
    }
}
/// 系统「应用模式」当前解析结果：`"light"` 或 `"dark"`。
#[tauri::command]
pub fn system_theme() -> &'static str {
    crate::theme::label(crate::theme::apps_use_light())
}

/// 读取外挂语言包（`lang/<id>.ini`），缺文件时回退内置简体中文。
#[tauri::command]
pub async fn load_language(id: String) -> Result<crate::i18n::LanguagePack, String> {
    tauri::async_runtime::spawn_blocking(move || crate::i18n::load(&id))
        .await
        .map_err(|e| format!("Failed to read language pack: {}", e))
}

/// 供前端在调试 / 支持场景中直接查看某个字体的原始注册表键。
#[tauri::command]
pub fn registry_location(scope: Scope) -> String {
    match scope {
        Scope::System => {
            format!(r"HKEY_LOCAL_MACHINE\{}", registry::FONTS_SUBKEY)
        }
        Scope::User => {
            format!(r"HKEY_CURRENT_USER\{}", registry::FONTS_SUBKEY)
        }
    }
}
/// 切换「字体禁用方式」时返回的迁移结果。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModeSwitchReport {
    pub mode: String,
    pub migrated: usize,
    pub failed: usize,
    pub errors: Vec<String>,
}

/// 当前 Windows 用户区域设置（BCP 47，例如 `zh-CN`）。
#[tauri::command]
pub fn system_locale() -> String {
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;

    let mut buffer = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(buffer.as_mut_ptr(), buffer.len() as i32) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..(len as usize - 1)])
}

/// 检测系统地区或系统时区是否为中国大陆，决定是否显示「更新来源」设置项。
#[tauri::command]
pub fn update_source_available() -> bool {
    crate::elevator::is_mainland_china_env()
}
/// 用系统默认浏览器打开外部链接（只允许 GitHub HTTPS）。
#[tauri::command]
pub async fn open_url(url: String) -> Result<(), String> {
    if !url.starts_with("https://github.com/") {
        return Err("Unsupported external link".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let operation: Vec<u16> = "open\0".encode_utf16().collect();
        let target: Vec<u16> = format!("{url}\0").encode_utf16().collect();
        let result = unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(
                std::ptr::null_mut(),
                operation.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL,
            )
        };
        if (result as isize) <= 32 {
            Err(format!("Unable to open link: {url}"))
        } else {
            Ok(())
        }
    })
    .await
    .map_err(|e| format!("Unable to open link: {e}"))?
}
/// 打开当前窗口的 DevTools（发布版需要 tauri `devtools` feature）。
#[tauri::command]
pub fn open_devtools(window: tauri::WebviewWindow) {
    window.open_devtools();
}
/// 列出可用的界面语言包（exe 同级 `lang/*.ini`）。
#[tauri::command]
pub async fn list_languages() -> Vec<crate::i18n::LanguageInfo> {
    tauri::async_runtime::spawn_blocking(crate::i18n::available)
        .await
        .unwrap_or_default()
}
/// 切换禁用方式：先恢复当前模式已停用的字体，再切到目标模式并重新停用。
#[tauri::command]
pub async fn set_disable_mode(
    _app: tauri::AppHandle,
    mode: String,
) -> Result<ModeSwitchReport, String> {
    tauri::async_runtime::spawn_blocking(move || set_disable_mode_sync(mode))
        .await
        .map_err(|err| format!("Failed to switch disable mode: {err}"))?
}

fn reapply_hidden_sync(current: &str, targets: &[FontEntry]) {
    if targets.is_empty() {
        return;
    }
    if current == "dynamic" {
        let mut users: Vec<FontEntry> = Vec::new();
        let mut systems: Vec<FontEntry> = Vec::new();
        for font in targets {
            if font.scope == Scope::User {
                users.push(font.clone());
            } else {
                systems.push(font.clone());
            }
        }
        if !users.is_empty() {
            let _ = crate::mode::disable(&users);
        }
        if !systems.is_empty() {
            let _ = inactive::set_hidden(&systems, true);
        }
    } else {
        let _ = inactive::set_hidden(targets, true);
    }
}

fn set_disable_mode_sync(mode: String) -> Result<ModeSwitchReport, String> {
    let _guard = crate::mode::lock_state()?;
    crate::preview::clear_caches();

    let mode = if mode == "dynamic" {
        "dynamic"
    } else {
        "windows"
    }
    .to_string();
    let mut current_settings = settings_store::load();
    let current = current_settings.disable_mode.clone();
    if current == mode {
        return Ok(ModeSwitchReport {
            mode,
            migrated: 0,
            failed: 0,
            errors: Vec::new(),
        });
    }

    let payload = enumerate::scan();

    // 当前模式下处于禁用状态的字体
    let disabled_ids: Vec<String> = if current == "dynamic" {
        let mut ids: Vec<String> = crate::mode::read_records_checked()?
            .into_iter()
            .map(|record| record.id)
            .collect();
        for font in &payload.fonts {
            if font.hidden && !ids.contains(&font.id) {
                ids.push(font.id.clone());
            }
        }
        ids
    } else {
        payload
            .fonts
            .iter()
            .filter(|font| font.hidden)
            .map(|font| font.id.clone())
            .collect()
    };

    // 1. 恢复当前模式已停用的字体；失败则回滚并中止切换，保持当前模式不变
    if current == "dynamic" {
        let hidden_systems: Vec<FontEntry> = payload
            .fonts
            .iter()
            .filter(|font| font.hidden)
            .cloned()
            .collect();
        if !hidden_systems.is_empty() {
            let report = inactive::set_hidden(&hidden_systems, false);
            if !report.errors.is_empty() {
                return Err(format!(
                    "Failed to restore Inactive Fonts: {}",
                    report.errors.join("; ")
                ));
            }
        }
        if let Err(err) = crate::mode::restore_all() {
            if !hidden_systems.is_empty() {
                let _ = inactive::set_hidden(&hidden_systems, true);
            }
            return Err(format!("Failed to restore isolated fonts: {}", err));
        }
    } else {
        let hidden: Vec<FontEntry> = payload
            .fonts
            .iter()
            .filter(|font| font.hidden)
            .cloned()
            .collect();
        let report = inactive::set_hidden(&hidden, false);
        if !report.errors.is_empty() {
            return Err(format!(
                "Failed to restore Inactive Fonts: {}",
                report.errors.join("; ")
            ));
        }
    }

    // 2. 重新扫描（动态恢复后字体回到注册表），按原集合在新模式下停用
    let payload = enumerate::scan();
    let targets: Vec<FontEntry> = payload
        .fonts
        .into_iter()
        .filter(|font| disabled_ids.contains(&font.id))
        .collect();

    let mut migrated = 0usize;
    if mode == "dynamic" {
        // 动态模式只处理用户作用域；系统作用域继续用 Windows 隐藏，避免切换后突然可见
        let (users, systems): (Vec<FontEntry>, Vec<FontEntry>) = targets
            .iter()
            .cloned()
            .partition(|font| font.scope == Scope::User);
        if !systems.is_empty() {
            let report = inactive::set_hidden(&systems, true);
            if !report.errors.is_empty() {
                reapply_hidden_sync(&current, &targets);
                return Err(format!(
                    "Failed to migrate system-scope fonts: {}",
                    report.errors.join("；")
                ));
            }
            migrated += report.changed;
        }
        match crate::mode::disable(&users) {
            Ok(count) => migrated += count,
            Err(err) => {
                if !systems.is_empty() {
                    let _ = inactive::set_hidden(&systems, false);
                }
                reapply_hidden_sync(&current, &targets);
                return Err(format!("Failed to switch disable mode: {}", err));
            }
        }
    } else {
        let report = inactive::set_hidden(&targets, true);
        if !report.errors.is_empty() {
            reapply_hidden_sync(&current, &targets);
            return Err(format!(
                "Failed to write Inactive Fonts: {}",
                report.errors.join("；")
            ));
        }
        migrated = report.changed;
    }

    // 3. 全部停用成功后才落盘新模式；保存失败则撤销新模式的停用
    current_settings.disable_mode = mode.clone();
    if let Err(err) = settings_store::save(&current_settings) {
        if mode == "dynamic" {
            let users: Vec<String> = targets
                .iter()
                .filter(|font| font.scope == Scope::User)
                .map(|font| font.id.clone())
                .collect();
            let _ = crate::mode::enable(&users);
            let _ = inactive::set_hidden(&targets, false);
        } else {
            let _ = inactive::set_hidden(&targets, false);
        }
        reapply_hidden_sync(&current, &targets);
        return Err(format!("Failed to write settings: {}", err));
    }

    std::thread::spawn(crate::fontchange::broadcast);

    Ok(ModeSwitchReport {
        mode,
        migrated,
        failed: disabled_ids.len().saturating_sub(migrated),
        errors: Vec::new(),
    })
}
/// 启动时对账：隔离目录里多出来的文件、清单里丢失的文件、自动合并恢复的重复安装字体数。
#[tauri::command]
pub async fn reconcile_disabled(force: Option<bool>) -> crate::mode::ReconcileReport {
    // 基础模式下不使用隔离目录，直接返回空结果，避免误报；重置流程强制完整对账
    if !force.unwrap_or(false) && crate::settings::load().disable_mode != "dynamic" {
        return crate::mode::ReconcileReport {
            extra: Vec::new(),
            missing: Vec::new(),
            reinstalled_count: 0,
        };
    }
    tauri::async_runtime::spawn_blocking(|| {
        let _guard = crate::mode::lock_state().ok();
        crate::mode::reconcile()
    })
    .await
    .unwrap_or(crate::mode::ReconcileReport {
        extra: Vec::new(),
        missing: Vec::new(),
        reinstalled_count: 0,
    })
}

/// 重置流程：恢复全部已停用字体（动态隔离 + Inactive Fonts）。
#[tauri::command]
pub async fn restore_all_fonts() -> Result<usize, String> {
    crate::preview::clear_caches();
    tauri::async_runtime::spawn_blocking(|| {
        let _guard = crate::mode::lock_state()?;
        crate::restore_fonts_for_uninstall()
    })
    .await
    .map_err(|err| format!("Failed to restore fonts: {err}"))?
}

/// 把指定的隔离字体文件移动到桌面 FontFox Uninstalled Fonts。
#[tauri::command]
pub async fn move_disabled_to_desktop(paths: Vec<String>) -> Result<usize, String> {
    crate::preview::clear_caches();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = crate::mode::lock_state()?;
        crate::move_files_to_desktop(&paths).map(|(_, count)| count)
    })
    .await
    .map_err(|err| format!("Failed to move fonts: {err}"))?
}

/// 把隔离目录里剩余字体全部移动到桌面。
#[tauri::command]
pub async fn move_quarantined_to_desktop() -> Result<usize, String> {
    crate::preview::clear_caches();
    tauri::async_runtime::spawn_blocking(|| {
        let _guard = crate::mode::lock_state()?;
        crate::move_quarantined_to_desktop().map(|(_, count)| count)
    })
    .await
    .map_err(|err| format!("Failed to move fonts: {err}"))?
}

/// 删除 `%USERPROFILE%\.FontFox\` 下的全部内容并恢复系统字体缩略图默认设置。
#[tauri::command]
pub async fn reset_user_data() -> Result<(), String> {
    crate::preview::clear_caches();
    tauri::async_runtime::spawn_blocking(|| {
        let _guard = crate::mode::lock_state()?;
        let _ = crate::file_assoc::set_font_thumbnails_disabled(false);
        crate::config::reset_app_dir()
    })
    .await
    .map_err(|err| format!("Failed to delete config directory: {err}"))?
}

/// 重启应用。
#[tauri::command]
pub fn restart_app(app: tauri::AppHandle) {
    app.restart();
}
/// 把多出来的文件收编为禁用记录。
#[tauri::command]
pub async fn adopt_disabled_files(paths: Vec<String>) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = crate::mode::lock_state()?;
        crate::mode::adopt(&paths)
    })
    .await
    .map_err(|err| format!("Failed to adopt disabled files: {err}"))?
}

/// 删除文件已丢失的清单记录。
#[tauri::command]
pub async fn drop_missing_disabled(ids: Vec<String>) -> usize {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = crate::mode::lock_state().ok();
        crate::mode::drop_missing(&ids)
    })
    .await
    .unwrap_or(0)
}

/// 删除隔离目录中未登记的额外字体文件。
#[tauri::command]
pub async fn remove_extra_disabled(paths: Vec<String>) -> Result<usize, String> {
    crate::preview::clear_caches();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = crate::mode::lock_state()?;
        crate::mode::remove_extra(&paths)
    })
    .await
    .map_err(|err| format!("Font file operation failed: {err}"))?
}
/// 详情面板所需的附加字段（按需查询，不包含在列表返回中）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FontExtras {
    pub id: String,
    pub families: Vec<String>,
    pub version: String,
    pub copyright: String,
}

#[tauri::command]
pub fn font_extras(app: tauri::AppHandle, ids: Vec<String>) -> Vec<FontExtras> {
    let state = app.state::<AppState>();
    let Ok(fonts) = state.fonts.lock() else {
        return Vec::new();
    };
    ids.iter()
        .filter_map(|id| {
            fonts
                .iter()
                .find(|font| &font.id == id)
                .map(|font| FontExtras {
                    id: font.id.clone(),
                    families: font.families.clone(),
                    version: font.version.clone(),
                    copyright: font.copyright.clone(),
                })
        })
        .collect()
}
/// 渲染一行预览样字（Rust 侧栅格化，WebView 不加载字体文件）。
///
/// `size` 是 CSS 像素字号，`dpr` 用来换算设备像素；返回 `data:image/png;base64,...`。
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn render_preview(
    path: String,
    face_index: Option<u32>,
    text: String,
    size: f32,
    color: String,
    dpr: f32,
    max_width: Option<f32>,
    max_height: Option<f32>,
    clip_width: Option<f32>,
    weight: Option<f32>,
    axes: Option<HashMap<String, f32>>,
    fresh: Option<bool>,
    fallback: Option<bool>,
) -> Result<String, String> {
    let face_index = face_index.unwrap_or(0);
    let max_width = max_width.unwrap_or(0.0);
    let max_height = max_height.unwrap_or(0.0);
    let clip_width = clip_width.unwrap_or(0.0);
    let weight = weight.unwrap_or(0.0);
    let axes = axes.unwrap_or_default();
    let fresh = fresh.unwrap_or(false);
    let fallback = fallback.unwrap_or(true);
    tauri::async_runtime::spawn_blocking(move || {
        crate::preview::render(
            &path, face_index, &text, size, &color, dpr, max_width, max_height, clip_width, weight,
            &axes, fresh, fallback,
        )
    })
    .await
    .map_err(|error| error.to_string())?
}

/// 递增字体查看器启动次数并返回递增后的计数。
#[tauri::command]
pub fn record_viewer_launch() -> Result<u32, String> {
    crate::config::increment_viewer_launch_count()
}

/// 将字体查看器启动次数清零（随「重置首次功能指引」触发）。
#[tauri::command]
pub fn reset_viewer_launch_count() -> Result<(), String> {
    crate::config::reset_viewer_launch_count()
}

/// 显示并聚焦当前窗口，同时补发 `WM_SIZE` 与重绘通知，
/// 避免隐藏初始化的 WebView2 在首帧显示或非激活态下滞留空白/透明帧。
#[tauri::command]
pub fn reveal_window(window: tauri::Window) {
    let _ = window.unminimize();
    let _ = window.show();
    if crate::take_start_maximized() {
        let _ = window.maximize();
    }
    let _ = window.set_focus();
    let is_maximized = window.is_maximized().unwrap_or(false);
    if let Ok(hwnd) = window.hwnd() {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::Graphics::Gdi::{
            RedrawWindow, RDW_ALLCHILDREN, RDW_INVALIDATE, RDW_UPDATENOW,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            GetClientRect, PostMessageW, SIZE_MAXIMIZED, SIZE_RESTORED, WM_SIZE,
        };
        unsafe {
            let mut rect: RECT = std::mem::zeroed();
            if GetClientRect(hwnd.0, &mut rect) != 0 {
                let w = (rect.right - rect.left).max(0) as usize;
                let h = (rect.bottom - rect.top).max(0) as usize;
                let lparam = ((h & 0xFFFF) << 16) | (w & 0xFFFF);
                let size_flag = if is_maximized {
                    SIZE_MAXIMIZED
                } else {
                    SIZE_RESTORED
                };
                PostMessageW(hwnd.0, WM_SIZE, size_flag as usize, lparam as isize);
            }
            RedrawWindow(
                hwnd.0,
                std::ptr::null(),
                std::ptr::null_mut(),
                RDW_INVALIDATE | RDW_UPDATENOW | RDW_ALLCHILDREN,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::display_version;

    #[test]
    fn formats_display_release_version() {
        assert_eq!(display_version("1200.0.0"), "1200");
        assert_eq!(display_version("2200.13.0"), "2200.13");
        assert_eq!(display_version("1000.1.2"), "1000.1.2");
    }
}
