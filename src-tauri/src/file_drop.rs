// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

//! 主窗口可控 Win32 OLE 文件拖放目标：
//! 启用时接受文件拖放并推送 `main-file-drop` 事件，禁用时返回 `DROPEFFECT_NONE`
//! 使 Windows 展示系统原生禁用光标。

use std::ffi::{c_void, OsString};
use std::os::windows::ffi::OsStringExt;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Arc;

use serde::Serialize;
use tauri::{Emitter, Manager};
use windows_sys::core::{GUID, HRESULT};
use windows_sys::Win32::Foundation::{
    BOOL, DRAGDROP_E_INVALIDHWND, E_NOINTERFACE, HWND, LPARAM, POINTL, S_OK,
};
use windows_sys::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, STGMEDIUM, TYMED_HGLOBAL};
use windows_sys::Win32::System::Ole::{
    RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop, DROPEFFECT, DROPEFFECT_COPY,
    DROPEFFECT_NONE,
};
use windows_sys::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows_sys::Win32::UI::WindowsAndMessaging::EnumChildWindows;

/// 推送给主窗口前端的文件拖放事件名。
pub const MAIN_FILE_DROP_EVENT: &str = "main-file-drop";

const CF_HDROP: u16 = 15;

const IID_IUNKNOWN: GUID = GUID {
    data1: 0x0000_0000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

const IID_IDROPTARGET: GUID = GUID {
    data1: 0x0000_0122,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// 主窗口拖放启用状态（由前端根据 `dropAction` 与模态弹窗状态动态切换）。
pub struct MainDropState {
    enabled: Arc<AtomicBool>,
    rehooked: AtomicBool,
}

impl MainDropState {
    pub fn new(initial: bool) -> Self {
        Self {
            enabled: Arc::new(AtomicBool::new(initial)),
            rehooked: AtomicBool::new(false),
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.enabled)
    }

    /// 前端就绪后在主线程补挂一次，覆盖 WebView2 异步创建的子窗口。
    pub fn ensure_hooked(&self, app: &tauri::AppHandle) {
        if self.rehooked.swap(true, Ordering::Relaxed) {
            return;
        }
        let app_handle = app.clone();
        let flag = self.flag();
        let _ = app.run_on_main_thread(move || {
            if let Some(window) = app_handle.get_webview_window("main") {
                if let Ok(hwnd) = window.hwnd() {
                    install(hwnd.0, app_handle.clone(), flag);
                }
            }
        });
    }
}

#[derive(Clone, Serialize)]
struct MainDropPayload {
    #[serde(rename = "type")]
    kind: &'static str,
    paths: Vec<String>,
}

#[repr(C)]
struct DropTargetVtbl {
    query_interface: unsafe extern "system" fn(*mut c_void, *const GUID, *mut *mut c_void) -> HRESULT,
    add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    drag_enter: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, POINTL, *mut DROPEFFECT) -> HRESULT,
    drag_over: unsafe extern "system" fn(*mut c_void, u32, POINTL, *mut DROPEFFECT) -> HRESULT,
    drag_leave: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    drop: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, POINTL, *mut DROPEFFECT) -> HRESULT,
}

#[repr(C)]
struct MainDropTarget {
    vtbl: *const DropTargetVtbl,
    refs: AtomicU32,
    enabled: Arc<AtomicBool>,
    valid: AtomicBool,
    active_enters: Arc<AtomicUsize>,
    app: tauri::AppHandle,
}

static DROP_TARGET_VTBL: DropTargetVtbl = DropTargetVtbl {
    query_interface,
    add_ref,
    release,
    drag_enter,
    drag_over,
    drag_leave,
    drop: drop_files,
};

