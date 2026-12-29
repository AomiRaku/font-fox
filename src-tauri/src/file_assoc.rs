// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 字体查看器当前用户（`HKCU`）文件关联：
//! 注册 / 取消受支持字体格式的默认打开方式，写入 FontFox 自定义格式图标并保留资源管理器缩略图预览。

use std::path::Path;

use serde::Serialize;
use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_EXPAND_SZ};
use winreg::{RegKey, RegValue};

const PROGID_PREFIX: &str = "FontFox.Viewer.";
const APP_EXE_KEY: &str = r"Software\Classes\Applications\fontfox-viewer.exe";
const CAPABILITIES_KEY: &str = r"Software\FontFox\Capabilities";
const REGISTERED_APPS_KEY: &str = r"Software\RegisteredApplications";
const REGISTERED_APP_NAME: &str = "FontFoxViewer";

const DEFAULT_PRINT_COMMAND: &str = r"%SystemRoot%\System32\fontview.exe /p %1";

/// Windows 资源管理器字体缩略图提取器（`IExtractImage`）。
const SHELLEX_THUMBNAIL_IID: &str = "{BB2E617C-0920-11d1-9A0B-00C04FC2D6C1}";
const SHELLEX_THUMBNAIL_CLSID: &str = "{B8BE1E19-B9E4-4ebb-B7F6-A8FE1B3871E0}";
/// Windows 内置桌面字体 ProgID（供当前用户层覆写 / 恢复字体图标缩略图）。
const SYSTEM_THUMBNAIL_PROGIDS: &[&str] = &["ttffile", "otffile", "ttcfile", "otcfile", "fonfile"];
/// Windows 资源管理器字体预览窗格处理器（`IPreviewHandler`）。
const SHELLEX_PREVIEW_IID: &str = "{8895b1c6-b41f-4c1c-a562-0d564250836f}";
const SHELLEX_PREVIEW_CLSID: &str = "{8a7cae0e-5951-49cb-bf20-ab3fa1e44b01}";
/// Windows 右键「安装 / 为所有用户安装」上下文菜单扩展。
const SHELLEX_INSTALL_CLSID: &str = "{1a184871-359e-4f67-aad9-5b9905d62232}";

#[derive(Clone, Copy)]
enum FriendlyTypeName {
    System(&'static str),
    /// 内嵌在 `fontfox-viewer.exe` 中的多语言 `RT_STRING` 资源 ID（与 `tools/apply-viewer-icon.ps1` 保持一致）。
    ViewerString(u16),
}

struct FormatSpec {
    ext: &'static str,
    /// 内嵌在 `fontfox-viewer.exe` 中的 `RT_GROUP_ICON` 资源 ID（与 `tools/apply-viewer-icon.ps1` 保持一致）。
    icon_res_id: u16,
    default_desc: &'static str,
    friendly_type_name: FriendlyTypeName,
    /// 保留 Windows `fontext.dll` 缩略图、预览窗格、右键安装与打印。
    desktop_shellex: bool,
}

const FORMAT_SPECS: &[FormatSpec] = &[
    FormatSpec {
        ext: "ttf",
        icon_res_id: 32520,
        default_desc: "TrueType Font file",
        friendly_type_name: FriendlyTypeName::System("@shell32.dll,-10158"),
        desktop_shellex: true,
    },
    FormatSpec {
        ext: "otf",
        icon_res_id: 32521,
        default_desc: "OpenType Font file",
        friendly_type_name: FriendlyTypeName::System("@shell32.dll,-10149"),
        desktop_shellex: true,
    },
    FormatSpec {
        ext: "ttc",
        icon_res_id: 32522,
        default_desc: "TrueType Collection Font file",
        friendly_type_name: FriendlyTypeName::System("@shell32.dll,-10159"),
        desktop_shellex: true,
    },
    FormatSpec {
        ext: "otc",
        icon_res_id: 32523,
        default_desc: "OpenType Collection Font file",
        friendly_type_name: FriendlyTypeName::ViewerString(101),
        desktop_shellex: true,
    },
    FormatSpec {
        ext: "woff",
        icon_res_id: 32524,
        default_desc: "WOFF Web Font file",
        friendly_type_name: FriendlyTypeName::ViewerString(102),
        desktop_shellex: false,
    },
    FormatSpec {
        ext: "woff2",
        icon_res_id: 32525,
        default_desc: "WOFF2 Web Font file",
        friendly_type_name: FriendlyTypeName::ViewerString(103),
        desktop_shellex: false,
    },
    FormatSpec {
        ext: "fnt",
        icon_res_id: 32527,
        default_desc: "BMFont Bitmap Font file",
        friendly_type_name: FriendlyTypeName::ViewerString(105),
        desktop_shellex: false,
    },
    FormatSpec {
        ext: "fon",
        icon_res_id: 32526,
        default_desc: "System Raster Font file",
        friendly_type_name: FriendlyTypeName::ViewerString(104),
        desktop_shellex: true,
    },
];

/// 前端展示与按钮联动所需的当前用户文件关联状态。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileAssociationStatus {
    pub associated: bool,
    pub has_any: bool,
    pub associated_exts: Vec<String>,
    pub overridden_exts: Vec<String>,
    pub extensions: Vec<String>,
}

