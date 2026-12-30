// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 动态卸载模式：注销用户字体并把文件移入隔离目录。
//! 只处理 HKCU 用户字体。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config;
use crate::model::{FontEntry, Scope};
use crate::registry;

/// 一条被隔离的字体记录（`disabled.json`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisabledRecord {
    pub id: String,
    pub value_name: String,
    pub family: String,
    pub style: String,
    pub display_name: String,
    /// 原来的字体文件路径（启用时移回这里）。
    pub source_path: String,
    /// 当前所在隔离文件的路径。
    pub quarantine_path: String,
    pub size: u64,
}

/// 隔离目录：`%USERPROFILE%\.FontFox\disabled\`
pub fn quarantine_dir() -> PathBuf {
    config::app_dir().join("disabled")
}

use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use std::sync::Mutex;

static MODE_IO_SEQ: AtomicU64 = AtomicU64::new(0);
/// 串行化所有涉及 `disabled.json` 与 `Inactive Fonts` 的读写操作。
static STATE_LOCK: Mutex<()> = Mutex::new(());

/// 获取字体停用/隔离状态全局锁。
pub fn lock_state() -> Result<std::sync::MutexGuard<'static, ()>, String> {
    STATE_LOCK
        .lock()
        .map_err(|_| "Font state lock is unavailable.".to_string())
}

/// 通知当前会话 GDI 字体表加载/卸载单个字体文件。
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

/// 清单与字体文件放在同一个目录里，便于整体搬运或删除。
fn index_file() -> PathBuf {
    quarantine_dir().join("disabled.json")
}

/// 严格读取禁用清单：文件不存在时返回空列表；存在但读取或解析失败时返回错误，避免静默清空。
pub fn read_records_checked() -> Result<Vec<DisabledRecord>, String> {
    let path = index_file();
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(format!("Unable to read disabled list: {err}")),
    };
    serde_json::from_str(&text)
        .map_err(|err| format!("Disabled list is corrupted: {err}"))
}

pub fn records() -> Vec<DisabledRecord> {
    read_records_checked().unwrap_or_default()
}

fn save(records: &[DisabledRecord]) -> Result<(), String> {
    let dir = quarantine_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|err| format!("Unable to create disabled directory: {err}"))?;
    let text = serde_json::to_string_pretty(records)
        .map_err(|err| format!("Unable to serialize disabled list: {err}"))?;
    let seq = MODE_IO_SEQ.fetch_add(1, AtomicOrdering::Relaxed);
    let tmp = dir.join(format!("disabled.{}.{seq}.tmp", std::process::id()));
    let target = dir.join("disabled.json");
    if let Err(err) = std::fs::write(&tmp, text) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Unable to write disabled list: {err}"));
    }
    if let Err(err) = std::fs::rename(&tmp, &target) {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Unable to replace disabled list: {err}"));
    }
    Ok(())
}

pub(crate) fn is_manifest_name(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return true;
    };
    name.eq_ignore_ascii_case("disabled.json") || name.to_ascii_lowercase().ends_with(".tmp")
}

/// 校验路径位于隔离目录直接子级、为普通文件且非清单/临时文件。
pub fn validate_quarantine_file(raw: &str) -> Result<PathBuf, String> {
    let dir = quarantine_dir();
    let canonical_dir = dir
        .canonicalize()
        .map_err(|err| format!("Unable to resolve disabled directory: {err}"))?;
    let canonical = PathBuf::from(raw)
        .canonicalize()
        .map_err(|err| format!("Unable to resolve disabled file: {err}"))?;
    if !canonical.is_file()
        || canonical.parent() != Some(canonical_dir.as_path())
        || is_manifest_name(&canonical)
    {
        return Err("Refusing to operate on a file outside the disabled directory".to_string());
    }
    Ok(canonical)
}

fn unique_target(file_name: &str) -> PathBuf {
    let dir = quarantine_dir();
    let stem = Path::new(file_name)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "font".to_string());
    let ext = Path::new(file_name)
        .extension()
        .map(|s| format!(".{}", s.to_string_lossy()))
        .unwrap_or_default();
    let mut candidate = dir.join(format!("{stem}{ext}"));
    let mut index = 1;
    while candidate.exists() {
        candidate = dir.join(format!("{stem}-{index}{ext}"));
        index += 1;
    }
    candidate
}

/// 同盘移动；跨盘时退回「复制 + 删除」。目标已存在时不覆盖，复制后删除失败会清掉副本。
fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if to.exists() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "destination already exists",
        ));
    }
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(_) => {
            if to.exists() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    "destination already exists",
                ));
            }
            if let Err(err) = std::fs::copy(from, to) {
                let _ = std::fs::remove_file(to);
                return Err(err);
            }
            if let Err(err) = std::fs::remove_file(from) {
                let _ = std::fs::remove_file(to);
                return Err(err);
            }
            Ok(())
        }
    }
}

/// 以删除权限试探文件是否可移动；不修改文件内容。
fn ensure_file_available(path: &Path) -> Result<(), String> {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    const SHARE_ALL: u32 = 0x0000_0007;
    let name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    match std::fs::OpenOptions::new()
        .access_mode(DELETE)
        .share_mode(SHARE_ALL)
        .open(path)
    {
        Ok(file) => {
            drop(file);
            Ok(())
        }
        Err(err) => {
            let reason = match err.raw_os_error() {
                Some(5) | Some(32) | Some(33) => "is in use or cannot be modified",
                _ => "cannot be accessed",
            };
            Err(format!("“{name}” {reason}: {err}"))
        }
    }
}

