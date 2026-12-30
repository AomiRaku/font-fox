// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

import { invoke } from "@tauri-apps/api/core";

import type {
  AboutPayload,
  DeleteReport,
  FileAssociationStatus,
  FontListPayload,
  HiddenReport,
  InstallCandidate,
  InstallItemResult,
  InstallPickerLabels,
  Scope,
  Settings,
  ViewerFontInfo,
  ViewerInitialLaunch,
  ViewerOpenResult,
  ViewerPickerLabels,
} from "./types";

export const api = {
  listFonts: () => invoke<FontListPayload>("list_fonts"),

  setFontsHidden: (ids: string[], hidden: boolean) =>
    invoke<HiddenReport>("set_fonts_hidden", { ids, hidden }),

  deleteFonts: (ids: string[]) => invoke<DeleteReport>("delete_fonts", { ids }),

  cleanMissing: (ids: string[]) => invoke<DeleteReport>("clean_missing", { ids }),

  getSettings: () => invoke<Settings>("get_settings"),

  loadLibrary: () => invoke<import("./types").Library>("load_library"),

  saveLibrary: (library: import("./types").Library) =>
    invoke<void>("save_library", { library }),

  exportFonts: (items: Array<{ path: string; fileName: string }>, labels: { title: string; folderTitle: string; fontFiles: string; allFiles: string; overwriteMessage: string }) =>
    invoke<number>("export_fonts", { items, labels }),

  launchInstaller: (paths?: string[]) =>
    invoke<void>("launch_installer", paths && paths.length > 0 ? { paths } : {}),

  launchViewer: (path?: string, options?: { single?: boolean; faceIndex?: number }) =>
    invoke<void>("launch_viewer", {
      path: path ?? null,
      single: options?.single ?? false,
      faceIndex: options?.faceIndex ?? null,
    }),

  setMainDropEnabled: (enabled: boolean) =>
    invoke<void>("set_main_drop_enabled", { enabled }),

  viewerAssociationStatus: () =>
    invoke<FileAssociationStatus>("viewer_association_status"),

  setViewerAssociations: (appName: string) =>
    invoke<FileAssociationStatus>("set_viewer_associations", { appName }),

  setViewerAssociation: (ext: string, appName: string) =>
    invoke<FileAssociationStatus>("set_viewer_association", { ext, appName }),

  clearViewerAssociations: () =>
    invoke<FileAssociationStatus>("clear_viewer_associations"),

  clearViewerAssociation: (ext: string) =>
    invoke<FileAssociationStatus>("clear_viewer_association", { ext }),

  setFontThumbnailsDisabled: (disabled: boolean) =>
    invoke<void>("set_font_thumbnails_disabled", { disabled }),

  openDefaultAppsSettings: () => invoke<void>("open_default_apps_settings"),

  launchMainApp: () => invoke<void>("launch_main_app"),

  takeInitialViewerLaunch: () =>
    invoke<ViewerInitialLaunch | null>("take_initial_viewer_launch"),

  pickViewerFont: (labels: ViewerPickerLabels) =>
    invoke<string | null>("pick_viewer_font", { labels }),

  pickViewerFolder: (labels: ViewerPickerLabels) =>
    invoke<string | null>("pick_viewer_folder", { labels }),

  openViewerTarget: (path: string, options?: { single?: boolean; faceIndex?: number }) =>
    invoke<ViewerOpenResult>("open_viewer_target", {
      path,
      single: options?.single ?? false,
      faceIndex: options?.faceIndex ?? 0,
    }),

  inspectViewerFont: (path: string, faceIndex = 0) =>
    invoke<ViewerFontInfo>("inspect_viewer_font", { path, faceIndex }),

  peekViewerFontName: (path: string) =>
    invoke<string | null>("peek_viewer_font_name", { path }),

  peekViewerFontNames: (paths: string[]) =>
    invoke<Array<[string, string]>>("peek_viewer_font_names", { paths }),

  takeInitialInstallPaths: () => invoke<string[]>("take_initial_install_paths"),

  pickInstallFiles: (labels: InstallPickerLabels) =>
    invoke<string[] | null>("pick_install_files", { labels }),

  pickInstallFolder: (labels: InstallPickerLabels) =>
    invoke<string | null>("pick_install_folder", { labels }),

  scanInstallSources: (paths: string[], isFolder: boolean) =>
    invoke<InstallCandidate[]>("scan_install_sources", { paths, isFolder }),

  scanDroppedPaths: (paths: string[]) =>
    invoke<InstallCandidate[]>("scan_dropped_paths", { paths }),

  beginInstallSession: (asSystem: boolean) =>
    invoke<void>("begin_install_session", { asSystem }),

  installFontItem: (candidate: InstallCandidate, asSystem: boolean, overwrite: boolean) =>
    invoke<InstallItemResult>("install_font_item", { candidate, asSystem, overwrite }),

  endInstallSession: (installedCount: number) =>
    invoke<void>("end_install_session", { installedCount }),

  notifyInstallDone: () => invoke<void>("notify_install_done"),
  saveSettings: (settings: Settings) =>
    invoke<void>("save_settings", { settings }),

  setTheme: (theme: string) => invoke<void>("set_theme", { theme }),

  setViewerSidebarOpen: (open: boolean) =>
    invoke<void>("set_viewer_sidebar_open", { open }),

  recordViewerLaunch: () => invoke<number>("record_viewer_launch"),

  resetViewerLaunchCount: () => invoke<void>("reset_viewer_launch_count"),

  about: () => invoke<AboutPayload>("about"),

  revealPath: (path: string) => invoke<void>("reveal_path", { path }),

  revealWindow: () => invoke<void>("reveal_window"),

  registryLocation: (scope: Scope) =>
    invoke<string>("registry_location", { scope }),

  /** Windows「应用模式」当前解析结果（读 AppsUseLightTheme）。 */
  systemTheme: () => invoke<string>("system_theme"),

  /** 切换字体禁用方式（会迁移当前已禁用的字体）。 */
  setDisableMode: (mode: "windows" | "dynamic") =>
    invoke<{ mode: string; migrated: number; failed: number; errors: string[] }>(
      "set_disable_mode",
      { mode },
    ),

  /** 重置流程：强制对账隔离目录与禁用清单（不受当前禁用模式限制）。 */
  reconcileDisabledForReset: () =>
    invoke<{
      extra: Array<{ path: string; fileName: string; family: string; style: string }>;
      missing: Array<{ id: string; family: string; style: string }>;
      reinstalledCount: number;
    }>("reconcile_disabled", { force: true }),

  /** 重置流程：恢复全部已停用字体。 */
  restoreAllFonts: () => invoke<number>("restore_all_fonts"),

  /** 把指定隔离字体文件移动到桌面 FontFox Uninstalled Fonts。 */
  moveDisabledToDesktop: (paths: string[]) =>
    invoke<number>("move_disabled_to_desktop", { paths }),

  /** 把隔离目录剩余字体全部移动到桌面。 */
  moveQuarantinedToDesktop: () =>
    invoke<number>("move_quarantined_to_desktop"),

  /** 删除 `%USERPROFILE%\.FontFox\` 下的全部内容。 */
  resetUserData: () => invoke<void>("reset_user_data"),

  /** 重启应用。 */
  restartApp: () => invoke<void>("restart_app"),

  /** 启动时对账隔离目录与禁用清单。 */
  reconcileDisabled: () =>
    invoke<{
      extra: Array<{ path: string; fileName: string; family: string; style: string }>;
      missing: Array<{ id: string; family: string; style: string }>;
      reinstalledCount: number;
    }>("reconcile_disabled"),

  /** 把多出来的隔离文件加入禁用清单。 */
  adoptDisabledFiles: (paths: string[]) => invoke<number>("adopt_disabled_files", { paths }),

  /** 删除文件已丢失的禁用清单记录。 */
  dropMissingDisabled: (ids: string[]) => invoke<number>("drop_missing_disabled", { ids }),

  /** 删除隔离目录中未登记的额外字体文件。 */
  removeExtraDisabled: (paths: string[]) =>
    invoke<number>("remove_extra_disabled", { paths }),

  /** 详情面板所需的附加字段（按需查询，不包含在列表返回中）。 */
  fontExtras: (ids: string[]) =>
    invoke<Array<{ id: string; families: string[]; version: string; copyright: string }>>(
      "font_extras",
      { ids },
    ),

  /** 用系统默认浏览器打开 GitHub 链接。 */
  openUrl: (url: string) => invoke<void>("open_url", { url }),

  /** 打开 DevTools（设置里的开发者工具开关）。 */
  openDevTools: () => invoke<void>("open_devtools"),
  micaSupported: () => invoke<boolean>("mica_supported"),
  setWindowMica: (mode: "off" | "sidebar" | "full", dark: boolean) =>
    invoke<void>("set_window_mica", { mode, dark }),

  /** 可用语言包列表（exe 同级 `lang/*.ini`）。 */
  listLanguages: () =>
    invoke<Array<{ id: string; name: string; code: string }>>("list_languages"),

  /** 当前 Windows 用户区域设置（BCP 47，例如 `zh-CN`）。 */
  systemLocale: () => invoke<string>("system_locale"),

  /** 检测系统地区或系统时区是否为中国大陆，控制「更新来源」设置项显隐。 */
  updateSourceAvailable: () => invoke<boolean>("update_source_available"),

  /** 检查最新 Release；没有新版本时返回 null。 */
  checkUpdate: (source: string) =>
    invoke<import("./types").UpdateInfo | null>("check_update", { source }),

  /** 读取指定版本的 release 正文。 */
  releaseNotes: (source: string, version: string) =>
    invoke<string>("release_notes", { source, version }),

  /** 启动 FontFox Elevator 独立窗口下载指定版本更新。 */
  startUpdateDownload: (source: string, version: string) =>
    invoke<void>("start_update_download", { source, version }),

  /** 读取外挂语言包（`lang/<id>.ini`）。 */
  loadLanguage: (id: string) =>
    invoke<import("./i18n").LanguagePack>("load_language", { id }),
};

/** 把 Rust 侧的错误统一压成可读字符串。 */
export function errorText(err: unknown): string {
  if (typeof err === "string") return err;
  if (err instanceof Error) return err.message;
  return String(err);
}