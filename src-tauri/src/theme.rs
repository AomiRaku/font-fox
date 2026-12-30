// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 读取系统应用明暗，并在变化时通知前端。

use std::time::Duration;

use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const APPS_USE_LIGHT: &str = "AppsUseLightTheme";

/// 事件名：系统应用明暗变化，值为 `"light"` 或 `"dark"`。
pub const THEME_EVENT: &str = "system-theme";
/// 事件名：应用主题设置变化，值为 `"system"`、`"light"` 或 `"dark"`。
pub const APP_THEME_EVENT: &str = "app-theme";
/// 事件名：字体查看器独立主题变化，值为 `"system"`、`"light"` 或 `"dark"`。
pub const APP_VIEWER_THEME_EVENT: &str = "app-viewer-theme";
/// 事件名：字体查看器是否跟随主程序主题开关变化，值为 `bool`。
pub const APP_VIEWER_FOLLOW_THEME_EVENT: &str = "app-viewer-follow-theme";
/// 事件名：字体查看器侧栏上次展开状态变化，值为 `bool`。
pub const APP_VIEWER_SIDEBAR_OPEN_EVENT: &str = "app-viewer-sidebar-open";
/// 事件名：行悬停高亮开关变化，值为 `bool`。
pub const APP_ROW_HOVER_EVENT: &str = "app-row-hover";
/// 事件名：自动检查更新开关变化，值为 `bool`。
pub const APP_AUTO_CHECK_UPDATES_EVENT: &str = "app-auto-check-updates";
/// 事件名：更新源设置变化，值为更新源键。
pub const APP_UPDATE_SOURCE_EVENT: &str = "app-update-source";

/// 读取「应用模式」是否为浅色；缺省按浅色处理（与 Windows 默认一致）。
pub fn apps_use_light() -> bool {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey(PERSONALIZE) else {
        return true;
    };
    match key.get_value::<u32, _>(APPS_USE_LIGHT) {
        Ok(value) => value != 0,
        Err(_) => true,
    }
}

pub fn label(light: bool) -> &'static str {
    if light {
        "light"
    } else {
        "dark"
    }
}

fn config_theme_stamp() -> Option<(std::time::SystemTime, u64)> {
    let meta = std::fs::metadata(crate::config::config_file()).ok()?;
    let modified = meta.modified().ok()?;
    Some((modified, meta.len()))
}

fn normalized_theme(value: &str) -> &'static str {
    match value {
        "light" => "light",
        "dark" => "dark",
        _ => "system",
    }
}

/// 后台轮询系统明暗（约 1s）与 `config.ini` 中的共享外观设置（200ms 轻量 stat），变化时发事件。
pub fn spawn_watcher(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        use tauri::Emitter;

        let mut last_sys = apps_use_light();
        let mut last_stamp = config_theme_stamp();
        let initial_cfg = crate::config::load();
        let mut last_app_theme = normalized_theme(&initial_cfg.theme).to_string();
        let mut last_viewer_theme = normalized_theme(&initial_cfg.viewer_theme).to_string();
        let mut last_viewer_follow = initial_cfg.viewer_follow_theme;
        let mut last_viewer_sidebar_open = initial_cfg.viewer_sidebar_open;
        let mut last_row_hover = initial_cfg.row_hover;
        let mut last_auto_check_updates = initial_cfg.auto_check_updates;
        let mut last_update_source = initial_cfg.update_source;
        let mut ticks = 0u32;

        loop {
            std::thread::sleep(Duration::from_millis(200));
            ticks = ticks.wrapping_add(1);

            let stamp = config_theme_stamp();
            if stamp != last_stamp {
                last_stamp = stamp;
                if stamp.is_none() {
                    continue;
                }
                let cfg = crate::config::load();
                let now_theme = normalized_theme(&cfg.theme);
                if now_theme != last_app_theme {
                    last_app_theme = now_theme.to_string();
                    let _ = app.emit(APP_THEME_EVENT, now_theme);
                }
                let now_viewer_theme = normalized_theme(&cfg.viewer_theme);
                if now_viewer_theme != last_viewer_theme {
                    last_viewer_theme = now_viewer_theme.to_string();
                    let _ = app.emit(APP_VIEWER_THEME_EVENT, now_viewer_theme);
                }
                if cfg.viewer_follow_theme != last_viewer_follow {
                    last_viewer_follow = cfg.viewer_follow_theme;
                    let _ = app.emit(APP_VIEWER_FOLLOW_THEME_EVENT, last_viewer_follow);
                }
                if cfg.viewer_sidebar_open != last_viewer_sidebar_open {
                    last_viewer_sidebar_open = cfg.viewer_sidebar_open;
                    let _ = app.emit(APP_VIEWER_SIDEBAR_OPEN_EVENT, last_viewer_sidebar_open);
                }
                if cfg.row_hover != last_row_hover {
                    last_row_hover = cfg.row_hover;
                    let _ = app.emit(APP_ROW_HOVER_EVENT, last_row_hover);
                }
                if cfg.auto_check_updates != last_auto_check_updates {
                    last_auto_check_updates = cfg.auto_check_updates;
                    let _ = app.emit(APP_AUTO_CHECK_UPDATES_EVENT, last_auto_check_updates);
                }
                if cfg.update_source != last_update_source {
                    last_update_source = cfg.update_source;
                    let _ = app.emit(APP_UPDATE_SOURCE_EVENT, last_update_source.as_str());
                }
            }

            if ticks % 5 == 0 {
                let now_sys = apps_use_light();
                if now_sys != last_sys {
                    last_sys = now_sys;
                    let _ = app.emit(THEME_EVENT, label(now_sys));
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_are_stable() {
        assert_eq!(label(true), "light");
        assert_eq!(label(false), "dark");
    }

    #[test]
    fn reading_registry_does_not_panic() {
        let _ = apps_use_light();
    }
}