fn paths_equal(a: &Path, b: &Path) -> bool {
    let ca = a
        .canonicalize()
        .unwrap_or_else(|_| a.to_path_buf())
        .to_string_lossy()
        .to_lowercase();
    let cb = b
        .canonicalize()
        .unwrap_or_else(|_| b.to_path_buf())
        .to_string_lossy()
        .to_lowercase();
    ca == cb
}

/// 比较两个普通文件的字节内容是否完全一致（先比大小再比 SHA-256）。
pub(crate) fn files_identical(a: &Path, b: &Path) -> bool {
    let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) else {
        return false;
    };
    if !ma.is_file() || !mb.is_file() || ma.len() != mb.len() {
        return false;
    }
    if paths_equal(a, b) {
        return true;
    }
    match (
        crate::elevator::sha256_file_hex(a),
        crate::elevator::sha256_file_hex(b),
    ) {
        (Ok(ha), Ok(hb)) => ha.eq_ignore_ascii_case(&hb),
        _ => false,
    }
}

/// 去除 `unique_target` 生成的 `-2` / `-3` 重名后缀，还原基础文件名。
fn strip_dup_suffix(file_name: &str) -> Option<String> {
    let path = Path::new(file_name);
    let stem = path.file_stem()?.to_str()?;
    let ext = path.extension().and_then(|e| e.to_str());
    let (base, num) = stem.rsplit_once('-')?;
    if base.is_empty() || num.is_empty() || !num.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(match ext {
        Some(ext) if !ext.is_empty() => format!("{base}.{ext}"),
        _ => base.to_string(),
    })
}

fn canonical_lower(path: &Path) -> String {
    path.canonicalize()
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .to_lowercase()
}

/// 当前 HKCU 活跃用户字体索引（按注册表值名与规范化文件路径）。
struct ActiveUserFonts {
    by_value_name: std::collections::HashMap<String, PathBuf>,
    by_path: std::collections::HashSet<String>,
}

impl ActiveUserFonts {
    fn load() -> Self {
        let mut by_value_name = std::collections::HashMap::new();
        let mut by_path = std::collections::HashSet::new();
        for value in registry::read_font_values(Scope::User).unwrap_or_default() {
            let resolved = registry::resolve_font_path(Scope::User, &value.data);
            if resolved.is_file() {
                by_path.insert(canonical_lower(&resolved));
            }
            by_value_name.insert(value.name.to_lowercase(), resolved);
        }
        Self {
            by_value_name,
            by_path,
        }
    }
}

fn remove_quarantine_file(path: &Path) -> bool {
    if !path.exists() || std::fs::remove_file(path).is_ok() {
        return true;
    }
    // 本进程预览缓存可能仍映射该隔离文件，清空后再试一次
    crate::preview::clear_caches();
    std::fs::remove_file(path).is_ok() || !path.exists()
}

/// 清理 `disabled.json` 中的两类冗余记录，返回 `(清单是否变更, 已合并恢复的同内容字体数)`：
/// 1. 活跃用户字体中已存在字节完全一致的字体（手动重装遗留），删除冗余隔离副本并移除记录；
/// 2. 同一 `id` 的重复记录（缺失副本、同路径副本或字节完全一致的重复文件），保留主记录并清理多余副本。
fn cleanup_redundant_records_in(
    records: &mut Vec<DisabledRecord>,
    active: &ActiveUserFonts,
    ensure_registered: bool,
) -> (bool, usize) {
    let mut changed = false;
    let mut resolved_ids: std::collections::HashSet<String> = std::collections::HashSet::new();

    // 阶段 1：处理活跃用户字体中已有相同内容字体的残留记录
    let mut after_active: Vec<DisabledRecord> = Vec::with_capacity(records.len());
    for record in records.drain(..) {
        let source = PathBuf::from(&record.source_path);
        let quarantine = PathBuf::from(&record.quarantine_path);
        let active_by_name = active
            .by_value_name
            .get(&record.value_name.to_lowercase())
            .filter(|p| p.is_file());
        let active_by_source = source
            .is_file()
            .then_some(&source)
            .filter(|p| active.by_path.contains(&canonical_lower(p)));
        let has_active_entry = active_by_name.is_some() || active_by_source.is_some();

        let identical_to_active = quarantine.is_file()
            && [active_by_name, active_by_source]
                .into_iter()
                .flatten()
                .any(|active_file| {
                    !paths_equal(active_file, &quarantine)
                        && files_identical(active_file, &quarantine)
                });

        if identical_to_active {
            if remove_quarantine_file(&quarantine) {
                changed = true;
                resolved_ids.insert(record.id.to_lowercase());
                continue;
            }
        } else if !has_active_entry
            && ensure_registered
            && source.is_file()
            && quarantine.is_file()
            && !paths_equal(&source, &quarantine)
            && files_identical(&source, &quarantine)
        {
            if registry::write_font_value(Scope::User, &record.value_name, &record.source_path)
                .is_ok()
            {
                add_font_resource(&source);
                if remove_quarantine_file(&quarantine) {
                    changed = true;
                    resolved_ids.insert(record.id.to_lowercase());
                    continue;
                }
            }
        } else if !quarantine.is_file() && has_active_entry {
            changed = true;
            continue;
        }
        after_active.push(record);
    }

    // 阶段 2：按 `id` 清理重复记录（优先保留存在隔离文件的首条，字节一致的多余副本一并删除）
    let mut primary_index: std::collections::HashMap<String, usize> =
        std::collections::HashMap::new();
    for (idx, record) in after_active.iter().enumerate() {
        let key = record.id.to_lowercase();
        let cur_exists = Path::new(&record.quarantine_path).is_file();
        match primary_index.get(&key).copied() {
            None => {
                primary_index.insert(key, idx);
            }
            Some(prev) => {
                let prev_exists = Path::new(&after_active[prev].quarantine_path).is_file();
                if !prev_exists && cur_exists {
                    primary_index.insert(key, idx);
                }
            }
        }
    }

    let mut deduped: Vec<DisabledRecord> = Vec::with_capacity(after_active.len());
    for (idx, record) in after_active.iter().enumerate() {
        let key = record.id.to_lowercase();
        let keep_idx = primary_index[&key];
        if idx == keep_idx {
            deduped.push(record.clone());
            continue;
        }
        let primary_q = Path::new(&after_active[keep_idx].quarantine_path);
        let dup_q = Path::new(&record.quarantine_path);
        let primary_exists = primary_q.is_file();
        let dup_exists = dup_q.is_file();

        if !dup_exists && primary_exists {
            changed = true;
            continue;
        }
        if paths_equal(primary_q, dup_q) {
            changed = true;
            continue;
        }
        if primary_exists && dup_exists && files_identical(primary_q, dup_q) {
            if std::fs::remove_file(dup_q).is_ok() || !dup_q.exists() {
                changed = true;
                continue;
            }
        }
        // 内容不同的副本予以保留，避免误删不同版本字体
        deduped.push(record.clone());
    }

    *records = deduped;
    (changed, resolved_ids.len())
}

