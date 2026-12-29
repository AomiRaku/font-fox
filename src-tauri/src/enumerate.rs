// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 字体枚举：注册表双源 + 文件系统 + `name` 表解析。

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use rayon::prelude::*;

use crate::inactive::InactiveSet;
use crate::model::{FontEntry, FontListPayload, Protection, Scope};
use crate::ownership;
use crate::parse;
use crate::registry;
use crate::system_fonts;

struct RawEntry {
    scope: Scope,
    value_name: String,
    path: PathBuf,
}

fn is_raster_ext(path: &std::path::Path) -> bool {
    matches!(
        path.extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .as_deref(),
        Some("fon")
    )
}

fn collect_scope(scope: Scope, out: &mut Vec<RawEntry>) -> Vec<String> {
    let mut errors = Vec::new();
    match registry::read_font_values(scope) {
        Ok(values) => {
            for value in values {
                let path = registry::resolve_font_path(scope, &value.data);
                out.push(RawEntry {
                    scope,
                    value_name: value.name,
                    path,
                });
            }
        }
        Err(err) => errors.push(format!(
            "Failed to read {} font registry: {}",
            scope.as_str(),
            err
        )),
    }
    errors
}

/// 全量扫描。
///
/// 性能目标：500+ 字体在 1–2 秒内完成（解析在 rayon 线程池上并行）。
pub fn scan() -> FontListPayload {
    ownership::clear_cache();
    let mut raw: Vec<RawEntry> = Vec::new();
    let mut errors = collect_scope(Scope::System, &mut raw);
    let user_start = raw.len();
    errors.extend(collect_scope(Scope::User, &mut raw));

    // HKCU 里可能重复注册了同一份系统字体文件（同路径不同作用域），
    // 这种情况下保留系统作用域那条，避免同一字体出现两行。
    let system_paths: HashSet<String> = raw[..user_start]
        .iter()
        .map(|r| r.path.to_string_lossy().to_lowercase())
        .collect();
    raw = {
        let mut kept = Vec::with_capacity(raw.len());
        for (idx, entry) in raw.into_iter().enumerate() {
            if idx >= user_start {
                let key = entry.path.to_string_lossy().to_lowercase();
                if system_paths.contains(&key) {
                    continue;
                }
            }
            kept.push(entry);
        }
        kept
    };

    let inactive = InactiveSet::load();

    let fonts: Vec<FontEntry> = raw
        .par_iter()
        .map(|raw| {
            let display_name = registry::strip_type_suffix(&raw.value_name);
            let file_name = raw
                .path
                .file_name()
                .map(|f| f.to_string_lossy().to_string())
                .unwrap_or_default();
            let raster = is_raster_ext(&raw.path);
            let metadata = std::fs::metadata(&raw.path).ok();
            let exists = metadata.is_some();
            let size = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
            let created_at = metadata
                .as_ref()
                .and_then(|m| m.created().ok())
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            let modified_at = metadata
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| duration.as_secs())
                .unwrap_or(0);
            // 安装时间：优先创建时间，退而求其次用修改时间；都没有就是 0
            let added_at = if created_at > 0 { created_at } else { modified_at };

            let meta = if exists {
                parse::read_meta(&raw.path, &display_name)
            } else {
                None
            };

            // 系统点阵字体（.fon）沿用注册表显示名，不按内部 dfFace 合并字族，避免同族不同 DPI 文件被混为同一字族。
            let family = if raster {
                display_name.clone()
            } else {
                meta.as_ref()
                    .map(|m| m.family.clone())
                    .filter(|f| !f.is_empty())
                    .unwrap_or_else(|| display_name.clone())
            };
            let style = meta.as_ref().map(|m| m.style.clone()).unwrap_or_default();
            let full_name = if raster {
                display_name.clone()
            } else {
                meta.as_ref()
                    .map(|m| m.full_name.clone())
                    .filter(|f| !f.is_empty())
                    .unwrap_or_else(|| display_name.clone())
            };
            let families = if raster {
                vec![family.clone()]
            } else {
                meta.as_ref()
                    .map(|m| m.families.clone())
                    .filter(|f| !f.is_empty())
                    .unwrap_or_else(|| vec![family.clone()])
            };

            let shared_system_file =
                raw.scope == Scope::User && registry::is_in_system_font_dir(&raw.path);

            let mut family_names: Vec<String> = families.clone();
            family_names.push(full_name.clone());
            family_names.push(display_name.clone());

            let mut protection = if shared_system_file {
                Protection::SharedSystemFile
            } else {
                // 只有系统作用域才值得去查文件所有权（用户字体永远可删）
                let system_owned =
                    exists && raw.scope == Scope::System && ownership::is_system_owned(&raw.path);
                system_fonts::evaluate(raw.scope, system_owned, &file_name, &family_names, raster)
            };
            if !exists {
                // 文件都不在了，删除只剩清理注册表，不算危险操作。
                protection = Protection::None;
            }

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

            let mut entry = FontEntry {
                id: format!("{}:{}", raw.scope.as_str(), raw.value_name.to_lowercase()),
                value_name: raw.value_name.clone(),
                display_name,
                family,
                style,
                full_name,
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
                scope: raw.scope,
                file_name,
                path: raw.path.as_os_str().to_string_lossy().to_string(),
                exists,
                size,
                added_at,
                created_at,
                modified_at,
                format,
                outline,
                signed: meta.as_ref().map(|m| m.signed).unwrap_or(false),
                families,
                protected: protection.is_protected(),
                protection,
                hidden: false,
                requires_elevation: raw.scope == Scope::System,
                version: meta.as_ref().map(|m| m.version.clone()).unwrap_or_default(),
                copyright: meta
                    .as_ref()
                    .map(|m| m.copyright.clone())
                    .unwrap_or_default(),
            };
            entry.hidden = inactive.contains(&entry);
            entry
        })
        .collect();

    let mut fonts = dedup_same_scope_entries(fonts);

    fonts.sort_by(|a, b| {
        let ka = a.family.to_lowercase();
        let kb = b.family.to_lowercase();
        ka.cmp(&kb)
            .then_with(|| a.style.to_lowercase().cmp(&b.style.to_lowercase()))
            .then_with(|| a.value_name.cmp(&b.value_name))
    });

    FontListPayload {
        fonts,
        locked_files: errors,
    }
}

