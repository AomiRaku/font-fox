// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! FontFox —— Windows 字体管理器的应用入口。

pub mod bmfont;
pub mod commands;
pub mod config;
pub mod delete;
pub mod elevation;
pub mod elevator;
pub mod enumerate;
pub mod export;
pub mod file_assoc;
pub mod file_drop;
pub mod fontchange;
pub mod i18n;
pub mod inactive;
pub mod install;
pub mod langs;
pub mod library;
mod mica;
pub mod mode;
pub mod model;
pub mod ownership;
pub mod parse;
mod preview;
pub mod raster;
pub mod registry;
mod restore_dialog;
pub mod settings;
pub mod system_fonts;
pub mod theme;
pub mod update;
pub mod viewer;
pub mod webfont;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use commands::AppState;

static START_MAXIMIZED: AtomicBool = AtomicBool::new(false);

pub(crate) fn take_start_maximized() -> bool {
    START_MAXIMIZED.swap(false, Ordering::SeqCst)
}

pub fn run() {
    // 提权子进程分支必须在 Tauri 初始化之前处理：它没有 WebView 窗口。
    let args: Vec<String> = std::env::args().collect();
    if let Some(position) = args.iter().position(|arg| arg == elevation::ELEVATED_FLAG) {
        let code = match args.get(position + 1) {
            Some(path) => delete::run_elevated_request(std::path::Path::new(path)),
            None => 2,
        };
        std::process::exit(code);
    }

    let initial_drop_enabled = settings::load().drop_action != "none";
    let main_drop_state = file_drop::MainDropState::new(initial_drop_enabled);
    let main_drop_flag = main_drop_state.flag();

    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(AppState::default())
        .manage(main_drop_state)
        .setup(move |app| {
            let ((init_w, init_h), (min_w, min_h), initial_bounds) =
                resolve_remembered_window_size(
                    app,
                    config::WindowKind::Main,
                    (1346.0, 944.0),
                    (1120.0, 760.0),
                );
            let window = tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::App("index.html".into()),
            )
            .title("FontFox")
            .inner_size(init_w, init_h)
            .min_inner_size(min_w, min_h)
            .resizable(true)
            .center()
            .background_color(tauri::window::Color(0, 0, 0, 0))
            .transparent(true)
            .disable_drag_drop_handler()
            .additional_browser_args(
                "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection",
            )
            .decorations(false)
            .visible(false)
            .shadow(true)
            .build()?;

            if let Ok(hwnd) = window.hwnd() {
                viewer::record_main_hwnd(hwnd.0 as isize);
                file_drop::install(hwnd.0, app.handle().clone(), main_drop_flag);
            }
            attach_window_size_memory(
                &window,
                config::WindowKind::Main,
                initial_bounds,
                Some(viewer::clear_main_hwnd),
            );

            // 上次会话中被 GDI 锁定的字体文件，在这里Retry清理。
            std::thread::spawn(delete::retry_pending);

            // 跟随系统「应用模式」：注册表变化时推给前端。
            theme::spawn_watcher(app.handle().clone());
            // 监听独立安装程序完成信号，即时触发字体列表刷新。
            install::spawn_install_done_watcher(app.handle().clone());
            update::cleanup_stale_updates();

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_fonts,
            commands::set_fonts_hidden,
            commands::delete_fonts,
            commands::clean_missing,
            commands::get_settings,
            commands::save_settings,
            commands::load_library,
            commands::save_library,
            commands::export_fonts,
            commands::launch_installer,
            commands::launch_viewer,
            commands::set_main_drop_enabled,
            commands::viewer_association_status,
            commands::set_viewer_associations,
            commands::set_viewer_association,
            commands::clear_viewer_associations,
            commands::clear_viewer_association,
            commands::set_font_thumbnails_disabled,
            commands::open_default_apps_settings,
            commands::reset_viewer_launch_count,
            commands::reveal_window,
            mica::mica_supported,
            mica::set_window_mica,
            commands::app_info,
            commands::about,
            commands::reveal_path,
            commands::registry_location,
            commands::system_theme,
            commands::load_language,
            commands::list_languages,
            commands::set_disable_mode,
            commands::font_extras,
            commands::render_preview,
            commands::reconcile_disabled,
            commands::open_devtools,
            commands::open_url,
            commands::system_locale,
            commands::update_source_available,
            update::check_update,
            update::release_notes,
            update::start_update_download,
            commands::restore_all_fonts,
            commands::move_disabled_to_desktop,
            commands::move_quarantined_to_desktop,
            commands::reset_user_data,
            commands::restart_app,
            commands::adopt_disabled_files,
            commands::drop_missing_disabled,
            commands::remove_extra_disabled,
        ])
        .run(tauri::generate_context!())
        .expect("FontFox failed to start");
}