/// 清理隔离目录中未登记、但与用户字体目录或已登记隔离文件字节完全一致的冗余重名副本。
fn cleanup_unindexed_identical_duplicates(records: &[DisabledRecord]) {
    let dir = quarantine_dir();
    let known: std::collections::HashSet<String> = records
        .iter()
        .filter_map(|record| {
            Path::new(&record.quarantine_path)
                .file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
        })
        .collect();
    let pending = crate::delete::pending_paths();
    let user_dir = registry::user_font_dir();

    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || is_manifest_name(&path) {
            continue;
        }
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if known.contains(&file_name.to_lowercase()) {
            continue;
        }
        let canon = path
            .canonicalize()
            .unwrap_or_else(|_| path.clone())
            .to_string_lossy()
            .to_lowercase();
        if pending.contains(&canon) {
            continue;
        }

        let mut candidates: Vec<PathBuf> = vec![user_dir.join(&file_name)];
        if let Some(base_name) = strip_dup_suffix(&file_name) {
            candidates.push(user_dir.join(&base_name));
            if known.contains(&base_name.to_lowercase()) {
                candidates.push(dir.join(&base_name));
            }
        }
        let is_dup = candidates
            .iter()
            .any(|cand| cand.is_file() && !paths_equal(&path, cand) && files_identical(&path, cand));
        if is_dup {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// 禁用：移文件 → 删注册表值。先做预检；执行中任何一步失败，回滚本次已做的全部改动并返回错误。
pub fn disable(entries: &[FontEntry]) -> Result<usize, String> {
    let mut records = read_records_checked()?;
    let active_fonts = ActiveUserFonts::load();
    let (cleaned, _) = cleanup_redundant_records_in(&mut records, &active_fonts, false);
    if cleaned {
        save(&records)?;
    }
    let existing_ids: std::collections::HashSet<String> =
        records.iter().map(|r| r.id.clone()).collect();
    let quarantine_root = quarantine_dir()
        .canonicalize()
        .unwrap_or_else(|_| quarantine_dir());

    // 收集批次外其他注册表条目引用的规范化路径，防止隔离多 face `.ttc`/`.otc` 共享文件破坏未停用条目
    let batch_keys: std::collections::HashSet<(Scope, String)> = entries
        .iter()
        .map(|entry| (entry.scope, entry.value_name.to_lowercase()))
        .collect();
    let mut external_referenced_paths: std::collections::HashSet<String> =
        std::collections::HashSet::new();
    for scope in [Scope::User, Scope::System] {
        let Ok(values) = registry::read_font_values(scope) else {
            continue;
        };
        for value in values {
            if batch_keys.contains(&(scope, value.name.to_lowercase())) {
                continue;
            }
            let resolved = registry::resolve_font_path(scope, &value.data);
            let norm = resolved
                .canonicalize()
                .unwrap_or(resolved)
                .to_string_lossy()
                .to_lowercase();
            external_referenced_paths.insert(norm);
        }
    }

    // 去重并过滤已在禁用清单中的条目；同一批次内禁止重复隔离同一个共享文件（如多 face .ttc）
    let mut seen_ids: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut seen_paths: std::collections::HashSet<String> = std::collections::HashSet::new();
    let mut unique_entries: Vec<&FontEntry> = Vec::with_capacity(entries.len());
    let mut preflight: Vec<String> = Vec::new();
    for entry in entries {
        if !seen_ids.insert(entry.id.clone()) {
            continue;
        }
        if entry.scope != Scope::User {
            preflight.push(format!(
                "“{}” is in system scope; dynamic mode does not support it",
                entry.family
            ));
            continue;
        }
        let source = PathBuf::from(&entry.path);
        if !source.is_file() {
            preflight.push(format!("Font file for “{}” does not exist", entry.family));
            continue;
        }
        if let Ok(canon) = source.canonicalize() {
            if canon.starts_with(&quarantine_root) {
                continue;
            }
            if existing_ids.contains(&entry.id) {
                preflight.push(format!(
                    "“{}” already has a different disabled copy in the disabled folder",
                    entry.family
                ));
                continue;
            }
            let path_key = canon.to_string_lossy().to_lowercase();
            if external_referenced_paths.contains(&path_key) {
                preflight.push(format!(
                    "“{}” shares a font collection file with another active font",
                    entry.family
                ));
                continue;
            }
            if !seen_paths.insert(path_key) {
                preflight.push(format!(
                    "“{}” shares a font collection file with another item in this batch",
                    entry.family
                ));
                continue;
            }
        } else if existing_ids.contains(&entry.id) {
            continue;
        }
        if let Err(err) = ensure_file_available(&source) {
            preflight.push(err);
            continue;
        }
        unique_entries.push(entry);
    }
    if !preflight.is_empty() {
        return Err(preflight.join("；"));
    }
    if unique_entries.is_empty() {
        return Ok(0);
    }

    let mut applied: Vec<DisabledRecord> = Vec::new();

    for entry in unique_entries {
        let source = PathBuf::from(&entry.path);
        let target = unique_target(&entry.file_name);
        remove_font_resource(&source);
        if let Err(err) = move_file(&source, &target) {
            add_font_resource(&source);
            rollback_disable(&applied);
            return Err(format!(
                "Failed to move “{}”: {}; changes were rolled back",
                entry.family, err
            ));
        }
        if let Err(err) = registry::delete_font_value(entry.scope, &entry.value_name) {
            let _ = move_file(&target, &source);
            add_font_resource(&source);
            rollback_disable(&applied);
            return Err(format!("{}; changes were rolled back", err));
        }
        applied.push(DisabledRecord {
            id: entry.id.clone(),
            value_name: entry.value_name.clone(),
            family: entry.family.clone(),
            style: entry.style.clone(),
            display_name: entry.display_name.clone(),
            source_path: entry.path.clone(),
            quarantine_path: target.to_string_lossy().to_string(),
            size: entry.size,
        });
    }

    records.extend(applied.iter().cloned());
    if let Err(err) = save(&records) {
        rollback_disable(&applied);
        return Err(err);
    }
    Ok(applied.len())
}

/// 回滚本次已禁用的字体：文件移回原路径，并写回注册表值。
fn rollback_disable(applied: &[DisabledRecord]) {
    for record in applied.iter().rev() {
        let source = PathBuf::from(&record.source_path);
        let quarantine = PathBuf::from(&record.quarantine_path);
        let _ = move_file(&quarantine, &source);
        let _ = registry::write_font_value(Scope::User, &record.value_name, &record.source_path);
        add_font_resource(&source);
    }
}

/// 启用：文件移回原位 → 写回注册表值。任一失败时回滚本次已恢复的条目并返回错误。
pub fn enable(ids: &[String]) -> Result<usize, String> {
    let mut records = read_records_checked()?;
    let mut unique_ids: Vec<String> = Vec::with_capacity(ids.len());
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        if seen.insert(id.clone()) {
            unique_ids.push(id.clone());
        }
    }

    let missing: Vec<String> = unique_ids
        .iter()
        .filter(|id| !records.iter().any(|record| &record.id == *id))
        .cloned()
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "The following fonts are not in the isolation list: {}",
            missing.join("、")
        ));
    }

    let mut preflight: Vec<String> = Vec::new();
    let mut already_identical: std::collections::HashSet<String> =
        std::collections::HashSet::new();
    for id in &unique_ids {
        let Some(record) = records.iter().find(|record| &record.id == id) else {
            continue;
        };
        let quarantine = PathBuf::from(&record.quarantine_path);
        let source = PathBuf::from(&record.source_path);
        if !quarantine.is_file() {
            preflight.push(format!(
                "Isolated font file for “{}” does not exist",
                record.family
            ));
            continue;
        }
        if source.exists() {
            if files_identical(&quarantine, &source) {
                already_identical.insert(id.clone());
            } else {
                preflight.push(format!(
                    "Original font path for “{}” is already occupied",
                    record.family
                ));
                continue;
            }
        }
        if let Err(err) = ensure_file_available(&quarantine) {
            preflight.push(err);
        }
    }
    if !preflight.is_empty() {
        return Err(preflight.join("；"));
    }

    let mut applied: Vec<DisabledRecord> = Vec::new();
    let mut restored_count = 0usize;
    for id in &unique_ids {
        let Some(position) = records.iter().position(|record| &record.id == id) else {
            continue;
        };
        let record = records[position].clone();
        let source = PathBuf::from(&record.source_path);
        let quarantine = PathBuf::from(&record.quarantine_path);

        if already_identical.contains(id) {
            if let Err(err) =
                registry::write_font_value(Scope::User, &record.value_name, &record.source_path)
            {
                rollback_enable(&applied);
                return Err(format!("{}; changes were rolled back", err));
            }
            add_font_resource(&source);
            if !paths_equal(&quarantine, &source) {
                let _ = std::fs::remove_file(&quarantine);
            }
            records.remove(position);
            restored_count += 1;
            continue;
        }

        if let Err(err) = move_file(&quarantine, &source) {
            rollback_enable(&applied);
            return Err(format!(
                "Failed to restore “{}”: {}; changes were rolled back",
                record.family, err
            ));
        }
        if let Err(err) =
            registry::write_font_value(Scope::User, &record.value_name, &record.source_path)
        {
            let _ = move_file(&source, &quarantine);
            rollback_enable(&applied);
            return Err(format!("{}; changes were rolled back", err));
        }
        add_font_resource(&source);
        applied.push(record);
        records.remove(position);
        restored_count += 1;
    }

    // 顺带清理同一 `id` 下残留的重复记录
    let active_fonts = ActiveUserFonts::load();
    cleanup_redundant_records_in(&mut records, &active_fonts, false);

    if let Err(err) = save(&records) {
        rollback_enable(&applied);
        return Err(err);
    }
    Ok(restored_count)
}