fn progid_for(ext: &str) -> String {
    format!("{PROGID_PREFIX}{ext}")
}

fn open_command_for(viewer_exe: &Path) -> String {
    format!("\"{}\" \"%1\"", viewer_exe.to_string_lossy())
}

fn default_icon_for(viewer_exe: &Path, icon_res_id: u16) -> String {
    format!("\"{}\",-{icon_res_id}", viewer_exe.to_string_lossy())
}

fn friendly_type_name_for(viewer_exe: &Path, source: FriendlyTypeName) -> String {
    match source {
        FriendlyTypeName::System(value) => value.to_string(),
        FriendlyTypeName::ViewerString(id) => format!("@{},-{id}", viewer_exe.to_string_lossy()),
    }
}

fn expand_sz(text: &str) -> RegValue {
    let mut bytes = Vec::with_capacity((text.len() + 1) * 2);
    for unit in text.encode_utf16().chain(std::iter::once(0)) {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    RegValue {
        bytes,
        vtype: REG_EXPAND_SZ,
    }
}

fn user_choice_progid(hkcu: &RegKey, ext: &str) -> Option<String> {
    let candidates = [
        // Windows 11 24H2+
        format!(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.{ext}\UserChoiceLatest\ProgId"
        ),
        // Windows 10 / 早期 Windows 11
        format!(
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.{ext}\UserChoice"
        ),
    ];
    for path in candidates {
        let Ok(key) = hkcu.open_subkey_with_flags(&path, KEY_READ) else {
            continue;
        };
        if let Ok(prog) = key.get_value::<String, _>("ProgId") {
            let trimmed = prog.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

/// 打开 Windows「默认应用」设置页；已注册能力时直达 FontFox 字体查看器条目。
pub fn open_default_apps_settings() -> Result<(), String> {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let registered = hkcu
        .open_subkey_with_flags(REGISTERED_APPS_KEY, KEY_READ)
        .ok()
        .and_then(|k| k.get_value::<String, _>(REGISTERED_APP_NAME).ok())
        .is_some();

    let primary = if registered {
        format!("ms-settings:defaultapps?registeredAppUser={REGISTERED_APP_NAME}")
    } else {
        "ms-settings:defaultapps".to_string()
    };

    let launch_uri = |uri: &str| -> bool {
        let verb: Vec<u16> = "open\0".encode_utf16().collect();
        let target: Vec<u16> = uri.encode_utf16().chain(std::iter::once(0)).collect();
        let code = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            ) as isize
        };
        code > 32
    };

    if launch_uri(&primary) {
        return Ok(());
    }
    if registered && launch_uri("ms-settings:defaultapps") {
        return Ok(());
    }
    Err("Unable to open Windows Default Apps settings.".to_string())
}

fn notify_shell_assoc_changed() {
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe {
        SHChangeNotify(
            SHCNE_ASSOCCHANGED as i32,
            SHCNF_IDLIST,
            std::ptr::null(),
            std::ptr::null(),
        );
    }
}

fn delete_subkey_if_empty(parent: &RegKey, name: &str) {
    let Ok(sub) = parent.open_subkey_with_flags(name, KEY_READ) else {
        return;
    };
    let empty_vals = sub.enum_values().next().is_none();
    let empty_keys = sub.enum_keys().next().is_none();
    drop(sub);
    if empty_vals && empty_keys {
        let _ = parent.delete_subkey(name);
    }
}

/// 查询字体查看器的当前用户文件关联状态。
pub fn status() -> FileAssociationStatus {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let expected_cmd = crate::viewer::viewer_exe_path()
        .ok()
        .map(|p| open_command_for(&p));

    let app_cmd = hkcu
        .open_subkey_with_flags(format!(r"{APP_EXE_KEY}\shell\open\command"), KEY_READ)
        .ok()
        .and_then(|k| k.get_value::<String, _>("").ok());
    let app_cmd_matches = match (&expected_cmd, &app_cmd) {
        (Some(expected), Some(actual)) => expected.eq_ignore_ascii_case(actual),
        _ => false,
    };

    let mut all_associated = expected_cmd.is_some();
    let mut has_any = false;
    let mut associated_exts = Vec::new();
    let mut overridden_exts = Vec::new();

    if let Ok(reg_apps) = hkcu.open_subkey_with_flags(REGISTERED_APPS_KEY, KEY_READ) {
        if reg_apps.get_value::<String, _>(REGISTERED_APP_NAME).is_ok() {
            has_any = true;
        }
    }
    if hkcu.open_subkey_with_flags(APP_EXE_KEY, KEY_READ).is_ok() {
        has_any = true;
    }

    for spec in FORMAT_SPECS {
        let dot_ext = format!(".{}", spec.ext);
        let progid = progid_for(spec.ext);
        let ext_path = format!(r"Software\Classes\{dot_ext}");
        let prog_path = format!(r"Software\Classes\{progid}");

        let ext_default = hkcu
            .open_subkey_with_flags(&ext_path, KEY_READ)
            .ok()
            .and_then(|k| k.get_value::<String, _>("").ok());
        let prog_cmd = hkcu
            .open_subkey_with_flags(format!(r"{prog_path}\shell\open\command"), KEY_READ)
            .ok()
            .and_then(|k| k.get_value::<String, _>("").ok());

        let has_open_with = hkcu
            .open_subkey_with_flags(format!(r"{ext_path}\OpenWithProgids"), KEY_READ)
            .ok()
            .and_then(|k| k.get_raw_value(&progid).ok())
            .is_some();

        let ext_matches = ext_default
            .as_deref()
            .is_some_and(|v| v.eq_ignore_ascii_case(&progid));
        if ext_matches || prog_cmd.is_some() || has_open_with {
            has_any = true;
        }

        let prog_cmd_matches = match (&expected_cmd, &prog_cmd) {
            (Some(expected), Some(actual)) => expected.eq_ignore_ascii_case(actual),
            _ => false,
        };

        let is_linked = match user_choice_progid(&hkcu, spec.ext) {
            Some(uc) => {
                if uc.eq_ignore_ascii_case(&progid) {
                    prog_cmd_matches
                } else if uc.eq_ignore_ascii_case(r"Applications\fontfox-viewer.exe") {
                    app_cmd_matches
                } else {
                    overridden_exts.push(dot_ext.clone());
                    false
                }
            }
            None => ext_matches && prog_cmd_matches,
        };

        if is_linked {
            associated_exts.push(dot_ext);
        } else {
            all_associated = false;
        }
    }

    FileAssociationStatus {
        associated: all_associated && overridden_exts.is_empty(),
        has_any,
        associated_exts,
        overridden_exts,
        extensions: FORMAT_SPECS
            .iter()
            .map(|spec| format!(".{}", spec.ext))
            .collect(),
    }
}

fn find_format_spec(ext: &str) -> Result<&'static FormatSpec, String> {
    let normalized = ext.trim().trim_start_matches('.');
    FORMAT_SPECS
        .iter()
        .find(|spec| spec.ext.eq_ignore_ascii_case(normalized))
        .ok_or_else(|| format!("Unsupported font format: {ext}"))
}

fn ensure_app_registration(
    hkcu: &RegKey,
    cmd: &str,
    display_name: &str,
) -> Result<(RegKey, RegKey), String> {
    // 1. Applications\fontfox-viewer.exe
    let (app_key, _) = hkcu
        .create_subkey(APP_EXE_KEY)
        .map_err(|e| format!("Unable to register viewer application: {e}"))?;
    app_key
        .set_value("FriendlyAppName", &display_name)
        .map_err(|e| format!("Unable to write FriendlyAppName: {e}"))?;
    let (app_cmd, _) = app_key
        .create_subkey(r"shell\open\command")
        .map_err(|e| format!("Unable to write viewer open command: {e}"))?;
    app_cmd
        .set_value("", &cmd)
        .map_err(|e| format!("Unable to write viewer command value: {e}"))?;
    let (supported_types, _) = app_key
        .create_subkey("SupportedTypes")
        .map_err(|e| format!("Unable to write SupportedTypes: {e}"))?;

    // 2. RegisteredApplications + Capabilities
    let (cap_key, _) = hkcu
        .create_subkey(CAPABILITIES_KEY)
        .map_err(|e| format!("Unable to create capabilities key: {e}"))?;
    cap_key
        .set_value("ApplicationName", &display_name)
        .map_err(|e| format!("Unable to write ApplicationName: {e}"))?;
    cap_key
        .set_value("ApplicationDescription", &display_name)
        .map_err(|e| format!("Unable to write ApplicationDescription: {e}"))?;
    let (file_assocs, _) = cap_key
        .create_subkey("FileAssociations")
        .map_err(|e| format!("Unable to create FileAssociations key: {e}"))?;
    let (reg_apps, _) = hkcu
        .create_subkey(REGISTERED_APPS_KEY)
        .map_err(|e| format!("Unable to open RegisteredApplications: {e}"))?;
    reg_apps
        .set_value(REGISTERED_APP_NAME, &CAPABILITIES_KEY)
        .map_err(|e| format!("Unable to register application capabilities: {e}"))?;

    Ok((supported_types, file_assocs))
}

fn register_format_spec(
    hkcu: &RegKey,
    viewer_exe: &Path,
    cmd: &str,
    supported_types: &RegKey,
    file_assocs: &RegKey,
    spec: &FormatSpec,
    disable_thumbnails: bool,
) -> Result<(), String> {
    let dot_ext = format!(".{}", spec.ext);
    let progid = progid_for(spec.ext);

    let _ = supported_types.set_value(&dot_ext, &"");
    file_assocs
        .set_value(&dot_ext, &progid)
        .map_err(|e| format!("Unable to write capability for {dot_ext}: {e}"))?;

    let (prog_key, _) = hkcu
        .create_subkey(format!(r"Software\Classes\{progid}"))
        .map_err(|e| format!("Unable to create ProgID {progid}: {e}"))?;
    prog_key
        .set_value("", &spec.default_desc)
        .map_err(|e| format!("Unable to write description for {progid}: {e}"))?;
    let ftn = friendly_type_name_for(viewer_exe, spec.friendly_type_name);
    let _ = prog_key.set_value("FriendlyTypeName", &ftn);
    // 与系统 ttffile/otffile 保持一致：避免资源管理器在缩略图上叠加额外角标
    let _ = prog_key.set_value("Treatment", &0u32);
    let _ = prog_key.set_value("TypeOverlay", &"");

    let icon_val = default_icon_for(viewer_exe, spec.icon_res_id);
    let (icon_key, _) = prog_key
        .create_subkey("DefaultIcon")
        .map_err(|e| format!("Unable to create DefaultIcon for {progid}: {e}"))?;
    icon_key
        .set_value("", &icon_val)
        .map_err(|e| format!("Unable to write DefaultIcon for {progid}: {e}"))?;

    let (open_cmd_key, _) = prog_key
        .create_subkey(r"shell\open\command")
        .map_err(|e| format!("Unable to create open command for {progid}: {e}"))?;
    open_cmd_key
        .set_value("", &cmd)
        .map_err(|e| format!("Unable to write open command for {progid}: {e}"))?;

    if spec.desktop_shellex {
        if disable_thumbnails {
            let _ = prog_key.delete_subkey_all(format!(r"shellex\{SHELLEX_THUMBNAIL_IID}"));
        } else if let Ok((thumb_key, _)) =
            prog_key.create_subkey(format!(r"shellex\{SHELLEX_THUMBNAIL_IID}"))
        {
            let _ = thumb_key.set_value("", &SHELLEX_THUMBNAIL_CLSID);
        }
        if let Ok((preview_key, _)) =
            prog_key.create_subkey(format!(r"shellex\{SHELLEX_PREVIEW_IID}"))
        {
            let _ = preview_key.set_value("", &SHELLEX_PREVIEW_CLSID);
        }
        if let Ok((install_key, _)) =
            prog_key.create_subkey(r"shellex\ContextMenuHandlers\InstallFont")
        {
            let _ = install_key.set_value("", &SHELLEX_INSTALL_CLSID);
        }
        if let Ok((print_key, _)) = prog_key.create_subkey(r"shell\print\command") {
            let _ = print_key.set_raw_value("", &expand_sz(DEFAULT_PRINT_COMMAND));
        }
    }

    let (ext_key, _) = hkcu
        .create_subkey(format!(r"Software\Classes\{dot_ext}"))
        .map_err(|e| format!("Unable to create {dot_ext} key: {e}"))?;
    ext_key
        .set_value("", &progid)
        .map_err(|e| format!("Unable to set default ProgID for {dot_ext}: {e}"))?;
    let (open_with, _) = ext_key
        .create_subkey("OpenWithProgids")
        .map_err(|e| format!("Unable to create OpenWithProgids for {dot_ext}: {e}"))?;
    open_with
        .set_value(&progid, &"")
        .map_err(|e| format!("Unable to register OpenWithProgids for {dot_ext}: {e}"))?;

    Ok(())
}

fn unregister_format_spec(hkcu: &RegKey, classes: Option<&RegKey>, spec: &FormatSpec) {
    let dot_ext = format!(".{}", spec.ext);
    let progid = progid_for(spec.ext);

    let _ = hkcu.delete_subkey_all(format!(r"Software\Classes\{progid}"));

    if let Ok(ext_key) =
        hkcu.open_subkey_with_flags(format!(r"Software\Classes\{dot_ext}"), KEY_READ | KEY_WRITE)
    {
        if let Ok(open_with) =
            ext_key.open_subkey_with_flags("OpenWithProgids", KEY_READ | KEY_WRITE)
        {
            let _ = open_with.delete_value(&progid);
            drop(open_with);
            delete_subkey_if_empty(&ext_key, "OpenWithProgids");
        }
        if let Ok(current_default) = ext_key.get_value::<String, _>("") {
            if current_default.eq_ignore_ascii_case(&progid) {
                let _ = ext_key.delete_value("");
            }
        }
        drop(ext_key);
        if let Some(cls) = classes {
            delete_subkey_if_empty(cls, &dot_ext);
        }
    }

    if let Ok(supported) = hkcu.open_subkey_with_flags(
        format!(r"{APP_EXE_KEY}\SupportedTypes"),
        KEY_READ | KEY_WRITE,
    ) {
        let _ = supported.delete_value(&dot_ext);
    }
    if let Ok(file_assocs) = hkcu.open_subkey_with_flags(
        format!(r"{CAPABILITIES_KEY}\FileAssociations"),
        KEY_READ | KEY_WRITE,
    ) {
        let _ = file_assocs.delete_value(&dot_ext);
    }
}

fn has_remaining_format_registration(hkcu: &RegKey) -> bool {
    for spec in FORMAT_SPECS {
        let progid = progid_for(spec.ext);
        if hkcu
            .open_subkey_with_flags(format!(r"Software\Classes\{progid}"), KEY_READ)
            .is_ok()
        {
            return true;
        }
    }
    false
}

fn cleanup_app_registration(hkcu: &RegKey) {
    let _ = hkcu.delete_subkey_all(APP_EXE_KEY);
    if let Ok(reg_apps) = hkcu.open_subkey_with_flags(REGISTERED_APPS_KEY, KEY_READ | KEY_WRITE) {
        let _ = reg_apps.delete_value(REGISTERED_APP_NAME);
    }
    let _ = hkcu.delete_subkey_all(CAPABILITIES_KEY);
    if let Ok(software) = hkcu.open_subkey_with_flags("Software", KEY_READ | KEY_WRITE) {
        delete_subkey_if_empty(&software, "FontFox");
    }
}

/// 将全部受支持字体格式关联到同目录 `fontfox-viewer.exe`，写入对应格式图标并按当前设置处理缩略图。
pub fn set_viewer_associations(app_name: &str) -> Result<FileAssociationStatus, String> {
    let viewer_exe = crate::viewer::viewer_exe_path()?;
    let cmd = open_command_for(&viewer_exe);
    let display_name = if app_name.trim().is_empty() {
        "FontFox Font Viewer"
    } else {
        app_name.trim()
    };
    let disable_thumbnails = crate::settings::load().disable_font_thumbnails;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (supported_types, file_assocs) = ensure_app_registration(&hkcu, &cmd, display_name)?;
    for spec in FORMAT_SPECS {
        register_format_spec(
            &hkcu,
            &viewer_exe,
            &cmd,
            &supported_types,
            &file_assocs,
            spec,
            disable_thumbnails,
        )?;
    }

    notify_shell_assoc_changed();
    Ok(status())
}

/// 将指定的一组受支持字体格式批量关联到同目录 `fontfox-viewer.exe`，写入对应格式图标并按当前设置处理缩略图。
pub fn set_viewer_associations_for_exts(
    exts: &[&str],
    app_name: &str,
) -> Result<FileAssociationStatus, String> {
    let mut specs = Vec::new();
    for raw in exts {
        if raw.trim().is_empty() {
            continue;
        }
        let spec = find_format_spec(raw)?;
        if !specs.iter().any(|s: &&FormatSpec| s.ext == spec.ext) {
            specs.push(spec);
        }
    }
    if specs.is_empty() {
        return Ok(status());
    }

    let viewer_exe = crate::viewer::viewer_exe_path()?;
    let cmd = open_command_for(&viewer_exe);
    let display_name = if app_name.trim().is_empty() {
        "FontFox Font Viewer"
    } else {
        app_name.trim()
    };
    let disable_thumbnails = crate::settings::load().disable_font_thumbnails;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (supported_types, file_assocs) = ensure_app_registration(&hkcu, &cmd, display_name)?;
    for spec in specs {
        register_format_spec(
            &hkcu,
            &viewer_exe,
            &cmd,
            &supported_types,
            &file_assocs,
            spec,
            disable_thumbnails,
        )?;
    }

    notify_shell_assoc_changed();
    Ok(status())
}

/// 将单个受支持字体格式关联到同目录 `fontfox-viewer.exe`，写入对应格式图标并按当前设置处理缩略图。
pub fn set_viewer_association(ext: &str, app_name: &str) -> Result<FileAssociationStatus, String> {
    let spec = find_format_spec(ext)?;
    let viewer_exe = crate::viewer::viewer_exe_path()?;
    let cmd = open_command_for(&viewer_exe);
    let display_name = if app_name.trim().is_empty() {
        "FontFox Font Viewer"
    } else {
        app_name.trim()
    };
    let disable_thumbnails = crate::settings::load().disable_font_thumbnails;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (supported_types, file_assocs) = ensure_app_registration(&hkcu, &cmd, display_name)?;
    register_format_spec(
        &hkcu,
        &viewer_exe,
        &cmd,
        &supported_types,
        &file_assocs,
        spec,
        disable_thumbnails,
    )?;

    notify_shell_assoc_changed();
    Ok(status())
}

/// 启用或禁用当前用户的 Windows 字体文件图标缩略图（同步维护 FontFox ProgID 与系统内置字体 ProgID）。
pub fn set_font_thumbnails_disabled(disabled: bool) -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let classes = hkcu
        .open_subkey_with_flags(r"Software\Classes", KEY_READ | KEY_WRITE)
        .or_else(|_| hkcu.create_subkey(r"Software\Classes").map(|(k, _)| k))
        .map_err(|e| format!("Unable to open Software\\Classes: {e}"))?;

    // 1. 同步已注册的 FontFox 桌面字体 ProgID
    for spec in FORMAT_SPECS.iter().filter(|s| s.desktop_shellex) {
        let progid = progid_for(spec.ext);
        let Ok(prog_key) = classes.open_subkey_with_flags(&progid, KEY_READ | KEY_WRITE) else {
            continue;
        };
        let thumb_rel = format!(r"shellex\{SHELLEX_THUMBNAIL_IID}");
        if disabled {
            let _ = prog_key.delete_subkey_all(&thumb_rel);
        } else {
            let (thumb_key, _) = prog_key
                .create_subkey(&thumb_rel)
                .map_err(|e| format!("Unable to restore thumbnail handler for {progid}: {e}"))?;
            thumb_key
                .set_value("", &SHELLEX_THUMBNAIL_CLSID)
                .map_err(|e| format!("Unable to write thumbnail CLSID for {progid}: {e}"))?;
        }
    }

    // 2. 在当前用户层覆写或恢复 Windows 内置字体 ProgID 的缩略图处理器
    for progid in SYSTEM_THUMBNAIL_PROGIDS {
        let thumb_path = format!(r"{progid}\shellex\{SHELLEX_THUMBNAIL_IID}");
        if disabled {
            let (thumb_key, _) = classes
                .create_subkey(&thumb_path)
                .map_err(|e| format!("Unable to override thumbnail handler for {progid}: {e}"))?;
            thumb_key
                .set_value("", &"")
                .map_err(|e| format!("Unable to disable thumbnail handler for {progid}: {e}"))?;
        } else {
            let _ = classes.delete_subkey_all(&thumb_path);
            if let Ok(prog_key) = classes.open_subkey_with_flags(progid, KEY_READ | KEY_WRITE) {
                delete_subkey_if_empty(&prog_key, "shellex");
            }
            delete_subkey_if_empty(&classes, progid);
        }
    }

    notify_shell_assoc_changed();
    Ok(())
}

