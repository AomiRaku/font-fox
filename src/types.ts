// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

import { languageList, t } from "./i18n";

export type Scope = "system" | "user";

export type Protection =
  | "none"
  | "system"
  | "core"
  | "raster"
  | "shared-system-file";

/** 一个字体单：用户自定义的字体集合。 */
export interface Collection {
  /** 标记颜色（十六进制，不含 #）。 */
  color: string;
  id: string;
  name: string;
  /** 字体 id 列表 */
  fonts: string[];
}

/** 收藏 + 字体单，持久化在 `.FontFox/library.json`。 */
export interface Library {
  favorites: string[];
  collections: Collection[];
}

export const DEFAULT_LIBRARY: Library = { favorites: [], collections: [] };

/** 字体单数量上限。 */
export const MAX_COLLECTIONS = 20;

/** 侧栏当前视图。 */
export type SidebarView =
  | { kind: "all" }
  | { kind: "favorites" }
  | { kind: "hidden" }
  | { kind: "missing" }
  | { kind: "collection"; id: string };
export interface FontEntry {
  id: string;
  valueName: string;
  displayName: string;
  family: string;
  style: string;
  fullName: string;
  /** 主语言：中文 / 日文 / 英语 …（列表「语言」列显示这个）。 */
  language: string;
  /** 依据字形覆盖算出的全部语言，按常见度排序。 */
  languages: string[];
  /** 可变字体（含 fvar 表）。 */
  variable: boolean;
  /** 可变字体 `wght` 轴范围；非可变字体为 0。 */
  weightMin: number;
  weightMax: number;
  /** 等宽字体。 */
  monospace: boolean;
  /** 含连字特性（GSUB 的 liga / clig）。 */
  ligatures: boolean;
  /** 含 TrueType hinting 表。 */
  hinting: boolean;
  /** OpenType 排版与高级特性键列表。 */
  layoutFeatures?: string[];
  /** 可变字体的全部可调轴。 */
  axes: FontAxis[];
  /** TTC 文件中匹配到的 face 索引（非 TTC 为 0）。 */
  faceIndex?: number;
  scope: Scope;
  fileName: string;
  path: string;
  exists: boolean;
  size: number;
  /** 安装时间（Unix 秒，优先文件创建时间，读不到时回退修改时间，仍失败为 0）。 */
  addedAt: number;
  /** 文件创建时间（Unix 秒），读不到时为 0。 */
  createdAt: number;
  /** 文件修改时间（Unix 秒），读不到时为 0。 */
  modifiedAt: number;
  format: string;
  /** 轮廓类型：`TrueType` / `PostScript` / `Bitmap` / `SVG` / `Raster` / 空串。 */
  outline?: string;
  /** 是否包含数字签名（`DSIG` 表或 TTC v2.0 签名）。 */
  signed?: boolean;
  families: string[];
  protected: boolean;
  protection: Protection;
  hidden: boolean;
  requiresElevation: boolean;
  version: string;
  copyright: string;
}

export interface FontListPayload {
  fonts: FontEntry[];
  lockedFiles: string[];
}

export interface HiddenPath {
  id: string;
  path: string;
  fileName: string;
  exists: boolean;
  size: number;
}

export interface HiddenReport {
  changed: number;
  errors: string[];
  paths: HiddenPath[];
}

export interface DeleteItem {
  id: string;
  family: string;
  registryRemoved: boolean;
  fileRemoved: boolean;
  fileLocked: boolean;
  error: string | null;
}

export interface DeleteReport {
  items: DeleteItem[];
  elevationRequired: boolean;
  cancelled: boolean;
  removedCount: number;
  lockedCount: number;
  errors: string[];
}

export type ViewMode = "compact" | "preview" | "grid";
/** system = 跟随系统；dark / light = 用户显式指定。 */
export type ThemeMode = "system" | "dark" | "light";
export type ResolvedTheme = "dark" | "light";

/** 预览字号固定，不提供调节。 */
export const PREVIEW_FONT_SIZE = 24;
/** 宫格卡片样字字号（CSS px）。 */
export const GRID_PREVIEW_FONT_SIZE = 18;