/// 回滚本次已恢复的字体：删掉刚写回的注册表值，并把文件放回隔离目录。
fn rollback_enable(applied: &[DisabledRecord]) {
    for record in applied.iter().rev() {
        let source = PathBuf::from(&record.source_path);
        let quarantine = PathBuf::from(&record.quarantine_path);
        remove_font_resource(&source);
        let _ = registry::delete_font_value(Scope::User, &record.value_name);
        let _ = move_file(&source, &quarantine);
    }
}
/// 查询若干 id 对应的隔离文件路径（删除隔离中的字体时使用真实路径）。
pub fn quarantine_paths(ids: &[String]) -> std::collections::HashMap<String, String> {
    records()
        .into_iter()
        .filter(|record| ids.iter().any(|id| id == &record.id))
        .map(|record| (record.id, record.quarantine_path))
        .collect()
}

/// 删除隔离目录中未登记的额外字体文件；只允许删除隔离目录内且不在禁用清单中的普通文件。
pub fn remove_extra(paths: &[String]) -> Result<usize, String> {
    let known: std::collections::HashSet<String> = read_records_checked()?
        .into_iter()
        .filter_map(|record| {
            Path::new(&record.quarantine_path)
                .file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
        })
        .collect();
    let mut removed = 0usize;
    for raw in paths {
        let canonical = match validate_quarantine_file(raw) {
            Ok(path) => path,
            Err(_) if !Path::new(raw).exists() => continue,
            Err(err) => return Err(err),
        };
        let file_key = canonical
            .file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if known.contains(&file_key) {
            return Err("Refusing to delete a font file that is registered in disabled.json".to_string());
        }
        match std::fs::remove_file(&canonical) {
            Ok(()) => removed += 1,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => {
                return Err(format!(
                    "Failed to delete {}: {err}",
                    canonical.file_name().unwrap_or_default().to_string_lossy()
                ));
            }
        }
    }
    Ok(removed)
}