/// 根据初始设置与系统主题计算窗口是否需要透明 Mica 表面及首帧底色。
fn initial_window_surface(use_mica: bool, theme_mode: &str) -> (bool, tauri::window::Color) {
    let dark = match theme_mode {
        "dark" => true,
        "light" => false,
        _ => !theme::apps_use_light(),
    };
    let bg = if use_mica {
        tauri::window::Color(0, 0, 0, 0)
    } else if dark {
        tauri::window::Color(0x11, 0x12, 0x14, 0xFF)
    } else {
        tauri::window::Color(0xF7, 0xF7, 0xF8, 0xFF)
    };
    (dark, bg)
}

/// 独立字体安装模块（`fontfox-installer.exe`）入口。
pub fn run_installer() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(position) = args.iter().position(|arg| arg == install::ELEVATED_INSTALL_FLAG) {
        let code = match args.get(position + 1) {
            Some(path) => install::run_elevated_worker(std::path::Path::new(path)),
            None => 2,
        };
        std::process::exit(code);
    }

    let initial_paths = install::parse_cli_paths(&args);
    let Some(_instance_guard) = install::acquire_single_instance(&initial_paths) else {
        return;
    };

    let initial_settings = settings::load();
    let use_mica = initial_settings.mica_mode == "full" && mica::is_supported();
    let (initial_dark, initial_bg) = initial_window_surface(use_mica, &initial_settings.theme);

    let install_state = std::sync::Arc::new(install::InstallState::with_initial_paths(initial_paths));
    let exit_state = std::sync::Arc::clone(&install_state);

    let app = tauri::Builder::default()
        .manage(install_state)
        .setup(move |app| {
            let mut builder = tauri::WebviewWindowBuilder::new(
                app,
                "installer",
                tauri::WebviewUrl::App("installer.html".into()),
            )
            .title("FontFox")
            .inner_size(720.0, 620.0)
            .resizable(false)
            .center()
            .background_color(initial_bg)
            .additional_browser_args(
                "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection",
            )
            .decorations(false)
            .visible(false)
            .shadow(true);
            if use_mica {
                builder = builder.transparent(true);
            }
            let window = builder.build()?;
            if use_mica {
                let effect = if initial_dark {
                    tauri::window::Effect::MicaDark
                } else {
                    tauri::window::Effect::MicaLight
                };
                let _ = window.set_effects(
                    tauri::window::EffectsBuilder::new().effect(effect).build(),
                );
            }

            if let Ok(hwnd) = window.hwnd() {
                install::record_installer_hwnd(hwnd.0 as isize);
            }
            install::spawn_open_paths_watcher(app.handle().clone());
            theme::spawn_watcher(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_theme,
            commands::system_theme,
            commands::system_locale,
            commands::list_languages,
            commands::load_language,
            commands::reveal_window,
            mica::mica_supported,
            mica::set_window_mica,
            commands::take_initial_install_paths,
            commands::pick_install_files,
            commands::pick_install_folder,
            commands::scan_install_sources,
            commands::scan_dropped_paths,
            commands::begin_install_session,
            commands::install_font_item,
            commands::end_install_session,
            commands::notify_install_done,
        ])
        .build(tauri::generate_context!())
        .expect("FontFox Installer failed to start");

    app.run(move |_, event| {
        let _keep = &_instance_guard;
        if let tauri::RunEvent::Exit = event {
            install::clear_installer_hwnd();
            if exit_state.take_installed() {
                install::notify_install_done();
            }
        }
    });
}

