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

/// 后台轮询系统明暗（约 1s）与 `config.ini` 中的应用主题设置（200ms 轻量 stat），变化时发事件。
pub fn spawn_watcher(app: tauri::AppHandle) {
    std::thread::spawn(move || {
        use tauri::Emitter;

        let mut last_sys = apps_use_light();
        let mut last_stamp = config_theme_stamp();
        let mut last_app_theme = normalized_theme(&crate::config::load().theme).to_string();
        let mut ticks = 0u32;

        loop {
            std::thread::sleep(Duration::from_millis(200));
            ticks = ticks.wrapping_add(1);

            let stamp = config_theme_stamp();
            if stamp != last_stamp {
                last_stamp = stamp;
                let now_theme = normalized_theme(&crate::config::load().theme);
                if now_theme != last_app_theme {
                    last_app_theme = now_theme.to_string();
                    let _ = app.emit(APP_THEME_EVENT, now_theme);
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