/// 恢复全部隔离字体（切换模式 / 卸载 / 重置前调用）。
/// 先自动清理同内容已安装残留与重复记录，再逐条尽力恢复其余字体；
/// 仅将真正失败的条目保留在清单中并报错，避免单条冲突阻断全部字体恢复。
pub fn restore_all() -> Result<usize, String> {
    let mut records = read_records_checked()?;
    let active_fonts = ActiveUserFonts::load();
    let (cleaned, mut restored) = cleanup_redundant_records_in(&mut records, &active_fonts, true);
    if cleaned {
        save(&records)?;
    }

    let mut remaining_records: Vec<DisabledRecord> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    let mut list_changed = false;

    for record in records {
        let source = PathBuf::from(&record.source_path);
        let quarantine = PathBuf::from(&record.quarantine_path);

        if !quarantine.is_file() {
            if source.is_file() {
                if registry::write_font_value(Scope::User, &record.value_name, &record.source_path)
                    .is_ok()
                {
                    add_font_resource(&source);
                    restored += 1;
                    list_changed = true;
                    continue;
                }
            }
            errors.push(format!(
                "Isolated font file for “{}” does not exist",
                record.family
            ));
            remaining_records.push(record);
            continue;
        }

        if source.exists() {
            if files_identical(&quarantine, &source) {
                match registry::write_font_value(
                    Scope::User,
                    &record.value_name,
                    &record.source_path,
                ) {
                    Ok(()) => {
                        add_font_resource(&source);
                        if !paths_equal(&quarantine, &source) {
                            let _ = std::fs::remove_file(&quarantine);
                        }
                        restored += 1;
                        list_changed = true;
                    }
                    Err(err) => {
                        errors.push(err);
                        remaining_records.push(record);
                    }
                }
                continue;
            }
            errors.push(format!(
                "Original font path for “{}” is already occupied",
                record.family
            ));
            remaining_records.push(record);
            continue;
        }

        if let Err(err) = ensure_file_available(&quarantine) {
            errors.push(err);
            remaining_records.push(record);
            continue;
        }
        if let Err(err) = move_file(&quarantine, &source) {
            errors.push(format!("Failed to restore “{}”: {}", record.family, err));
            remaining_records.push(record);
            continue;
        }
        if let Err(err) =
            registry::write_font_value(Scope::User, &record.value_name, &record.source_path)
        {
            let _ = move_file(&source, &quarantine);
            errors.push(err);
            remaining_records.push(record);
            continue;
        }
        add_font_resource(&source);
        restored += 1;
        list_changed = true;
    }

    if list_changed {
        save(&remaining_records)?;
    }

    cleanup_unindexed_identical_duplicates(&remaining_records);

    let known: std::collections::HashSet<String> = remaining_records
        .iter()
        .filter_map(|record| {
            Path::new(&record.quarantine_path)
                .file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
        })
        .collect();
    let pending = crate::delete::pending_paths();
    let mut unindexed = 0usize;
    if let Ok(entries) = std::fs::read_dir(quarantine_dir()) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() || is_manifest_name(&path) {
                continue;
            }
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default();
            if known.contains(&name) {
                continue;
            }
            let canon = path
                .canonicalize()
                .unwrap_or_else(|_| path.clone())
                .to_string_lossy()
                .to_lowercase();
            if pending.contains(&canon) {
                continue;
            }
            unindexed += 1;
        }
    }
    if unindexed > 0 {
        errors.push(format!(
            "{unindexed} unindexed font file(s) remain in the disabled directory"
        ));
    }

    if !errors.is_empty() {
        return Err(errors.join("；"));
    }
    Ok(restored)
}

