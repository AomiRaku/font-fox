// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! `Inactive Fonts` 位于 HKCU，类型为 `REG_MULTI_SZ`。
//! 写入家族名；读取时按家族名、完整名、注册表值名或文件名匹配。

use std::collections::HashSet;

use crate::model::{FontEntry, HiddenReport};
use crate::registry::{read_inactive_fonts, write_inactive_fonts};
use crate::system_fonts::normalize;

/// `Inactive Fonts` 归一化后的查找集合。
#[derive(Debug, Clone, Default)]
pub struct InactiveSet {
    keys: HashSet<String>,
}

impl InactiveSet {
    pub fn load() -> Self {
        let raw = read_inactive_fonts().unwrap_or_default();
        let keys = raw
            .iter()
            .map(|s| normalize(s))
            .filter(|s| !s.is_empty())
            .collect();
        Self { keys }
    }

    /// 仅匹配单个样式的候选键（排除纯家族名，避免牵连同族其他样式）。
    fn style_keys_from(
        family: &str,
        display_name: &str,
        full_name: &str,
        file_name: &str,
    ) -> Vec<String> {
        let family_key = normalize(family);
        let mut out = Vec::with_capacity(3);
        for value in [display_name, full_name] {
            let key = normalize(value);
            if !key.is_empty() && key != family_key && !out.contains(&key) {
                out.push(key);
            }
        }
        let file_key = normalize(file_name);
        if !file_key.is_empty() && !out.contains(&file_key) {
            out.push(file_key);
        }
        out
    }

    fn style_keys(entry: &FontEntry) -> Vec<String> {
        Self::style_keys_from(
            &entry.family,
            &entry.display_name,
            &entry.full_name,
            &entry.file_name,
        )
    }

    /// 用于比对的候选键：样式键 + 兼容系统设置的家族名键。
    fn candidate_keys_from(
        family: &str,
        display_name: &str,
        full_name: &str,
        file_name: &str,
    ) -> Vec<String> {
        let mut out = Self::style_keys_from(family, display_name, full_name, file_name);
        let family_key = normalize(family);
        if !family_key.is_empty() && !out.contains(&family_key) {
            out.push(family_key);
        }
        out
    }

    fn candidate_keys(entry: &FontEntry) -> Vec<String> {
        Self::candidate_keys_from(
            &entry.family,
            &entry.display_name,
            &entry.full_name,
            &entry.file_name,
        )
    }

    pub fn contains_meta(
        &self,
        family: &str,
        display_name: &str,
        full_name: &str,
        file_name: &str,
    ) -> bool {
        if self.keys.is_empty() {
            return false;
        }
        Self::candidate_keys_from(family, display_name, full_name, file_name)
            .iter()
            .any(|k| self.keys.contains(k))
    }

    pub fn contains(&self, entry: &FontEntry) -> bool {
        if self.keys.is_empty() {
            return false;
        }
        Self::candidate_keys(entry)
            .iter()
            .any(|k| self.keys.contains(k))
    }

    /// 隐藏时写入单个样式的唯一标识：优先取与家族名不同的展示名 / 完整名称，其次取文件名，
    /// 避免把家族名写入 Inactive Fonts 导致同族全部样式被连带隐藏。
    fn identifier_for(entry: &FontEntry) -> String {
        let family_key = normalize(&entry.family);
        for value in [&entry.display_name, &entry.full_name] {
            let trimmed = value.trim();
            if !trimmed.is_empty() && normalize(trimmed) != family_key {
                return trimmed.to_string();
            }
        }
        let file = entry.file_name.trim();
        if !file.is_empty() {
            return file.to_string();
        }
        for value in [&entry.display_name, &entry.full_name] {
            let trimmed = value.trim();
            if !trimmed.is_empty() {
                return trimmed.to_string();
            }
        }
        entry.id.clone()
    }
}

/// 计算隐藏 / 显示后的新列表，并与当前值比较后写回。
fn apply<F>(mutate: F) -> Result<usize, String>
where
    F: FnOnce(&mut Vec<String>) -> usize,
{
    let mut items = read_inactive_fonts()?;
    let before = items.len();
    let changed = mutate(&mut items);
    if changed == 0 && items.len() == before {
        return Ok(0);
    }
    items.retain(|s| !s.trim().is_empty());
    write_inactive_fonts(&items)?;
    Ok(changed)
}

/// 把给定字体标记为隐藏。返回实际新增的条目数。
pub fn hide(entries: &[FontEntry]) -> Result<usize, String> {
    let mut wanted: Vec<String> = Vec::new();
    for entry in entries {
        let id = InactiveSet::identifier_for(entry);
        if !wanted.iter().any(|w| normalize(w) == normalize(&id)) {
            wanted.push(id);
        }
    }

    apply(|items| {
        let existing: HashSet<String> = items.iter().map(|s| normalize(s)).collect();
        let mut added = 0;
        for id in &wanted {
            if !existing.contains(&normalize(id)) {
                items.push(id.clone());
                added += 1;
            }
        }
        added
    })
}