/// 独立字体查看器（`fontfox-viewer.exe`）入口。
pub fn run_viewer() {
    preview::use_viewer_cache_limits();
    let args: Vec<String> = std::env::args().collect();
    let initial_launch = viewer::parse_cli_launch(&args);
    let viewer_state = std::sync::Arc::new(viewer::ViewerState::with_initial_launch(initial_launch));

    let initial_settings = settings::load();
    let use_mica = initial_settings.mica_mode == "full" && mica::is_supported();
    let effective_theme = if initial_settings.viewer_follow_theme {
        initial_settings.theme.as_str()
    } else {
        initial_settings.viewer_theme.as_str()
    };
    let (initial_dark, initial_bg) = initial_window_surface(use_mica, effective_theme);

    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(viewer_state)
        .setup(move |app| {
            let ((init_w, init_h), (min_w, min_h), initial_bounds) =
                resolve_remembered_window_size(
                    app,
                    config::WindowKind::Viewer,
                    (1320.0, 820.0),
                    (840.0, 560.0),
                );
            let mut builder = tauri::WebviewWindowBuilder::new(
                app,
                "viewer",
                tauri::WebviewUrl::App("viewer.html".into()),
            )
            .title("FontFox")
            .inner_size(init_w, init_h)
            .min_inner_size(min_w, min_h)
            .resizable(true)
            .center()
            .background_color(initial_bg)
            .additional_browser_args(
                "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection",
            )
            .decorations(false)
            .visible(false)
            .shadow(true);
            if use_mica {
                builder = builder.transparent(true);
            }
            if let Some(icon) = decode_png_icon(include_bytes!("../icons/viewer.png")) {
                builder = builder.icon(icon)?;
            }
            let window = builder.build()?;
            if use_mica {
                let effect = if initial_dark {
                    tauri::window::Effect::MicaDark
                } else {
                    tauri::window::Effect::MicaLight
                };
                let _ = window.set_effects(
                    tauri::window::EffectsBuilder::new().effect(effect).build(),
                );
            }

            attach_window_size_memory(&window, config::WindowKind::Viewer, initial_bounds, None);
            theme::spawn_watcher(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::set_theme,
            commands::set_viewer_sidebar_open,
            commands::record_viewer_launch,
            commands::viewer_association_status,
            commands::set_viewer_associations,
            commands::open_default_apps_settings,
            commands::system_theme,
            commands::system_locale,
            commands::list_languages,
            commands::load_language,
            commands::open_devtools,
            commands::reveal_path,
            commands::reveal_window,
            commands::launch_installer,
            commands::launch_main_app,
            commands::render_preview,
            commands::take_initial_viewer_launch,
            commands::pick_viewer_font,
            commands::pick_viewer_folder,
            commands::open_viewer_target,
            commands::inspect_viewer_font,
            commands::peek_viewer_font_name,
            commands::peek_viewer_font_names,
            update::check_update,
            update::start_update_download,
            mica::mica_supported,
            mica::set_window_mica,
        ])
        .run(tauri::generate_context!())
        .expect("FontFox Viewer failed to start");
}
/// 卸载恢复：失败时弹原生「Retry」对话框（只有Retry，关闭窗口也Retry），
/// 连续Retry 4 次仍失败则把隔离字体复制到桌面文件夹，并提示手动重新安装。
pub fn restore_fonts_for_uninstall_with_retry() -> Result<usize, String> {
    const MAX_RETRIES: usize = 4;
    let mut retries = 0usize;
    loop {
        match restore_fonts_for_uninstall() {
            Ok(count) => return Ok(count),
            Err(error) => {
                if retries >= MAX_RETRIES {
                    let (folder, copied) = copy_quarantined_to_desktop();
                    restore_dialog::show_final(&error, &folder, copied);
                    return Err(error);
                }
                retries += 1;
                restore_dialog::show_retry(&error);
            }
        }
    }
}

/// 获取用户真实的桌面路径（兼容 OneDrive 重定向与自定义桌面位置）。
pub(crate) fn desktop_folder() -> Option<std::path::PathBuf> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Desktop, SHGetKnownFolderPath};

    let mut raw: *mut u16 = std::ptr::null_mut();
    let hr = unsafe { SHGetKnownFolderPath(&FOLDERID_Desktop, 0, std::ptr::null_mut(), &mut raw) };
    if hr == 0 && !raw.is_null() {
        let mut len = 0usize;
        unsafe {
            while *raw.add(len) != 0 {
                len += 1;
            }
            let path = std::path::PathBuf::from(String::from_utf16_lossy(
                std::slice::from_raw_parts(raw, len),
            ));
            CoTaskMemFree(raw as *const std::ffi::c_void);
            if path.is_dir() {
                return Some(path);
            }
        }
    }

    let profile = std::path::PathBuf::from(std::env::var_os("USERPROFILE")?);
    let one_drive = profile.join("OneDrive").join("Desktop");
    if one_drive.is_dir() {
        Some(one_drive)
    } else {
        Some(profile.join("Desktop"))
    }
}