/// 把隔离中的字体拼成 `FontEntry`，让列表里仍能看到并重新启用它们。
pub fn merged_entries(fonts: &mut Vec<FontEntry>) {
    for record in records() {
        if fonts.iter().any(|font| font.id == record.id) {
            continue;
        }
        let path = PathBuf::from(&record.quarantine_path);
        let file_meta = std::fs::metadata(&path).ok();
        let exists = file_meta.as_ref().map(|m| m.is_file()).unwrap_or(false);
        let size = if record.size > 0 {
            record.size
        } else {
            file_meta.as_ref().map(|meta| meta.len()).unwrap_or(0)
        };
        let created_at = file_meta
            .as_ref()
            .and_then(|m| m.created().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let modified_at = file_meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let added_at = if created_at > 0 { created_at } else { modified_at };
        let raster = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| ext.eq_ignore_ascii_case("fon"))
            .unwrap_or(false);
        // 隔离文件仍可解析；恢复可变字体轴、语言等元信息，避免停用后被当成普通字体。
        let meta = if exists && !raster {
            crate::parse::read_meta(&path, &record.display_name)
        } else {
            None
        };
        let language = meta
            .as_ref()
            .map(|m| m.language.clone())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| "未知".to_string());
        let format = if raster {
            "Raster".to_string()
        } else {
            meta.as_ref()
                .map(|m| m.format.clone())
                .unwrap_or_else(|| "Unknown".to_string())
        };
        let outline = if raster {
            "Raster".to_string()
        } else {
            meta.as_ref().map(|m| m.outline.clone()).unwrap_or_default()
        };
        fonts.push(FontEntry {
            id: record.id.clone(),
            value_name: record.value_name.clone(),
            display_name: record.display_name.clone(),
            family: record.family.clone(),
            style: meta
                .as_ref()
                .map(|m| m.style.clone())
                .filter(|style| !style.is_empty())
                .unwrap_or_else(|| record.style.clone()),
            full_name: meta
                .as_ref()
                .map(|m| m.full_name.clone())
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| record.display_name.clone()),
            language,
            languages: meta
                .as_ref()
                .map(|m| m.languages.clone())
                .unwrap_or_default(),
            variable: meta.as_ref().map(|m| m.variable).unwrap_or(false),
            weight_min: meta.as_ref().map(|m| m.weight_min).unwrap_or(0),
            weight_max: meta.as_ref().map(|m| m.weight_max).unwrap_or(0),
            monospace: meta.as_ref().map(|m| m.monospace).unwrap_or(false),
            ligatures: meta.as_ref().map(|m| m.ligatures).unwrap_or(false),
            hinting: meta.as_ref().map(|m| m.hinting).unwrap_or(false),
            layout_features: meta
                .as_ref()
                .map(|m| m.layout_features.clone())
                .unwrap_or_default(),
            axes: meta.as_ref().map(|m| m.axes.clone()).unwrap_or_default(),
            face_index: meta.as_ref().map(|m| m.face_index).unwrap_or(0),
            scope: Scope::User,
            file_name: path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default(),
            path: record.quarantine_path.clone(),
            exists,
            size,
            added_at,
            created_at,
            modified_at,
            format,
            outline,
            signed: meta.as_ref().map(|m| m.signed).unwrap_or(false),
            families: meta
                .as_ref()
                .map(|m| m.families.clone())
                .unwrap_or_default(),
            protected: false,
            protection: crate::model::Protection::None,
            hidden: true,
            requires_elevation: false,
            version: meta.as_ref().map(|m| m.version.clone()).unwrap_or_default(),
            copyright: meta
                .as_ref()
                .map(|m| m.copyright.clone())
                .unwrap_or_default(),
        });
    }
}
/// 隔离目录里多出来的文件（不在 `disabled.json` 里）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtraFile {
    pub path: String,
    pub file_name: String,
    pub family: String,
    pub style: String,
}

/// 对账结果：目录里多出来的文件 / 清单里少掉的文件 / 自动合并恢复的手动重复安装字体数。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconcileReport {
    pub extra: Vec<ExtraFile>,
    pub missing: Vec<DisabledRecord>,
    pub reinstalled_count: usize,
}