/// 把给定字体从隐藏列表移除。返回实际移除的条目数。
/// 同时清除命中的样式级键与家族名键，避免二者并存时只删其一导致字重仍保持隐藏。
pub fn show(entries: &[FontEntry]) -> Result<usize, String> {
    let style_sets: Vec<Vec<String>> = entries.iter().map(InactiveSet::style_keys).collect();
    let family_keys: Vec<String> = entries
        .iter()
        .map(|entry| normalize(&entry.family))
        .collect();

    apply(|items| {
        let before = items.len();
        let existing: HashSet<String> = items.iter().map(|s| normalize(s)).collect();
        let mut to_remove: HashSet<String> = HashSet::new();
        for (styles, family) in style_sets.iter().zip(family_keys.iter()) {
            for key in styles {
                if existing.contains(key) {
                    to_remove.insert(key.clone());
                }
            }
            if !family.is_empty() && existing.contains(family) {
                to_remove.insert(family.clone());
            }
        }
        items.retain(|item| !to_remove.contains(&normalize(item)));
        before - items.len()
    })
}

/// 按字体元信息从 `Inactive Fonts` 移除命中的隐藏条目（覆盖安装已停用字体时调用）。
pub fn show_meta(targets: &[(&str, &str, &str, &str)]) -> Result<usize, String> {
    if targets.is_empty() {
        return Ok(0);
    }
    let style_sets: Vec<Vec<String>> = targets
        .iter()
        .map(|&(family, display_name, full_name, file_name)| {
            InactiveSet::style_keys_from(family, display_name, full_name, file_name)
        })
        .collect();
    let family_keys: Vec<String> = targets
        .iter()
        .map(|&(family, _, _, _)| normalize(family))
        .collect();

    apply(|items| {
        let before = items.len();
        let existing: HashSet<String> = items.iter().map(|s| normalize(s)).collect();
        let mut to_remove: HashSet<String> = HashSet::new();
        for (styles, family) in style_sets.iter().zip(family_keys.iter()) {
            for key in styles {
                if existing.contains(key) {
                    to_remove.insert(key.clone());
                }
            }
            if !family.is_empty() && existing.contains(family) {
                to_remove.insert(family.clone());
            }
        }
        items.retain(|item| !to_remove.contains(&normalize(item)));
        before - items.len()
    })
}

/// 批量设置隐藏状态。
pub fn set_hidden(entries: &[FontEntry], hidden: bool) -> HiddenReport {
    let mut report = HiddenReport::default();
    if entries.is_empty() {
        return report;
    }
    match if hidden { hide(entries) } else { show(entries) } {
        Ok(n) => report.changed = n,
        Err(err) => report.errors.push(err),
    }
    report
}

/// 删除字体时同步清理样式级隐藏状态，不移除家族名键以免误启用同族其它已停用样式。
pub fn purge(entries: &[FontEntry]) {
    if entries.is_empty() {
        return;
    }
    let to_remove: HashSet<String> = entries
        .iter()
        .flat_map(InactiveSet::style_keys)
        .collect();
    if to_remove.is_empty() {
        return;
    }
    let _ = apply(|items| {
        let before = items.len();
        items.retain(|item| !to_remove.contains(&normalize(item)));
        before - items.len()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Protection, Scope};

    fn entry(family: &str, full: &str, file: &str) -> FontEntry {
        FontEntry {
            id: format!("user:{}", family),
            value_name: format!("{} (TrueType)", family),
            display_name: family.to_string(),
            family: family.to_string(),
            style: "Regular".to_string(),
            full_name: full.to_string(),
            language: "英语".to_string(),
            languages: vec!["英语".to_string()],
            variable: false,
            weight_min: 0,
            weight_max: 0,
            monospace: false,
            ligatures: true,
            hinting: false,
            layout_features: Vec::new(),
            axes: Vec::new(),
            face_index: 0,
            scope: Scope::User,
            file_name: file.to_string(),
            path: format!("C:\\fonts\\{}", file),
            exists: true,
            size: 1,
            added_at: 0,
            created_at: 0,
            modified_at: 0,
            format: "TrueType".to_string(),
            outline: "TrueType".to_string(),
            signed: false,
            families: vec![family.to_string()],
            protected: false,
            protection: Protection::None,
            hidden: false,
            requires_elevation: false,
            version: String::new(),
            copyright: String::new(),
        }
    }

    #[test]
    fn matches_on_any_identifier() {
        let set = InactiveSet {
            keys: ["arial unicode ms".to_string()].into_iter().collect(),
        };
        assert!(set.contains(&entry(
            "Arial Unicode MS",
            "Arial Unicode MS",
            "ARIALUNI.TTF"
        )));
        assert!(!set.contains(&entry("Arial", "Arial", "arial.ttf")));
    }

    #[test]
    fn identifier_prefers_style_over_family() {
        let e = entry("Foo Family", "Foo Family Regular", "foo.ttf");
        assert_eq!(InactiveSet::identifier_for(&e), "Foo Family Regular");
        let regular = entry("Arial", "Arial", "arial.ttf");
        assert_eq!(InactiveSet::identifier_for(&regular), "arial.ttf");
    }

    #[test]
    fn contains_meta_matches_style_file_and_family_keys() {
        let set = InactiveSet {
            keys: ["inter bold".to_string(), "myfont.ttf".to_string()]
                .into_iter()
                .collect(),
        };
        assert!(set.contains_meta("Inter", "Inter Bold", "Inter Bold", "Inter-Bold.ttf"));
        assert!(!set.contains_meta("Inter", "Inter Regular", "Inter Regular", "Inter-Regular.ttf"));
        assert!(set.contains_meta("MyFont", "MyFont", "MyFont", "MyFont.ttf"));
    }
}