fn unique_destination(dir: &std::path::Path, src: &std::path::Path) -> std::path::PathBuf {
    let Some(name) = src.file_name() else {
        return dir.join("font");
    };
    let stem = src
        .file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "font".to_string());
    let ext = src
        .extension()
        .map(|value| format!(".{}", value.to_string_lossy()))
        .unwrap_or_default();
    let mut target = dir.join(name);
    let mut index = 1usize;
    while target.exists() {
        target = dir.join(format!("{stem}-{index}{ext}"));
        index += 1;
    }
    target
}

/// 把指定的隔离目录内字体文件移动到 `桌面\FontFox Uninstalled Fonts`，返回 (目录, 成功数量)。
pub fn move_files_to_desktop(paths: &[String]) -> Result<(String, usize), String> {
    let desktop =
        desktop_folder().ok_or_else(|| "Unable to locate the desktop folder".to_string())?;
    let target_dir = desktop.join("FontFox Uninstalled Fonts");
    std::fs::create_dir_all(&target_dir)
        .map_err(|err| format!("Unable to create desktop folder: {err}"))?;

    let mut moved = 0usize;
    let mut errors: Vec<String> = Vec::new();
    for raw in paths {
        let source = match crate::mode::validate_quarantine_file(raw) {
            Ok(path) => path,
            Err(_) if !std::path::Path::new(raw).exists() => continue,
            Err(err) => {
                errors.push(err);
                continue;
            }
        };
        let target = unique_destination(&target_dir, &source);
        let result = std::fs::rename(&source, &target).or_else(|_| {
            if let Err(err) = std::fs::copy(&source, &target) {
                let _ = std::fs::remove_file(&target);
                return Err(err);
            }
            if let Err(err) = std::fs::remove_file(&source) {
                let _ = std::fs::remove_file(&target);
                return Err(err);
            }
            Ok(())
        });
        match result {
            Ok(()) => moved += 1,
            Err(err) => errors.push(format!("{}：{}", source.display(), err)),
        }
    }
    if errors.is_empty() {
        Ok((target_dir.to_string_lossy().to_string(), moved))
    } else {
        Err(errors.join("；"))
    }
}

/// 把隔离目录里剩余的所有字体文件移动到桌面，返回 (目录, 成功数量)。
pub fn move_quarantined_to_desktop() -> Result<(String, usize), String> {
    let mut paths: Vec<String> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(crate::mode::quarantine_dir()) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() || crate::mode::is_manifest_name(&path) {
                continue;
            }
            if path
                .extension()
                .map(|ext| ext.eq_ignore_ascii_case("json"))
                .unwrap_or(false)
            {
                continue;
            }
            paths.push(path.to_string_lossy().to_string());
        }
    }
    move_files_to_desktop(&paths)
}

fn copy_quarantined_to_desktop() -> (String, usize) {
    let Some(desktop) = desktop_folder() else {
        return (String::new(), 0);
    };
    let target_dir = desktop.join("FontFox Uninstalled Fonts");
    if std::fs::create_dir_all(&target_dir).is_err() {
        return (target_dir.to_string_lossy().to_string(), 0);
    }

    let mut copied = 0usize;
    if let Ok(entries) = std::fs::read_dir(crate::mode::quarantine_dir()) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() || crate::mode::is_manifest_name(&path) {
                continue;
            }
            if path
                .extension()
                .map(|ext| ext.eq_ignore_ascii_case("json"))
                .unwrap_or(false)
            {
                continue;
            }
            let target = unique_destination(&target_dir, &path);
            if std::fs::copy(&path, &target).is_ok() {
                copied += 1;
            }
        }
    }
    (target_dir.to_string_lossy().to_string(), copied)
}
/// 卸载前恢复停用字体；失败时返回错误描述。
pub fn restore_fonts_for_uninstall() -> Result<usize, String> {
    let restored = crate::mode::restore_all()?;
    let mut errors: Vec<String> = Vec::new();
    if let Err(error) = crate::registry::clear_inactive_fonts() {
        errors.push(error);
    }
    if errors.is_empty() {
        Ok(restored)
    } else {
        Err(errors.join("；"))
    }
}