/// 用清单与隔离目录对账（启动时调用），同时自动清理重复与已重装的同内容冗余隔离副本。
pub fn reconcile() -> ReconcileReport {
    let mut records = match read_records_checked() {
        Ok(list) => list,
        Err(_) => records(),
    };
    let active_fonts = ActiveUserFonts::load();
    let (cleaned, reinstalled_count) =
        cleanup_redundant_records_in(&mut records, &active_fonts, false);
    if cleaned {
        let _ = save(&records);
    }
    cleanup_unindexed_identical_duplicates(&records);

    let dir = quarantine_dir();
    let mut extra: Vec<ExtraFile> = Vec::new();

    let known: std::collections::HashSet<String> = records
        .iter()
        .filter_map(|record| {
            Path::new(&record.quarantine_path)
                .file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
        })
        .collect();
    let pending = crate::delete::pending_paths();

    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            // 清单与写入临时文件不算字体
            if is_manifest_name(&path) {
                continue;
            }
            let file_name = path
                .file_name()
                .map(|name| name.to_string_lossy().to_string())
                .unwrap_or_default();
            if known.contains(&file_name.to_lowercase()) {
                continue;
            }
            let canon = path
                .canonicalize()
                .unwrap_or_else(|_| path.clone())
                .to_string_lossy()
                .to_lowercase();
            if pending.contains(&canon) {
                continue;
            }
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let meta = crate::parse::read_meta(&path, &stem);
            extra.push(ExtraFile {
                path: path.to_string_lossy().to_string(),
                file_name,
                family: meta
                    .as_ref()
                    .map(|m| m.family.clone())
                    .filter(|f| !f.is_empty())
                    .unwrap_or(stem),
                style: meta.map(|m| m.style).unwrap_or_default(),
            });
        }
    }

    let missing: Vec<DisabledRecord> = records
        .into_iter()
        .filter(|record| !Path::new(&record.quarantine_path).is_file())
        .collect();

    ReconcileReport {
        extra,
        missing,
        reinstalled_count,
    }
}

/// 把多出来的文件收编成禁用记录（仅限隔离目录内文件，原路径按用户字体目录 + 文件名推断）。
pub fn adopt(paths: &[String]) -> Result<usize, String> {
    let mut records = read_records_checked()?;
    let mut known_files: std::collections::HashSet<String> = records
        .iter()
        .filter_map(|record| {
            Path::new(&record.quarantine_path)
                .file_name()
                .map(|name| name.to_string_lossy().to_lowercase())
        })
        .collect();
    let mut added = 0usize;
    for raw in paths {
        let canonical = validate_quarantine_file(raw)?;
        let file_name = canonical
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        if !known_files.insert(file_name.to_lowercase()) {
            continue;
        }
        let stem = canonical
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        let meta = crate::parse::read_meta(&canonical, &stem);
        let family = meta
            .as_ref()
            .map(|m| m.family.clone())
            .filter(|f| !f.is_empty())
            .unwrap_or_else(|| stem.clone());
        let style = meta.as_ref().map(|m| m.style.clone()).unwrap_or_default();
        let base_value = if style.is_empty() {
            format!("{} (TrueType)", family)
        } else {
            format!("{} {} (TrueType)", family, style)
        };
        let mut value_name = base_value.clone();
        let mut id = format!("user:{}", value_name.to_lowercase());
        if records.iter().any(|record| record.id == id) {
            let disambiguated = format!("{} [{}] (TrueType)", base_value.trim_end_matches(" (TrueType)"), stem);
            value_name = disambiguated;
            id = format!("user:{}", value_name.to_lowercase());
            let mut suffix = 2usize;
            while records.iter().any(|record| record.id == id) {
                value_name = format!(
                    "{} [{}-{}] (TrueType)",
                    base_value.trim_end_matches(" (TrueType)"),
                    stem,
                    suffix
                );
                id = format!("user:{}", value_name.to_lowercase());
                suffix += 1;
            }
        }
        let source_path = crate::registry::user_font_dir().join(&file_name);
        let stored_path = quarantine_dir().join(&file_name);
        records.push(DisabledRecord {
            id,
            value_name,
            family,
            style,
            display_name: stem,
            source_path: source_path.to_string_lossy().to_string(),
            quarantine_path: stored_path.to_string_lossy().to_string(),
            size: std::fs::metadata(&canonical).map(|meta| meta.len()).unwrap_or(0),
        });
        added += 1;
    }
    if added > 0 {
        save(&records)?;
    }
    Ok(added)
}

