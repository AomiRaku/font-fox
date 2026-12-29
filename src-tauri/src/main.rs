// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

// 发布构建不弹出控制台窗口。
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn resolve_viewer_app_name() -> String {
    let lang_file = std::env::current_exe().ok().and_then(|exe| {
        let lang_dir = exe.parent()?.join("lang");
        let cfg_lang = fontfox_lib::elevator::read_user_lang();
        let locale = fontfox_lib::commands::system_locale();
        fontfox_lib::elevator::resolve_lang_file(&lang_dir, &cfg_lang, &locale)
    });
    if let Some(path) = lang_file {
        if let Ok(text) = std::fs::read_to_string(path) {
            let section = fontfox_lib::elevator::parse_lang_section(&text, "viewer");
            if let Some(title) = section.get("title").filter(|s| !s.trim().is_empty()) {
                return title.trim().to_string();
            }
        }
    }
    "FontFox Font Viewer".to_string()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();

    // 安装程序调用：批量关联指定格式到字体查看器后退出（不创建窗口）
    if let Some(pos) = args.iter().position(|arg| arg == "--set-associations") {
        if let Some(csv) = args.get(pos + 1) {
            let exts: Vec<&str> = csv.split(',').map(str::trim).filter(|s| !s.is_empty()).collect();
            let app_name = resolve_viewer_app_name();
            let _ = fontfox_lib::file_assoc::set_viewer_associations_for_exts(&exts, &app_name);
        }
        return;
    }

    // 卸载程序调用：清理当前用户的文件关联与缩略图覆写后退出（不创建窗口）
    if args.iter().any(|arg| arg == "--clear-associations") {
        let _ = fontfox_lib::file_assoc::clear_viewer_associations();
        let _ = fontfox_lib::file_assoc::set_font_thumbnails_disabled(false);
        return;
    }
    // 卸载程序调用：恢复所有停用字体后直接退出（不创建窗口）
    if args.iter().any(|arg| arg == "--restore-fonts") {
        let result = fontfox_lib::restore_fonts_for_uninstall_with_retry();
        let message = match &result {
            Ok(count) => format!("restored={count}"),
            Err(error) => format!("error={error}"),
        };
        if let Some(dir) = std::env::var_os("TEMP") {
            let _ = std::fs::write(
                std::path::Path::new(&dir).join("fontfox-restore.log"),
                message,
            );
        }
        if result.is_err() {
            std::process::exit(1);
        }
        return;
    }
    fontfox_lib::run()
}