/// 同一作用域内多条注册表值指向同一现存文件且解析到同一 face 时去重，
/// 优先保留包含 `&` 的完整集合条目，其次保留更长的注册表值名；缺失文件残留项保留以便逐条清理。
fn dedup_same_scope_entries(fonts: Vec<FontEntry>) -> Vec<FontEntry> {
    fn prefer_candidate(candidate: &FontEntry, current: &FontEntry) -> bool {
        let c_amp = candidate.value_name.contains('&');
        let cur_amp = current.value_name.contains('&');
        if c_amp != cur_amp {
            return c_amp;
        }
        if candidate.value_name.len() != current.value_name.len() {
            return candidate.value_name.len() > current.value_name.len();
        }
        candidate.value_name < current.value_name
    }

    let mut out: Vec<FontEntry> = Vec::with_capacity(fonts.len());
    let mut seen: HashMap<(Scope, String, u32), usize> = HashMap::new();
    for entry in fonts {
        if !entry.exists {
            out.push(entry);
            continue;
        }
        let key = (entry.scope, entry.path.to_lowercase(), entry.face_index);
        if let Some(&idx) = seen.get(&key) {
            if prefer_candidate(&entry, &out[idx]) {
                out[idx] = entry;
            }
        } else {
            let idx = out.len();
            seen.insert(key, idx);
            out.push(entry);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(value_name: &str, path: &str, face_index: u32, exists: bool) -> FontEntry {
        FontEntry {
            id: format!("system:{}", value_name.to_lowercase()),
            value_name: value_name.to_string(),
            display_name: value_name.to_string(),
            family: "微软雅黑".to_string(),
            style: "Regular".to_string(),
            full_name: "微软雅黑".to_string(),
            language: "中文".to_string(),
            languages: vec!["中文".to_string()],
            variable: false,
            weight_min: 0,
            weight_max: 0,
            monospace: false,
            ligatures: false,
            hinting: false,
            layout_features: Vec::new(),
            axes: Vec::new(),
            face_index,
            scope: Scope::System,
            file_name: "msyh.ttc".to_string(),
            path: path.to_string(),
            exists,
            size: 1024,
            added_at: 0,
            created_at: 0,
            modified_at: 0,
            format: "TrueType Collection".to_string(),
            outline: "TrueType".to_string(),
            signed: false,
            families: vec!["微软雅黑".to_string()],
            protected: true,
            protection: Protection::System,
            hidden: false,
            requires_elevation: true,
            version: String::new(),
            copyright: String::new(),
        }
    }

    #[test]
    fn dedups_same_scope_same_file_and_face_preferring_collection_name() {
        let kept = dedup_same_scope_entries(vec![
            sample("Microsoft YaHei (TrueType)", r"C:\Windows\Fonts\msyh.ttc", 0, true),
            sample(
                "Microsoft YaHei & Microsoft YaHei UI (TrueType)",
                r"C:\WINDOWS\Fonts\MSYH.TTC",
                0,
                true,
            ),
        ]);
        assert_eq!(kept.len(), 1);
        assert_eq!(
            kept[0].value_name,
            "Microsoft YaHei & Microsoft YaHei UI (TrueType)"
        );
    }

    #[test]
    fn keeps_distinct_faces_and_missing_residue_entries() {
        let kept = dedup_same_scope_entries(vec![
            sample("Microsoft YaHei (TrueType)", r"C:\Windows\Fonts\msyh.ttc", 0, true),
            sample("Microsoft YaHei UI (TrueType)", r"C:\Windows\Fonts\msyh.ttc", 1, true),
            sample("Stale A (TrueType)", r"C:\Windows\Fonts\gone.ttf", 0, false),
            sample("Stale B (TrueType)", r"C:\Windows\Fonts\gone.ttf", 0, false),
        ]);
        assert_eq!(kept.len(), 4);
    }
}