fn guid_eq(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

unsafe fn extract_hdrop_paths(data_obj: *mut c_void) -> Vec<String> {
    if data_obj.is_null() {
        return Vec::new();
    }
    type GetDataFn =
        unsafe extern "system" fn(*mut c_void, *const FORMATETC, *mut STGMEDIUM) -> HRESULT;
    let vtbl = *(data_obj as *const *const *const c_void);
    if vtbl.is_null() {
        return Vec::new();
    }
    let get_data: GetDataFn = std::mem::transmute(*vtbl.add(3));
    let format = FORMATETC {
        cfFormat: CF_HDROP,
        ptd: ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT,
        lindex: -1,
        tymed: TYMED_HGLOBAL as u32,
    };
    let mut medium: STGMEDIUM = std::mem::zeroed();
    if get_data(data_obj, &format, &mut medium) < 0 {
        return Vec::new();
    }

    let mut out = Vec::new();
    if medium.tymed == TYMED_HGLOBAL as u32 {
        let hdrop = medium.u.hGlobal as HDROP;
        if !hdrop.is_null() {
            let count = DragQueryFileW(hdrop, u32::MAX, ptr::null_mut(), 0);
            for index in 0..count {
                let len = DragQueryFileW(hdrop, index, ptr::null_mut(), 0) as usize;
                if len == 0 {
                    continue;
                }
                let mut buf = vec![0u16; len + 1];
                let written =
                    DragQueryFileW(hdrop, index, buf.as_mut_ptr(), buf.len() as u32) as usize;
                if written == 0 {
                    continue;
                }
                let path = OsString::from_wide(&buf[..written.min(len)])
                    .to_string_lossy()
                    .to_string();
                if !path.is_empty() {
                    out.push(path);
                }
            }
        }
    }
    ReleaseStgMedium(&mut medium);
    out
}

unsafe extern "system" fn query_interface(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() {
        return E_NOINTERFACE;
    }
    if !riid.is_null() {
        let id = &*riid;
        if guid_eq(id, &IID_IUNKNOWN) || guid_eq(id, &IID_IDROPTARGET) {
            *ppv = this;
            add_ref(this);
            return S_OK;
        }
    }
    *ppv = ptr::null_mut();
    E_NOINTERFACE
}

unsafe extern "system" fn add_ref(this: *mut c_void) -> u32 {
    let target = &*(this as *const MainDropTarget);
    target.refs.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn release(this: *mut c_void) -> u32 {
    let target = &*(this as *const MainDropTarget);
    let prev = target.refs.fetch_sub(1, Ordering::Release);
    if prev == 1 {
        std::sync::atomic::fence(Ordering::Acquire);
        drop(Box::from_raw(this as *mut MainDropTarget));
    }
    prev - 1
}

unsafe extern "system" fn drag_enter(
    this: *mut c_void,
    data_obj: *mut c_void,
    _key_state: u32,
    _pt: POINTL,
    effect: *mut DROPEFFECT,
) -> HRESULT {
    let target = &*(this as *const MainDropTarget);
    if !target.enabled.load(Ordering::Relaxed) {
        if target.valid.swap(false, Ordering::Relaxed)
            && target.active_enters.fetch_sub(1, Ordering::AcqRel) == 1
        {
            let _ = target.app.emit(
                MAIN_FILE_DROP_EVENT,
                MainDropPayload {
                    kind: "leave",
                    paths: Vec::new(),
                },
            );
        }
        if !effect.is_null() {
            *effect = DROPEFFECT_NONE;
        }
        return S_OK;
    }

    let paths = extract_hdrop_paths(data_obj);
    let valid = !paths.is_empty();
    let prev_valid = target.valid.swap(valid, Ordering::Relaxed);
    if !effect.is_null() {
        *effect = if valid {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_NONE
        };
    }
    if valid && !prev_valid {
        if target.active_enters.fetch_add(1, Ordering::AcqRel) == 0 {
            let _ = target
                .app
                .emit(MAIN_FILE_DROP_EVENT, MainDropPayload { kind: "enter", paths });
        }
    } else if !valid && prev_valid && target.active_enters.fetch_sub(1, Ordering::AcqRel) == 1 {
        let _ = target.app.emit(
            MAIN_FILE_DROP_EVENT,
            MainDropPayload {
                kind: "leave",
                paths: Vec::new(),
            },
        );
    }
    S_OK
}

unsafe extern "system" fn drag_over(
    this: *mut c_void,
    _key_state: u32,
    _pt: POINTL,
    effect: *mut DROPEFFECT,
) -> HRESULT {
    let target = &*(this as *const MainDropTarget);
    let active = target.enabled.load(Ordering::Relaxed) && target.valid.load(Ordering::Relaxed);
    if !effect.is_null() {
        *effect = if active {
            DROPEFFECT_COPY
        } else {
            DROPEFFECT_NONE
        };
    }
    S_OK
}

unsafe extern "system" fn drag_leave(this: *mut c_void) -> HRESULT {
    let target = &*(this as *const MainDropTarget);
    if target.valid.swap(false, Ordering::Relaxed)
        && target.active_enters.fetch_sub(1, Ordering::AcqRel) == 1
    {
        let _ = target.app.emit(
            MAIN_FILE_DROP_EVENT,
            MainDropPayload {
                kind: "leave",
                paths: Vec::new(),
            },
        );
    }
    S_OK
}

unsafe extern "system" fn drop_files(
    this: *mut c_void,
    data_obj: *mut c_void,
    _key_state: u32,
    _pt: POINTL,
    effect: *mut DROPEFFECT,
) -> HRESULT {
    let target = &*(this as *const MainDropTarget);
    let was_valid = target.valid.swap(false, Ordering::Relaxed);
    let active_before = if was_valid {
        target.active_enters.fetch_sub(1, Ordering::AcqRel)
    } else {
        0
    };
    if !target.enabled.load(Ordering::Relaxed) || !was_valid {
        if active_before == 1 {
            let _ = target.app.emit(
                MAIN_FILE_DROP_EVENT,
                MainDropPayload {
                    kind: "leave",
                    paths: Vec::new(),
                },
            );
        }
        if !effect.is_null() {
            *effect = DROPEFFECT_NONE;
        }
        return S_OK;
    }

    let paths = extract_hdrop_paths(data_obj);
    if !effect.is_null() {
        *effect = if paths.is_empty() {
            DROPEFFECT_NONE
        } else {
            DROPEFFECT_COPY
        };
    }
    if !paths.is_empty() {
        let _ = target
            .app
            .emit(MAIN_FILE_DROP_EVENT, MainDropPayload { kind: "drop", paths });
    } else if active_before == 1 {
        let _ = target.app.emit(
            MAIN_FILE_DROP_EVENT,
            MainDropPayload {
                kind: "leave",
                paths: Vec::new(),
            },
        );
    }
    S_OK
}

fn inject_hwnd(
    hwnd: HWND,
    app: &tauri::AppHandle,
    enabled: &Arc<AtomicBool>,
    active_enters: &Arc<AtomicUsize>,
) {
    unsafe {
        if RevokeDragDrop(hwnd) == DRAGDROP_E_INVALIDHWND {
            return;
        }
        let raw = Box::into_raw(Box::new(MainDropTarget {
            vtbl: &DROP_TARGET_VTBL,
            refs: AtomicU32::new(1),
            enabled: Arc::clone(enabled),
            valid: AtomicBool::new(false),
            active_enters: Arc::clone(active_enters),
            app: app.clone(),
        })) as *mut c_void;
        let _ = RegisterDragDrop(hwnd, raw);
        release(raw);
    }
}

/// 在主窗口及其 WebView2 子窗口上安装可控文件拖放目标（需在 UI 线程调用）。
pub(crate) fn install(hwnd: HWND, app: tauri::AppHandle, enabled: Arc<AtomicBool>) {
    struct Ctx {
        app: tauri::AppHandle,
        enabled: Arc<AtomicBool>,
        active_enters: Arc<AtomicUsize>,
    }

    unsafe extern "system" fn enum_cb(child: HWND, lparam: LPARAM) -> BOOL {
        let ctx = &*(lparam as *const Ctx);
        inject_hwnd(child, &ctx.app, &ctx.enabled, &ctx.active_enters);
        1
    }

    let ctx = Ctx {
        app,
        enabled,
        active_enters: Arc::new(AtomicUsize::new(0)),
    };
    inject_hwnd(hwnd, &ctx.app, &ctx.enabled, &ctx.active_enters);
    unsafe {
        EnumChildWindows(hwnd, Some(enum_cb), &ctx as *const Ctx as LPARAM);
    }
}