/// 取消全部由 FontFox 写入的字体查看器文件关联并恢复系统默认。
pub fn clear_viewer_associations() -> Result<FileAssociationStatus, String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let classes = hkcu
        .open_subkey_with_flags(r"Software\Classes", KEY_READ | KEY_WRITE)
        .ok();

    for spec in FORMAT_SPECS {
        unregister_format_spec(&hkcu, classes.as_ref(), spec);
    }
    cleanup_app_registration(&hkcu);

    notify_shell_assoc_changed();
    Ok(status())
}

/// 取消单个受支持字体格式由 FontFox 写入的文件关联并恢复系统默认；无剩余格式时同步清理应用注册项。
pub fn clear_viewer_association(ext: &str) -> Result<FileAssociationStatus, String> {
    let spec = find_format_spec(ext)?;
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let classes = hkcu
        .open_subkey_with_flags(r"Software\Classes", KEY_READ | KEY_WRITE)
        .ok();

    unregister_format_spec(&hkcu, classes.as_ref(), spec);
    if !has_remaining_format_registration(&hkcu) {
        cleanup_app_registration(&hkcu);
    }

    notify_shell_assoc_changed();
    Ok(status())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_specs_match_viewer_supported_exts() {
        let spec_exts: Vec<&str> = FORMAT_SPECS.iter().map(|s| s.ext).collect();
        assert_eq!(spec_exts, crate::viewer::SUPPORTED_EXTS);
    }

    #[test]
    fn formats_progid_open_command_and_default_icon() {
        let exe = Path::new(r"C:\Program Files\FontFox\fontfox-viewer.exe");
        assert_eq!(progid_for("ttf"), "FontFox.Viewer.ttf");
        assert_eq!(
            open_command_for(exe),
            r#""C:\Program Files\FontFox\fontfox-viewer.exe" "%1""#
        );
        assert_eq!(
            default_icon_for(exe, 32520),
            r#""C:\Program Files\FontFox\fontfox-viewer.exe",-32520"#
        );
        assert_eq!(
            friendly_type_name_for(exe, FriendlyTypeName::ViewerString(101)),
            r"@C:\Program Files\FontFox\fontfox-viewer.exe,-101"
        );
        let ids: std::collections::HashSet<u16> =
            FORMAT_SPECS.iter().map(|spec| spec.icon_res_id).collect();
        assert_eq!(ids.len(), FORMAT_SPECS.len());
        assert_eq!(find_format_spec(".ttf").unwrap().ext, "ttf");
        assert_eq!(find_format_spec("WOFF2").unwrap().ext, "woff2");
        assert!(find_format_spec(".exe").is_err());
    }
}