const WORK_AREA_MARGIN: f64 = 24.0;

/// 按显示器工作区（扣除任务栏，逻辑像素）钳制初始与最小窗口尺寸，防止小屏或高缩放下越界。
fn clamp_window_size(
    target: (f64, f64),
    min: (f64, f64),
    work_area: (f64, f64),
) -> ((f64, f64), (f64, f64)) {
    let clamp_axis = |goal: f64, floor: f64, avail: f64| -> (f64, f64) {
        if !avail.is_finite() || avail <= 0.0 {
            return (goal, floor);
        }
        let max_fit = (avail - WORK_AREA_MARGIN).max(avail.min(320.0));
        let eff_min = floor.min(max_fit);
        let eff_goal = goal.clamp(eff_min, max_fit);
        (eff_goal.round(), eff_min.round())
    };
    let (w, min_w) = clamp_axis(target.0, min.0, work_area.0);
    let (h, min_h) = clamp_axis(target.1, min.1, work_area.1);
    ((w, h), (min_w, min_h))
}

fn resolve_remembered_window_size(
    app: &tauri::App,
    kind: config::WindowKind,
    default: (f64, f64),
    min: (f64, f64),
) -> ((f64, f64), (f64, f64), config::WindowBounds) {
    let saved_state = config::load_window_state();
    let saved = match kind {
        config::WindowKind::Main => saved_state.main,
        config::WindowKind::Viewer => saved_state.viewer,
    };
    let target = if saved.has_size() {
        (saved.width as f64, saved.height as f64)
    } else {
        default
    };
    let ((init_w, init_h), (min_w, min_h)) = resolve_window_size(app, target, min);
    let bounds = config::WindowBounds {
        width: init_w.round().max(1.0) as u32,
        height: init_h.round().max(1.0) as u32,
        maximized: saved.maximized,
    };
    ((init_w, init_h), (min_w, min_h), bounds)
}

struct ResizeDebounce {
    pending: Option<config::WindowBounds>,
    seq: u64,
    stopped: bool,
}

/// 监听窗口尺寸与最大化状态变化，单工作线程防抖持久化并在关闭时取消挂起任务后即时落盘。
fn attach_window_size_memory(
    window: &tauri::WebviewWindow,
    kind: config::WindowKind,
    initial: config::WindowBounds,
    on_destroy: Option<fn()>,
) {
    if initial.maximized {
        START_MAXIMIZED.store(true, Ordering::SeqCst);
    }
    let bounds = Arc::new(Mutex::new(initial));
    let debounce = Arc::new((
        Mutex::new(ResizeDebounce {
            pending: None,
            seq: 0,
            stopped: false,
        }),
        Condvar::new(),
    ));
    let worker_debounce = Arc::clone(&debounce);
    std::thread::spawn(move || {
        let (lock, cvar) = &*worker_debounce;
        let Ok(mut state) = lock.lock() else {
            return;
        };
        loop {
            while state.pending.is_none() && !state.stopped {
                let Ok(next) = cvar.wait(state) else {
                    return;
                };
                state = next;
            }
            if state.stopped {
                return;
            }
            let target_seq = state.seq;
            let Ok((next, _)) =
                cvar.wait_timeout(state, std::time::Duration::from_millis(450))
            else {
                return;
            };
            state = next;
            if state.stopped {
                return;
            }
            if state.seq == target_seq {
                if let Some(snapshot) = state.pending.take() {
                    drop(state);
                    let _ = config::save_window_bounds(kind, snapshot);
                    let Ok(relocked) = lock.lock() else {
                        return;
                    };
                    state = relocked;
                }
            }
        }
    });

    let flushed = Arc::new(AtomicBool::new(false));
    let win_handle = window.clone();

    window.on_window_event(move |event| match event {
        tauri::WindowEvent::Resized(size) => {
            if size.width == 0 || size.height == 0 {
                return;
            }
            if !win_handle.is_visible().unwrap_or(false)
                || win_handle.is_minimized().unwrap_or(false)
            {
                return;
            }
            let is_max = win_handle.is_maximized().unwrap_or(false);
            let next = {
                let Ok(mut guard) = bounds.lock() else {
                    return;
                };
                let prev = *guard;
                guard.maximized = is_max;
                if !is_max {
                    let scale = win_handle.scale_factor().unwrap_or(1.0).max(0.5);
                    let w = (size.width as f64 / scale).round() as u32;
                    let h = (size.height as f64 / scale).round() as u32;
                    if w >= 320 && h >= 240 {
                        guard.width = w;
                        guard.height = h;
                    }
                }
                if *guard == prev {
                    None
                } else {
                    Some(*guard)
                }
            };
            if let Some(snapshot) = next {
                let (lock, cvar) = &*debounce;
                if let Ok(mut d) = lock.lock() {
                    if !d.stopped {
                        d.pending = Some(snapshot);
                        d.seq = d.seq.wrapping_add(1);
                        cvar.notify_one();
                    }
                }
            }
        }
        tauri::WindowEvent::CloseRequested { .. } => {
            flushed.store(true, Ordering::SeqCst);
            let (lock, cvar) = &*debounce;
            if let Ok(mut d) = lock.lock() {
                d.pending = None;
                d.seq = d.seq.wrapping_add(1);
                d.stopped = true;
                cvar.notify_one();
            }
            let snapshot = {
                let Ok(mut guard) = bounds.lock() else {
                    return;
                };
                if win_handle.is_visible().unwrap_or(false)
                    && !win_handle.is_minimized().unwrap_or(false)
                {
                    guard.maximized = win_handle.is_maximized().unwrap_or(guard.maximized);
                }
                *guard
            };
            let _ = config::save_window_bounds(kind, snapshot);
        }
        tauri::WindowEvent::Destroyed => {
            let (lock, cvar) = &*debounce;
            if let Ok(mut d) = lock.lock() {
                d.pending = None;
                d.seq = d.seq.wrapping_add(1);
                d.stopped = true;
                cvar.notify_one();
            }
            if !flushed.swap(true, Ordering::SeqCst) {
                if let Ok(guard) = bounds.lock() {
                    let _ = config::save_window_bounds(kind, *guard);
                }
            }
            if let Some(cb) = on_destroy {
                cb();
            }
        }
        _ => {}
    });
}