export interface Settings {
  /** 界面语言：`system` 表示跟随系统，其余为 `lang/<id>.ini` 的 id。 */
  language: string;
  /** 是否在主程序列表、筛选与分组中显示 Windows 系统点阵字体（`.fon`）。 */
  showRasterFonts: boolean;
  /** 是否禁用 Windows 资源管理器的字体文件图标缩略图。 */
  disableFontThumbnails: boolean;
  viewMode: ViewMode;
  previewText: string;
  theme: ThemeMode;
  /** 字体查看器主题是否跟随主程序。 */
  viewerFollowTheme: boolean;
  /** 字体查看器独立主题模式（关闭跟随时生效）。 */
  viewerTheme: ThemeMode;
  /** 字体查看器侧栏上次展开状态。 */
  viewerSidebarOpen: boolean;
  /** 右侧详情面板是否展开（持久化）。 */
  detailOpen: boolean;
  /** 紧凑列表模式下选中 / 取消选择时是否自动显示 / 隐藏侧栏。 */
  autoDetail: boolean;
  /** 双击列表内字体时是否先显示详情面板（已显示时再双击打开字体）。 */
  dblClickShowDetail: boolean;
  /** 是否持久启用开发者工具快捷键。 */
  devTools: boolean;
  /** 字体列表行是否显示悬停底色。 */
  rowHover: boolean;
  /** 字体列表行是否显示深浅交错底色。 */
  rowStripes: boolean;
  /** Mica 模式：关闭 / 仅侧栏 / 整个界面。 */
  micaMode: MicaMode;
  /** 启动与打开关于页时是否自动检查更新。 */
  autoCheckUpdates: boolean;
  /** 软件更新源。 */
  updateSource: UpdateSource;
  /** 启动更新弹窗当日取消记录（本地日期 `YYYY-MM-DD`，空串表示未记录）。 */
  updateDismissedDate: string;
  /** 字体禁用方式：windows（Inactive Fonts）或 dynamic（注销 + 隔离文件）。 */
  disableMode: DisableMode;
  /** 下次启动时应用的禁用方式；空串表示没有待应用变更。 */
  disableModeNext: DisableMode | "";
  /** 拖放文件到主窗口时执行的操作。 */
  dropAction: DropAction;
  /** 是否已完成首次使用指引。 */
  onboardingDone: boolean;
}

export type DropAction = "none" | "install" | "view";

export interface FontAxis {
  /** 四字符轴标签：wght / wdth / slnt / ital / opsz … */
  tag: string;
  min: number;
  max: number;
  default: number;
}

export type DisableMode = "windows" | "dynamic";

export type UpdateSource = "github" | "mirror1" | "mirror2" | "mirror3";

export type MicaMode = "off" | "sidebar" | "full";

export interface UpdateInfo {
  latestVersion: string;
  notes: string;
}


export interface AboutPayload {
  version: string;
  licenseName: string;
  licenseText: string;
  noticeText: string;
  thirdPartyText: string;
}

export interface InstallPickerLabels {
  filesTitle: string;
  folderTitle: string;
  fontFiles: string;
  allFiles: string;
}

export interface InstallCandidate {
  path: string;
  fileName: string;
  family: string;
  style: string;
  displayName: string;
  version: string;
  size: number;
  format: string;
  valueName: string;
}

export type InstallItemResult =
  | { status: "installed" }
  | {
      status: "duplicate";
      existingName: string;
      existingVersion: string;
      existingSize: number;
      existingFileName: string;
      existingDisabled: boolean;
    }
  | { status: "error"; message: string };

export interface ViewerPickerLabels {
  fontTitle: string;
  folderTitle: string;
  fontFiles: string;
  allFiles: string;
}

export interface ViewerDirEntry {
  path: string;
  fileName: string;
  stem: string;
  ext: string;
  size: number;
}

export interface ViewerFaceOption {
  index: number;
  label: string;
}

export interface ViewerFontInfo {
  path: string;
  fileName: string;
  size: number;
  created: number;
  modified: number;
  family: string;
  style: string;
  fullName: string;
  displayName: string;
  language: string;
  languages: string[];
  variable: boolean;
  weightMin: number;
  weightMax: number;
  axes: FontAxis[];
  monospace: boolean;
  ligatures: boolean;
  hinting: boolean;
  layoutFeatures: string[];
  format: string;
  outline: string;
  signed: boolean;
  version: string;
  copyright: string;
  faceIndex: number;
  faces: ViewerFaceOption[];
  installable: boolean;
  alreadyInstalled: boolean;
}

export interface ViewerInitialLaunch {
  path: string;
  single: boolean;
  faceIndex: number;
}

export interface FileAssociationStatus {
  associated: boolean;
  hasAny: boolean;
  associatedExts: string[];
  overriddenExts: string[];
  extensions: string[];
}

export interface ViewerOpenResult {
  directory: string;
  directoryName: string;
  entries: ViewerDirEntry[];
  activeIndex: number;
  font: ViewerFontInfo;
  singleMode: boolean;
}

/** 预览文本为空时使用的默认文案（输入框留空 ≠ 没有预览文字）。 */
export function defaultPreviewText(): string {
  return t("preview.defaultText");
}

/** 字体查看器瀑布预览的默认文案。 */
export function defaultViewerPreviewText(): string {
  return t("preview.defaultTextLong");
}