/// 删除文件已丢失的记录（用户确认后调用）。
pub fn drop_missing(ids: &[String]) -> usize {
    let Ok(mut records) = read_records_checked() else {
        return 0;
    };
    let before = records.len();
    records.retain(|record| !ids.iter().any(|id| id == &record.id));
    let removed = before - records.len();
    if removed > 0 {
        let _ = save(&records);
    }
    removed
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    #[test]
    fn probes_unlocked_and_locked_files() {
        let path = std::env::temp_dir().join(format!(
            "fontfox-mode-lock-{}-{}.tmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::write(&path, b"x").expect("write fixture");
        assert!(ensure_file_available(&path).is_ok());

        let locked = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .expect("lock fixture");
        assert!(ensure_file_available(&path).is_err());
        drop(locked);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn move_file_does_not_overwrite_existing_target() {
        let base = std::env::temp_dir().join(format!(
            "fontfox-mode-move-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&base).expect("create fixture dir");
        let source = base.join("source.ttf");
        let target = base.join("target.ttf");
        std::fs::write(&source, b"source").expect("write source");
        std::fs::write(&target, b"target").expect("write target");

        assert!(move_file(&source, &target).is_err());
        assert_eq!(std::fs::read(&source).expect("read source"), b"source");
        assert_eq!(std::fs::read(&target).expect("read target"), b"target");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn cleans_duplicate_and_already_installed_identical_records() {
        let base = std::env::temp_dir().join(format!(
            "fontfox-mode-dedup-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|time| time.as_nanos())
                .unwrap_or(0)
        ));
        let fonts_dir = base.join("fonts");
        let disabled_dir = base.join("disabled");
        std::fs::create_dir_all(&fonts_dir).unwrap();
        std::fs::create_dir_all(&disabled_dir).unwrap();

        // 1. 原路径已有字节完全一致的活跃字体 + 两条重复隔离副本
        let active_a = fonts_dir.join("A.ttf");
        let q_a1 = disabled_dir.join("A.ttf");
        let q_a2 = disabled_dir.join("A-2.ttf");
        std::fs::write(&active_a, b"same-font-a").unwrap();
        std::fs::write(&q_a1, b"same-font-a").unwrap();
        std::fs::write(&q_a2, b"same-font-a").unwrap();

        // 2. 未在活跃目录、但清单内有两条字节完全一致的重复记录
        let q_b1 = disabled_dir.join("B.ttf");
        let q_b2 = disabled_dir.join("B-2.ttf");
        std::fs::write(&q_b1, b"same-font-b").unwrap();
        std::fs::write(&q_b2, b"same-font-b").unwrap();

        // 3. 原路径存在不同内容的活跃字体，隔离副本内容不同：必须保留避免丢数据
        let active_c = fonts_dir.join("C.ttf");
        let q_c = disabled_dir.join("C.ttf");
        std::fs::write(&active_c, b"new-version-c").unwrap();
        std::fs::write(&q_c, b"old-version-c").unwrap();

        // 4. 活跃注册表使用不同文件名但字节一致（手动从改名文件重装）
        let active_d = fonts_dir.join("D_copy.ttf");
        let q_d = disabled_dir.join("D.ttf");
        std::fs::write(&active_d, b"same-font-d").unwrap();
        std::fs::write(&q_d, b"same-font-d").unwrap();

        // 5. 活跃注册表使用不同值名但指向相同原路径且字节一致
        let active_e = fonts_dir.join("E.ttf");
        let q_e = disabled_dir.join("E.ttf");
        std::fs::write(&active_e, b"same-font-e").unwrap();
        std::fs::write(&q_e, b"same-font-e").unwrap();

        let make_rec = |id: &str, val: &str, src: &Path, q: &Path| DisabledRecord {
            id: id.to_string(),
            value_name: val.to_string(),
            family: val.to_string(),
            style: "Regular".to_string(),
            display_name: val.to_string(),
            source_path: src.to_string_lossy().to_string(),
            quarantine_path: q.to_string_lossy().to_string(),
            size: 11,
        };

        let mut list = vec![
            make_rec("user:a", "A (TrueType)", &active_a, &q_a2),
            make_rec("user:a", "A (TrueType)", &active_a, &q_a1),
            make_rec("user:b", "B (TrueType)", &fonts_dir.join("B.ttf"), &q_b1),
            make_rec("user:b", "B (TrueType)", &fonts_dir.join("B.ttf"), &q_b2),
            make_rec("user:c", "C (TrueType)", &active_c, &q_c),
            make_rec("user:d", "D (TrueType)", &fonts_dir.join("D.ttf"), &q_d),
            make_rec("user:e-old", "E Old (TrueType)", &active_e, &q_e),
        ];

        let mut by_value_name = std::collections::HashMap::new();
        by_value_name.insert("a (truetype)".to_string(), active_a.clone());
        by_value_name.insert("c (truetype)".to_string(), active_c.clone());
        by_value_name.insert("d (truetype)".to_string(), active_d.clone());
        by_value_name.insert("e localized (truetype)".to_string(), active_e.clone());
        let by_path: std::collections::HashSet<String> = [&active_a, &active_c, &active_d, &active_e]
            .into_iter()
            .map(|p| canonical_lower(p))
            .collect();
        let active = ActiveUserFonts {
            by_value_name,
            by_path,
        };

        let (changed, resolved) = cleanup_redundant_records_in(&mut list, &active, false);
        assert!(changed);
        assert_eq!(resolved, 3);
        assert!(!q_a1.exists());
        assert!(!q_a2.exists());
        assert!(q_b1.exists());
        assert!(!q_b2.exists());
        assert!(q_c.exists());
        assert!(!q_d.exists());
        assert!(!q_e.exists());

        let remaining_ids: Vec<&str> = list.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(remaining_ids, vec!["user:b", "user:c"]);
        assert_eq!(strip_dup_suffix("小米兰亭Pro-2.ttf").as_deref(), Some("小米兰亭Pro.ttf"));
        assert_eq!(strip_dup_suffix("MiSans-Regular.ttf"), None);

        let _ = std::fs::remove_dir_all(&base);
    }
}
