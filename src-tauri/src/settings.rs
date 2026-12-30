// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 用户偏好读写与取值校验。

use crate::config;
use crate::model::Settings;

const VIEW_MODES: [&str; 3] = ["compact", "preview", "grid"];
const THEMES: [&str; 3] = ["system", "dark", "light"];
const DISABLE_MODES: [&str; 2] = ["windows", "dynamic"];
const UPDATE_SOURCES: [&str; 4] = ["github", "mirror1", "mirror2", "mirror3"];
const MICA_MODES: [&str; 3] = ["off", "sidebar", "full"];
const DROP_ACTIONS: [&str; 3] = ["none", "install", "view"];

/// 待应用的禁用方式：只接受已知值，且不能与当前生效值相同。
fn pick_optional_mode(value: &str, current: &str) -> String {
    if DISABLE_MODES.contains(&value) && value != current {
        value.to_string()
    } else {
        String::new()
    }
}

fn normalize_update_source(value: &str, fallback: &str) -> String {
    let value = match value {
        "mirror" => "mirror2",
        other => other,
    };
    pick(value, &UPDATE_SOURCES, fallback)
}

fn resolve_update_source(value: &str, fallback: &str, allow_mirror: bool) -> String {
    if !allow_mirror {
        return fallback.to_string();
    }
    normalize_update_source(value, fallback)
}

fn normalize_language(value: &str, fallback: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else if trimmed.eq_ignore_ascii_case("zh-mo") {
        "zh-hk".to_string()
    } else {
        trimmed.to_string()
    }
}

fn normalize_iso_date(value: &str) -> String {
    let trimmed = value.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[5..7].iter().all(u8::is_ascii_digit)
        && bytes[8..10].iter().all(u8::is_ascii_digit)
    {
        trimmed.to_string()
    } else {
        String::new()
    }
}

fn pick(value: &str, allowed: &[&str], fallback: &str) -> String {
    if allowed.contains(&value) {
        value.to_string()
    } else {
        fallback.to_string()
    }
}

pub fn load() -> Settings {
    let mut settings = config::load();
    let defaults = Settings::default();

    settings.view_mode = pick(&settings.view_mode, &VIEW_MODES, &defaults.view_mode);
    settings.theme = pick(&settings.theme, &THEMES, &defaults.theme);
    settings.viewer_theme = pick(&settings.viewer_theme, &THEMES, &settings.theme);
    settings.disable_mode = pick(
        &settings.disable_mode,
        &DISABLE_MODES,
        &defaults.disable_mode,
    );
    settings.disable_mode_next =
        pick_optional_mode(&settings.disable_mode_next, &settings.disable_mode);
    let normalized_source =
        normalize_update_source(&settings.update_source, &defaults.update_source);
    let allow_mirror = crate::elevator::is_mainland_china_env();
    let reset_update_source = !allow_mirror && normalized_source != defaults.update_source;
    settings.update_source =
        resolve_update_source(&normalized_source, &defaults.update_source, allow_mirror);
    settings.update_dismissed_date = normalize_iso_date(&settings.update_dismissed_date);
    settings.mica_mode = pick(&settings.mica_mode, &MICA_MODES, &defaults.mica_mode);
    settings.drop_action = pick(&settings.drop_action, &DROP_ACTIONS, &defaults.drop_action);
    if !crate::mica::is_supported() {
        settings.mica_mode = "off".to_string();
    }
    settings.language = normalize_language(&settings.language, &defaults.language);
    if reset_update_source {
        let _ = config::save(&settings);
    }
    settings
}

fn normalize(settings: &Settings) -> Settings {
    let defaults = Settings::default();
    let mut normalized = settings.clone();
    normalized.view_mode = pick(&settings.view_mode, &VIEW_MODES, &defaults.view_mode);
    normalized.theme = pick(&settings.theme, &THEMES, &defaults.theme);
    normalized.viewer_theme = pick(&settings.viewer_theme, &THEMES, &normalized.theme);
    normalized.disable_mode = pick(
        &settings.disable_mode,
        &DISABLE_MODES,
        &defaults.disable_mode,
    );
    normalized.disable_mode_next =
        pick_optional_mode(&settings.disable_mode_next, &normalized.disable_mode);
    normalized.update_source = resolve_update_source(
        &settings.update_source,
        &defaults.update_source,
        crate::elevator::is_mainland_china_env(),
    );
    normalized.update_dismissed_date = normalize_iso_date(&settings.update_dismissed_date);
    normalized.mica_mode = pick(&settings.mica_mode, &MICA_MODES, &defaults.mica_mode);
    normalized.drop_action = pick(&settings.drop_action, &DROP_ACTIONS, &defaults.drop_action);
    if !crate::mica::is_supported() {
        normalized.mica_mode = "off".to_string();
    }
    normalized.language = normalize_language(&normalized.language, &defaults.language);
    normalized
}

pub fn save(settings: &Settings) -> Result<(), String> {
    let normalized = normalize(settings);
    config::save(&normalized)
}

/// 在配置锁保护下执行局部字段更新并归一化写回。
pub fn update<F>(mutate: F) -> Result<(), String>
where
    F: FnOnce(&mut Settings),
{
    config::update_settings(|current| {
        let mut normalized = normalize(current);
        mutate(&mut normalized);
        *current = normalize(&normalized);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_theme() {
        assert_eq!(pick("neon", &THEMES, "system"), "system");
        assert_eq!(pick("light", &THEMES, "system"), "light");
        assert_eq!(pick("system", &THEMES, "dark"), "system");
    }

    #[test]
    fn rejects_unknown_view_mode() {
        assert_eq!(pick("masonry", &VIEW_MODES, "compact"), "compact");
        assert_eq!(pick("preview", &VIEW_MODES, "compact"), "preview");
        assert_eq!(pick("grid", &VIEW_MODES, "compact"), "grid");
    }

    #[test]
    fn normalizes_update_sources() {
        assert_eq!(normalize_update_source("mirror", "github"), "mirror2");
        assert_eq!(normalize_update_source("mirror1", "github"), "mirror1");
        assert_eq!(normalize_update_source("mirror2", "github"), "mirror2");
        assert_eq!(normalize_update_source("mirror3", "github"), "mirror3");
        assert_eq!(normalize_update_source("other", "github"), "github");
    }

    #[test]
    fn resets_mirror_source_outside_mainland_china() {
        assert_eq!(resolve_update_source("mirror1", "github", true), "mirror1");
        assert_eq!(resolve_update_source("mirror2", "github", true), "mirror2");
        assert_eq!(resolve_update_source("mirror3", "github", true), "mirror3");
        assert_eq!(resolve_update_source("mirror1", "github", false), "github");
        assert_eq!(resolve_update_source("mirror2", "github", false), "github");
        assert_eq!(resolve_update_source("mirror3", "github", false), "github");
        assert_eq!(resolve_update_source("mirror", "github", false), "github");
        assert_eq!(resolve_update_source("github", "github", false), "github");
    }

    #[test]
    fn validates_iso_date_stamp() {
        assert_eq!(normalize_iso_date("2026-12-30"), "2026-12-30");
        assert_eq!(normalize_iso_date(" 2026-01-05 "), "2026-01-05");
        assert_eq!(normalize_iso_date("2026-1-5"), "");
        assert_eq!(normalize_iso_date("invalid"), "");
    }
}