export const DEFAULT_SETTINGS: Settings = {
  viewMode: "preview",
  previewText: "",
  theme: "system",
  viewerFollowTheme: true,
  viewerTheme: "system",
  viewerSidebarOpen: false,
  language: "system",
  showRasterFonts: false,
  disableFontThumbnails: false,
  autoCheckUpdates: true,
  updateSource: "github",
  updateDismissedDate: "",
  detailOpen: false,
  autoDetail: false,
  dblClickShowDetail: false,
  devTools: false,
  rowHover: false,
  rowStripes: true,
  micaMode: "sidebar",
  disableMode: "dynamic",
  disableModeNext: "",
  dropAction: "install",
  onboardingDone: false,
};

const PROTECTION_KEYS: Record<Protection, string> = {
  none: "",
  system: "protection.system",
  core: "protection.core",
  raster: "protection.raster",
  "shared-system-file": "protection.sharedSystemFile",
};

/** 受保护原因的可读文案（跟随界面语言）。 */
export function protectionLabel(kind: Protection): string {
  const key = PROTECTION_KEYS[kind];
  return key ? t(key) : "";
}

/** 锁图标的悬停提示：共享系统目录的用户字体显示对应说明，其余系统字体显示统一受保护提示。 */
export function protectedTooltip(kind: Protection): string {
  if (kind === "shared-system-file") {
    return protectionLabel(kind) || t("switch.protectedTitle");
  }
  return t("switch.protectedTitle");
}

function fileExtensionTag(fileName: string): string {
  const dot = fileName.lastIndexOf(".");
  if (dot <= 0 || dot >= fileName.length - 1) return "";
  return fileName.slice(dot).toUpperCase();
}

/** 字体容器格式文案（附大写扩展名，如 `OpenType 轮廓 (.OTF)`）。 */
export function formatFontFormat(format: string, fileName?: string): string {
  let label: string;
  switch (format) {
    case "TrueType":
      label = t("viewer.formatTrueType");
      break;
    case "OpenType":
      label = t("viewer.formatOpenType");
      break;
    case "TrueType Collection":
      label = t("viewer.formatCollection");
      break;
    case "WOFF":
      label = t("viewer.formatWoff");
      break;
    case "WOFF2":
      label = t("viewer.formatWoff2");
      break;
    case "Raster":
      label = t("viewer.formatRaster");
      break;
    case "BMFont":
      label = t("viewer.formatBmfont");
      break;
    default:
      label = format || t("language.unknown");
      break;
  }
  const ext = fileName ? fileExtensionTag(fileName) : "";
  return ext ? `${label} (${ext})` : label;
}

/** 字体轮廓类型文案。 */
export function formatFontOutline(outline?: string): string {
  switch (outline) {
    case "TrueType":
      return t("detail.outlineTrueType");
    case "PostScript":
      return t("detail.outlinePostScript");
    case "Bitmap":
      return t("detail.outlineBitmap");
    case "SVG":
      return t("detail.outlineSvg");
    case "Raster":
      return t("detail.outlineRaster");
    default:
      return t("language.unknown");
  }
}

/** 数字签名状态文案。 */
export function formatFontSignature(signed?: boolean): string {
  return t(signed ? "detail.signed" : "detail.unsigned");
}

const FEATURE_ORDER: ReadonlyArray<{ key: string; i18n: string }> = [
  { key: "openTypeLayout", i18n: "feature.openTypeLayout" },
  { key: "kerning", i18n: "feature.kerning" },
  { key: "ligatures", i18n: "feature.ligatures" },
  { key: "markPositioning", i18n: "feature.markPositioning" },
  { key: "vertical", i18n: "feature.vertical" },
  { key: "smallCaps", i18n: "feature.smallCaps" },
  { key: "stylisticAlternates", i18n: "feature.stylisticAlternates" },
  { key: "figureStyles", i18n: "feature.figureStyles" },
  { key: "fractions", i18n: "feature.fractions" },
  { key: "localizedForms", i18n: "feature.localizedForms" },
  { key: "math", i18n: "feature.math" },
  { key: "color", i18n: "feature.color" },
  { key: "monospace", i18n: "feature.monospace" },
  { key: "hinting", i18n: "feature.hinting" },
  { key: "variable", i18n: "feature.variable" },
];

/** 汇总一组字体的排版能力与特性文案，按固定顺序排列；无特性时返回「无」。 */
export function formatFontFeatures(
  fonts: ReadonlyArray<{
    monospace: boolean;
    ligatures: boolean;
    hinting: boolean;
    variable: boolean;
    layoutFeatures?: string[];
  }>,
): string {
  const present = new Set<string>();
  for (const font of fonts) {
    if (font.monospace) present.add("monospace");
    if (font.ligatures) present.add("ligatures");
    if (font.hinting) present.add("hinting");
    if (font.variable) present.add("variable");
    for (const key of font.layoutFeatures ?? []) {
      present.add(key);
    }
  }
  const labels = FEATURE_ORDER.filter((item) => present.has(item.key)).map((item) =>
    t(item.i18n),
  );
  return labels.length > 0 ? languageList(labels) : t("detail.none");
}