fn resolve_window_size(
    app: &tauri::App,
    target: (f64, f64),
    min: (f64, f64),
) -> ((f64, f64), (f64, f64)) {
    app.primary_monitor()
        .ok()
        .flatten()
        .map(|monitor| {
            let scale = monitor.scale_factor().max(0.5);
            let area = monitor.work_area().size;
            clamp_window_size(
                target,
                min,
                (area.width as f64 / scale, area.height as f64 / scale),
            )
        })
        .unwrap_or((target, min))
}

/// 解码内嵌 PNG 图标为 Tauri 窗口图标（RGBA8）。
fn decode_png_icon(bytes: &[u8]) -> Option<tauri::image::Image<'static>> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let data = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data
            .chunks_exact(3)
            .flat_map(|px| [px[0], px[1], px[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => data
            .chunks_exact(2)
            .flat_map(|px| [px[0], px[0], px[0], px[1]])
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    Some(tauri::image::Image::new_owned(rgba, info.width, info.height))
}

#[cfg(test)]
mod tests {
    use super::{clamp_window_size, decode_png_icon};

    #[test]
    fn decodes_embedded_viewer_icon() {
        let icon = decode_png_icon(include_bytes!("../icons/viewer.png"))
            .expect("viewer.png 应能正常解码为窗口图标");
        assert_eq!(icon.width(), 256);
        assert_eq!(icon.height(), 256);
        assert_eq!(icon.rgba().len(), 256 * 256 * 4);
    }

    #[test]
    fn clamp_window_size_keeps_default_on_large_display() {
        assert_eq!(
            clamp_window_size((1346.0, 944.0), (1120.0, 760.0), (2048.0, 1112.0)),
            ((1346.0, 944.0), (1120.0, 760.0))
        );
    }

    #[test]
    fn clamp_window_size_fits_small_or_high_dpi_work_area() {
        assert_eq!(
            clamp_window_size((1346.0, 944.0), (1120.0, 760.0), (1536.0, 825.0)),
            ((1346.0, 801.0), (1120.0, 760.0))
        );
        assert_eq!(
            clamp_window_size((1346.0, 944.0), (1120.0, 760.0), (1280.0, 688.0)),
            ((1256.0, 664.0), (1120.0, 664.0))
        );
    }
}
