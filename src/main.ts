// SPDX-License-Identifier: Apache-2.0

import "./style.css";

import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

import { api, errorText } from "./api";
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";
import {
  closeContextMenu,
  isContextMenuOpen,
  type MenuItem,
  openContextMenu,
  repositionContextMenu,
} from "./contextmenu";
import { closeDropdown, createDropdown } from "./dropdown";
import logoUrl from "../docs/img/Logo.svg?url";
import wordmarkLightUrl from "../docs/img/Text_L.svg?url";
import wordmarkDarkUrl from "../docs/img/Text_D.svg?url";
import { icon, mountIcons, type IconName } from "./icons";
import { initMarquee, scheduleMarqueeSync } from "./marquee";
import {
  isGuideOpen,
  openGuide,
  unionElementRects,
  type GuideRect,
  type GuideStep,
} from "./guide";
import { applyStaticTranslations, languageCode, languageLabel, setLanguagePack, t } from "./i18n";
import {
  closeAxesPanel,
  renderDetail,
  renderFamilyDetail,
  syncFamilyExpandButton,
} from "./detail";
import { protectedTooltip } from "./types";
import {
  closeFilterMenu,
  createFilters,
  filtersActive,
  isFilterMenuOpen,
  openFilterMenu,
} from "./filtermenu";
import { VirtualList, type VirtualRow } from "./list";
import { PreviewPool } from "./preview";
import {
  GROUP_H,
  GRID_CARD_W,
  GRID_GAP,
  buildFontVirtualRow,
  buildFontCard,
  buildFamilyCard,
  buildFamilyPlaceholder,
  buildGridVirtualRow,
  formatBytes,
  previewSample,
  buildFamilyRow,
  buildGroupRow,
  el,
  type RowContext,
} from "./rows";
import {
  DEFAULT_SETTINGS,
  DEFAULT_LIBRARY,
  MAX_COLLECTIONS,
  type Collection,
  type Library,
  type SidebarView,
  type DeleteReport,
  type FontEntry,
  type ResolvedTheme,
  type Settings,
  type ThemeMode,
  type DisableMode,
  type DropAction,
  type FileAssociationStatus,
  type UpdateInfo,
  type UpdateSource,
  type MicaMode,
} from "./types";
import {
  attachOverlayScrollbar,
  detachOverlayScrollbar,
  refreshAllOverlayScrollbars,
  refreshOverlayScrollbar,
} from "./scrollbar";

const byId = <T extends HTMLElement>(id: string): T =>
  document.getElementById(id) as T;

const dom = {
  search: byId<HTMLInputElement>("search"),
  searchPlaceholder: byId<HTMLSpanElement>("search-placeholder"),
  searchClear: byId<HTMLButtonElement>("search-clear"),
  previewBtn: byId<HTMLButtonElement>("preview-btn"),
  filter: byId<HTMLButtonElement>("filter"),
  titlebarUpdate: byId<HTMLButtonElement>("titlebar-update"),
  viewport: byId<HTMLDivElement>("viewport"),
  spacer: byId<HTMLDivElement>("spacer"),
  rows: byId<HTMLDivElement>("rows"),
  groupPin: byId<HTMLDivElement>("group-pin"),
  empty: byId<HTMLDivElement>("empty"),
  emptyTitle: byId<HTMLDivElement>("empty-title"),
  emptyHint: byId<HTMLDivElement>("empty-hint"),
  detail: byId<HTMLElement>("detail"),
  toastStack: byId<HTMLDivElement>("toast-stack"),
  collections: byId<HTMLDivElement>("collections"),
  collectionAdd: byId<HTMLButtonElement>("collection-add"),
  navAll: byId<HTMLButtonElement>("nav-all"),
  navFavorites: byId<HTMLButtonElement>("nav-favorites"),
  navHidden: byId<HTMLButtonElement>("nav-hidden"),
  collectionsEmpty: byId<HTMLDivElement>("collections-empty"),
  emptyArt: byId<HTMLDivElement>("empty-art"),
  titlebar: document.querySelector<HTMLElement>(".titlebar") as HTMLElement,
  winMin: byId<HTMLButtonElement>("win-min"),
  winMax: byId<HTMLButtonElement>("win-max"),
  winClose: byId<HTMLButtonElement>("win-close"),
  more: byId<HTMLButtonElement>("sidebar-more"),
  navMissing: byId<HTMLButtonElement>("nav-missing"),
  countAll: byId<HTMLSpanElement>("count-all"),
  countFavorites: byId<HTMLSpanElement>("count-favorites"),
  countHidden: byId<HTMLSpanElement>("count-hidden"),
  countMissing: byId<HTMLSpanElement>("count-missing"),
  detailToggle: byId<HTMLButtonElement>("detail-toggle"),
  actionsBtn: byId<HTMLButtonElement>("actions-btn"),
  groupButton: byId<HTMLButtonElement>("group"),
  groupLabel: byId<HTMLSpanElement>("group-label"),

  viewButtons: Array.from(
    document.querySelectorAll<HTMLButtonElement>("button[data-view]"),
  ),
  sortButtons: Array.from(
    document.querySelectorAll<HTMLButtonElement>("[data-sort]"),
  ),
  segThumb: byId<HTMLSpanElement>("seg-thumb"),
};

/** 每个虚拟行对应的分组信息，用于吸顶标题。 */
interface RowMeta {
  kind: "group" | "font";
  groupKey: string;
  label: string;
  count: number;
  collapsed: boolean;
}

interface State {
  fonts: FontEntry[];
  filtered: FontEntry[];
  /** 当前视觉顺序（分组模式下系统字体在前），键盘导航与渲染共用。 */
  visible: FontEntry[];
  query: string;
  settings: Settings;
  selectedIds: Set<string>;
  /** Shift 范围选择的起点。 */
  anchorId: string | null;
  registryKeys: Record<string, string>;
  scanning: boolean;
  /** 已折叠的分组 key；默认收起“受保护的系统字体”。 */
  collapsed: Set<string>;
  /** 详情面板是否展开技术细节（注册表等）。 */
  detailsOpen: boolean;
  /** 当前排序：默认按名称升序。 */
  sort: { key: "name" | "enabled" | "language" | "size"; dir: 1 | -1 };
  /** 收藏与字体单。 */
  library: Library;
  /** 侧栏当前视图。 */
  view: SidebarView;
  /** 已展开的字族（`作用域:家族`）。默认全部折叠。 */
  expandedFamilies: Set<string>;
  /** 本次列表里每个字族包含的字体（折叠时不在 visible 里）。 */
  familyMembers: Map<string, FontEntry[]>;
  /** 每个字族行键对应的 `(scopeKey, family)`，用于精确切换展开状态。 */
  familyScopes: Map<string, { scopeKey: string; family: string }>;

  /** 筛选条件。 */
  filters: ReturnType<typeof createFilters>;

  /** 分组依据；默认不分组。 */
  groupBy: GroupMode;
}

const state: State = {
  fonts: [],
  filtered: [],
  visible: [],
  query: "",
  settings: { ...DEFAULT_SETTINGS },
  selectedIds: new Set<string>(),
  anchorId: null,
  registryKeys: {},

  scanning: false,
  collapsed: new Set<string>(),
  detailsOpen: false,
  sort: { key: "name", dir: 1 },
  library: { favorites: [], collections: [] },
  view: { kind: "all" },
  expandedFamilies: new Set<string>(),
  familyMembers: new Map<string, FontEntry[]>(),
  familyScopes: new Map<string, { scopeKey: string; family: string }>(),

  filters: createFilters(),
  groupBy: "none",
};

const appWindow = getCurrentWindow();
const pool = new PreviewPool();
const systemTheme = window.matchMedia("(prefers-color-scheme: dark)");

let list: VirtualList;
let rowMeta: RowMeta[] = [];
let rowOffsets: number[] = [];
let rowKeys: string[] = [];
let rowHeights: number[] = [];
/** 视觉阅读顺序（从左到右、从上到下）的全部可选中单元键（字体 id / 字族键）。 */
let unitKeys: string[] = [];
/** 每个虚拟行包含的可选中单元键列表（分组头为空数组）。 */
let rowUnitKeys: string[][] = [];
/** 单元键到所在虚拟行下标的映射。 */
let unitToRowIndex = new Map<string, number>();
/** 当前宫格视图使用的列数（顶层 / 展开字族子行）。 */
let currentGridCols = 4;
let currentGridChildCols = 4;

function computeGridCols(extraIndent = 0): number {
  const avail = Math.max(0, (dom.viewport.clientWidth || 720) - 32 - extraIndent);
  return Math.max(1, Math.floor((avail + GRID_GAP) / (GRID_CARD_W + GRID_GAP)));
}

function rowKeyForUnit(key: string): string {
  const idx = unitToRowIndex.get(key);
  return idx !== undefined ? (rowKeys[idx] ?? key) : key;
}

const GRID_FLIP_SELECTOR =
  ".row.card, .card-placeholder, :scope > .row--family-head, :scope > .group-slot";

function gridFlipKey(node: HTMLElement): string {
  if (node.dataset.id) return `id:${node.dataset.id}`;
  if (node.dataset.placeholderKey) return `fam-ph:${node.dataset.placeholderKey}`;
  if (node.dataset.familyKey) {
    return node.classList.contains("card")
      ? `fam:${node.dataset.familyKey}`
      : `fam-head:${node.dataset.familyKey}`;
  }
  if (node.dataset.key) return `row:${node.dataset.key}`;
  return "";
}

function findUnitGridRect(
  rects: Map<string, { left: number; top: number }>,
  unitKey: string,
): { left: number; top: number } | undefined {
  if (unitKey.startsWith("family:")) {
    return rects.get(`fam:${unitKey}`) ?? rects.get(`fam-head:${unitKey}`);
  }
  return rects.get(`id:${unitKey}`);
}

/** 采集当前可视宫格元素的位置，用于列数变化或展开/收起后的 FLIP 位移补位动画。 */
function captureGridRects(): Map<string, { left: number; top: number }> {
  const rects = new Map<string, { left: number; top: number }>();
  for (const node of dom.rows.querySelectorAll<HTMLElement>(GRID_FLIP_SELECTOR)) {
    const key = gridFlipKey(node);
    if (!key) continue;
    const rect = node.getBoundingClientRect();
    rects.set(key, { left: rect.left, top: rect.top });
  }
  return rects;
}

/** 将新挂载的宫格元素从旧位置平滑位移到新位置；新出现的元素按场景轻微位移或柔和淡入。 */
function playGridFlip(
  prevRects: Map<string, { left: number; top: number }>,
  mode: "reflow" | "expand" | "collapse" = "reflow",
): void {
  if (prevRects.size === 0) return;
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  const vpRect = dom.viewport.getBoundingClientRect();
  const maxDy = Math.max(240, dom.viewport.clientHeight * 0.9);
  const animatedChildRows = new Set<HTMLElement>();

  // 新展开的字族子样式宫格行整体轻微向下位移淡入（连同左侧竖线与行内卡片同步到位）
  for (const childRow of dom.rows.querySelectorAll<HTMLElement>(".grid-row--family-child")) {
    const cards = Array.from(childRow.querySelectorAll<HTMLElement>(".row.card"));
    if (cards.length === 0) continue;
    const anyPrev = cards.some((card) => {
      const k = gridFlipKey(card);
      return k ? prevRects.has(k) : false;
    });
    if (anyPrev) continue;
    const rect = childRow.getBoundingClientRect();
    if (rect.bottom < vpRect.top - 160 || rect.top > vpRect.bottom + 160) continue;
    animatedChildRows.add(childRow);
    childRow.animate(
      [
        { opacity: 0, transform: "translateY(-8px)" },
        { opacity: 1, transform: "translateY(0)" },
      ],
      { duration: 180, easing: "cubic-bezier(0.2, 0, 0, 1)" },
    );
  }

  for (const node of dom.rows.querySelectorAll<HTMLElement>(GRID_FLIP_SELECTOR)) {
    const childRow = node.closest<HTMLElement>(".grid-row--family-child");
    if (childRow && animatedChildRows.has(childRow)) continue;
    const key = gridFlipKey(node);
    if (!key) continue;
    const next = node.getBoundingClientRect();
    if (next.bottom < vpRect.top - 160 || next.top > vpRect.bottom + 160) continue;
    const prev = prevRects.get(key);
    if (prev) {
      const dx = prev.left - next.left;
      const dy = prev.top - next.top;
      if (Math.abs(dx) < 0.5 && Math.abs(dy) < 0.5) continue;
      const clampedDy = Math.max(-maxDy, Math.min(maxDy, dy));
      node.animate(
        [
          { transform: `translate(${dx}px, ${clampedDy}px)` },
          { transform: "translate(0, 0)" },
        ],
        { duration: 220, easing: "cubic-bezier(0.2, 0, 0, 1)" },
      );
    } else if (childRow || (!node.classList.contains("card") && node.classList.contains("row--family-head"))) {
      node.animate(
        [
          { opacity: 0, transform: "translateY(-8px)" },
          { opacity: 1, transform: "translateY(0)" },
        ],
        { duration: 180, easing: "cubic-bezier(0.2, 0, 0, 1)" },
      );
    } else if (node.classList.contains("card-placeholder")) {
      node.animate(
        [{ opacity: 0 }, { opacity: 1 }],
        { duration: 180, easing: "cubic-bezier(0.2, 0, 0, 1)" },
      );
    } else if (node.classList.contains("card")) {
      const rising =
        mode === "collapse" ||
        Boolean(node.dataset.familyKey && prevRects.has(`fam-head:${node.dataset.familyKey}`));
      node.animate(
        rising
          ? [
              { opacity: 0, transform: "translateY(8px)" },
              { opacity: 1, transform: "translateY(0)" },
            ]
          : [
              { opacity: 0, transform: "scale(0.96)" },
              { opacity: 1, transform: "scale(1)" },
            ],
        { duration: 180, easing: "cubic-bezier(0.2, 0, 0, 1)" },
      );
    }
  }
}


/* ───────────────────────────── 通用 UI ───────────────────────────── */

/** 通用错误模态弹窗：标题「错误」，正文为后端返回内容，仅一个高亮「好」按钮。 */
function showInfoDialog(title: string, message: string, extra?: HTMLElement): void {
  const shell = buildModal({ title, closable: false });
  const { overlay, body, footer } = shell;
  body.appendChild(el("p", "modal__lead", message));
  if (extra) body.appendChild(extra);

  const ok = el("button", "btn btn--primary", t("dialog.ok")) as HTMLButtonElement;
  ok.type = "button";
  const dismiss = (): void => dismissModal(overlay);
  ok.addEventListener("click", dismiss);
  footer.appendChild(ok);

  presentModal(overlay, dismiss);
  ok.focus();
}

function showErrorDialog(message: string): void {
  showInfoDialog(t("dialog.errorTitle"), message);
}

/** 右上角提示条：新提示置顶，计时结束后淡出。 */
function toast(message: string, danger = false): void {
  const node = el("div", danger ? "toast toast--danger" : "toast", message);
  const before = Array.from(dom.toastStack.children).map((child) =>
    child.getBoundingClientRect().top,
  );

  dom.toastStack.prepend(node);
  node.classList.add("toast--in");

  // 旧提示的下移用 transform 补间，避免瞬移
  Array.from(dom.toastStack.children)
    .slice(1)
    .forEach((child, index) => {
      const delta = (before[index] ?? 0) - child.getBoundingClientRect().top;
      if (delta === 0) return;
      const target = child as HTMLElement;
      target.style.transition = "none";
      target.style.transform = `translateY(${delta}px)`;
      requestAnimationFrame(() => {
        target.style.transition = "transform 180ms ease-out";
        target.style.transform = "";
      });
    });

  window.setTimeout(() => {
    node.classList.add("toast--leaving");
    window.setTimeout(() => node.remove(), 180);
  }, danger ? 6500 : 3600);
}

let saveTimer = 0;
let saveDirty = false;
/** 重置流程中禁止任何延迟保存，避免配置目录被删后又被写回。 */
let suppressPersistence = false;
function scheduleSave(): void {
  if (suppressPersistence) return;
  saveDirty = true;
  window.clearTimeout(saveTimer);
  saveTimer = window.setTimeout(() => {
    saveTimer = 0;
    saveDirty = false;
    void api.saveSettings(state.settings).catch(() => {
      /* 偏好写入失败不阻塞使用 */
    });
  }, 350);
}

/** 窗口关闭或重启前立即把尚未落盘的防抖改动写回磁盘。 */
async function flushPendingSaves(): Promise<void> {
  if (suppressPersistence) return;
  const tasks: Promise<unknown>[] = [];
  if (saveTimer || saveDirty) {
    window.clearTimeout(saveTimer);
    saveTimer = 0;
    saveDirty = false;
    tasks.push(api.saveSettings(state.settings).catch(() => {}));
  }
  if (libraryTimer || libraryDirty) {
    window.clearTimeout(libraryTimer);
    libraryTimer = 0;
    libraryDirty = false;
    tasks.push(api.saveLibrary(state.library).catch(() => {}));
  }
  if (tasks.length > 0) await Promise.allSettled(tasks);
}
/** 原生窗口主题（WebView2 的媒体查询不一定跟随系统，用它兜底）。 */
let nativeTheme: "light" | "dark" | null = null;


function resolveTheme(): ResolvedTheme {
  if (state.settings.theme === "system") {
    return nativeTheme ?? (systemTheme.matches ? "dark" : "light");
  }
  return state.settings.theme;
}

/** 上一次实际解析出的主题；只有真正变色时才重绘预览。 */
let appliedTheme: ResolvedTheme | null = null;

/** 先设置窗口底色再显示，避免首帧使用系统默认白底。 */
let micaSupport: boolean | null = null;

/** 最近一次检测到的「更新来源」可见状态（系统地区或时区为中国大陆时为 true）。 */
let updateSourceVisible: boolean | null = null;

async function syncUpdateSourceAvailability(): Promise<boolean> {
  let available = false;
  try {
    available = await api.updateSourceAvailable();
  } catch {
    available = false;
  }
  updateSourceVisible = available;
  if (!available && state.settings.updateSource !== "github") {
    state.settings.updateSource = "github";
    scheduleSave();
  }
  return available;
}

async function isMicaSupported(): Promise<boolean> {
  if (micaSupport !== null) return micaSupport;
  try {
    micaSupport = await api.micaSupported();
  } catch {
    micaSupport = false;
  }
  return micaSupport;
}

let micaSeq = 0;

async function syncWindowMica(): Promise<MicaMode> {
  const seq = ++micaSeq;
  const mode = state.settings.micaMode;
  if (mode === "off") {
    document.documentElement.dataset.mica = "off";
    try {
      await api.setWindowMica("off", resolveTheme() === "dark");
      if (seq !== micaSeq) return state.settings.micaMode;
      await appWindow.setBackgroundColor(resolveTheme() === "dark" ? "#111214" : "#F7F7F8");
    } catch {
      /* 平台不支持时保留纯色窗口 */
    }
    return "off";
  }
  if (!(await isMicaSupported())) {
    if (seq !== micaSeq) return state.settings.micaMode;
    state.settings.micaMode = "off";
    document.documentElement.dataset.mica = "off";
    return "off";
  }
  if (seq !== micaSeq) return state.settings.micaMode;
  try {
    await api.setWindowMica(mode, resolveTheme() === "dark");
    if (seq !== micaSeq) return state.settings.micaMode;
    document.documentElement.dataset.mica = mode;
    await appWindow.setBackgroundColor("#00000000");
    return mode;
  } catch {
    if (seq !== micaSeq) return state.settings.micaMode;
    state.settings.micaMode = "off";
    document.documentElement.dataset.mica = "off";
    return "off";
  }
}
async function revealWindow(): Promise<void> {
  try {
    const mica = document.documentElement.dataset.mica;
    await appWindow.setBackgroundColor(
      mica === "sidebar" || mica === "full"
        ? "#00000000"
        : resolveTheme() === "dark" ? "#111214" : "#F7F7F8",
    );
  } catch {
    /* 权限或平台不支持时只影响首帧底色 */
  }
  try {
    await appWindow.show();
  } catch {
    /* 窗口已显示或平台不支持 */
  }
}
function applyTheme(): void {
  const resolved = resolveTheme();
  const changed = appliedTheme !== null && appliedTheme !== resolved;
  appliedTheme = resolved;
  document.documentElement.dataset.theme = resolved;
  document.documentElement.dataset.themeMode = state.settings.theme;
  try {
    localStorage.setItem("fontfox.themeMode", state.settings.theme);
    if (state.settings.viewerFollowTheme) {
      localStorage.setItem("fontfox.viewerThemeMode", state.settings.theme);
    }
  } catch {
    /* localStorage 不可用时只影响启动遮罩，不影响主题 */
  }
  // 让原生窗口边框跟随解析后的主题
  void appWindow.setTheme(resolved).catch(() => undefined);
  if (!changed) return;
  // 预览位图按当前主题文字色渲染：清缓存后重绘，让所有预览按新颜色重新请求
  pool.resetBitmaps();
  pool.clearLive();
  renderAll();
}

const THEME_ORDER: ThemeMode[] = ["system", "light", "dark"];
function themeLabel(mode: ThemeMode): string {
  return t(`theme.${mode}`);
}

function themeIconFor(mode: ThemeMode): IconName {
  if (mode === "light") return "sun";
  if (mode === "dark") return "moon";
  return "light-dark";
}

function selectThemeMode(mode: ThemeMode): void {
  if (state.settings.theme === mode) return;
  state.settings.theme = mode;
  if (state.settings.viewerFollowTheme) {
    state.settings.viewerTheme = mode;
  }
  applyTheme();
  if (state.settings.micaMode !== "off") void syncWindowMica();
  if (!suppressPersistence) {
    window.clearTimeout(saveTimer);
    saveTimer = 0;
    saveDirty = false;
    void api.saveSettings(state.settings).catch(() => undefined);
  }
}

/** 应用字体列表行悬停设置。 */
function applyRowHover(): void {
  dom.rows.classList.toggle("rows--hover", state.settings.rowHover);
}

/** 应用字体列表交错行底色设置。 */
function applyRowStripes(): void {
  document.documentElement.dataset.rowStripes = state.settings.rowStripes ? "on" : "off";
}

type SortKey = "name" | "enabled" | "language" | "size";

function applySort(key: SortKey): void {
  const current = state.sort;
  if (current.key === key) {
    state.sort = { key, dir: (current.dir === 1 ? -1 : 1) as 1 | -1 };
  } else {
    state.sort = { key, dir: 1 };
  }
  applyFilter();
  syncSortMarks();
  rebuild();
}

function syncSortMarks(): void {
  for (const button of dom.sortButtons) {
    const active = button.dataset.sort === state.sort.key;
    button.dataset.dir = active ? String(state.sort.dir) : "";
    button.classList.toggle("col--sorted", active);
  }
}

let segThumbReady = false;

/** 视图切换滑块：由 data-active 驱动 CSS 位移。 */
function syncSegThumb(): void {
  const cluster = dom.segThumb.parentElement;
  if (!cluster) return;

  if (!segThumbReady) {
    cluster.dataset.noAnim = "true";
    cluster.dataset.active = state.settings.viewMode;
    requestAnimationFrame(() => {
      delete cluster.dataset.noAnim;
    });
    segThumbReady = true;
    return;
  }
  cluster.dataset.active = state.settings.viewMode;
}

function syncToolbar(): void {
  for (const button of dom.viewButtons) {
    button.setAttribute(
      "aria-pressed",
      String(button.dataset.view === state.settings.viewMode),
    );
  }
  document.documentElement.dataset.view = state.settings.viewMode;
  syncPreviewButton();
  syncSortMarks();
  // 布局完成后才能拿到按钮位置
  requestAnimationFrame(() => syncSegThumb());
}

/* ───────────────────────────── 过滤与统计 ───────────────────────────── */

function matches(entry: FontEntry, query: string): boolean {
  return (
    entry.family.toLowerCase().includes(query) ||
    entry.displayName.toLowerCase().includes(query) ||
    entry.fullName.toLowerCase().includes(query) ||
    entry.fileName.toLowerCase().includes(query) ||
    entry.valueName.toLowerCase().includes(query)
  );
}

const LANGUAGE_RANK: Record<string, number> = {
  中文: 0,
  日文: 1,
  韩文: 2,
  英语: 3,
  德语: 3,
  法语: 3,
  西班牙语: 3,
  葡萄牙语: 3,
  意大利语: 3,
  荷兰语: 3,
  瑞典语: 3,
  挪威语: 3,
  丹麦语: 3,
  芬兰语: 3,
  波兰语: 3,
  捷克语: 3,
  匈牙利语: 3,
  罗马尼亚语: 3,
  土耳其语: 3,
  越南语: 3,
  俄语: 4,
  乌克兰语: 4,
  阿拉伯语: 5,
  波斯语: 5,
  希伯来语: 6,
  希腊语: 7,
  泰语: 8,
  印地语: 9,
  其他: 10,
  未知: 11,
};

const NAME_COLLATOR = new Intl.Collator("zh-CN", { numeric: true, sensitivity: "base" });
/** 汉字按拼音排；引擎不支持该 collation 时退回默认中文排序。 */
const PINYIN_COLLATOR = (() => {
  try {
    return new Intl.Collator("zh-CN-u-co-pinyin", { sensitivity: "base" });
  } catch {
    return NAME_COLLATOR;
  }
})();

/** 名称排序类别：符号、数字、英文、拼音、其他文字。 */
function nameBucket(name: string): number {
  const first = Array.from(name.trim())[0];
  if (!first) return 5;
  if (/^[0-9]$/.test(first)) return 1;
  if (/^[A-Za-z\u00C0-\u024F\u1E00-\u1EFF]$/.test(first)) return 2;
  if (/^[\u3400-\u4DBF\u4E00-\u9FFF\uF900-\uFAFF]$/.test(first)) return 3;
  if (/^[\p{P}\p{S}]$/u.test(first)) return 0;
  return 4;
}

function byName(a: FontEntry, b: FontEntry): number {
  const bucketDiff = nameBucket(a.family) - nameBucket(b.family);
  if (bucketDiff !== 0) return bucketDiff;
  const collator =
    nameBucket(a.family) === 3 ? PINYIN_COLLATOR : NAME_COLLATOR;
  const byFamily = collator.compare(a.family, b.family);
  if (byFamily !== 0) return byFamily;
  // 同家族名时按字重兜底，保证顺序稳定
  return NAME_COLLATOR.compare(a.style, b.style);
}

/** 主程序当前可见的字体池：关闭「显示系统点阵字体」时过滤系统点阵字体（.fon）。 */
function visibleFonts(): FontEntry[] {
  return state.settings.showRasterFonts
    ? state.fonts
    : state.fonts.filter((entry) => entry.format !== "Raster");
}

/** 当前视图范围内的字体（全部 / 收藏 / 某个字体单）。 */
function scopedFonts(): FontEntry[] {
  const all = visibleFonts();
  const view = state.view;
  if (view.kind === "hidden") {
    return all.filter((entry) => entry.hidden);
  }
  if (view.kind === "missing") {
    return all.filter((entry) => !entry.exists);
  }
  if (view.kind === "favorites") {
    const ids = new Set(state.library.favorites);
    return all.filter((entry) => ids.has(entry.id));
  }
  if (view.kind === "collection") {
    const collection = state.library.collections.find((c) => c.id === view.id);
    const ids = new Set(collection?.fonts ?? []);
    return all.filter((entry) => ids.has(entry.id));
  }
  return all;
}

/** 每个家族的样式数量，用于「单样式 / 多样式」筛选。 */
function familyStyleCount(): Map<string, number> {
  const counts = new Map<string, number>();
  for (const entry of visibleFonts()) {
    const key = entry.family.trim().toLowerCase();
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  return counts;
}

const SIZE_MB = 1024 * 1024;

function sizeBuckets(entry: FontEntry): string[] {
  const mb = entry.size / SIZE_MB;
  const out: string[] = [];
  if (mb < 1) out.push("lt1");
  if (mb >= 1 && mb < 5) out.push("1to5");
  if (mb >= 5 && mb < 10) out.push("5to10");
  if (mb >= 10 && mb < 20) out.push("10to20");
  if (mb >= 20 && mb < 50) out.push("20to50");
  if (mb >= 50) out.push("gt50");
  return out;
}

/** 当前筛选条件是否放行该字体。 */
function passesFilters(
  entry: FontEntry,
  styleFamilies: {
    single: Set<string>;
    multi: Set<string>;
    variable: Set<string>;
    raster: Set<string>;
  } | null,
): boolean {
  const filters = state.filters;

  if (filters.languages.size > 0) {
    const hit = entry.languages?.some((language) => filters.languages.has(language));
    if (!hit) return false;
  }

  if (filters.styles.size > 0 && styleFamilies) {
    // 样式按「家族」判定：命中就把整个家族都算进去
    const key = entry.family.trim().toLowerCase();
    const matched =
      (filters.styles.has("single") && styleFamilies.single.has(key)) ||
      (filters.styles.has("multi") && styleFamilies.multi.has(key)) ||
      (filters.styles.has("variable") && styleFamilies.variable.has(key)) ||
      (filters.styles.has("raster") && styleFamilies.raster.has(key));
    if (!matched) return false;
  }

  if (filters.sizes.size > 0) {
    const buckets = sizeBuckets(entry);
    if (!buckets.some((bucket) => filters.sizes.has(bucket as never))) return false;
  }

  if (filters.features.size > 0) {
    const ok =
      (filters.features.has("monospace") && entry.monospace) ||
      (filters.features.has("ligature") && entry.ligatures);
    if (!ok) return false;
  }

  return true;
}

/** 设备上出现过的语言（去重，按中文排序）。 */
function availableLanguages(): string[] {
  const set = new Set<string>();
  for (const entry of visibleFonts()) {
    for (const language of entry.languages ?? []) set.add(language);
  }
  return [...set].sort((a, b) => a.localeCompare(b, "zh-CN"));
}

/** 有筛选时按钮变成实心图标 + 「已筛选出 N 项」。 */
function updateFilterButton(): void {
  const active = filtersActive(state.filters);
  const iconName = active ? "filter-filled" : "filter";
  const slot = dom.filter.querySelector("svg");
  if (slot && slot.dataset.iconName !== iconName) {
    slot.replaceWith(icon(iconName, "icon-slot--filter"));
    const next = dom.filter.querySelector("svg");
    if (next) next.dataset.iconName = iconName;
  }
  dom.filter.classList.toggle("is-active", active);
  const tip = active
    ? t("toolbar.filterActive", {
        label: t("toolbar.filter"),
        count: t("filters.label", { count: state.filtered.length }),
      })
    : t("toolbar.filter");
  dom.filter.title = tip;
  dom.filter.setAttribute("aria-label", tip);
}

/** 列表底部的统计提示行高度（非空列表末尾展示总数或搜索结果数）。 */
const LIST_FOOTER_H = 48;

function closeAllPopovers(): void {
  if (isFilterMenuOpen()) closeFilterMenu();
  closeDropdown();
  closePreviewPopover(true);
  closeGroupMenu();
  closeContextMenu(undefined, true);
}

function toggleFilterMenu(): void {
  if (isFilterMenuOpen()) {
    closeFilterMenu();
    dom.filter.classList.remove("is-open");
    dom.filter.setAttribute("aria-expanded", "false");
    return;
  }
  closeAllPopovers();
  dom.filter.classList.add("is-open");
  dom.filter.setAttribute("aria-expanded", "true");
  openFilterMenu(dom.filter, {
    filters: state.filters,
    languages: availableLanguages(),
    languageLabel,
    showRasterFonts: state.settings.showRasterFonts,
    onChange: () => {
      applyFilter();
      pruneSelectionToFiltered();
      syncAutoDetail();
      rebuild();
      renderDetailPane();
      updateFilterButton();
    },
    onClose: () => {
      dom.filter.classList.remove("is-open");
      dom.filter.setAttribute("aria-expanded", "false");
    },
  });
}
function applyFilter(): void {
  const query = state.query.trim().toLowerCase();
  const source = scopedFonts();

  // 先算一次家族索引，避免每个条目重复统计
  const styleCounts = filtersActive(state.filters) ? familyStyleCount() : new Map<string, number>();
  const styleFamilies = (() => {
    if (!filtersActive(state.filters) || state.filters.styles.size === 0) return null;
    const single = new Set<string>();
    const multi = new Set<string>();
    const variable = new Set<string>();
    const raster = new Set<string>();
    for (const entry of visibleFonts()) {
      const key = entry.family.trim().toLowerCase();
      if (entry.format === "Raster") {
        raster.add(key);
      } else if (entry.variable) {
        variable.add(key);
      }
    }
    for (const [family, count] of styleCounts) {
      if (raster.has(family)) continue;
      if (count === 1) single.add(family);
      else multi.add(family);
    }
    return { single, multi, variable, raster };
  })();

  const rows = source.filter(
    (entry) =>
      (query.length === 0 || matches(entry, query)) &&
      passesFilters(entry, styleFamilies),
  );

  const { key, dir } = state.sort;
  rows.sort((a, b) => {
    if (key === "enabled") {
      const delta = Number(a.hidden) - Number(b.hidden);
      if (delta !== 0) return delta * dir;
      return byName(a, b);
    }
    if (key === "language") {
      const delta =
        (LANGUAGE_RANK[a.language] ?? 11) - (LANGUAGE_RANK[b.language] ?? 11);
      if (delta !== 0) return delta * dir;
      return byName(a, b);
    }
    if (key === "size") {
      const delta = a.size - b.size;
      if (delta !== 0) return delta * dir;
      return byName(a, b);
    }
    return byName(a, b) * dir;
  });

  state.filtered = rows;
  // 计数随筛选结果变化，统一在过滤后刷新
  updateStats();
  updateFilterButton();
  syncSelectAllState();
}

/** 侧栏各分类的数量：总数 / 收藏 / 已停用 / 缺失。 */
function updateStats(): void {
  const poolFonts = visibleFonts();
  const favoriteIds = new Set(state.library.favorites);
  const hiddenCount = poolFonts.filter((f) => f.hidden).length;
  const missingCount = poolFonts.filter((f) => !f.exists).length;
  const favorites = poolFonts.filter((f) => favoriteIds.has(f.id)).length;

  dom.countAll.textContent = String(poolFonts.length);
  dom.countFavorites.textContent = String(favorites);
  dom.countHidden.textContent = String(hiddenCount);
  dom.countMissing.textContent = String(missingCount);

  // 没有缺失字体时整个入口隐藏
  dom.navMissing.hidden = missingCount === 0;
  if (missingCount === 0 && state.view.kind === "missing") {
    switchView({ kind: "all" });
  }
}

/* ───────────────────────────── 选择 ───────────────────────────── */

/** 多选：普通点击单选；Ctrl 增减；Shift 以锚点做范围选择。 */
/** 某个 scoped 字族行的成员（按分组拆开时各行为独立子集）。 */
function familyMembersOfKey(key: string): FontEntry[] {
  return state.familyMembers.get(key) ?? [];
}

/** 同名字族的并集（跨分组 / 跨作用域），用于选择归并与详情兜底。 */
function familyMembers(family: string): FontEntry[] {
  const out: FontEntry[] = [];
  const seen = new Set<string>();
  for (const members of state.familyMembers.values()) {
    for (const entry of members) {
      if (entry.family !== family || seen.has(entry.id)) continue;
      out.push(entry);
      seen.add(entry.id);
    }
  }
  return out;
}


interface SelectedFamily {
  family: string;
  members: FontEntry[];
  key: string;
}

/** 当前选择若恰好是某一个字族行（某个分组里的子集）的全部字体，返回该字族。 */
/** 侧栏详情进入批量视图才算多选；整族选择仍按单选处理。 */
function hasBatchSelection(): boolean {
  return state.selectedIds.size > 1 && soleSelectedFamily() === null;
}

function matchingFamily(entries: FontEntry[]): SelectedFamily | null {
  if (entries.length < 2) return null;
  const ids = new Set(entries.map((entry) => entry.id));
  for (const [key, members] of state.familyMembers) {
    if (members.length < 2 || members.length !== ids.size) continue;
    if (members.every((entry) => ids.has(entry.id))) {
      return { family: members[0].family, members, key };
    }
  }
  return null;
}

function soleSelectedFamily(): SelectedFamily | null {
  if (state.selectedIds.size === 0) return null;
  for (const [key, members] of state.familyMembers) {
    if (members.length < 2 || members.length !== state.selectedIds.size) continue;
    if (members.every((entry) => state.selectedIds.has(entry.id))) {
      return { family: members[0].family, members, key };
    }
  }
  return null;
}

function isFamilyExpanded(rowKey: string): boolean {
  const target = state.familyScopes.get(rowKey);
  return target ? state.expandedFamilies.has(familyKey(target.scopeKey, target.family)) : false;
}

function toggleFamilyByRowKey(rowKey: string): void {
  const target = state.familyScopes.get(rowKey);
  if (target) toggleFamily(target.scopeKey, target.family);
}

/** 列表当前的可选中单元：字体行，或一个可整体选中的字族行。 */
interface SelectionUnit {
  key: string;
  ids: string[];
}

function selectionUnits(): SelectionUnit[] {
  const units: SelectionUnit[] = [];
  for (const key of unitKeys) {
    if (key.startsWith("family:")) {
      units.push({
        key,
        ids: familyMembersOfKey(key).map((entry) => entry.id),
      });
      continue;
    }
    units.push({ key, ids: [key] });
  }
  return units;
}

/** 某个字体属于哪一行字族（返回 scoped key）；单样式字体不属于任何字族。 */
function familyOfFont(id: string): string {
  for (const [key, members] of state.familyMembers) {
    if (members.some((entry) => entry.id === id)) return key;
  }
  return "";
}

/** Shift 范围：按当前行顺序取两个单元之间的全部字体 id。 */
function applyRange(targetKey: string): boolean {
  const anchor = state.anchorId;
  if (!anchor) return false;
  const units = selectionUnits();
  const from = units.findIndex((unit) => unit.key === anchor);
  const to = units.findIndex((unit) => unit.key === targetKey);
  if (from < 0 || to < 0) return false;
  const [start, end] = from <= to ? [from, to] : [to, from];

  // 范围终点落在某个字族行的子行上（没有完整覆盖该字族行）时，
  // 跳过这个字族行的标题单元，只选范围里的子行，避免整族被选中
  const skippedFamilies = new Set<string>();
  for (const endpoint of [anchor, targetKey]) {
    if (endpoint.startsWith("family:")) continue;
    const familyKey = familyOfFont(endpoint);
    if (!familyKey) continue;
    if (units.slice(start, end + 1).some((unit) => unit.key === familyKey)) {
      skippedFamilies.add(familyKey);
    }
  }

  const ids = new Set<string>();
  for (let i = start; i <= end; i += 1) {
    const unit = units[i];
    if (unit.key.startsWith("family:") && skippedFamilies.has(unit.key)) continue;
    for (const id of unit.ids) ids.add(id);
  }
  state.selectedIds.clear();
  for (const id of ids) state.selectedIds.add(id);
  return true;
}

/** 就地刷新行选中态（重建节点会丢掉双击的第二下）。 */
function syncRowSelection(): void {
  for (const node of dom.rows.querySelectorAll<HTMLElement>(".row")) {
    const id = node.dataset.id;
    if (id) {
      node.classList.toggle("row--selected", state.selectedIds.has(id));
      continue;
    }
    const members = node.dataset.familyKey
      ? familyMembersOfKey(node.dataset.familyKey)
      : [];
    node.classList.toggle(
      "row--selected",
      members.length > 0 && members.every((entry) => state.selectedIds.has(entry.id)),
    );
  }
  syncSelectAllState();
}

/** 选中单个字体行：普通点击替换，Ctrl 增减，Shift 按行顺序做范围选择。 */
function selectEntry(entry: FontEntry, event: MouseEvent): void {
  if (event.shiftKey && applyRange(entry.id)) {
    syncAutoDetail();
    syncRowSelection();
    renderDetailPane();
    return;
  }
  const additive = event.ctrlKey || event.metaKey;
  if (additive) {
    if (state.selectedIds.has(entry.id)) {
      state.selectedIds.delete(entry.id);
    } else {
      state.selectedIds.add(entry.id);
    }
    state.anchorId = entry.id;
  } else {
    state.selectedIds = new Set([entry.id]);
    state.anchorId = entry.id;
  }
  syncAutoDetail();
  syncRowSelection();
  renderDetailPane();
}
/** 选中字族行：整族等价于“全选族内字体”，Ctrl / Shift 语义与字体行一致。 */
function selectFamily(
  family: string,
  event?: MouseEvent,
  members: FontEntry[] = familyMembers(family),
  key = `family:${family}`,
): void {
  if (members.length === 0) return;

  if (event?.shiftKey && applyRange(key)) {
    syncAutoDetail();
    syncRowSelection();
    renderDetailPane();
    return;
  }

  const additive = Boolean(event?.ctrlKey || event?.metaKey);
  const allSelected = members.every((member) => state.selectedIds.has(member.id));
  if (additive && allSelected) {
    for (const member of members) state.selectedIds.delete(member.id);
  } else if (additive) {
    for (const member of members) state.selectedIds.add(member.id);
  } else {
    state.selectedIds.clear();
    for (const member of members) state.selectedIds.add(member.id);
  }
  state.anchorId = key;
  syncAutoDetail();
  syncRowSelection();
  renderDetailPane();
}

function selectedEntries(): FontEntry[] {
  if (state.selectedIds.size === 0) return [];
  const out: FontEntry[] = [];
  const seen = new Set<string>();
  const push = (entry: FontEntry): void => {
    if (seen.has(entry.id)) return;
    out.push(entry);
    seen.add(entry.id);
  };

  for (const entry of state.visible) {
    if (state.selectedIds.has(entry.id)) push(entry);
  }
  for (const id of state.selectedIds) {
    if (seen.has(id)) continue;
    const entry = state.fonts.find((item) => item.id === id);
    if (entry) push(entry);
  }
  return out;
}

/** 同步表头全选方块：当前列表全部选中时点亮。 */
function syncSelectAllState(): void {
  const ids = state.filtered.map((entry) => entry.id);
  const all = ids.length > 0 && ids.every((id) => state.selectedIds.has(id));
  for (const button of document.querySelectorAll(".list-head__select-all")) {
    button.classList.toggle("is-all-selected", all);
  }
}

/** 表头左侧选中槽：全选当前列表，已全选时清空。 */
function toggleSelectAll(): void {
  const ids = state.filtered.map((entry) => entry.id);
  if (ids.length === 0) return;
  const allSelected = ids.every((id) => state.selectedIds.has(id));
  state.selectedIds = allSelected ? new Set() : new Set(ids);
  state.anchorId = null;
  syncAutoDetail();
  renderAll();
}

/** Ctrl+A：全选当前列表内容；已全选时保持选中，不反选。 */
function selectAllVisible(): void {
  const ids = state.filtered.map((entry) => entry.id);
  if (ids.length === 0) return;
  state.selectedIds = new Set(ids);
  state.anchorId = null;
  syncAutoDetail();
  renderAll();
}

function clearSelection(): void {
  if (state.selectedIds.size === 0 && state.anchorId === null) return;
  state.selectedIds.clear();
  state.anchorId = null;
  syncAutoDetail();
  syncRowSelection();
  renderDetailPane();
}

/** 反向选择：当前列表里未选中的选上、已选中的取消。 */
function invertSelection(): void {
  const next = new Set<string>();
  for (const entry of state.filtered) {
    if (!state.selectedIds.has(entry.id)) next.add(entry.id);
  }
  state.selectedIds = next;
  state.anchorId = null;
  syncAutoDetail();
  renderAll();
}

/* ───────────────────────────── 渲染 ───────────────────────────── */

function makeRowContext(): RowContext {
  return {
    settings: state.settings,
    pool,
    get selectedIds() {
      return state.selectedIds;
    },
    favoriteIds: new Set(state.library.favorites),
    isTogglePending: (id) => pendingToggleIds.has(id),
    effectiveHidden,
    handlers: {
      select: (entry, event) => selectEntry(entry, event),
      toggleHidden: (entry) => {
        void toggleHidden([entry]);
      },
    },
  };
}

type GroupMode = "none" | "enabled" | "style" | "modifiable" | "location" | "added";

interface GroupSpec {
  key: string;
  label: string;
  entries: FontEntry[];
}

/** 分组：受保护系统字体 / 第三方系统字体 / 用户字体。 */
/** 时间分组的标签与顺序（对齐资源管理器的「今天 / 昨天 / …」）。 */
function addedBucket(addedAt: number): { key: string; label: string; order: number } {
  const dayMs = 86_400_000;
  const now = new Date();
  const today = new Date(now.getFullYear(), now.getMonth(), now.getDate()).getTime();
  const when = addedAt > 0 ? new Date(addedAt * 1000) : null;
  if (!when) return { key: "older", label: t("groups.older"), order: 8 };
  const day = new Date(when.getFullYear(), when.getMonth(), when.getDate()).getTime();
  const days = Math.round((today - day) / dayMs);
  const sameYear = when.getFullYear() === now.getFullYear();
  const sameMonth = sameYear && when.getMonth() === now.getMonth();
  if (days <= 0) return { key: "today", label: t("groups.today"), order: 0 };
  if (days === 1) return { key: "yesterday", label: t("groups.yesterday"), order: 1 };
  if (days === 2) return { key: "before-yesterday", label: t("groups.beforeYesterday"), order: 2 };
  if (days < 7) return { key: "this-week", label: t("groups.thisWeek"), order: 3 };
  if (sameMonth) return { key: "this-month", label: t("groups.thisMonth"), order: 4 };
  const lastMonth = sameYear && when.getMonth() === now.getMonth() - 1;
  if (lastMonth) return { key: "last-month", label: t("groups.lastMonth"), order: 5 };
  if (sameYear) return { key: "this-year", label: t("groups.thisYear"), order: 6 };
  if (when.getFullYear() === now.getFullYear() - 1) {
    return { key: "last-year", label: t("groups.lastYear"), order: 7 };
  }
  return { key: "older", label: t("groups.older"), order: 8 };
}

/** 当前分组依据下的分桶；不分组时返回空数组（列表直接平铺）。 */
function buildGroups(): GroupSpec[] {
  if (state.groupBy === "none") return [];

  const buckets = new Map<string, { order: number; label: string; entries: FontEntry[] }>();
  const styleCounts = state.groupBy === "style" ? familyStyleCount() : null;


  const add = (entry: FontEntry, key: string, order: number, label: string): void => {
    const bucket = buckets.get(key);
    if (bucket) {
      bucket.entries.push(entry);
      return;
    }
    buckets.set(key, { order, label, entries: [entry] });
  };

  for (const entry of state.filtered) {
    switch (state.groupBy) {
      case "enabled":
        if (!entry.exists) add(entry, "missing", 2, t("groups.missing"));
        else if (entry.hidden) add(entry, "disabled", 1, t("groups.disabled"));
        else add(entry, "enabled", 0, t("groups.enabled"));
        break;
      case "style": {
        if (entry.format === "Raster") {
          add(entry, "raster", 3, t("groups.raster"));
          break;
        }
        if (entry.variable) {
          add(entry, "variable", 2, t("groups.variable"));
          break;
        }
        const family = entry.family.trim().toLowerCase();
        const count = styleCounts?.get(family) ?? 1;
        if (count <= 1) add(entry, "single", 0, t("groups.single"));
        else add(entry, "multi", 1, t("groups.multi"));
        break;
      }
      case "modifiable":
        if (entry.protected) add(entry, "protected", 0, t("groups.protected"));
        else add(entry, "normal", 1, t("groups.normal"));
        break;
      case "location": {
        const path = entry.path.toLowerCase();
        if (path.includes("\\microsoft\\windows\\fonts\\")) {
          add(entry, "user-dir", 1, t("groups.userDir"));
        } else if (path.includes("\\windows\\fonts\\")) {
          add(entry, "system-dir", 0, t("groups.systemDir"));
        } else {
          add(entry, "other-dir", 2, t("groups.other"));
        }
        break;
      }
      case "added": {
        const bucket = addedBucket(entry.addedAt);
        add(entry, bucket.key, bucket.order, bucket.label);
        break;
      }
      default:
        break;
    }
  }

  return [...buckets.entries()]
    .sort((a, b) => a[1].order - b[1].order)
    .map(([key, bucket]) => ({ key, label: bucket.label, entries: bucket.entries }));
}

/** 把一组字体按家族聚拢，保持原有顺序。 */
function groupByFamily(entries: FontEntry[]): Map<string, FontEntry[]> {
  const families = new Map<string, FontEntry[]>();
  for (const entry of entries) {
    const key = entry.family.trim().toLowerCase() || entry.family;
    const bucket = families.get(key);
    if (bucket) bucket.push(entry);
    else families.set(key, [entry]);
  }
  return families;
}

function familyKey(scopeKey: string, family: string): string {
  return `${scopeKey}:${family.trim().toLowerCase()}`;
}

/** 最近一次收起字族的记录，用于避免收起动效期间或占位块连点落到回归卡片上误触发重新展开。 */
let lastCollapsedFamily: { key: string; at: number; fromPlaceholder: boolean } | null = null;

/** 展开 / 收起一个字族。 */
function toggleFamily(scopeKey: string, family: string, fromPlaceholder = false): void {
  const key = familyKey(scopeKey, family);
  const expanding = !state.expandedFamilies.has(key);
  if (
    expanding &&
    lastCollapsedFamily &&
    lastCollapsedFamily.key === key &&
    performance.now() - lastCollapsedFamily.at < 260
  ) {
    return;
  }
  const prevGridRects = state.settings.viewMode === "grid" ? captureGridRects() : null;
  if (expanding) {
    state.expandedFamilies.add(key);
    state.collapsed.delete(scopeKey);
  } else {
    state.expandedFamilies.delete(key);
    lastCollapsedFamily = { key, at: performance.now(), fromPlaceholder };
  }
  animateNextRebuild = expanding ? "expand" : "collapse";
  spinFamily = { key, dir: expanding ? "expand" : "collapse" };
  rebuild();
  if (prevGridRects) {
    list.flush();
    playGridFlip(prevGridRects, expanding ? "expand" : "collapse");
  }
  syncFamilyExpandButton(dom.detail, isFamilyExpanded);
}

/** 双击字族标题行：默认直接切换展开状态；开启「双击字体显示详情面板」且侧栏隐藏时先显示侧栏。 */
function activateFamily(
  scopeKey: string,
  displayName: string,
  family: string,
  members: FontEntry[],
  rowKey: string,
): void {
  const key = familyKey(scopeKey, family);
  if (
    lastCollapsedFamily &&
    lastCollapsedFamily.key === key &&
    lastCollapsedFamily.fromPlaceholder &&
    performance.now() - lastCollapsedFamily.at < 550
  ) {
    return;
  }
  if (state.settings.dblClickShowDetail) {
    if (!state.settings.detailOpen) {
      selectFamily(displayName, undefined, members, rowKey);
      detailAutoOpened = false;
      applyDetailOpen(true);
      scheduleSave();
      return;
    }
    if (Date.now() - autoDetailOpenedAt < 500) return;
  }
  toggleFamily(scopeKey, family);
}


/** 下一次 rebuild 是否播放展开/收起动画（只有用户点展开/收起时才播）。 */
let animateNextRebuild: false | "expand" | "collapse" = false;
/** 本次重建要播放箭头旋转的字族（切换展开 / 收起时设置）。 */
let spinFamily: { key: string; dir: "expand" | "collapse" } | null = null;

function rebuild(): void {

  const ctx = makeRowContext();
  const listMode = state.settings.viewMode;
  const rows: VirtualRow[] = [];
  const ordered: FontEntry[] = [];
  const meta: RowMeta[] = [];
  const nextRowUnitKeys: string[][] = [];
  const familyMap = new Map<string, FontEntry[]>();
  const familyScopeMap = new Map<string, { scopeKey: string; family: string }>();
  // 判断字体所属字族是否本来就有多个样式；即使当前视图只剩一个样式，也要显示样式名。
  const familyStyleCounts = new Map<string, number>();
  for (const font of visibleFonts()) {
    const familyKey = font.family.trim().toLowerCase() || font.family;
    familyStyleCounts.set(familyKey, (familyStyleCounts.get(familyKey) ?? 0) + 1);
  }

  /** 一个字族内的字体行（展开时才有）。 */
  const pushFamily = (
    entries: FontEntry[],
    scopeKey: string,
    alternateBase: number,
    showStyle = false,
  ): void => {
    for (let i = 0; i < entries.length; i += 1) {
      const entry = entries[i];
      ordered.push(entry);
      rows.push(
        buildFontVirtualRow(
          entry,
          ctx,
          listMode,
          (alternateBase + i) % 2 === 1,
          entries.length > 1,
          i === 0,
          i === entries.length - 1,
          showStyle || entries.length > 1,
        ),
      );
      meta.push({
        kind: "font",
        groupKey: scopeKey,
        label: "",
        count: entries.length,
        collapsed: false,
      });
      nextRowUnitKeys.push([entry.id]);
    }
  };

  const makeFamilyOptions = (
    scopeKey: string,
    family: string,
    displayName: string,
    members: FontEntry[],
    expanded: boolean,
    alternate: number,
    rowKey: string,
  ) => {
    const total = members.reduce((sum, item) => sum + item.size, 0);
    const key = familyKey(scopeKey, family);
    return {
      expanded,
      alternate: alternate % 2 === 1,
      animateChevron: spinFamily?.key === key ? spinFamily.dir : null,
      animateMeta: spinFamily?.key === key ? spinFamily.dir : null,
      favorite: members.every((entry) => ctx.favoriteIds.has(entry.id)),
      isSelected: () =>
        members.length > 0 && members.every((entry) => state.selectedIds.has(entry.id)),
      preview: listMode === "preview",
      sample: () => previewSample(members[0], ctx),
      language: members[0].language || t("language.unknown"),
      totalSize: formatBytes(total),
      // 只要还有一个样式是启用的，总控开关就保持开启
      enabled: members.some((item) => !item.hidden),
      isEnabled: () => members.some((item) => !effectiveHidden(item)),
      isPending: () => members.some((item) => pendingToggleIds.has(item.id)),
      hidden: members.every((item) => item.hidden),
      missing: members.every((item) => !item.exists),
      // 整族都不可操作（受保护）时显示锁；全缺失的非受保护字族在行渲染中显示「—」
      lockedLabel: (() => {
        if (members.some((item) => item.exists && !item.protected)) return undefined;
        const sample = members.find((item) => item.protected);
        return sample ? protectedTooltip(sample.protection) : undefined;
      })(),
      rowKey,
      onSelect: (event: MouseEvent) => selectFamily(displayName, event, members, rowKey),
      onActivate: () => activateFamily(scopeKey, displayName, family, members, rowKey),
      onToggleExpand: () => toggleFamily(scopeKey, family),
      onToggleHidden: () => {
        void toggleHidden(members);
      },
    };
  };

  const pushFamiliesGrid = (entries: FontEntry[], scopeKey: string): void => {
    const cols = computeGridCols();
    const childCols = computeGridCols(32);
    currentGridCols = cols;
    currentGridChildCols = childCols;
    let gridRowSeq = 0;
    let isFirstRowInScope = true;
    let pending: Array<{ unitKey: string; render: () => HTMLElement }> = [];

    const flushPending = (isLastInScope: boolean): void => {
      if (pending.length === 0) return;
      const totalChunks = Math.ceil(pending.length / cols);
      for (let c = 0; c < totalChunks; c += 1) {
        const chunk = pending.slice(c * cols, (c + 1) * cols);
        const first = isFirstRowInScope && c === 0;
        const last = isLastInScope && c === totalChunks - 1;
        const chunkKey = `grid:${scopeKey}:${gridRowSeq++}`;
        rows.push(
          buildGridVirtualRow(
            chunkKey,
            cols,
            () => chunk.map((item) => item.render()),
            { first, last },
          ),
        );
        meta.push({
          kind: "font",
          groupKey: scopeKey,
          label: "",
          count: chunk.length,
          collapsed: false,
        });
        nextRowUnitKeys.push(chunk.filter((item) => item.unitKey).map((item) => item.unitKey));
      }
      isFirstRowInScope = false;
      pending = [];
    };

    const groupedFamilies = Array.from(groupByFamily(entries));
    for (let fIdx = 0; fIdx < groupedFamilies.length; fIdx += 1) {
      const [family, members] = groupedFamilies[fIdx];
      const displayName = members[0].family;
      const key = familyKey(scopeKey, family);
      const expanded = state.expandedFamilies.has(key);

      if (members.length === 1) {
        const entry = members[0];
        const showStyle = (familyStyleCounts.get(family) ?? 1) > 1;
        ordered.push(entry);
        pending.push({
          unitKey: entry.id,
          render: () => buildFontCard(entry, ctx, showStyle),
        });
        continue;
      }

      const rowKey = `family:${key}`;
      familyMap.set(rowKey, [...members]);
      familyScopeMap.set(rowKey, { scopeKey, family });
      const famOpts = makeFamilyOptions(scopeKey, family, displayName, members, expanded, 0, rowKey);

      if (!expanded) {
        const hasVariable = members.some((entry) => entry.variable);
        pending.push({
          unitKey: rowKey,
          render: () =>
            buildFamilyCard(displayName, members.length, members[0], famOpts, ctx, hasVariable),
        });
        continue;
      }

      // 展开的字族：在原位保留可点击收起的占位块并冲刷当前卡片行，再渲染通栏字族标题与缩进的子样式宫格行
      pending.push({
        unitKey: "",
        render: () =>
          buildFamilyPlaceholder(displayName, rowKey, () => toggleFamily(scopeKey, family, true)),
      });
      flushPending(false);
      rows.push(
        buildFamilyRow(displayName, members.length, {
          ...famOpts,
          alternate: false,
          preview: false,
        }),
      );
      meta.push({
        kind: "font",
        groupKey: scopeKey,
        label: family,
        count: members.length,
        collapsed: false,
      });
      nextRowUnitKeys.push([rowKey]);
      isFirstRowInScope = false;

      const totalChildChunks = Math.ceil(members.length / childCols);
      for (let c = 0; c < totalChildChunks; c += 1) {
        const chunk = members.slice(c * childCols, (c + 1) * childCols);
        for (const entry of chunk) ordered.push(entry);
        const chunkKey = `grid:${scopeKey}:fam:${key}:${c}`;
        rows.push(
          buildGridVirtualRow(
            chunkKey,
            childCols,
            () => chunk.map((entry) => buildFontCard(entry, ctx, true)),
            {
              first: c === 0,
              last: c === totalChildChunks - 1,
              familyChild: true,
              familyStart: c === 0,
              familyEnd: c === totalChildChunks - 1,
            },
          ),
        );
        meta.push({
          kind: "font",
          groupKey: scopeKey,
          label: "",
          count: chunk.length,
          collapsed: false,
        });
        nextRowUnitKeys.push(chunk.map((entry) => entry.id));
      }
    }

    flushPending(true);
  };

  const pushFamilies = (entries: FontEntry[], scopeKey: string): void => {
    if (listMode === "grid") {
      pushFamiliesGrid(entries, scopeKey);
      return;
    }
    let alternate = 0;
    for (const [family, members] of groupByFamily(entries)) {
      const displayName = members[0].family;
      const key = familyKey(scopeKey, family);
      const expanded = state.expandedFamilies.has(key);
      // 只有一个样式的「字族」直接按普通字体行显示，不做可折叠标题
      if (members.length === 1) {
        pushFamily(
          members,
          scopeKey,
          alternate,
          (familyStyleCounts.get(family) ?? 1) > 1,
        );
        alternate += 1;
        continue;
      }

      const rowKey = `family:${key}`;
      familyMap.set(rowKey, [...members]);
      familyScopeMap.set(rowKey, { scopeKey, family });

      rows.push(
        buildFamilyRow(
          displayName,
          members.length,
          makeFamilyOptions(scopeKey, family, displayName, members, expanded, alternate, rowKey),
        ),
      );
      meta.push({
        kind: "font",
        groupKey: scopeKey,
        label: family,
        count: members.length,
        collapsed: !expanded,
      });
      nextRowUnitKeys.push([rowKey]);

      alternate += 1; // 标题行本身也占一格
      if (!expanded) continue;
      pushFamily(members, scopeKey, alternate, true);
      alternate += members.length;
    }
  };

  const groups = buildGroups();
  if (groups.length > 0) {
    let firstGroup = true;
    for (const group of groups) {
      const collapsed = state.collapsed.has(group.key);
      const toggle = (): void => toggleGroup(group.key);
      const spin =
        spinChevron && spinChevron.key === group.key ? spinChevron.dir : null;
      rows.push(
        buildGroupRow(group.label, group.entries.length, `group:${group.key}`, {
          collapsed,
          divided: !firstGroup,
          onToggle: toggle,
          spin,
        }),
      );
      meta.push({
        kind: "group",
        groupKey: group.key,
        label: group.label,
        count: group.entries.length,
        collapsed,
      });
      nextRowUnitKeys.push([]);
      firstGroup = false;

      if (collapsed) continue;
      pushFamilies(group.entries, group.key);
    }
  } else {
    pushFamilies(state.filtered, "view");
  }

  if (rows.length > 0) {
    const footerText = state.query.trim()
      ? t("toolbar.resultCount", { count: state.filtered.length })
      : t("list.fontCount", { count: state.filtered.length });
    const lastGroupKey = meta[meta.length - 1]?.groupKey ?? "view";
    rows.push({
      key: "list:footer",
      height: LIST_FOOTER_H,
      render: () => el("div", "list-footer", footerText),
    });
    meta.push({
      kind: "font",
      groupKey: lastGroupKey,
      label: "",
      count: 0,
      collapsed: false,
    });
    nextRowUnitKeys.push([]);
  }

  spinChevron = null;
  state.familyMembers = familyMap;
  state.familyScopes = familyScopeMap;
  state.visible = ordered;
  rowMeta = meta;
  rowKeys = rows.map((row) => row.key);
  rowHeights = rows.map((row) => row.height);
  rowUnitKeys = nextRowUnitKeys;
  const nextUnits: string[] = [];
  const nextMap = new Map<string, number>();
  for (let r = 0; r < nextRowUnitKeys.length; r += 1) {
    for (const uKey of nextRowUnitKeys[r]) {
      nextUnits.push(uKey);
      nextMap.set(uKey, r);
    }
  }
  unitKeys = nextUnits;
  unitToRowIndex = nextMap;
  rowOffsets = [];
  let offset = 0;
  for (const row of rows) {
    rowOffsets.push(offset);
    offset += row.height;
  }

  lastRowCount = rows.length;
  list.setRows(
    rows,
    listMode !== "grid" && animateNextRebuild !== false,
    animateNextRebuild || "expand",
  );
  animateNextRebuild = false;
  spinFamily = null;
  refreshOverlayScrollbar(dom.viewport);
  updateGroupPin();
  updateEmptyState(rows.length === 0);
  syncSwitchPending();

}

/** 最近一次 rebuild 产出的总行数（含折叠字族行），用于刷新结束时判定空态。 */
let lastRowCount = 0;

/** 空态文案随场景变化：扫描中 / 无匹配 / 无字体。 */
function updateEmptyState(empty: boolean): void {
  dom.empty.hidden = !empty;
  if (!empty) return;
  dom.emptyArt.hidden = state.scanning;
  if (state.scanning) {
    dom.emptyTitle.textContent = t("list.emptyScanning");
    dom.emptyHint.textContent = "";
    return;
  }
  if (state.query.trim()) {
    dom.emptyTitle.textContent = t("list.emptyNoMatch");
    dom.emptyHint.textContent = t("list.emptyNoMatchHint", { query: state.query.trim() });
    return;
  }
  if (filtersActive(state.filters)) {
    dom.emptyTitle.textContent = t("list.emptyNoMatch");
    dom.emptyHint.textContent = "";
    return;
  }
  if (state.view.kind === "collection") {
    dom.emptyTitle.textContent = t("list.emptyCollection");
    dom.emptyHint.textContent = t("list.emptyCollectionHint");
    return;
  }
  if (state.view.kind === "missing") {
    dom.emptyTitle.textContent = t("list.emptyMissing");
    dom.emptyHint.textContent = "";
    return;
  }
  if (state.view.kind === "favorites") {
    dom.emptyTitle.textContent = t("list.emptyFavorites");
    dom.emptyHint.textContent = "";
    return;
  }
  if (state.view.kind === "hidden") {
    dom.emptyTitle.textContent = t("list.emptyHidden");
    dom.emptyHint.textContent = t("list.emptyHiddenHint");
    return;
  }
  dom.emptyTitle.textContent = t("list.emptyNone");
  dom.emptyHint.textContent = t("list.emptyNoneHint");
}

/* ─────────────────────── 吸顶分组标题 ─────────────────────── */

interface PinBand {
  band: HTMLElement;
  label: HTMLElement;
  count: HTMLElement;
  toggle: HTMLButtonElement;
  groupKey: string;
}

let pinBand: PinBand | null = null;
let pinVisible = false;

/** 吸顶标题只创建一次，之后原地改文字，避免切换分组时闪一下。 */
function ensurePinBand(): PinBand {
  if (pinBand) return pinBand;

  const toggle = el("button", "group__toggle");
  toggle.type = "button";
  // 与列表内的分组带一致：红色加号 / 减号
  toggle.appendChild(el("span", "group__sign"));

  const label = el("span", "group__label");
  const count = el("span", "group__count");
  toggle.appendChild(label);
  toggle.appendChild(count);

  const band = el("div", "group");
  band.appendChild(toggle);
  dom.groupPin.appendChild(band);

  toggle.addEventListener("click", (event) => {
    event.stopPropagation();
    const key = pinBand?.groupKey;
    if (!key) return;
    toggleGroup(key);
  });

  band.addEventListener("click", () => {
    const key = pinBand?.groupKey;
    if (key) toggleGroup(key);
  });

  pinBand = { band, label, count, toggle, groupKey: "" };
  return pinBand;
}

/** 本次切换要旋转加减号的分组，rebuild 时消费一次。 */
let spinChevron: { key: string; dir: "expand" | "collapse" } | null = null;

function toggleGroup(key: string): void {
  const expanding = state.collapsed.has(key);
  if (expanding) state.collapsed.delete(key);
  else state.collapsed.add(key);

  // 收起前先看本组标题是否已经被顶出视口：这种情况下行高骤减会让
  // 浏览器把 scrollTop 夹到新的最大值，视觉上会跳到下一组去
  const headerIndex = rowKeys.indexOf(`group:${key}`);
  const headerOffset = headerIndex >= 0 ? (rowOffsets[headerIndex] ?? 0) : 0;
  const wasAboveViewport = dom.viewport.scrollTop > headerOffset + 1;

  spinChevron = { key, dir: expanding ? "expand" : "collapse" };
  rebuild();

  if (!expanding && wasAboveViewport) {
    // 把这一组的标题重新贴回顶部，不让它闪到下一组
    const index = rowKeys.indexOf(`group:${key}`);
    if (index >= 0) {
      dom.viewport.scrollTop = Math.max(0, rowOffsets[index] ?? 0);
    }
    updateGroupPin();
  }
}

interface PinState {
  meta: RowMeta;
  /** 下一个分组头相对视口顶部的距离，用于"把标题顶上去"。 */
  nextDistance: number | null;
}

function computePin(): PinState | null {
  const scrollTop = dom.viewport.scrollTop;
  if (rowMeta.length === 0) return null;

  // 最后一个「顶端已滚出视口」的分组头就是当前分组
  let current = -1;
  for (let i = 0; i < rowMeta.length; i += 1) {
    if (rowMeta[i].kind !== "group") continue;
    if (rowOffsets[i] <= scrollTop) current = i;
    else break;
  }
  if (current < 0) return null;
  // 真实标题刚好还在视口顶部时，不画副本
  if (rowOffsets[current] >= scrollTop) return null;

  let next = -1;
  for (let i = current + 1; i < rowMeta.length; i += 1) {
    if (rowMeta[i].kind === "group") {
      next = i;
      break;
    }
  }

  return {
    meta: rowMeta[current],
    nextDistance: next >= 0 ? rowOffsets[next] - scrollTop : null,
  };
}

function updateGroupPin(): void {
  const pin = computePin();

  // 位置与宽度跟随视口：兼容分类标题栏显隐，右侧让出滚动条
  const scrollbar = dom.viewport.offsetWidth - dom.viewport.clientWidth;
  dom.groupPin.style.top = `${dom.viewport.offsetTop}px`;
  dom.groupPin.style.right = `${scrollbar}px`;

  if (!pin) {
    if (pinVisible) {
      dom.groupPin.hidden = true;
      if (pinBand) {
        pinBand.band.style.transform = "";
        pinBand.groupKey = "";
      }
      pinVisible = false;
    }
    return;
  }

  const band = ensurePinBand();
  band.groupKey = pin.meta.groupKey;
  if (band.label.textContent !== pin.meta.label) {
    band.label.textContent = pin.meta.label;
  }
  const nextCount = String(pin.meta.count);
  if (band.count.textContent !== nextCount) {
    band.count.textContent = nextCount;
  }
  // 展开状态每次都要同步：吸顶状态下点开 / 收起也要更新加号减号
  band.toggle.setAttribute("aria-expanded", String(!pin.meta.collapsed));
  band.toggle.title = pin.meta.collapsed ? t("list.expandGroup") : t("list.collapseGroup");
  band.band.classList.toggle("group--collapsed", pin.meta.collapsed);

  // 下一个标题逼近时把当前吸顶标题顶出去，而不是硬切
  let push = 0;
  if (pin.nextDistance !== null && pin.nextDistance < GROUP_H) {
    push = pin.nextDistance - GROUP_H;
  }
  band.band.style.transform = push === 0 ? "" : `translateY(${push}px)`;

  if (!pinVisible) {
    dom.groupPin.hidden = false;
    pinVisible = true;
  }
}

/* ───────────────────────────── 分组菜单 ───────────────────────────── */

interface GroupOption {
  mode: GroupMode;
  label: string;
}

function groupOptions(): GroupOption[] {
  return [
    { mode: "none", label: t("groups.none") },
    { mode: "enabled", label: t("groups.byEnabled") },
    { mode: "style", label: t("groups.byStyle") },
    { mode: "modifiable", label: t("groups.byModifiable") },
    { mode: "location", label: t("groups.byLocation") },
    { mode: "added", label: t("groups.byAdded") },
  ];
}

/** 分组按钮的激活态：选中任何分组依据时变宽显示当前依据名称。 */
function syncGroupButton(): void {
  const active = state.groupBy !== "none";
  const current = groupOptions().find((option) => option.mode === state.groupBy);
  dom.groupButton.classList.toggle("is-active", active);
  dom.groupButton.classList.toggle("icon-btn--labeled", active);
  dom.groupButton.setAttribute("aria-pressed", String(active));
  dom.groupLabel.hidden = !active;
  dom.groupLabel.textContent = active && current ? current.label : "";
  const tip =
    active && current
      ? t("toolbar.groupActive", { label: t("toolbar.group"), value: current.label })
      : t("toolbar.group");
  dom.groupButton.title = tip;
  dom.groupButton.setAttribute("aria-label", tip);
}

let groupMenu: HTMLDivElement | null = null;
let previewPopover: HTMLElement | null = null;
let previewPopoverCleanup: (() => void) | null = null;

function syncPreviewButton(): void {
  dom.previewBtn.classList.toggle("is-active", state.settings.previewText.length > 0);
}

function closePreviewPopover(immediate = false): void {
  if (!previewPopover) return;
  const panel = previewPopover;
  previewPopover = null;
  previewPopoverCleanup?.();
  previewPopoverCleanup = null;
  dom.previewBtn.classList.remove("is-open");
  dom.previewBtn.setAttribute("aria-expanded", "false");
  if (immediate) {
    panel.remove();
    return;
  }
  panel.classList.add("is-closing");
  window.setTimeout(() => panel.remove(), 60);
}

function togglePreviewPopover(): void {
  if (previewPopover) {
    closePreviewPopover();
    return;
  }
  closeAllPopovers();
  const panel = el("div", "viewer-preview-popover");
  const field = el("div", "viewer-preview-popover__field");
  const input = el("input", "input viewer-preview-popover__input") as HTMLInputElement;
  input.type = "text";
  input.placeholder = t("toolbar.previewInput");
  input.maxLength = 512;
  input.spellcheck = false;
  input.setAttribute("aria-label", t("toolbar.previewLabel"));
  input.value = state.settings.previewText;

  const clearBtn = el("button", "field__clear") as HTMLButtonElement;
  clearBtn.type = "button";
  clearBtn.hidden = state.settings.previewText.length === 0;
  clearBtn.setAttribute("aria-label", t("toolbar.clearPreview"));
  clearBtn.appendChild(icon("close"));

  bindInputMenu(input);

  const syncClear = (): void => {
    clearBtn.hidden = input.value.length === 0;
    syncPreviewButton();
  };

  // 预览文字只影响本次会话，不写入配置
  input.addEventListener("input", () => {
    state.settings.previewText = input.value;
    syncClear();
    renderAll();
  });

  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      closePreviewPopover();
      dom.previewBtn.focus();
    }
  });

  clearBtn.addEventListener("click", () => {
    state.settings.previewText = "";
    input.value = "";
    syncClear();
    input.focus();
    renderAll();
  });

  field.append(input, clearBtn);
  panel.appendChild(field);
  document.body.appendChild(panel);

  const rect = dom.previewBtn.getBoundingClientRect();
  const width = 260;
  panel.style.width = `${width}px`;
  const left = Math.max(8, Math.min(window.innerWidth - width - 8, rect.left));
  panel.style.left = `${Math.round(left)}px`;
  panel.style.top = `${Math.round(rect.bottom + 4)}px`;

  dom.previewBtn.classList.add("is-open");
  dom.previewBtn.setAttribute("aria-expanded", "true");

  const onOutside = (event: PointerEvent): void => {
    const target = event.target as Node | null;
    if (panel.contains(target) || dom.previewBtn.contains(target)) return;
    if (target instanceof Element && target.closest(".ctx")) return;
    closePreviewPopover();
  };
  const onKey = (event: KeyboardEvent): void => {
    if (event.key !== "Escape" || isContextMenuOpen()) return;
    event.preventDefault();
    event.stopPropagation();
    closePreviewPopover();
    dom.previewBtn.focus();
  };
  const onResize = (): void => closePreviewPopover(true);
  document.addEventListener("pointerdown", onOutside, true);
  document.addEventListener("keydown", onKey, true);
  window.addEventListener("resize", onResize);
  previewPopoverCleanup = () => {
    document.removeEventListener("pointerdown", onOutside, true);
    document.removeEventListener("keydown", onKey, true);
    window.removeEventListener("resize", onResize);
  };
  previewPopover = panel;

  input.focus();
  input.setSelectionRange(input.value.length, input.value.length);
}

function onGroupMenuOutside(event: PointerEvent): void {
  if (!groupMenu) return;
  const target = event.target as Node | null;
  if (target && (groupMenu.contains(target) || dom.groupButton.contains(target))) return;
  closeGroupMenu();
}

function onGroupMenuKey(event: KeyboardEvent): void {
  if (event.key !== "Escape") return;
  event.preventDefault();
  event.stopPropagation();
  closeGroupMenu();
  dom.groupButton.focus();
}

function closeGroupMenu(): void {
  if (!groupMenu) return;
  const menu = groupMenu;
  groupMenu = null;
  document.removeEventListener("pointerdown", onGroupMenuOutside, true);
  document.removeEventListener("keydown", onGroupMenuKey, true);
  window.removeEventListener("resize", closeGroupMenu);
  window.removeEventListener("blur", closeGroupMenu);
  dom.groupButton.classList.remove("is-open");
  menu.classList.add("is-closing");
  window.setTimeout(() => menu.remove(), 60);
}

function toggleGroupMenu(): void {
  if (groupMenu) {
    closeGroupMenu();
    return;
  }
  closeAllPopovers();

  const menu = el("div", "group-menu");
  menu.setAttribute("role", "menu");

  for (const option of groupOptions()) {
    const item = el("button", "group-menu__item") as HTMLButtonElement;
    item.type = "button";
    item.setAttribute("role", "menuitemradio");
    const active = state.groupBy === option.mode;
    item.setAttribute("aria-checked", String(active));
    const mark = el("span", "group-menu__check");
    if (active) {
      item.classList.add("is-active");
      mark.appendChild(el("span", "group-menu__dot"));
    }
    item.appendChild(mark);
    item.appendChild(el("span", "group-menu__label", option.label));
    item.addEventListener("click", () => {
      closeGroupMenu();
      if (state.groupBy === option.mode) return;
      state.groupBy = option.mode;
      state.collapsed.clear();
      syncGroupButton();
      rebuild();
      syncAutoDetail();
      renderDetailPane();
    });
    menu.appendChild(item);
  }

  document.body.appendChild(menu);
  const anchor = dom.groupButton.getBoundingClientRect();
  const width = menu.getBoundingClientRect().width;
  const left = Math.min(anchor.left, window.innerWidth - width - 8);
  menu.style.left = `${Math.round(Math.max(8, left))}px`;
  menu.style.top = `${Math.round(anchor.bottom + 4)}px`;
  groupMenu = menu;
  dom.groupButton.classList.add("is-open");
  document.addEventListener("pointerdown", onGroupMenuOutside, true);
  document.addEventListener("keydown", onGroupMenuKey, true);
  window.addEventListener("resize", closeGroupMenu);
  window.addEventListener("blur", closeGroupMenu);
}

/* ───────────────────────────── 「更多」菜单 ───────────────────────────── */

function buildMoreMenuItems(): MenuItem[] {
  const activeMode = state.settings.theme;
  return [
    {
      label: t("more.install"),
      icon: "import",
      run: () => {
        void api.launchInstaller().catch((err) => {
          const msg = errorText(err);
          showErrorDialog(
            msg.includes("INSTALLER_NOT_FOUND") ? t("install.moduleMissing") : msg,
          );
        });
      },
    },
    {
      label: t("viewer.themeMode"),
      icon: themeIconFor(activeMode),
      children: [
        {
          label: t("theme.dark"),
          checked: activeMode === "dark",
          run: () => selectThemeMode("dark"),
        },
        {
          label: t("theme.light"),
          checked: activeMode === "light",
          run: () => selectThemeMode("light"),
        },
        {
          label: t("theme.system"),
          checked: activeMode === "system",
          run: () => selectThemeMode("system"),
        },
      ],
    },
    { label: t("more.settings"), icon: "cogwheel", run: () => openSettings() },
  ];
}

function toggleMoreMenu(): void {
  if (isContextMenuOpen(dom.more)) {
    closeContextMenu();
    return;
  }
  closeAllPopovers();
  const anchor = dom.more.getBoundingClientRect();
  dom.more.classList.add("is-open");
  openContextMenu(buildMoreMenuItems(), Math.max(8, Math.round(anchor.left)), Math.round(anchor.top - 6), {
    above: true,
    anchor: dom.more,
    menuClass: "ctx--more",
    onClose: () => dom.more.classList.remove("is-open"),
  });
}
/* ───────────────────────────── 详情面板 ───────────────────────────── */

/** 已经请求过附加字段的字体（避免重复拉取 / 递归渲染） */
const extrasFetched = new Set<string>();

/** 详情面板的版权 / 版本 / TTC 家族名按需拉取，拉回后合并并重渲染一次。 */
function requestExtras(entries: FontEntry[]): void {
  const ids = entries.filter((entry) => !extrasFetched.has(entry.id)).map((entry) => entry.id);
  if (ids.length === 0) return;
  for (const id of ids) extrasFetched.add(id);
  const seq = refreshSeq;
  void api
    .fontExtras(ids)
    .then((list) => {
      if (seq !== refreshSeq) return;
      for (const extra of list) {
        const entry = state.fonts.find((font) => font.id === extra.id);
        if (!entry) continue;
        entry.families = extra.families;
        entry.version = extra.version;
        entry.copyright = extra.copyright;
      }
      if (!hasBatchSelection() && ids.some((id) => state.selectedIds.has(id))) {
        renderDetailPane();
      }
    })
    .catch(() => {
      if (seq !== refreshSeq) return;
      // 拉取失败时移除标记，下次打开详情可以重试
      for (const id of ids) extrasFetched.delete(id);
    });
}

function renderDetailPane(): void {
  const handlers = {
    toggleDetails: () => {
      // 展开 / 收起由详情面板自己用 DOM 动画处理，这里只记状态，避免重建后滚动跳回顶部
      state.detailsOpen = !state.detailsOpen;
    },
    openInViewer: (target: FontEntry) => {
      openEntryInViewer(target);
    },
    toggleFamily: (familyRowKey: string) => {
      toggleFamilyByRowKey(familyRowKey);
    },
    cleanMissing: (target: FontEntry) => {
      void cleanMissing(target);
    },
  };

  // 详情内容每次重建：先销毁旧的元信息滚动条，重建后再挂到新的 .detail__scroll 上
  detachOverlayScrollbar(dom.detail.querySelector<HTMLElement>(".detail__scroll"));

  // 选中的恰好是一个字族行（某个分组里的子集）的全部字体时，右侧显示该字族信息
  const selectedFamily = soleSelectedFamily();
  if (selectedFamily) {
    const family = selectedFamily.family;
    const members = selectedFamily.members;
    if (members.length > 0) {
      requestExtras(members);
      renderFamilyDetail(
        dom.detail,
        family,
        members,
        {
          settings: state.settings,
          pool,
          registryKey: "—",
          detailsOpen: false,
        },
        handlers,
        {
          key: selectedFamily.key,
          expanded: isFamilyExpanded(selectedFamily.key),
        },
      );
      attachOverlayScrollbar(dom.detail.querySelector<HTMLElement>(".detail__scroll"));
      return;
    }
  }

  const entries = selectedEntries();
  if (entries.length === 1) requestExtras(entries);
  const registryKey = state.registryKeys[entries[0]?.scope ?? ""] ?? "—";
  renderDetail(
    dom.detail,
    entries,
    {
      settings: state.settings,
      pool,
      registryKey,
      detailsOpen: state.detailsOpen,
    },
    handlers,
  );
  attachOverlayScrollbar(dom.detail.querySelector<HTMLElement>(".detail__scroll"));
}

function renderAll(): void {
  rebuild();
  renderDetailPane();
  syncSelectAllState();
}

/* ───────────────────────────── 数据操作 ───────────────────────────── */

function exportFileName(entry: FontEntry): string {
  const family = (entry.family || entry.displayName || "font").trim();
  const style = entry.style?.trim();
  return style ? `${family}-${style}` : family;
}

async function exportFonts(entries: FontEntry[]): Promise<void> {
  const items = entries
    .filter((entry) => entry.exists)
    .map((entry) => ({ path: entry.path, fileName: exportFileName(entry) }));
  if (items.length === 0) return;
  try {
    const count = await api.exportFonts(items, {
      title: t("export.title"),
      folderTitle: t("export.folderTitle"),
      fontFiles: t("export.fontFiles"),
      allFiles: t("export.allFiles"),
      overwriteMessage: t("export.overwriteMessage"),
    });
    if (count > 0) showInfoDialog(t("dialog.exportDoneTitle"), t("toast.exported", { count }));
  } catch (err) {
    showErrorDialog(errorText(err));
  }
}
let refreshSeq = 0;

async function refresh(): Promise<boolean> {
  const seq = ++refreshSeq;
  state.scanning = true;
  if (state.fonts.length === 0) {
    updateEmptyState(true);
  }
  try {
    const payload = await api.listFonts();
    if (seq !== refreshSeq) return false;
    state.fonts = payload.fonts;
    // 列表接口不带附加字段，刷新后允许详情重新拉取，并清掉前端位图缓存以反映文件替换
    extrasFetched.clear();
    pool.resetBitmaps();

    if (payload.lockedFiles.length > 0) {
      showErrorDialog(payload.lockedFiles.join("\n"));
    }
    applyFilter();
    const ids = new Set(visibleFonts().map((f) => f.id));
    for (const id of Array.from(state.selectedIds)) {
      if (!ids.has(id)) state.selectedIds.delete(id);
    }

    if (state.anchorId && !ids.has(state.anchorId)) state.anchorId = null;
    syncAutoDetail();
    renderSidebar();
    renderAll();
    return true;
  } catch (err) {
    if (seq === refreshSeq) {
      showErrorDialog(errorText(err));
    }
    return false;
  } finally {
    if (seq === refreshSeq) {
      state.scanning = false;
      updateEmptyState(lastRowCount === 0);
    }
  }
}

/** 手动重新扫描字体，完成后弹窗提示数量变化。 */
async function rescanWithToast(): Promise<void> {
  const before = visibleFonts().length;
  if (!(await refresh())) return;
  const delta = visibleFonts().length - before;
  if (delta === 0) {
    showInfoDialog(t("dialog.reloadDoneTitle"), t("toast.noFontChanges"));
  } else if (delta > 0) {
    showInfoDialog(t("dialog.reloadDoneTitle"), t("toast.fontsAdded", { count: delta }));
  } else {
    showInfoDialog(t("dialog.reloadDoneTitle"), t("toast.fontsRemoved", { count: -delta }));
  }
}

/** 批量切换后同步字族总控开关（行是原地更新的，不会重建）。 */
function syncFamilySwitches(): void {
  for (const head of dom.rows.querySelectorAll<HTMLElement>(".row--family-head")) {
    const family = head.dataset.family;
    if (!family) continue;
    const key = head.dataset.familyKey;
    const members = key ? familyMembersOfKey(key) : familyMembers(family);
    if (members.length === 0) continue;
    const on = members.some((entry) => !effectiveHidden(entry));
    const sw = head.querySelector<HTMLButtonElement>(".switch");
    if (!sw) continue;
    sw.setAttribute("aria-checked", String(on));
    // 与行内开关一致：标题也随状态更新
    sw.title = t(on ? "switch.on" : "switch.off");
  }
}
/** 字体的可读名称：家族 + 字重。 */
function fontLabel(entry: FontEntry): string {
  return entry.style ? `${entry.family} ${entry.style}` : entry.family;
}

/** 正在等待后台写入完成的字体 id：对应行的开关保持禁用，防止重复点击。 */
const pendingToggleIds = new Set<string>();
/** 后台写入完成前，开关先显示的预期状态；名称样式仍保持旧状态。 */
const pendingHiddenStates = new Map<string, boolean>();

function effectiveHidden(entry: FontEntry): boolean {
  return pendingHiddenStates.get(entry.id) ?? entry.hidden;
}

/** 目标中是否有字体正在等待禁用 / 启用写入完成。 */
function isTogglePending(entries: FontEntry[]): boolean {
  return entries.some((entry) => pendingToggleIds.has(entry.id));
}

/** 行开关与字族总控开关的禁用态：有待完成写入时禁用。 */
function syncSwitchPending(): void {
  for (const node of dom.rows.querySelectorAll<HTMLElement>(".row")) {
    const switchEl = node.querySelector<HTMLButtonElement>(".switch");
    if (!switchEl) continue;
    const id = node.dataset.id;
    const pending = id
      ? pendingToggleIds.has(id)
      : (() => {
          const key = node.dataset.familyKey;
          const members = key
            ? familyMembersOfKey(key)
            : familyMembers(node.dataset.family ?? "");
          return members.some((entry) => pendingToggleIds.has(entry.id));
        })();
    switchEl.disabled = pending;
    switchEl.classList.toggle("switch--pending", pending);
    if (id) {
      const entry = state.fonts.find((font) => font.id === id);
      if (entry) {
        const on = !effectiveHidden(entry);
        switchEl.setAttribute("aria-checked", String(on));
        switchEl.title = on ? t("switch.on") : t("switch.off");
      }
    } else {
      const key = node.dataset.familyKey;
      const members = key
        ? familyMembersOfKey(key)
        : familyMembers(node.dataset.family ?? "");
      if (members.length > 0) {
        const on = members.some((entry) => !effectiveHidden(entry));
        switchEl.setAttribute("aria-checked", String(on));
        switchEl.title = on ? t("switch.on") : t("switch.off");
      }
    }
  }
}

async function toggleHidden(entries: FontEntry[]): Promise<void> {
  const targets = entries.filter(
    (e) => e.exists && !e.protected && !pendingToggleIds.has(e.id) && !deletingIds.has(e.id),
  );
  if (targets.length === 0) return;
  const targetIds = targets.map((e) => e.id);
  // 只要还有显示的，就整体隐藏；全隐藏时整体显示
  const nextHidden = targets.some((e) => !e.hidden);
  // 后台写入通常只要几毫秒；保留一个最短禁用窗口，避免“看起来没禁用”而被连续点击
  const startedAt = performance.now();
  const minPendingMs = 800;
  for (const target of targets) {
    pendingToggleIds.add(target.id);
    // 开关先切到目标状态；名称样式等写入完成后再生效。
    pendingHiddenStates.set(target.id, nextHidden);
  }

  // 开关立即响应，名称和「已停用」归属保持旧状态，直到加载圈消失；详情面板按钮同步禁用。
  for (const target of targets) syncRowSwitch(target);
  syncFamilySwitches();
  syncSwitchPending();
  renderDetailPane();

  let outcome: "ok" | "error" = "ok";
  let partialChanged = false;
  let message = "";
  let pathChanges: Array<{ id: string; path: string; fileName: string; exists: boolean; size: number }> = [];
  try {
    const report = await api.setFontsHidden(targetIds, nextHidden);
    pathChanges = report.paths ?? [];
    if (report.errors.length > 0) {
      outcome = "error";
      partialChanged = report.changed > 0 || pathChanges.length > 0;
      message = report.errors.join("\n");
    } else {
      message =
        targets.length === 1
          ? nextHidden
            ? t("hidden.oneOn", { name: fontLabel(targets[0]) })
            : t("hidden.oneOff", { name: fontLabel(targets[0]) })
          : nextHidden
            ? t("hidden.manyOn", { count: targets.length })
            : t("hidden.manyOff", { count: targets.length });
    }
  } catch (err) {
    outcome = "error";
    message = errorText(err);
  } finally {
    const remaining = minPendingMs - (performance.now() - startedAt);
    if (remaining > 0) {
      await new Promise((resolve) => window.setTimeout(resolve, remaining));
    }
    for (const id of targetIds) {
      pendingToggleIds.delete(id);
      pendingHiddenStates.delete(id);
    }
    // 加载圈消失、名称状态生效、Toast 出现在同一轮更新里。
    if (outcome === "ok") {
      applyHiddenState(targetIds, nextHidden, pathChanges);
    } else if (partialChanged) {
      void refresh();
    }
    syncSwitchPending();
    syncFamilyRowState();
    renderDetailPane();
  }
  // 等开关恢复可点、后台写入彻底结束后再弹提示，避免和禁用态重叠
  if (outcome === "ok") toast(message);
  else showErrorDialog(message);
}

/** 清理已不在当前筛选结果中的选中项，避免视图切换/移除后残留幽灵选中。 */
function pruneSelectionToFiltered(): void {
  const visible = new Set(state.filtered.map((entry) => entry.id));
  let removed = false;
  for (const id of Array.from(state.selectedIds)) {
    if (!visible.has(id)) {
      state.selectedIds.delete(id);
      removed = true;
    }
  }
  if (removed && state.anchorId && !state.anchorId.startsWith("family:") && !visible.has(state.anchorId)) {
    state.anchorId = null;
  }
}

/** 把隐藏状态与最新路径落到模型并就地刷新界面（不重建整表，保留开关动画）。 */
function applyHiddenState(
  targetIds: string[],
  hidden: boolean,
  pathChanges: Array<{ id: string; path: string; fileName: string; exists: boolean; size: number }> = [],
): void {
  const idSet = new Set(targetIds);
  const currentTargets = state.fonts.filter((entry) => idSet.has(entry.id));
  for (const entry of currentTargets) entry.hidden = hidden;
  for (const change of pathChanges) {
    const entry = state.fonts.find((font) => font.id === change.id);
    if (!entry) continue;
    entry.path = change.path;
    entry.fileName = change.fileName;
    entry.exists = change.exists;
    entry.size = change.size;
  }

  if (
    state.sort.key === "enabled" ||
    state.view.kind === "hidden" ||
    state.groupBy === "enabled"
  ) {
    // 顺序或分组归属会变（含「已停用」视图移除已启用的行），必须整表重排并清理离场选中项
    applyFilter();
    pruneSelectionToFiltered();
    syncAutoDetail();
    renderAll();
    return;
  }
  for (const entry of currentTargets) syncRowSwitch(entry);
  syncFamilySwitches();
  syncFamilyRowState();
  renderDetailPane();
  updateStats();
}

/** 整族状态变化后，同步字族标题的停用 / 缺失样式。 */
function syncFamilyRowState(): void {
  for (const head of dom.rows.querySelectorAll<HTMLElement>(".row--family-head")) {
    const family = head.dataset.family;
    if (!family) continue;
    const key = head.dataset.familyKey;
    const members = key ? familyMembersOfKey(key) : familyMembers(family);
    if (members.length === 0) continue;
    head.classList.toggle("row--hidden", members.every((entry) => entry.hidden));
    head.classList.toggle("row--missing", members.every((entry) => !entry.exists));
  }
}

/** 原地刷新某一行的开关状态（不重建 DOM，保留过渡动画）。 */
function syncRowSwitch(entry: FontEntry): void {
  const row = dom.rows.querySelector<HTMLElement>(
    `.row[data-id="${CSS.escape(entry.id)}"]`,
  );
  if (!row) return;
  row.classList.toggle("row--hidden", entry.hidden);
  const sw = row.querySelector<HTMLButtonElement>(".switch");
  if (!sw) return;
  const on = !effectiveHidden(entry);
  sw.setAttribute("aria-checked", String(on));
  sw.title = on ? t("switch.on") : t("switch.off");
}

/** 删除后仍有文件被占用：提示用户重启电脑并再次打开 FontFox 时自动清理。 */
function showFontsLockedNotice(): void {
  const shell = buildModal({ title: t("delete.lockedTitle"), closable: false });
  const { overlay, body, footer } = shell;
  body.appendChild(el("p", "modal__lead", t("delete.lockedNote")));

  const ok = el("button", "btn btn--primary", t("delete.ok")) as HTMLButtonElement;
  ok.type = "button";
  const dismiss = (): void => dismissModal(overlay);
  ok.addEventListener("click", dismiss);
  footer.appendChild(ok);

  presentModal(overlay, dismiss);
  ok.focus();
}

function describeDelete(report: DeleteReport, count: number): void {
  if (report.cancelled) {
    showErrorDialog(t("toast.deleteCancelled"));
    return;
  }
  if (report.errors.length > 0) {
    showErrorDialog(report.errors.join("\n"));
  }
  if (report.lockedCount > 0) {
    showFontsLockedNotice();
    return;
  }
  if (report.errors.length > 0) return;
  if (report.removedCount > 0) {
    toast(
      count === 1
        ? t("toast.deletedOne")
        : t("toast.deletedMany", { count: report.removedCount }),
    );
  } else {
    showErrorDialog(t("toast.deleteNothing"));
  }
}

const deletingIds = new Set<string>();

async function performDelete(entries: FontEntry[]): Promise<void> {
  const targets = entries.filter((entry) => !deletingIds.has(entry.id));
  if (targets.length === 0) return;
  const targetIds = targets.map((entry) => entry.id);
  for (const id of targetIds) deletingIds.add(id);
  try {
    const report = await api.deleteFonts(targetIds);
    describeDelete(report, targets.length);
  } catch (err) {
    showErrorDialog(errorText(err));
  } finally {
    for (const id of targetIds) {
      deletingIds.delete(id);
      state.selectedIds.delete(id);
    }
    if (state.anchorId && targetIds.includes(state.anchorId)) {
      state.anchorId = null;
    }
    await refresh();
  }
}

const cleaningMissingIds = new Set<string>();

async function cleanMissing(entry: FontEntry): Promise<void> {
  if (cleaningMissingIds.has(entry.id)) return;
  cleaningMissingIds.add(entry.id);
  try {
    const report = await api.cleanMissing([entry.id]);
    if (report.errors.length > 0) {
      showErrorDialog(report.errors.join("\n"));
    } else {
      toast(t("toast.cleaned", { name: entry.family }));
    }
  } catch (err) {
    showErrorDialog(errorText(err));
  } finally {
    cleaningMissingIds.delete(entry.id);
    await refresh();
  }
}

function moveSelection(delta: number): void {
  const units = selectionUnits();
  if (units.length === 0) return;
  let current = state.anchorId
    ? units.findIndex((unit) => unit.key === state.anchorId)
    : -1;
  if (current < 0 && state.selectedIds.size > 0) {
    current = units.findIndex(
      (unit) => unit.ids.length > 0 && unit.ids.every((id) => state.selectedIds.has(id)),
    );
  }
  if (current < 0 && state.selectedIds.size > 0) {
    current = units.findIndex((unit) => unit.ids.some((id) => state.selectedIds.has(id)));
  }
  const next =
    current < 0
      ? delta > 0
        ? 0
        : units.length - 1
      : Math.min(units.length - 1, Math.max(0, current + delta));
  const target = units[next];
  state.selectedIds = new Set(target.ids);
  state.anchorId = target.key;
  syncAutoDetail();
  list.scrollToKey(rowKeyForUnit(target.key));
  syncRowSelection();
  renderDetailPane();
}

/** 宫格视图下的上下方向键移动：保持同列下标，跨过分组头。 */
function moveGridVertical(dir: -1 | 1): void {
  const units = selectionUnits();
  if (units.length === 0) return;
  let currentKey = state.anchorId;
  if (!currentKey || !unitToRowIndex.has(currentKey)) {
    const found = units.find(
      (u) => u.ids.length > 0 && u.ids.every((id) => state.selectedIds.has(id)),
    ) ?? units.find((u) => u.ids.some((id) => state.selectedIds.has(id)));
    currentKey = found?.key ?? null;
  }
  if (!currentKey) {
    moveSelection(dir);
    return;
  }
  const rowIdx = unitToRowIndex.get(currentKey);
  if (rowIdx === undefined) {
    moveSelection(dir);
    return;
  }
  const currentRowUnits = rowUnitKeys[rowIdx] ?? [];
  const colIdx = Math.max(0, currentRowUnits.indexOf(currentKey));
  let nextRow = rowIdx + dir;
  while (nextRow >= 0 && nextRow < rowUnitKeys.length) {
    const candidates = rowUnitKeys[nextRow];
    if (candidates && candidates.length > 0) {
      const targetKey = candidates[Math.min(colIdx, candidates.length - 1)];
      const target = units.find((u) => u.key === targetKey);
      if (!target) return;
      state.selectedIds = new Set(target.ids);
      state.anchorId = target.key;
      syncAutoDetail();
      list.scrollToKey(rowKeys[nextRow]);
      syncRowSelection();
      renderDetailPane();
      return;
    }
    nextRow += dir;
  }
}

/* ───────────────────────────── 弹窗外壳 ───────────────────────────── */

interface ModalShell {
  overlay: HTMLElement;
  panel: HTMLElement;
  body: HTMLElement;
  head: HTMLElement;
  footer: HTMLElement;
  /** 不可关闭的弹窗（如删除确认）不创建关闭按钮。 */
  close: HTMLButtonElement | null;
}

let modalTitleSeq = 0;

function trapModalTab(event: KeyboardEvent, overlay: HTMLElement): void {
  const focusable = Array.from(
    overlay.querySelectorAll<HTMLElement>(
      'button:not(:disabled), [href], input:not(:disabled), select:not(:disabled), textarea:not(:disabled), [tabindex]:not([tabindex="-1"])',
    ),
  ).filter((node) => node.offsetParent !== null);
  if (focusable.length === 0) {
    event.preventDefault();
    return;
  }
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  const active = document.activeElement as HTMLElement | null;
  if (event.shiftKey) {
    if (!active || !overlay.contains(active) || active === first) {
      event.preventDefault();
      last.focus();
    }
  } else if (!active || !overlay.contains(active) || active === last) {
    event.preventDefault();
    first.focus();
  }
}

function buildModal(options: {
  title: string;
  wide?: boolean;
  narrow?: boolean;
  closable?: boolean;
}): ModalShell {
  const overlay = el("div", "modal");
  const panelClass = options.wide
    ? "modal__panel modal__panel--wide"
    : options.narrow
      ? "modal__panel modal__panel--narrow"
      : "modal__panel";
  const panel = el("div", panelClass);
  const titleId = `modal-title-${++modalTitleSeq}`;
  panel.setAttribute("role", "dialog");
  panel.setAttribute("aria-modal", "true");
  panel.setAttribute("aria-labelledby", titleId);

  const head = el("div", "modal__head");
  const titleEl = el("span", "modal__title", options.title);
  titleEl.id = titleId;
  head.appendChild(titleEl);
  head.appendChild(el("span", "modal__spacer"));
  let close: HTMLButtonElement | null = null;
  if (options.closable !== false) {
    close = el("button", "modal__close") as HTMLButtonElement;
    close.type = "button";
    close.setAttribute("aria-label", t("delete.close"));
    close.appendChild(icon("close"));
    head.appendChild(close);
  }
  panel.appendChild(head);

  const body = el("div", "modal__body");
  attachOverlayScrollbar(body);
  panel.appendChild(body);
  const footer = el("div", "modal__footer");
  panel.appendChild(footer);

  overlay.appendChild(panel);

  // 弹窗遮罩盖住标题栏时，顶部仍保留一条可拖动区域
  const dragRegion = el("div", "modal__drag-region");
  dragRegion.setAttribute("data-tauri-drag-region", "");
  dragRegion.addEventListener("dblclick", (event) => {
    if ((event.target as HTMLElement | null)?.closest("button, input, select")) return;
    void appWindow.toggleMaximize();
  });
  overlay.appendChild(dragRegion);
  return { overlay, panel, body, head, footer, close };
}

/** 模态弹窗栈：统一按最顶层弹窗响应 Escape 与 Tab 焦点循环，避免穿透到底层。 */
const modalStack: Array<{ overlay: HTMLElement; onEscape?: () => void; prevFocus: HTMLElement | null }> = [];

document.addEventListener("keydown", (event) => {
  if (modalStack.length === 0) return;
  const top = modalStack[modalStack.length - 1];
  if (event.key === "Tab") {
    trapModalTab(event, top.overlay);
    return;
  }
  if (event.key !== "Escape") return;
  event.preventDefault();
  top.onEscape?.();
});

/** 弹窗入场：先挂载再加类，让过渡真的跑起来。 */
function presentModal(overlay: HTMLElement, onEscape?: () => void): void {
  hideFileDropOverlay();
  const prevFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  modalStack.push({ overlay, onEscape, prevFocus });
  overlay.style.zIndex = String(100 + (modalStack.length - 1) * 2);
  syncMainDropEnabled();
  document.body.appendChild(overlay);
  // 先让初始状态真正参与一次布局，否则同一帧里加类不会触发过渡
  void overlay.offsetWidth;
  requestAnimationFrame(() => overlay.classList.add("modal--in"));
}

/** 关闭弹窗：面板淡出与背景压暗都是 0.1s，等动画结束再移除节点。 */
function dismissModal(overlay: HTMLElement): void {
  closeDropdown();
  const idx = modalStack.findIndex((entry) => entry.overlay === overlay);
  const removed = idx >= 0 ? modalStack.splice(idx, 1)[0] : null;
  syncMainDropEnabled();
  detachOverlayScrollbar(overlay.querySelector<HTMLElement>(".modal__body"));
  for (const listEl of overlay.querySelectorAll<HTMLElement>(".modal__list")) {
    detachOverlayScrollbar(listEl);
  }
  overlay.inert = true;
  overlay.classList.remove("modal--in");
  window.setTimeout(() => overlay.remove(), 140);
  if (removed?.prevFocus?.isConnected) removed.prevFocus.focus();
}

/* ───────────────────────────── 删除确认弹窗 ───────────────────────────── */

function openDeleteDialog(entries: FontEntry[]): void {
  // 破坏性确认：不提供右上角关闭，也不允许点外部关闭
  const shell = buildModal({ title: t("delete.title"), closable: false });
  const { overlay, body, footer } = shell;

  const needsElevation = entries.some((e) => e.requiresElevation);
  const lead = el("p", "modal__lead", t("delete.confirmList", { count: entries.length }));
  if (needsElevation) lead.append(" ", t("delete.warnUacShort"));
  body.appendChild(lead);

  const list = el("div", "modal__list");
  for (const entry of entries) {
    const item = el("div", "modal__item");
    item.appendChild(el("span", "modal__item-name", entry.family || entry.displayName));
    if (entry.style) {
      item.appendChild(el("span", "modal__item-style", entry.style));
    }
    list.appendChild(item);
  }
  body.appendChild(list);
  // 名单最多 9 行，超出后内部滚动（悬浮滚动条）
  attachOverlayScrollbar(list)?.setInset(2).setPinned(true);
  window.requestAnimationFrame(() => refreshOverlayScrollbar(list));

  const cancel = el("button", "btn btn--soft", t("delete.cancel")) as HTMLButtonElement;
  cancel.type = "button";
  const confirm = el("button", "btn btn--ghost-danger", t("delete.confirm")) as HTMLButtonElement;
  confirm.type = "button";
  const permanent = el("span", "modal__footer-note modal__footer-note--danger");
  permanent.append(
    icon("about", "modal__footer-info"),
    document.createTextNode(t("delete.warnPermanent")),
  );
  footer.appendChild(permanent);
  footer.appendChild(cancel);
  footer.appendChild(confirm);

  let settled = false;
  const dismiss = (): void => {
    if (settled) return;
    settled = true;
    dismissModal(overlay);
  };

  cancel.addEventListener("click", dismiss);
  confirm.addEventListener("click", () => {
    if (settled) return;
    settled = true;
    dismissModal(overlay);
    void performDelete(entries);
  });

  presentModal(overlay, dismiss);
  confirm.focus();
}

/* ───────────────────────────── 关于面板 ───────────────────────────── */

const GITHUB_PROFILE = "https://github.com/AomiRaku";
const GITHUB_REPO = "https://github.com/AomiRaku/font-fox";
const GITHUB_ISSUES = "https://github.com/AomiRaku/font-fox/issues";

function openExternal(url: string): void {
  void api.openUrl(url).catch((err) => showErrorDialog(errorText(err)));
}

/** 独立窗口：开源许可（声明 / 许可证 / 第三方组件）。 */
function openLicenseDialog(
  payload: { noticeText: string; licenseText: string; thirdPartyText: string },
  onClose?: () => void,
): void {
  const shell = buildModal({ title: t("about.licenseTitle"), wide: true });
  const { overlay, head, body, footer, close } = shell;
  footer.remove();
  body.classList.add("modal__body--tabs");

  const tabs = el("div", "modal__tabs");
  head.insertBefore(tabs, close);
  const pre = el("pre", "modal__pre");
  const panes = [payload.noticeText, payload.licenseText, payload.thirdPartyText];
  const labels = [
    t("about.tabNotice"),
    t("about.tabLicense"),
    t("about.tabThirdParty"),
  ];
  const tabButtons: HTMLButtonElement[] = [];

  const show = (index: number): void => {
    pre.textContent = panes[index] ?? "";
    tabButtons.forEach((tab, i) => {
      tab.setAttribute("aria-selected", String(i === index));
    });
  };

  labels.forEach((label, index) => {
    const tab = el("button", "tab", label) as HTMLButtonElement;
    tab.type = "button";
    tab.addEventListener("click", () => show(index));
    tabButtons.push(tab);
    tabs.appendChild(tab);
  });

  let closed = false;
  const finish = (): void => {
    if (closed) return;
    closed = true;
    dismissModal(overlay);
    onClose?.();
  };
  close?.addEventListener("click", finish);

  body.appendChild(pre);
  show(0);
  presentModal(overlay, finish);
  (close ?? tabButtons[0])?.focus();
}

function localizedUpdateNotes(raw: string): string {
  const log = raw.split(/^\s*\*\*\*\s*$/m)[0] ?? "";
  const parts = log.split(/^\s*---\s*$/m);
  const zh = (parts[0] ?? "").replace(/^\s*中文\s*[:：]\s*/, "").trim();
  const en = (parts[1] ?? "").replace(/^\s*English\s*[:：]\s*/i, "").trim();
  return languageCode().toLowerCase().startsWith("zh") ? zh || en : en || zh;
}

function updateNotesBlock(raw: string): HTMLElement {
  const wrap = el("div", "update__notes");
  wrap.textContent = localizedUpdateNotes(raw) || t("update.emptyNotes");
  return wrap;
}

function openUpdateFailure(message = t("update.failedBody")): void {
  const shell = buildModal({ title: t("update.failedTitle"), closable: false });
  const { overlay, body, footer } = shell;
  body.appendChild(el("p", "modal__lead", message));
  const ok = el("button", "btn btn--primary", t("update.ok")) as HTMLButtonElement;
  ok.type = "button";
  footer.appendChild(ok);
  const close = (): void => dismissModal(overlay);
  ok.addEventListener("click", close);
  presentModal(overlay, close);
  ok.focus();
}

function localDateStamp(): string {
  const now = new Date();
  const year = now.getFullYear();
  const month = String(now.getMonth() + 1).padStart(2, "0");
  const day = String(now.getDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

function openUpdateDialog(
  update: UpdateInfo,
  titleKey: "update.foundTitle" | "update.newTitle",
  onCancel?: () => void,
): void {
  const shell = buildModal({
    title: t(titleKey, { version: update.latestVersion }),
    closable: false,
  });
  const { overlay, body, footer } = shell;
  body.appendChild(updateNotesBlock(update.notes));

  const download = el("button", "btn btn--primary", t("update.download")) as HTMLButtonElement;
  download.type = "button";
  const close = el("button", "btn btn--soft", t("update.close")) as HTMLButtonElement;
  close.type = "button";
  footer.append(close, download);

  const dismiss = (): void => dismissModal(overlay);
  const cancel = (): void => {
    dismiss();
    onCancel?.();
  };
  download.addEventListener("click", () => {
    dismiss();
    void launchUpdateDownload(update);
  });
  close.addEventListener("click", cancel);
  presentModal(overlay, cancel);
  close.focus();
}

function openUpdateDialog1(update: UpdateInfo): void {
  openUpdateDialog(update, "update.foundTitle", () => {
    const today = localDateStamp();
    if (state.settings.updateDismissedDate === today) return;
    state.settings.updateDismissedDate = today;
    void api.saveSettings(state.settings).catch(() => undefined);
  });
}

function openUpdateDialog2(update: UpdateInfo): void {
  openUpdateDialog(update, "update.newTitle");
}

let cachedAppVersion = "";

async function currentAppVersion(): Promise<string> {
  if (cachedAppVersion) return cachedAppVersion;
  try {
    cachedAppVersion = (await api.about()).version;
  } catch {
    cachedAppVersion = "";
  }
  return cachedAppVersion;
}
interface UpdateCheckOptions {
  manual: boolean;
  isOpen: () => boolean;
  onChecking: () => void;
  onIdle: () => void;
  onAvailable: (info: UpdateInfo) => void;
  currentVersion?: string;
}

/** 共享更新检查：后台检查，手动模式下负责打开对应的结果弹窗。 */
async function runUpdateCheck(options: UpdateCheckOptions): Promise<void> {
  options.onChecking();
  try {
    const info = await api.checkUpdate(state.settings.updateSource);
    if (!options.isOpen()) return;
    if (info) {
      options.onAvailable(info);
      if (options.manual) openUpdateDialog2(info);
      return;
    }
    options.onIdle();
    if (!options.manual) return;
    const version = options.currentVersion ?? (await currentAppVersion());
    if (!options.isOpen()) return;
    openUpdateLatestDialog(version);
  } catch {
    if (!options.isOpen()) return;
    options.onIdle();
    if (options.manual) openUpdateFailure();
  }
}
function openUpdateLatestDialog(currentVersion: string): void {
  const shell = buildModal({ title: t("update.latestTitle"), closable: false });
  const { overlay, body, footer } = shell;
  body.appendChild(el("p", "modal__lead", t("update.latestBody")));

  const changelog = el("button", "link update__link update__skip", t("update.changelog")) as HTMLButtonElement;
  changelog.type = "button";
  const ok = el("button", "btn btn--primary", t("update.ok")) as HTMLButtonElement;
  ok.type = "button";
  footer.append(changelog, ok);

  let settled = false;
  const dismiss = (): void => {
    if (settled) return;
    settled = true;
    dismissModal(overlay);
  };
  changelog.addEventListener("click", () => {
    if (settled) return;
    settled = true;
    dismissModal(overlay);
    void openUpdateLog(currentVersion);
  });
  ok.addEventListener("click", dismiss);
  presentModal(overlay, dismiss);
  ok.focus();
}

async function openUpdateLog(version: string): Promise<void> {
  let notes = "";
  try {
    notes = await api.releaseNotes(state.settings.updateSource, version);
  } catch (err) {
    const missing = String(err).includes("RELEASE_NOT_FOUND");
    openUpdateFailure(t(missing ? "update.logMissingVersion" : "update.logFailed"));
    return;
  }
  const shell = buildModal({ title: t("update.logTitle", { version }), closable: false });
  const { overlay, body, footer } = shell;
  body.appendChild(updateNotesBlock(notes));
  const close = el("button", "btn btn--soft", t("update.close")) as HTMLButtonElement;
  close.type = "button";
  footer.appendChild(close);
  const dismiss = (): void => dismissModal(overlay);
  close.addEventListener("click", dismiss);
  presentModal(overlay, dismiss);
  close.focus();
}

async function launchUpdateDownload(update: UpdateInfo): Promise<void> {
  try {
    await flushPendingSaves();
    await api.startUpdateDownload(state.settings.updateSource, update.latestVersion);
  } catch (err) {
    const msg = errorText(err);
    openUpdateFailure(
      msg.includes("ELEVATOR_NOT_FOUND") ? t("update.elevatorMissing") : msg,
    );
  }
}

let startupUpdate: UpdateInfo | null = null;

function syncTitlebarUpdate(): void {
  const visible = state.settings.autoCheckUpdates && startupUpdate !== null;
  dom.titlebarUpdate.hidden = !visible;
  if (!visible || !startupUpdate) return;
  const label = t("update.foundTitle", { version: startupUpdate.latestVersion });
  dom.titlebarUpdate.textContent = label;
  dom.titlebarUpdate.title = t("update.viewHint");
  dom.titlebarUpdate.setAttribute("aria-label", label);
}

async function checkStartupUpdate(): Promise<void> {
  try {
    const update = await api.checkUpdate(state.settings.updateSource);
    if (!update) return;
    startupUpdate = update;
    syncTitlebarUpdate();
    if (!state.settings.autoCheckUpdates) return;
    if (state.settings.updateDismissedDate === localDateStamp()) return;
    if (document.querySelector(".modal") || isGuideOpen()) return;
    openUpdateDialog1(update);
  } catch {
    /* 启动检查失败不提示 */
  }
}
let openingAbout = false;

async function openAbout(): Promise<void> {
  if (openingAbout) return;
  openingAbout = true;
  let payload;
  try {
    payload = await api.about();
  } catch (err) {
    showErrorDialog(errorText(err));
    return;
  } finally {
    openingAbout = false;
  }

  cachedAppVersion = payload.version;
  const shell = buildModal({ title: t("app.name"), wide: true });
  const { overlay, panel, body, footer, head } = shell;
  panel.classList.add("modal__panel--about");
  head.remove();
  panel.removeAttribute("aria-labelledby");
  panel.setAttribute("aria-label", t("settings.tabAbout"));
  body.classList.add("about__body");

  const main = el("div", "about");
  const logo = el("img", "about__icon") as HTMLImageElement;
  logo.src = logoUrl;
  logo.alt = "";
  const wordmark = el("div", "about__wordmark");
  const wordmarkLight = el("img", "about__wordmark--light") as HTMLImageElement;
  wordmarkLight.src = wordmarkLightUrl;
  wordmarkLight.alt = "FontFox";
  const wordmarkDark = el("img", "about__wordmark--dark") as HTMLImageElement;
  wordmarkDark.src = wordmarkDarkUrl;
  wordmarkDark.alt = "FontFox";
  wordmark.append(wordmarkLight, wordmarkDark);

  const tagline = el("p", "about__tagline", t("about.tagline"));
  const version = el(
    "p",
    "about__version",
    t("about.versionLine", { version: payload.version }),
  );
  const credits = el("p", "about__credits");
  credits.appendChild(document.createTextNode(`${t("about.madeWith")} `));
  const author = el("button", "about__link link", t("about.authorName")) as HTMLButtonElement;
  author.type = "button";
  author.addEventListener("click", () => openExternal(GITHUB_PROFILE));
  credits.appendChild(author);

  const licenseLine = el(
    "p",
    "about__license-line",
    t("about.licenseLine", { license: payload.licenseName }),
  );
  const links = el("div", "about__links");
  const openSource = el("button", "about__link link", t("about.openSource")) as HTMLButtonElement;
  openSource.type = "button";
  const feedback = el("button", "about__link link", t("about.feedback")) as HTMLButtonElement;
  feedback.type = "button";
  feedback.addEventListener("click", () => openExternal(GITHUB_ISSUES));
  links.append(openSource, feedback);

  main.append(logo, wordmark, tagline, version, credits, licenseLine, links);

  body.replaceChildren(main);

  const github = el("a", "about__github link") as HTMLAnchorElement;
  github.href = GITHUB_REPO;
  github.target = "_blank";
  github.rel = "noreferrer";
  github.append(icon("github-logo"), document.createTextNode(t("about.github")));
  github.addEventListener("click", (event) => {
    event.preventDefault();
    openExternal(GITHUB_REPO);
  });
  const updateStatus = el("span", "about__update-status");
  const check = el("button", "btn btn--soft about__check", t("about.checkUpdate")) as HTMLButtonElement;
  check.type = "button";
  const close = el("button", "btn btn--soft", t("delete.close")) as HTMLButtonElement;
  close.type = "button";

  let knownUpdate: UpdateInfo | null = null;
  let updateState: "idle" | "checking" | "available" = "checking";
  let statusTimer = 0;
  const applyUpdateState = (
    state: "idle" | "checking" | "available",
    info?: UpdateInfo,
  ): void => {
    updateState = state;
    window.clearTimeout(statusTimer);
    check.disabled = state === "checking";
    check.className =
      state === "available" ? "btn btn--brand about__check" : "btn btn--soft about__check";
    if (state === "idle") {
      updateStatus.classList.remove("is-visible");
      statusTimer = window.setTimeout(() => {
        if (updateState === "idle") updateStatus.replaceChildren();
      }, 130);
      check.textContent = t("about.checkUpdate");
      return;
    }
    updateStatus.replaceChildren();
    if (state === "checking") {
      updateStatus.appendChild(el("span", "spinner"));
      check.textContent = t("about.checking");
    } else if (state === "available" && info) {
      updateStatus.textContent = t("about.newVersion", { version: info.latestVersion });
      check.textContent = t("about.updateButton");
    }
    requestAnimationFrame(() => updateStatus.classList.add("is-visible"));
  };
  let aboutClosed = false;
  const performUpdateCheck = (manual: boolean): Promise<void> =>
    runUpdateCheck({
      manual,
      isOpen: () => !aboutClosed,
      onChecking: () => applyUpdateState("checking"),
      onIdle: () => applyUpdateState("idle"),
      onAvailable: (info) => {
        knownUpdate = info;
        applyUpdateState("available", info);
      },
      currentVersion: payload.version,
    });
  check.addEventListener("click", () => {
    if (updateState === "checking") return;
    if (updateState === "available" && knownUpdate) {
      openUpdateDialog2(knownUpdate);
      return;
    }
    void performUpdateCheck(true);
  });

  footer.classList.add("about__footer");
  footer.append(github, updateStatus, check, close);

  const dismiss = (): void => {
    if (aboutClosed) return;
    aboutClosed = true;
    dismissModal(overlay);
  };
  close.addEventListener("click", dismiss);
  openSource.addEventListener("click", () => {
    dismiss();
    openLicenseDialog(payload, () => {
      void openAbout();
    });
  });

  if (state.settings.autoCheckUpdates) {
    applyUpdateState("checking");
  } else {
    applyUpdateState("idle");
  }
  presentModal(overlay, dismiss);
  close.focus();
  if (state.settings.autoCheckUpdates) {
    void performUpdateCheck(false);
  }
}
const SYSTEM_LANGUAGE = "system";

interface LanguageChoice {
  id: string;
  name: string;
  code: string;
}

function normalizeLocale(value: string): string {
  return value.trim().toLowerCase().replace(/_/g, "-");
}

async function languageChoices(): Promise<LanguageChoice[]> {
  try {
    return await api.listLanguages();
  } catch {
    return [];
  }
}

/** 把设置值解析成实际加载的语言文件 id。 */
async function resolveLanguageId(
  setting: string,
  choices?: LanguageChoice[],
): Promise<string> {
  if (setting !== SYSTEM_LANGUAGE) return setting;
  const list = choices ?? (await languageChoices());
  if (list.length === 0) return "zh-cn";

  let locale = "";
  try {
    locale = await api.systemLocale();
  } catch {
    locale = "";
  }
  if (!locale) locale = navigator.language;

  const normalized = normalizeLocale(locale);
  if (!normalized) return list[0].id;

  const exact = list.find((item) => normalizeLocale(item.code) === normalized);
  if (exact) return exact.id;

  const primary = normalized.split("-")[0];
  if (primary === "zh") {
    const simplified =
      normalized.includes("hans") ||
      normalized === "zh-sg" ||
      normalized === "zh-my" ||
      normalized === "zh-cn";
    const hkMo =
      normalized === "zh-hk" ||
      normalized === "zh-mo" ||
      normalized.endsWith("-hk") ||
      normalized.endsWith("-mo");
    const preferred = simplified
      ? ["zh-cn"]
      : hkMo
        ? ["zh-hk", "zh-tw"]
        : normalized.includes("hant")
          ? ["zh-tw", "zh-hk"]
          : ["zh-hk"];
    for (const code of preferred) {
      const match = list.find((item) => normalizeLocale(item.code) === code);
      if (match) return match.id;
    }
  } else {
    const sameLanguage = list.find(
      (item) => normalizeLocale(item.code).split("-")[0] === primary,
    );
    if (sameLanguage) return sameLanguage.id;
  }

  const english = list.find((item) => normalizeLocale(item.code) === "en-us");
  return (english ?? list.find((item) => normalizeLocale(item.code) === "zh-cn") ?? list[0]).id;
}
/* ───────────────────────────── 设置 ───────────────────────────── */

type SettingsTab = "appearance" | "behavior" | "fileAssociation" | "other";

/** 设置窗口：左侧分类侧栏 + 右侧内容区。 */
function openSettings(initialTab: SettingsTab = "appearance"): void {
  const shell = buildModal({ title: t("settings.title"), closable: false });
  const { overlay, head, body, footer, panel } = shell;
  panel.classList.add("modal__panel--settings");

  let closed = false;
  const cleanups: Array<() => void> = [];
  const dismiss = (): void => {
    if (closed) return;
    closed = true;
    for (const cleanup of cleanups) cleanup();
    cleanups.length = 0;
    dismissModal(overlay);
  };

  const tabs: Array<{ id: SettingsTab; label: string; icon: IconName }> = [
    { id: "appearance", label: t("settings.tabAppearance"), icon: "workspace" },
    { id: "behavior", label: t("settings.tabBehavior"), icon: "mouse-click" },
    { id: "fileAssociation", label: t("settings.tabFileAssociation"), icon: "document-success" },
    { id: "other", label: t("settings.tabOther"), icon: "configuration" },
  ];

  // 左侧分类栏 + 右侧主列（复用原 head / body / footer）
  const sidebar = el("aside", "settings-sidebar");
  const sidebarHead = el("div", "settings-sidebar__head");
  sidebarHead.appendChild(el("span", "modal__title", t("settings.title")));
  const nav = el("nav", "settings-nav");
  nav.setAttribute("role", "tablist");
  nav.setAttribute("aria-orientation", "vertical");

  const sidebarBottom = el("div", "settings-sidebar__bottom");
  const aboutBtn = el("button", "sidebar__item settings-nav__item") as HTMLButtonElement;
  aboutBtn.type = "button";
  aboutBtn.append(icon("about"), el("span", "sidebar__name", t("settings.tabAbout")));
  aboutBtn.addEventListener("click", () => {
    void openAbout();
  });
  sidebarBottom.appendChild(aboutBtn);
  sidebar.append(sidebarHead, nav, sidebarBottom);

  const mainCol = el("div", "settings-main");
  const headTitle = head.querySelector<HTMLElement>(".modal__title");
  mainCol.append(head, body, footer);
  panel.replaceChildren(sidebar, mainCol);

  const row = (
    labelText: string,
    control: HTMLElement,
    desc?: string,
    extra?: HTMLElement,
  ): HTMLElement => {
    const item = el("div", "settings-row");
    const info = el("div", "settings-row__info");
    info.appendChild(el("div", "settings-row__label", labelText));
    if (desc) info.appendChild(el("p", "settings-row__desc", desc));
    if (extra) info.appendChild(extra);
    item.append(info, control);
    return item;
  };

  const switchRow = (
    label: string,
    checked: boolean,
    onChange: (value: boolean) => void,
    desc?: string,
  ): HTMLElement => {
    const control = el("button", "switch") as HTMLButtonElement;
    control.type = "button";
    control.setAttribute("role", "switch");
    control.setAttribute("aria-checked", String(checked));
    control.setAttribute("aria-label", label);
    control.title = label;
    control.appendChild(el("span", "switch__knob"));
    control.addEventListener("click", () => {
      const next = control.getAttribute("aria-checked") !== "true";
      control.setAttribute("aria-checked", String(next));
      onChange(next);
    });
    return row(label, control, desc);
  };

  const section = (title: string | undefined, items: HTMLElement[]): HTMLElement => {
    const group = el("section", "settings-group");
    if (title) group.appendChild(el("h4", "settings-group__title", title));
    const card = el("div", "settings-group__card");
    card.append(...items);
    group.appendChild(card);
    return group;
  };

  // ── 界面 ──
  const appearancePane = el("div", "settings-list");
  const languageSelect = createDropdown(
    [{ value: SYSTEM_LANGUAGE, label: t("settings.systemLanguage") }],
    state.settings.language,
    (id) => {
      void changeLanguage(id);
    },
  );
  languageSelect.el.classList.add("settings-row__control", "dropdown--sm");
  const languageRow = row(t("settings.language"), languageSelect.el);
  languageRow.querySelector(".settings-row__label")?.append(
    icon("earth-filled", "settings-row__icon"),
  );

  const themeSelect = createDropdown(
    THEME_ORDER.map((mode) => ({ value: mode, label: themeLabel(mode) })),
    state.settings.theme,
    (value) => {
      selectThemeMode(value as ThemeMode);
    },
  );
  themeSelect.el.classList.add("settings-row__control", "dropdown--sm");
  const themeRow = row(t("settings.theme"), themeSelect.el);

  const viewerFollowThemeRow = switchRow(
    t("settings.viewerFollowTheme"),
    state.settings.viewerFollowTheme,
    (value) => {
      state.settings.viewerFollowTheme = value;
      try {
        localStorage.setItem(
          "fontfox.viewerThemeMode",
          value ? state.settings.theme : state.settings.viewerTheme,
        );
      } catch {
        /* localStorage 不可用时不影响设置保存 */
      }
      scheduleSave();
    },
  );

  const micaSelect = createDropdown(
    [
      { value: "off", label: t("settings.micaOff") },
      { value: "sidebar", label: t("settings.micaSidebar") },
      { value: "full", label: t("settings.micaFull") },
    ],
    state.settings.micaMode,
    (value) => {
      state.settings.micaMode = value as MicaMode;
      scheduleSave();
      void syncWindowMica().then((effective) => {
        if (!closed && state.settings.micaMode === value && effective !== value) {
          micaSelect.setValue(effective);
        }
      });
    },
  );
  micaSelect.el.classList.add("settings-row__control", "dropdown--sm");
  const micaRow = row(
    t("settings.sidebarMica"),
    micaSelect.el,
    t("settings.sidebarMicaHint"),
  );
  void api
    .micaSupported()
    .then((supported) => {
      const button = micaSelect.el.querySelector<HTMLButtonElement>("button");
      if (button) button.disabled = !supported;
      micaRow.classList.toggle("is-disabled", !supported);
      if (!supported) {
        state.settings.micaMode = "off";
        micaSelect.setValue("off");
      }
    })
    .catch(() => undefined);

  const rowStripesRow = switchRow(
    t("settings.rowStripes"),
    state.settings.rowStripes,
    (value) => {
      state.settings.rowStripes = value;
      applyRowStripes();
      scheduleSave();
    },
    t("settings.rowStripesHint"),
  );

  appearancePane.append(
    section(t("settings.groupLanguage"), [languageRow]),
    section(t("settings.groupTheme"), [themeRow, viewerFollowThemeRow, micaRow]),
    section(t("settings.groupList"), [rowStripesRow]),
  );

  // ── 操作 ──
  const behaviorPane = el("div", "settings-list");
  const rowHoverRow = switchRow(
    t("settings.rowHover"),
    state.settings.rowHover,
    (value) => {
      state.settings.rowHover = value;
      applyRowHover();
      scheduleSave();
    },
    t("settings.rowHoverHint"),
  );

  const autoDetailRow = switchRow(
    t("settings.autoDetail"),
    state.settings.autoDetail,
    (value) => {
      state.settings.autoDetail = value;
      if (!value) detailAutoOpened = false;
      scheduleSave();
      if (value) syncAutoDetail();
    },
    t("settings.autoDetailHint"),
  );

  const dblClickRow = switchRow(
    t("settings.dblClickShowDetail"),
    state.settings.dblClickShowDetail,
    (value) => {
      state.settings.dblClickShowDetail = value;
      scheduleSave();
    },
    t("settings.dblClickShowDetailHint"),
  );

  const dropActionSelect = createDropdown(
    [
      { value: "none", label: t("settings.dropActionNone") },
      { value: "install", label: t("settings.dropActionInstall") },
      { value: "view", label: t("settings.dropActionView") },
    ],
    state.settings.dropAction,
    (value) => {
      state.settings.dropAction = value as DropAction;
      syncMainDropEnabled();
      scheduleSave();
    },
  );
  dropActionSelect.el.classList.add("settings-row__control", "dropdown--sm");
  const dropActionRow = row(
    t("settings.dropAction"),
    dropActionSelect.el,
    t("settings.dropActionHint"),
  );
  behaviorPane.append(
    section(t("settings.groupDragDrop"), [dropActionRow]),
    section(t("settings.groupInteraction"), [rowHoverRow, autoDetailRow, dblClickRow]),
  );

  // ── 文件关联 ──
  const fileAssociationPane = el("div", "settings-list");
  const assocRow = el("div", "settings-row settings-row--stacked");
  assocRow.appendChild(el("div", "settings-row__label", t("settings.assocViewerTitle")));
  const assocDesc = el("p", "settings-row__desc", t("settings.assocViewerDesc"));

  const defaultAssocExts = [".ttf", ".otf", ".ttc", ".otc", ".woff", ".woff2", ".fnt", ".fon"];
  const assocFormatDescKeys: Record<string, string> = {
    ".ttf": "settings.assocFormatTtf",
    ".otf": "settings.assocFormatOtf",
    ".ttc": "settings.assocFormatTtc",
    ".otc": "settings.assocFormatOtc",
    ".woff": "settings.assocFormatWoff",
    ".woff2": "settings.assocFormatWoff2",
    ".fon": "settings.assocFormatFon",
    ".fnt": "settings.assocFormatFnt",
  };
  const assocGrid = el("div", "settings-assoc__grid");
  const assocChips = new Map<string, HTMLButtonElement>();

  const assocActions = el("div", "settings-row__actions");
  const assocSetBtn = el(
    "button",
    "btn btn--primary btn--sm",
    t("settings.assocSetDefault"),
  ) as HTMLButtonElement;
  assocSetBtn.type = "button";
  const assocClearBtn = el(
    "button",
    "btn btn--soft btn--sm",
    t("settings.assocClearAll"),
  ) as HTMLButtonElement;
  assocClearBtn.type = "button";
  assocActions.append(assocSetBtn, assocClearBtn);

  const assocOverriddenHint = el("p", "settings-hint settings-assoc__hint");
  const assocOverriddenText = el("span", "");
  const assocOpenSystemBtn = el(
    "button",
    "link settings-assoc__link",
    t("settings.assocOpenSystem"),
  ) as HTMLButtonElement;
  assocOpenSystemBtn.type = "button";
  assocOpenSystemBtn.addEventListener("click", () => {
    void api.openDefaultAppsSettings().catch((err) => {
      showErrorDialog(errorText(err));
    });
  });
  assocOverriddenHint.append(assocOverriddenText, document.createTextNode(" "), assocOpenSystemBtn);
  assocOverriddenHint.hidden = true;
  assocRow.append(assocDesc, assocGrid, assocActions, assocOverriddenHint);

  const disableThumbnailsSwitch = el("button", "switch") as HTMLButtonElement;
  disableThumbnailsSwitch.type = "button";
  disableThumbnailsSwitch.setAttribute("role", "switch");
  disableThumbnailsSwitch.setAttribute("aria-checked", String(state.settings.disableFontThumbnails));
  disableThumbnailsSwitch.setAttribute("aria-label", t("settings.disableFontThumbnails"));
  disableThumbnailsSwitch.title = t("settings.disableFontThumbnails");
  disableThumbnailsSwitch.appendChild(el("span", "switch__knob"));
  disableThumbnailsSwitch.addEventListener("click", () => {
    if (disableThumbnailsSwitch.disabled) return;
    const prev = state.settings.disableFontThumbnails;
    const next = !prev;
    state.settings.disableFontThumbnails = next;
    disableThumbnailsSwitch.setAttribute("aria-checked", String(next));
    disableThumbnailsSwitch.disabled = true;
    void api
      .setFontThumbnailsDisabled(next)
      .then(() => {
        disableThumbnailsSwitch.disabled = false;
      })
      .catch((err) => {
        disableThumbnailsSwitch.disabled = false;
        state.settings.disableFontThumbnails = prev;
        disableThumbnailsSwitch.setAttribute("aria-checked", String(prev));
        showErrorDialog(errorText(err));
      });
  });
  const disableThumbnailsRow = row(
    t("settings.disableFontThumbnails"),
    disableThumbnailsSwitch,
    t("settings.disableFontThumbnailsHint"),
  );

  fileAssociationPane.append(
    section(undefined, [assocRow]),
    section(undefined, [disableThumbnailsRow]),
  );

  let assocBusy = false;
  let assocAllLinked = false;
  let assocHasAny = false;
  const syncAssocButtons = (): void => {
    assocSetBtn.textContent = t(
      assocAllLinked ? "settings.assocAlreadyDefault" : "settings.assocSetDefault",
    );
    assocSetBtn.disabled = assocBusy || assocAllLinked;
    assocClearBtn.disabled = assocBusy || !assocHasAny;
    for (const chip of assocChips.values()) {
      chip.disabled = assocBusy;
    }
  };
  const setAssocBusy = (busy: boolean): void => {
    assocBusy = busy;
    syncAssocButtons();
  };

  const showAssocOverriddenDialog = (formats: string[]): void => {
    const infoShell = buildModal({ title: t("settings.tabFileAssociation"), closable: false });
    const { overlay: infoOverlay, body: infoBody, footer: infoFooter } = infoShell;
    const message =
      formats.length === 1
        ? t("settings.assocOverriddenSingle", { ext: formats[0] })
        : t("settings.assocOverriddenHint", { formats: formats.join(" ") });
    infoBody.appendChild(el("p", "modal__lead", message));
    const closeInfo = (): void => dismissModal(infoOverlay);
    const openBtn = el(
      "button",
      "btn btn--primary",
      t("settings.assocOpenSystemButton"),
    ) as HTMLButtonElement;
    openBtn.type = "button";
    openBtn.addEventListener("click", () => {
      closeInfo();
      void api.openDefaultAppsSettings().catch((err) => {
        showErrorDialog(errorText(err));
      });
    });
    infoFooter.appendChild(openBtn);
    presentModal(infoOverlay, closeInfo);
    openBtn.focus();
  };

  const confirmClearAssociation = (message: string, onConfirm: () => void): void => {
    const confirmShell = buildModal({ title: t("settings.assocClear"), closable: false });
    const { overlay: confirmOverlay, body: confirmBody, footer: confirmFooter } = confirmShell;
    confirmBody.appendChild(el("p", "modal__lead", message));
    const cancelBtn = el("button", "btn btn--soft", t("settings.assocKeep")) as HTMLButtonElement;
    cancelBtn.type = "button";
    const clearBtn = el(
      "button",
      "btn btn--ghost-danger",
      t("settings.assocClear"),
    ) as HTMLButtonElement;
    clearBtn.type = "button";
    const closeConfirm = (): void => dismissModal(confirmOverlay);
    cancelBtn.addEventListener("click", closeConfirm);
    clearBtn.addEventListener("click", () => {
      closeConfirm();
      onConfirm();
    });
    confirmFooter.append(cancelBtn, clearBtn);
    presentModal(confirmOverlay, closeConfirm);
    cancelBtn.focus();
  };

  let assocSeq = 0;

  const handleAssocChipClick = (ext: string, chip: HTMLButtonElement): void => {
    if (assocBusy) return;
    if (chip.classList.contains("is-associated")) {
      confirmClearAssociation(t("settings.assocClearSingleConfirm", { ext }), () => {
        if (closed || assocBusy) return;
        const seq = ++assocSeq;
        setAssocBusy(true);
        void api
          .clearViewerAssociation(ext)
          .then((status) => {
            setAssocBusy(false);
            if (!closed && seq === assocSeq) applyAssocStatus(status);
          })
          .catch((err) => {
            setAssocBusy(false);
            showErrorDialog(errorText(err));
          });
      });
      return;
    }

    const seq = ++assocSeq;
    setAssocBusy(true);
    void api
      .setViewerAssociation(ext, t("viewer.title"))
      .then((status) => {
        setAssocBusy(false);
        if (closed || seq !== assocSeq) return;
        applyAssocStatus(status);
        if (status.overriddenExts.some((item) => item.toLowerCase() === ext)) {
          showAssocOverriddenDialog([ext]);
        }
      })
      .catch((err) => {
        setAssocBusy(false);
        const msg = errorText(err);
        showErrorDialog(
          msg.includes("VIEWER_NOT_FOUND") ? t("viewer.moduleMissing") : msg,
        );
      });
  };

  const ensureAssocChips = (exts: string[]): void => {
    const normalized = exts.map((ext) => ext.toLowerCase());
    if (
      assocChips.size === normalized.length &&
      normalized.every((ext) => assocChips.has(ext))
    ) {
      return;
    }
    assocChips.clear();
    assocGrid.replaceChildren();
    for (const ext of normalized) {
      const chip = el("button", "settings-assoc__chip") as HTMLButtonElement;
      chip.type = "button";
      const badge = el("span", "settings-assoc__badge");
      badge.append(
        icon("checkbox-check", "settings-assoc__icon-check"),
        icon("checkbox-cross", "settings-assoc__icon-cross"),
      );
      const extSpan = el("span", "settings-assoc__ext", ext);
      const descKey = assocFormatDescKeys[ext];
      const descSpan = el("span", "settings-assoc__desc", descKey ? t(descKey) : "");
      chip.append(badge, extSpan, descSpan);
      chip.title = t("settings.assocClickLink");
      chip.disabled = assocBusy;
      chip.addEventListener("click", () => handleAssocChipClick(ext, chip));
      assocChips.set(ext, chip);
      assocGrid.appendChild(chip);
    }
    scheduleMarqueeSync();
  };
  ensureAssocChips(defaultAssocExts);

  const applyAssocStatus = (status: FileAssociationStatus): void => {
    const exts = status.extensions.length > 0 ? status.extensions : defaultAssocExts;
    ensureAssocChips(exts);
    const linked = new Set(status.associatedExts.map((ext) => ext.toLowerCase()));
    for (const [ext, chip] of assocChips) {
      const isLinked = linked.has(ext);
      chip.classList.toggle("is-associated", isLinked);
      chip.setAttribute("aria-pressed", String(isLinked));
      chip.title = t(isLinked ? "settings.assocClickUnlink" : "settings.assocClickLink");
    }
    assocAllLinked = status.associated;
    assocHasAny = status.hasAny || status.associatedExts.length > 0;
    syncAssocButtons();
    if (status.overriddenExts.length > 0) {
      assocOverriddenText.textContent = t("settings.assocOverriddenHint", {
        formats: status.overriddenExts.join(" "),
      });
      assocOverriddenHint.hidden = false;
    } else {
      assocOverriddenHint.hidden = true;
    }
  };
  const refreshAssocStatus = (): void => {
    if (closed || assocBusy) return;
    const seq = ++assocSeq;
    void api
      .viewerAssociationStatus()
      .then((status) => {
        if (!closed && !assocBusy && seq === assocSeq) applyAssocStatus(status);
      })
      .catch(() => undefined);
  };
  const onAssocWindowFocus = (): void => {
    if (closed || activeTab !== "fileAssociation") return;
    refreshAssocStatus();
  };
  window.addEventListener("focus", onAssocWindowFocus);
  cleanups.push(() => window.removeEventListener("focus", onAssocWindowFocus));

  if (initialTab !== "fileAssociation") refreshAssocStatus();

  assocSetBtn.addEventListener("click", () => {
    if (assocBusy) return;
    const seq = ++assocSeq;
    setAssocBusy(true);
    void api
      .setViewerAssociations(t("viewer.title"))
      .then((status) => {
        setAssocBusy(false);
        if (closed || seq !== assocSeq) return;
        applyAssocStatus(status);
        if (status.overriddenExts.length > 0) {
          showAssocOverriddenDialog(status.overriddenExts);
        }
      })
      .catch((err) => {
        setAssocBusy(false);
        const msg = errorText(err);
        showErrorDialog(
          msg.includes("VIEWER_NOT_FOUND") ? t("viewer.moduleMissing") : msg,
        );
      });
  });

  assocClearBtn.addEventListener("click", () => {
    if (assocBusy) return;
    confirmClearAssociation(t("settings.assocClearAllConfirm"), () => {
      if (closed || assocBusy) return;
      const seq = ++assocSeq;
      setAssocBusy(true);
      void api
        .clearViewerAssociations()
        .then((status) => {
          setAssocBusy(false);
          if (!closed && seq === assocSeq) applyAssocStatus(status);
        })
        .catch((err) => {
          setAssocBusy(false);
          showErrorDialog(errorText(err));
        });
    });
  });

  // ── 其他设置 ──
  const otherPane = el("div", "settings-list");
  const showRasterRow = switchRow(
    t("settings.showRasterFonts"),
    state.settings.showRasterFonts,
    (value) => {
      state.settings.showRasterFonts = value;
      if (!value) {
        state.filters.styles.delete("raster");
        const allowedLangs = new Set(availableLanguages());
        for (const lang of Array.from(state.filters.languages)) {
          if (!allowedLangs.has(lang)) state.filters.languages.delete(lang);
        }
      }
      scheduleSave();
      applyFilter();
      pruneSelectionToFiltered();
      updateStats();
      renderSidebar();
      updateFilterButton();
      syncAutoDetail();
      renderAll();
    },
    t("settings.showRasterFontsHint"),
  );
  const autoCheckRow = switchRow(
    t("settings.autoCheckUpdates"),
    state.settings.autoCheckUpdates,
    (value) => {
      state.settings.autoCheckUpdates = value;
      syncTitlebarUpdate();
      scheduleSave();
    },
    t("settings.autoCheckHint"),
  );

  const checkButton = el("button", "btn btn--soft btn--sm", t("settings.checkUpdate")) as HTMLButtonElement;
  checkButton.type = "button";
  const checkStatus = el("span", "settings-update__status");
  const checkControl = el("div", "settings-update");
  checkControl.append(checkStatus, checkButton);
  let knownUpdate: UpdateInfo | null = null;
  let checkState: "idle" | "checking" | "available" = "idle";
  const setCheckState = (
    next: "idle" | "checking" | "available",
    info?: UpdateInfo,
  ): void => {
    checkState = next;
    checkButton.disabled = next === "checking";
    checkButton.className = next === "available" ? "btn btn--brand btn--sm" : "btn btn--soft btn--sm";
    checkButton.textContent = next === "checking"
      ? t("about.checking")
      : next === "available"
        ? t("about.updateButton")
        : t("settings.checkUpdate");
    checkStatus.replaceChildren();
    if (next === "checking") {
      checkStatus.appendChild(el("span", "spinner"));
    } else if (next === "available" && info) {
      checkStatus.textContent = t("about.newVersion", { version: info.latestVersion });
    }
  };
  checkButton.addEventListener("click", () => {
    if (checkState === "checking") return;
    if (checkState === "available" && knownUpdate) {
      openUpdateDialog2(knownUpdate);
      return;
    }
    void runUpdateCheck({
      manual: true,
      isOpen: () => !closed,
      onChecking: () => setCheckState("checking"),
      onIdle: () => setCheckState("idle"),
      onAvailable: (info) => {
        knownUpdate = info;
        setCheckState("available", info);
      },
    });
  });
  const updateSourceSelect = createDropdown(
    [
      { value: "github", label: t("settings.updateSourceGithub") },
      { value: "mirror1", label: t("settings.updateSourceMirror1") },
      { value: "mirror2", label: t("settings.updateSourceMirror2") },
      { value: "mirror3", label: t("settings.updateSourceMirror3") },
    ],
    state.settings.updateSource,
    (value) => {
      state.settings.updateSource = value as UpdateSource;
      scheduleSave();
    },
  );
  updateSourceSelect.el.classList.add("settings-row__control", "dropdown--sm");
  const updateSourceRow = row(
    t("settings.updateSource"),
    updateSourceSelect.el,
    t("settings.updateSourceHint"),
  );
  updateSourceRow.hidden = updateSourceVisible !== true;

  let updateSourceSeq = 0;
  const refreshUpdateSourceVisibility = (): void => {
    if (closed) return;
    const seq = ++updateSourceSeq;
    void syncUpdateSourceAvailability().then((available) => {
      if (closed || seq !== updateSourceSeq) return;
      updateSourceRow.hidden = !available;
      updateSourceSelect.setValue(state.settings.updateSource);
      if (activeTab === "other") {
        requestAnimationFrame(() => refreshOverlayScrollbar(body));
      }
    });
  };
  const onOtherWindowFocus = (): void => {
    if (closed || activeTab !== "other") return;
    refreshUpdateSourceVisibility();
  };
  window.addEventListener("focus", onOtherWindowFocus);
  cleanups.push(() => window.removeEventListener("focus", onOtherWindowFocus));

  const checkUpdateRow = row(t("settings.checkUpdate"), checkControl);
  const resetGuideButton = el(
    "button",
    "btn btn--solid",
    t("settings.reset"),
  ) as HTMLButtonElement;
  resetGuideButton.type = "button";
  resetGuideButton.addEventListener("click", () => openResetGuideDialog(dismiss));
  const resetGuideRow = row(t("settings.resetGuide"), resetGuideButton);

  const resetButton = el(
    "button",
    "btn btn--solid btn--danger",
    t("settings.reset"),
  ) as HTMLButtonElement;
  resetButton.type = "button";
  resetButton.addEventListener("click", () => openResetDialog(dismiss));
  const resetRow = row(t("settings.resetFontFox"), resetButton);

  otherPane.append(
    section(t("settings.groupList"), [showRasterRow]),
    section(t("settings.groupUpdate"), [autoCheckRow, updateSourceRow, checkUpdateRow]),
    section(t("settings.groupReset"), [resetGuideRow, resetRow]),
  );
  if (initialTab !== "other") refreshUpdateSourceVisibility();

  void api
    .listLanguages()
    .then((languages) => {
      const current = state.settings.language;
      const options = [
        { value: SYSTEM_LANGUAGE, label: t("settings.systemLanguage") },
        ...languages.map((item) => ({ value: item.id, label: item.name })),
      ];
      if (current !== SYSTEM_LANGUAGE && !languages.some((item) => item.id === current)) {
        options.push({ value: current, label: current });
      }
      languageSelect.setOptions(options);
      languageSelect.setValue(current);
    })
    .catch(() => undefined);

  let activeTab: SettingsTab = initialTab;

  async function changeLanguage(id: string): Promise<void> {
    if (id === state.settings.language) return;
    const seq = ++languageChangeSeq;
    try {
      const target = await resolveLanguageId(id);
      if (seq !== languageChangeSeq) return;
      const pack = await api.loadLanguage(target);
      if (seq !== languageChangeSeq) return;
      setLanguagePack(pack);
      state.settings.language = id;
      scheduleSave();
      applyStaticTranslations();
      document.documentElement.lang = languageCode() || "zh-CN";
      document.title = t("app.name");
      applyDetailOpen(state.settings.detailOpen);
      syncTitlebarUpdate();
      void syncMaximizeLabel();
      renderSidebar();
      syncToolbar();
      updateFilterButton();
      syncGroupButton();
      renderAll();
      // 用新语言重建设置窗口并保持当前分类（仅在设置仍处于打开状态时）
      if (!closed) {
        dismiss();
        openSettings(activeTab);
      }
    } catch (err) {
      if (seq !== languageChangeSeq) return;
      showErrorDialog(errorText(err));
      languageSelect.setValue(state.settings.language);
    }
  }

  // 高级选项：字体禁用方式，重启后生效
  const advanced = el("div", "settings-advanced");
  const advancedToggle = el("button", "settings-advanced__toggle") as HTMLButtonElement;
  advancedToggle.type = "button";
  advancedToggle.setAttribute("aria-expanded", "false");
  advancedToggle.append(
    el("span", "", t("settings.advanced")),
    icon("chevron-down", "settings-advanced__chev"),
  );

  const advancedBody = el("div", "settings-advanced__body");
  const advancedInner = el("div", "settings-advanced__inner");
  const advancedCard = el("div", "settings-group__card");

  const modes: Array<[DisableMode, string]> = [
    ["dynamic", t("settings.modeDynamic")],
    ["windows", t("settings.modeWindows")],
  ];
  const pendingMode = state.settings.disableModeNext;
  const initialMode =
    pendingMode && pendingMode !== state.settings.disableMode
      ? pendingMode
      : state.settings.disableMode;

  const hint = el("p", "settings-hint", t("settings.restartHint"));
  hint.hidden = initialMode === state.settings.disableMode;

  const select = createDropdown(
    modes.map(([value, label]) => ({ value, label })),
    initialMode,
    (value) => {
      const next = value as DisableMode;
      const pending = next !== state.settings.disableMode;
      state.settings.disableModeNext = pending ? next : "";
      hint.hidden = !pending;
      scheduleSave();
    },
  );
  select.el.classList.add("settings-row__control", "dropdown--sm");

  const disableRow = row(t("settings.disableMode"), select.el, t("settings.disableHint"), hint);
  advancedCard.appendChild(disableRow);

  const devSwitch = el("button", "switch") as HTMLButtonElement;
  devSwitch.type = "button";
  devSwitch.setAttribute("role", "switch");
  devSwitch.setAttribute("aria-checked", String(state.settings.devTools));
  devSwitch.setAttribute("aria-label", t("settings.devtools"));
  devSwitch.title = t("settings.devtools");
  devSwitch.appendChild(el("span", "switch__knob"));
  devSwitch.addEventListener("click", () => {
    state.settings.devTools = !state.settings.devTools;
    devSwitch.setAttribute("aria-checked", String(state.settings.devTools));
    scheduleSave();
  });
  advancedCard.appendChild(
    row(t("settings.devtools"), devSwitch, t("settings.devtoolsHint")),
  );

  advancedInner.appendChild(advancedCard);
  advancedBody.appendChild(advancedInner);
  advanced.append(advancedToggle, advancedBody);
  advancedToggle.addEventListener("click", () => {
    const open = !advanced.classList.contains("is-open");
    advanced.classList.toggle("is-open", open);
    advancedToggle.setAttribute("aria-expanded", String(open));
    window.setTimeout(() => refreshOverlayScrollbar(body), 190);
  });
  otherPane.appendChild(advanced);

  const panes: Record<SettingsTab, HTMLElement> = {
    appearance: appearancePane,
    behavior: behaviorPane,
    fileAssociation: fileAssociationPane,
    other: otherPane,
  };
  body.append(appearancePane, behaviorPane, fileAssociationPane, otherPane);

  const tabButtons = new Map<SettingsTab, HTMLButtonElement>();
  const selectTab = (tabId: SettingsTab): void => {
    activeTab = tabId;
    const activeDef = tabs.find((item) => item.id === tabId);
    if (headTitle && activeDef) headTitle.textContent = activeDef.label;
    for (const [id, button] of tabButtons) {
      const selected = id === tabId;
      button.classList.toggle("is-active", selected);
      button.setAttribute("aria-selected", String(selected));
    }
    for (const [id, pane] of Object.entries(panes) as Array<[SettingsTab, HTMLElement]>) {
      pane.hidden = id !== tabId;
    }
    if (tabId === "fileAssociation") {
      refreshAssocStatus();
      requestAnimationFrame(() => scheduleMarqueeSync());
    } else if (tabId === "other") {
      refreshUpdateSourceVisibility();
    }
    body.scrollTop = 0;
    requestAnimationFrame(() => refreshOverlayScrollbar(body));
  };

  for (const item of tabs) {
    const btn = el("button", "sidebar__item settings-nav__item") as HTMLButtonElement;
    btn.type = "button";
    btn.setAttribute("role", "tab");
    btn.append(icon(item.icon), el("span", "sidebar__name", item.label));
    btn.addEventListener("click", () => selectTab(item.id));
    tabButtons.set(item.id, btn);
    nav.appendChild(btn);
  }

  selectTab(initialTab);

  const close = el("button", "btn btn--soft", t("settings.close")) as HTMLButtonElement;
  close.type = "button";
  close.addEventListener("click", dismiss);
  footer.appendChild(close);

  presentModal(overlay, dismiss);
  close.focus();
}
/* ───────────────────────────── 首次使用指引 ───────────────────────────── */

function saveOnboardingDone(done: boolean): void {
  state.settings.onboardingDone = done;
  if (suppressPersistence) return;
  window.clearTimeout(saveTimer);
  saveTimer = 0;
  saveDirty = false;
  void api.saveSettings(state.settings).catch(() => undefined);
}

/** 选取第 5 / 6 步共用的示例字体行：优先视口内带启用开关的单个字体行，保证两步落在同一行。 */
function findGuideSampleRow(): HTMLElement | null {
  const vp = dom.viewport.getBoundingClientRect();
  if (vp.width <= 0 || vp.height <= 0) return null;

  const pick = (selector: string, requireSwitch: boolean): HTMLElement | null => {
    const nodes = Array.from(dom.rows.querySelectorAll<HTMLElement>(selector));
    let partial: HTMLElement | null = null;
    for (const node of nodes) {
      if (requireSwitch && !node.querySelector(".switch")) continue;
      const r = node.getBoundingClientRect();
      if (r.width <= 0 || r.height <= 0) continue;
      if (r.top >= vp.top + 2 && r.bottom <= vp.bottom - 2) return node;
      if (!partial && r.bottom > vp.top + 16 && r.top < vp.bottom - 16) {
        partial = node;
      }
    }
    return partial;
  };

  return (
    pick(".row[data-id]", true) ??
    pick(".row.row--family-head", true) ??
    pick(".row[data-id]", false) ??
    pick(".row.row--family-head", false)
  );
}

function findGuideFontRowRect(): GuideRect | null {
  const vp = dom.viewport.getBoundingClientRect();
  if (vp.width <= 0 || vp.height <= 0) return null;

  const target = findGuideSampleRow();
  if (!target) {
    return {
      x: vp.left + 16,
      y: vp.top + 16,
      w: Math.min(480, Math.max(160, vp.width - 32)),
      h: 76,
    };
  }

  const r = target.getBoundingClientRect();
  if (target.classList.contains("card")) {
    const left = Math.max(vp.left + 4, r.left - 4);
    const top = Math.max(vp.top + 4, r.top - 4);
    const right = Math.min(vp.right - 4, r.right + 4);
    const bottom = Math.min(vp.bottom - 4, r.bottom + 4);
    return {
      x: left,
      y: top,
      w: Math.max(40, right - left),
      h: Math.max(40, bottom - top),
    };
  }

  const top = Math.max(vp.top + 2, r.top);
  const bottom = Math.min(vp.bottom - 2, r.bottom);
  return {
    x: vp.left + 6,
    y: top,
    w: Math.max(120, vp.width - 12),
    h: Math.max(28, bottom - top),
  };
}

function findGuideSwitchRect(): GuideRect | null {
  const vp = dom.viewport.getBoundingClientRect();
  if (vp.width <= 0 || vp.height <= 0) return null;

  const sampleRow = findGuideSampleRow();
  const sw = sampleRow?.querySelector<HTMLElement>(".switch") ?? null;
  if (sw) {
    const r = sw.getBoundingClientRect();
    if (r.width > 0 && r.height > 0) {
      return {
        x: r.left - 8,
        y: r.top - 6,
        w: r.width + 16,
        h: r.height + 12,
      };
    }
  }

  const fallbackCell =
    sampleRow?.querySelector<HTMLElement>(".cell--switch, .card__switch") ?? null;
  if (fallbackCell) {
    const r = fallbackCell.getBoundingClientRect();
    if (r.width > 0 && r.height > 0) {
      const top = Math.max(vp.top + 2, r.top);
      const bottom = Math.min(vp.bottom - 2, r.bottom);
      return {
        x: r.left,
        y: top,
        w: Math.max(36, r.width),
        h: Math.max(28, bottom - top),
      };
    }
  }

  const head = document.querySelector<HTMLElement>(
    `.list-head[data-mode="${state.settings.viewMode}"] .col--switch`,
  );
  return unionElementRects([head], 6, 4);
}

/** 选取第 7 步展示多选与全选的可见行（最多 3 项，位于选中标记列框选范围内）。 */
function findGuideSelectDemoRows(): HTMLElement[] {
  const head = document.querySelector<HTMLElement>(
    `.list-head[data-mode="${state.settings.viewMode}"]`,
  );
  const vp = dom.viewport.getBoundingClientRect();
  if (!head || vp.width <= 0 || vp.height <= 0) return [];

  const hr = head.getBoundingClientRect();
  const isGrid = state.settings.viewMode === "grid";
  const candidates = Array.from(
    dom.rows.querySelectorAll<HTMLElement>(".row[data-id], .row.row--family-head:not(.row--expanded)"),
  )
    .map((node) => ({ node, rect: node.getBoundingClientRect() }))
    .filter(({ rect }) => {
      if (rect.width <= 0 || rect.height <= 0) return false;
      if (isGrid && rect.left > hr.left + 32) return false;
      return rect.top >= hr.bottom - 4 && rect.top < vp.bottom - 16;
    })
    .sort((a, b) => a.rect.top - b.rect.top);

  const picked: HTMLElement[] = [];
  for (const { node, rect } of candidates) {
    if (picked.length >= 3) break;
    // 优先保证整行（宫格模式下保证左上角选中角标）落在视口内
    const minVisibleBottom = isGrid ? rect.top + 28 : rect.bottom;
    if (minVisibleBottom <= vp.bottom - 4 || picked.length === 0) {
      picked.push(node);
    }
  }
  return picked;
}

function findGuideSelectColumnRect(demoRows?: HTMLElement[]): GuideRect | null {
  const head = document.querySelector<HTMLElement>(
    `.list-head[data-mode="${state.settings.viewMode}"]`,
  );
  const headBtn = head?.querySelector<HTMLElement>(".list-head__select-all");
  const vp = dom.viewport.getBoundingClientRect();
  if (!head || !headBtn || vp.width <= 0 || vp.height <= 0) return null;

  const hr = head.getBoundingClientRect();
  const isGrid = state.settings.viewMode === "grid";
  const y = hr.top + 2;
  const rows = (demoRows && demoRows.length > 0 ? demoRows : findGuideSelectDemoRows()).filter(
    (node) => node.isConnected,
  );

  let bottom = Math.min(vp.bottom - 12, hr.bottom + 180);
  if (rows.length > 0) {
    const lastRect = rows[rows.length - 1].getBoundingClientRect();
    if (lastRect.height > 0) {
      const targetBottom = isGrid ? lastRect.top + 28 : lastRect.bottom;
      bottom = Math.min(vp.bottom - 4, Math.max(hr.bottom + 6, targetBottom));
    }
  }

  const width = isGrid ? 34 : 24;
  return {
    x: hr.left + 4,
    y,
    w: width,
    h: Math.max(28, bottom - y),
  };
}

function launchOnboardingGuide(): void {
  if (isGuideOpen() || modalStack.length > 0) return;
  closeContextMenu(undefined, true);
  if (isFilterMenuOpen()) closeFilterMenu();
  closeGroupMenu();
  closePreviewPopover(true);
  closeAxesPanel();
  closeDropdown();
  hideFileDropOverlay();

  let savedSelection: { ids: Set<string>; anchor: string | null } | null = null;
  let selectDemoRows: HTMLElement[] = [];
  const enterSelectDemo = (): void => {
    if (!savedSelection) {
      savedSelection = {
        ids: new Set(state.selectedIds),
        anchor: state.anchorId,
      };
    }
    selectDemoRows = findGuideSelectDemoRows();
    const demoIds = new Set<string>();
    for (const node of selectDemoRows) {
      const id = node.dataset.id;
      if (id) {
        demoIds.add(id);
      } else if (node.dataset.familyKey) {
        for (const member of familyMembersOfKey(node.dataset.familyKey)) {
          demoIds.add(member.id);
        }
      }
    }
    state.selectedIds = demoIds;
    state.anchorId = null;
    syncRowSelection();
    renderDetailPane();
  };
  const leaveSelectDemo = (): void => {
    selectDemoRows = [];
    if (!savedSelection) return;
    state.selectedIds = savedSelection.ids;
    state.anchorId = savedSelection.anchor;
    savedSelection = null;
    syncRowSelection();
    renderDetailPane();
  };

  let guideMoreMenuEl: HTMLElement | null = null;
  const openInertMoreMenu = (): void => {
    const anchor = dom.more.getBoundingClientRect();
    dom.more.classList.add("is-open");
    guideMoreMenuEl = openContextMenu(
      buildMoreMenuItems(),
      Math.max(8, Math.round(anchor.left)),
      Math.round(anchor.top - 6),
      {
        above: true,
        anchor: dom.more,
        menuClass: "ctx--more",
        inert: true,
        highlightIndex: 0,
        onClose: () => {
          dom.more.classList.remove("is-open");
          guideMoreMenuEl = null;
        },
      },
    );
  };
  const repositionInertMoreMenu = (): void => {
    if (!guideMoreMenuEl) return;
    const anchor = dom.more.getBoundingClientRect();
    repositionContextMenu(Math.max(8, Math.round(anchor.left)), Math.round(anchor.top - 6), {
      above: true,
    });
  };

  const viewCluster = byId<HTMLElement>("view-cluster");
  const steps: GuideStep[] = [
    {
      id: "view",
      icon: "tiles",
      title: t("guide.stepViewTitle"),
      body: t("guide.stepViewBody"),
      placement: "bottom-start",
      getRect: () => unionElementRects([viewCluster], 4, 4),
    },
    {
      id: "groupFilter",
      icon: "filter-filled",
      title: t("guide.stepFilterTitle"),
      body: t("guide.stepFilterBody"),
      placement: "bottom-start",
      getRect: () => unionElementRects([dom.groupButton, dom.filter], 4, 4),
    },
    {
      id: "preview",
      icon: "control-textbox",
      title: t("guide.stepPreviewTitle"),
      body: t("guide.stepPreviewBody"),
      placement: "bottom-start",
      getRect: () => unionElementRects([dom.previewBtn], 4, 4),
    },
    {
      id: "detail",
      icon: "navigation-right",
      title: t("guide.stepDetailTitle"),
      body: t("guide.stepDetailBody"),
      placement: "bottom-end",
      getRect: () => unionElementRects([dom.detailToggle], 4, 4),
    },
    {
      id: "dblClick",
      icon: "open-external",
      title: t("guide.stepDblClickTitle"),
      body: t("guide.stepDblClickBody"),
      tip: { icon: "mouse-click", text: t("guide.stepDblClickTip") },
      placement: "bottom",
      getRect: findGuideFontRowRect,
    },
    {
      id: "toggle",
      icon: "eye-filled",
      title: t("guide.stepToggleTitle"),
      body: t("guide.stepToggleBody"),
      tip: { icon: "lock", text: t("guide.stepToggleTip") },
      placement: "left",
      getRect: findGuideSwitchRect,
    },
    {
      id: "select",
      icon: "checkboxes",
      title: t("guide.stepSelectTitle"),
      body: t("guide.stepSelectBody"),
      tip: { icon: "more-menu", text: t("guide.stepSelectTip") },
      placement: "right-start",
      onEnter: enterSelectDemo,
      onLeave: leaveSelectDemo,
      getRect: () => findGuideSelectColumnRect(selectDemoRows),
    },
    {
      id: "install",
      icon: "import",
      title: t("guide.stepInstallTitle"),
      body: t("guide.stepInstallBody"),
      tip: { icon: "import", text: t("guide.stepInstallTip") },
      placement: "right-end",
      onEnter: openInertMoreMenu,
      onLayout: repositionInertMoreMenu,
      onLeave: () => closeContextMenu(undefined, true),
      getRect: () => unionElementRects([dom.more, guideMoreMenuEl], 4, 4),
    },
  ];

  openGuide({
    steps,
    onToggleMaximize: () => void appWindow.toggleMaximize(),
    onFinish: () => {
      saveOnboardingDone(true);
      syncMainDropEnabled();
    },
  });
  syncMainDropEnabled();
}

function openResetGuideDialog(onConfirmStart?: () => void): void {
  const shell = buildModal({ title: t("settings.resetGuide"), closable: false });
  const { overlay, body, footer } = shell;
  body.appendChild(el("p", "modal__lead", t("settings.resetGuideConfirm")));

  const cancel = el("button", "btn btn--soft", t("delete.cancel")) as HTMLButtonElement;
  cancel.type = "button";
  const confirm = el("button", "btn btn--primary", t("settings.reset")) as HTMLButtonElement;
  confirm.type = "button";
  footer.append(cancel, confirm);

  const dismiss = (): void => dismissModal(overlay);
  cancel.addEventListener("click", dismiss);
  confirm.addEventListener("click", () => {
    dismiss();
    onConfirmStart?.();
    saveOnboardingDone(false);
    void api.resetViewerLaunchCount().catch(() => undefined);
    window.setTimeout(() => {
      if (modalStack.length === 0) launchOnboardingGuide();
    }, 160);
  });

  presentModal(overlay, dismiss);
  cancel.focus();
}

/* ───────────────────────────── 重置 FontFox ───────────────────────────── */

let languageChangeSeq = 0;
let resetting = false;

function openResetDialog(onConfirmStart?: () => void): void {
  if (resetting) return;
  const shell = buildModal({ title: t("settings.resetFontFox"), closable: false });
  const { overlay, body, footer } = shell;
  body.appendChild(el("p", "modal__lead", t("settings.resetConfirm")));

  const hint = el("span", "modal__footer-note");
  hint.append(
    icon("about", "modal__footer-info"),
    document.createTextNode(t("settings.resetHint")),
  );
  const cancel = el("button", "btn btn--soft", t("delete.cancel")) as HTMLButtonElement;
  cancel.type = "button";
  const reset = el("button", "btn btn--ghost-danger", t("settings.reset")) as HTMLButtonElement;
  reset.type = "button";
  footer.append(hint, cancel, reset);

  const dismiss = (): void => dismissModal(overlay);
  cancel.addEventListener("click", dismiss);
  reset.addEventListener("click", () => {
    dismiss();
    onConfirmStart?.();
    void runReset();
  });

  presentModal(overlay, dismiss);
  cancel.focus();
}

async function runReset(): Promise<void> {
  if (resetting) return;
  resetting = true;
  try {
    const report = await api.reconcileDisabledForReset();
    if (report.extra.length > 0) {
      const ok = await askResetExtra(report.extra);
      if (!ok) return;
    }
    if (report.missing.length > 0) {
      const ok = await askResetMissing(report.missing);
      if (!ok) return;
    }

    await enableAllForReset();

    // 先停掉所有延迟保存，再删配置目录，避免删完又被写回
    suppressPersistence = true;
    window.clearTimeout(saveTimer);
    window.clearTimeout(libraryTimer);
    saveTimer = 0;
    libraryTimer = 0;
    saveDirty = false;
    libraryDirty = false;
    await api.resetUserData();
    await showResetDone();
  } catch (err) {
    suppressPersistence = false;
    showErrorDialog(errorText(err));
  } finally {
    resetting = false;
  }
}

/** 重置对账：多出来的隔离文件。取消关闭即中止重置。 */
function askResetExtra(
  extra: Array<{ path: string; fileName: string; family: string; style: string }>,
): Promise<boolean> {
  return new Promise((resolve) => {
    const shell = buildModal({ title: t("reconcile.extraTitle") });
    const { overlay, body, footer, close } = shell;
    body.appendChild(
      el("p", "modal__lead", t("reconcile.extraLead", { count: extra.length })),
    );
    const list = el("div", "modal__list");
    for (const file of extra) {
      const row = el("div", "modal__item");
      row.appendChild(el("span", "modal__item-name", file.family || file.fileName));
      row.appendChild(el("span", "modal__item-style", file.fileName));
      list.appendChild(row);
    }
    body.appendChild(list);
    attachOverlayScrollbar(list)?.setInset(2).setPinned(true);

    let settled = false;
    const finish = (ok: boolean): void => {
      if (settled) return;
      settled = true;
      dismissModal(overlay);
      resolve(ok);
    };
    const move = el("button", "btn btn--soft", t("settings.moveToDesktop")) as HTMLButtonElement;
    move.type = "button";
    const adopt = el("button", "btn btn--primary", t("reconcile.adopt")) as HTMLButtonElement;
    adopt.type = "button";
    footer.append(move, adopt);

    const setBusy = (busy: boolean): void => {
      move.disabled = busy;
      adopt.disabled = busy;
    };
    move.addEventListener("click", () => {
      void (async () => {
        setBusy(true);
        try {
          await api.moveDisabledToDesktop(extra.map((file) => file.path));
          finish(true);
        } catch (err) {
          showErrorDialog(errorText(err));
          setBusy(false);
        }
      })();
    });
    adopt.addEventListener("click", () => {
      void (async () => {
        setBusy(true);
        try {
          await api.adoptDisabledFiles(extra.map((file) => file.path));
          finish(true);
        } catch (err) {
          showErrorDialog(errorText(err));
          setBusy(false);
        }
      })();
    });
    close?.addEventListener("click", () => finish(false));
    presentModal(overlay, () => finish(false));
    move.focus();
  });
}

/** 重置对账：清单里丢失的文件；只有「删除记录」按钮。 */
function askResetMissing(
  missing: Array<{ id: string; family: string; style: string }>,
): Promise<boolean> {
  return new Promise((resolve) => {
    const shell = buildModal({ title: t("reconcile.missingTitle"), closable: false });
    const { overlay, body, footer } = shell;
    body.appendChild(
      el("p", "modal__lead", t("reconcile.missingLead", { count: missing.length })),
    );
    const list = el("div", "modal__list");
    for (const record of missing) {
      const row = el("div", "modal__item");
      row.appendChild(el("span", "modal__item-name", record.family || record.id));
      if (record.style) {
        row.appendChild(el("span", "modal__item-style", record.style));
      }
      list.appendChild(row);
    }
    body.appendChild(list);
    attachOverlayScrollbar(list)?.setInset(2).setPinned(true);

    const drop = el("button", "btn btn--ghost-danger", t("reconcile.drop")) as HTMLButtonElement;
    drop.type = "button";
    footer.appendChild(drop);
    drop.addEventListener("click", () => {
      void (async () => {
        drop.disabled = true;
        try {
          await api.dropMissingDisabled(missing.map((record) => record.id));
          dismissModal(overlay);
          resolve(true);
        } catch (err) {
          showErrorDialog(errorText(err));
          drop.disabled = false;
        }
      })();
    });
    presentModal(overlay);
    drop.focus();
  });
}

function askEnableRetry(): Promise<void> {
  return new Promise((resolve) => {
    const shell = buildModal({ title: t("settings.retryTitle"), closable: false });
    const { overlay, body, footer } = shell;
    body.appendChild(el("p", "modal__lead", t("settings.enableFailed")));
    const retry = el("button", "btn btn--primary", t("settings.retryTitle")) as HTMLButtonElement;
    retry.type = "button";
    footer.appendChild(retry);
    retry.addEventListener("click", () => {
      dismissModal(overlay);
      resolve();
    });
    presentModal(overlay);
    retry.focus();
  });
}

function showEnablePartial(): Promise<void> {
  return new Promise((resolve) => {
    const shell = buildModal({ title: t("settings.enablePartialTitle"), closable: false });
    const { overlay, body, footer } = shell;
    body.appendChild(el("p", "modal__lead", t("settings.enablePartial")));
    const ok = el("button", "btn btn--primary", t("settings.ok")) as HTMLButtonElement;
    ok.type = "button";
    footer.appendChild(ok);
    ok.addEventListener("click", () => {
      dismissModal(overlay);
      resolve();
    });
    presentModal(overlay);
    ok.focus();
  });
}

async function enableAllForReset(): Promise<void> {
  let retries = 0;
  for (;;) {
    try {
      await api.restoreAllFonts();
      return;
    } catch {
      if (retries >= 3) {
        // 移动失败时不能继续删配置目录，否则失败字体文件会丢失
        await api.moveQuarantinedToDesktop();
        await showEnablePartial();
        return;
      }
      retries += 1;
      await askEnableRetry();
    }
  }
}

function showResetDone(): Promise<void> {
  return new Promise((resolve) => {
    const shell = buildModal({ title: t("settings.resetDone"), closable: false });
    const { overlay, body, footer } = shell;
    detachOverlayScrollbar(body);
    body.remove();
    const restart = el("button", "btn btn--primary", t("settings.restart")) as HTMLButtonElement;
    restart.type = "button";
    footer.appendChild(restart);
    restart.addEventListener("click", () => {
      void api.restartApp().catch((err) => showErrorDialog(errorText(err)));
      resolve();
    });
    presentModal(overlay);
    restart.focus();
  });
}
/* ───────────────────────────── 禁用文件对账 ───────────────────────────── */

/** 启动时对账禁用清单与隔离目录。 */
async function checkDisabledFiles(): Promise<void> {
  let report;
  try {
    report = await api.reconcileDisabled();
  } catch {
    return;
  }
  if (report.reinstalledCount > 0) {
    await refresh();
    await showReinstalledNotice();
  }
  if (report.extra.length > 0) {
    await askAdoptDisabled(report.extra);
  }
  if (report.missing.length > 0) {
    await askDropMissingDisabled(report.missing);
  }
}

function showReinstalledNotice(): Promise<void> {
  return new Promise((resolve) => {
    const shell = buildModal({ title: t("reconcile.reinstalledTitle"), closable: false });
    const { overlay, body, footer } = shell;
    body.appendChild(el("p", "modal__lead", t("reconcile.reinstalledBody")));

    const ok = el("button", "btn btn--primary", t("dialog.ok")) as HTMLButtonElement;
    ok.type = "button";
    let settled = false;
    const finish = (): void => {
      if (settled) return;
      settled = true;
      dismissModal(overlay);
      resolve();
    };
    ok.addEventListener("click", finish);
    footer.appendChild(ok);

    presentModal(overlay, finish);
    ok.focus();
  });
}

function askAdoptDisabled(
  extra: Array<{ path: string; fileName: string; family: string; style: string }>,
): Promise<void> {
  return new Promise((resolve) => {
    const shell = buildModal({ title: t("reconcile.extraTitle"), closable: false });
    const { overlay, body, footer } = shell;
    body.appendChild(
      el("p", "modal__lead", t("reconcile.extraLead", { count: extra.length })),
    );
    const list = el("div", "modal__list");
    for (const file of extra) {
      const row = el("div", "modal__item");
      row.appendChild(el("span", "modal__item-name", file.family || file.fileName));
      row.appendChild(el("span", "modal__item-style", file.fileName));
      list.appendChild(row);
    }
    body.appendChild(list);
    attachOverlayScrollbar(list)?.setInset(2).setPinned(true);
    window.requestAnimationFrame(() => refreshOverlayScrollbar(list));

    let settled = false;
    const finish = (): void => {
      if (settled) return;
      settled = true;
      dismissModal(overlay);
      resolve();
    };
    const remove = el(
      "button",
      "btn btn--ghost-danger modal__footer-delete",
      t("reconcile.deleteFile"),
    ) as HTMLButtonElement;
    remove.type = "button";
    const later = el("button", "btn btn--soft", t("reconcile.later")) as HTMLButtonElement;
    later.type = "button";
    later.addEventListener("click", finish);
    const adopt = el("button", "btn btn--primary", t("reconcile.adopt")) as HTMLButtonElement;
    adopt.type = "button";
    adopt.addEventListener("click", () => {
      void (async () => {
        setBusy(true);
        try {
          await api.adoptDisabledFiles(extra.map((file) => file.path));
          await refresh();
        } catch (err) {
          showErrorDialog(errorText(err));
          setBusy(false);
          return;
        }
        finish();
      })();
    });
    const setBusy = (busy: boolean): void => {
      remove.disabled = busy;
      later.disabled = busy;
      adopt.disabled = busy;
    };
    remove.addEventListener("click", () => {
      void (async () => {
        setBusy(true);
        try {
          await api.removeExtraDisabled(extra.map((file) => file.path));
          await refresh();
        } catch (err) {
          showErrorDialog(errorText(err));
          setBusy(false);
          return;
        }
        finish();
      })();
    });
    footer.append(remove, later, adopt);
    presentModal(overlay, finish);
    adopt.focus();
  });
}

function askDropMissingDisabled(
  missing: Array<{ id: string; family: string; style: string }>,
): Promise<void> {
  return new Promise((resolve) => {
    const shell = buildModal({ title: t("reconcile.missingTitle"), closable: false });
    const { overlay, body, footer } = shell;
    body.appendChild(
      el("p", "modal__lead", t("reconcile.missingLead", { count: missing.length })),
    );
    const list = el("div", "modal__list");
    for (const record of missing) {
      const row = el("div", "modal__item");
      row.appendChild(el("span", "modal__item-name", record.family || record.id));
      if (record.style) {
        row.appendChild(el("span", "modal__item-style", record.style));
      }
      list.appendChild(row);
    }
    body.appendChild(list);
    attachOverlayScrollbar(list)?.setInset(2).setPinned(true);
    window.requestAnimationFrame(() => refreshOverlayScrollbar(list));

    let settled = false;
    const finish = (): void => {
      if (settled) return;
      settled = true;
      dismissModal(overlay);
      resolve();
    };
    const later = el("button", "btn btn--soft", t("reconcile.later")) as HTMLButtonElement;
    later.type = "button";
    later.addEventListener("click", finish);
    const drop = el(
      "button",
      "btn btn--ghost-danger modal__footer-delete",
      t("reconcile.drop"),
    ) as HTMLButtonElement;
    drop.type = "button";
    drop.addEventListener("click", () => {
      void (async () => {
        drop.disabled = true;
        later.disabled = true;
        try {
          await api.dropMissingDisabled(missing.map((record) => record.id));
          await refresh();
        } catch (err) {
          showErrorDialog(errorText(err));
          drop.disabled = false;
          later.disabled = false;
          return;
        }
        finish();
      })();
    });
    footer.append(drop, later);
    presentModal(overlay, finish);
    later.focus();
  });
}

/* ───────────────────────────── 事件绑定 ───────────────────────────── */

/** 屏蔽 WebView 的浏览器默认行为。 */



/** 列表滚动：更新吸顶标题。 */
function onListScroll(): void {
  updateGroupPin();
}

function openDevTools(): void {
  void api.openDevTools().catch((err) => showErrorDialog(errorText(err)));
}

function bindShellBehavior(): void {
  const devMode = import.meta.env.DEV;

  document.addEventListener("contextmenu", (event) => {
    const target = event.target as HTMLElement | null;
    // 输入框与合集条目有各自的菜单，其余一律禁掉
    if (target?.closest("input, textarea, .sidebar__item--sub")) return;
    const selectable = target?.closest<HTMLElement>(".kv__v, .modal__pre, .update__notes");
    if (selectable) {
      event.preventDefault();
      const selected = window.getSelection()?.toString() ?? "";
      // 没有选中文字时只屏蔽浏览器菜单，不弹自定义菜单
      if (selected.trim().length === 0) return;
      openContextMenu(
        [
          {
            label: t("ctx.copy"),
            run: async () => {
              try {
                await writeText(selected);
              } catch (err) {
                showErrorDialog(errorText(err) || t("toast.clipboardFailed"));
              }
            },
          },
        ],
        event.clientX,
        event.clientY,
      );
      return;
    }
    event.preventDefault();
  });

  // 选中的文字不允许拖放（输入框内也不允许把文字拖走）
  document.addEventListener(
    "dragstart",
    (event) => {
      if ((event.target as HTMLElement | null)?.closest(".sidebar__item--sub")) return;
      event.preventDefault();
    },
    true,
  );

  // Ctrl + 滚轮缩放
  document.addEventListener(
    "wheel",
    (event) => {
      if (event.ctrlKey) event.preventDefault();
    },
    { passive: false },
  );

  document.addEventListener("keydown", (event) => {
    const mod = event.ctrlKey || event.metaKey;
    const key = event.key.toLowerCase();

    // 页面缩放 / 打印 / 查找
    if (mod && ["+", "-", "=", "0", "p", "f", "u", "j", "g"].includes(key)) {
      event.preventDefault();
      return;
    }
    // 开发者工具开关：允许 F5 / Ctrl+R 重载，F12 / F15 打开 DevTools
    if (event.key === "F12" || event.key === "F15") {
      event.preventDefault();
      if (state.settings.devTools) openDevTools();
      return;
    }
    if (event.key === "F7") {
      event.preventDefault();
      return;
    }
    if (state.settings.devTools && (event.key === "F5" || (mod && key === "r"))) return;
    // 刷新：开发期保留，方便看改动
    if (!devMode && ((mod && key === "r") || event.key === "F5")) {
      event.preventDefault();
      return;
    }
  });
}
/** 输入框右键菜单：复制 / 粘贴 / 剪切。 */
function bindInputMenu(input: HTMLInputElement): void {
  const insert = (text: string): void => {
    if (!input.isConnected) return;
    const from = input.selectionStart ?? input.value.length;
    const to = input.selectionEnd ?? from;
    const max = input.maxLength;
    const allowed =
      max > 0 ? text.slice(0, Math.max(0, max - (input.value.length - (to - from)))) : text;
    input.focus();
    input.setRangeText(allowed, from, to, "end");
    input.dispatchEvent(new Event("input", { bubbles: true }));
  };

  input.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    event.stopPropagation();
    const from = input.selectionStart ?? 0;
    const to = input.selectionEnd ?? 0;
    const selected = input.value.slice(from, to);

    openContextMenu(
      [
        {
          label: t("ctx.copy"),
          disabled: selected.length === 0,
          run: async () => {
            try {
              await writeText(selected);
            } catch (err) {
              showErrorDialog(errorText(err) || t("toast.clipboardFailed"));
            } finally {
              if (input.isConnected) input.focus();
            }
          },
        },
        {
          label: t("ctx.paste"),
          run: async () => {
            try {
              const text = await readText();
              if (text) insert(text);
              else if (input.isConnected) input.focus();
            } catch (err) {
              showErrorDialog(errorText(err) || t("toast.clipboardFailed"));
            }
          },
        },
        {
          label: t("ctx.cut"),
          disabled: selected.length === 0,
          run: async () => {
            try {
              await writeText(selected);
              insert("");
            } catch (err) {
              showErrorDialog(errorText(err) || t("toast.clipboardFailed"));
            } finally {
              if (input.isConnected) input.focus();
            }
          },
        },
      ],
      event.clientX,
      event.clientY,
      { anchor: input },
    );
  });
}

/* ───────────────────────────── 收藏与字体单 ───────────────────────────── */

let libraryTimer = 0;
let libraryDirty = false;
function scheduleLibrarySave(): void {
  if (suppressPersistence) return;
  libraryDirty = true;
  window.clearTimeout(libraryTimer);
  libraryTimer = window.setTimeout(() => {
    libraryTimer = 0;
    libraryDirty = false;
    void api.saveLibrary(state.library).catch((err) => showErrorDialog(errorText(err)));
  }, 250);
}

function isFavorite(id: string): boolean {
  return state.library.favorites.includes(id);
}

function currentCollection(): Collection | null {
  const view = state.view;
  if (view.kind !== "collection") return null;
  return state.library.collections.find((c) => c.id === view.id) ?? null;
}

/** 侧栏条目与选中态。 */
/** 字体单可用的 10 种标记色。 */
const COLLECTION_COLORS = [
  "E21414", "EB6B26", "FFC300", "B4D400", "23C22D",
  "22B7AB", "0FC3E7", "0084FF", "9239FF", "FF3FC9",
];

/** 随机取一个当前没被占用的标记色；用满时退回随机色。 */
function pickCollectionColor(): string {
  const used = new Set(state.library.collections.map((item) => item.color));
  const free = COLLECTION_COLORS.filter((color) => !used.has(color));
  const pool = free.length > 0 ? free : COLLECTION_COLORS;
  return pool[Math.floor(Math.random() * pool.length)];
}

function renderSidebar(): void {
  dom.navAll.classList.toggle("is-active", state.view.kind === "all");
  dom.navFavorites.classList.toggle("is-active", state.view.kind === "favorites");
  dom.navHidden.classList.toggle("is-active", state.view.kind === "hidden");
  dom.navMissing.classList.toggle("is-active", state.view.kind === "missing");

  dom.collections.replaceChildren();
  const collections = state.library.collections;
  dom.collectionsEmpty.hidden = collections.length > 0;

  const visibleIdSet =
    state.fonts.length > 0 ? new Set(visibleFonts().map((font) => font.id)) : null;

  collections.forEach((collection, index) => {
    const item = el("button", "sidebar__item sidebar__item--sub");
    item.type = "button";
    item.dataset.id = collection.id;
    if (state.view.kind === "collection" && state.view.id === collection.id) {
      item.classList.add("is-active");
    }

    const marker = el("span", "sidebar__marker");
    // 缺少颜色字段时按序号分配，避免重复同色
    const color = collection.color || COLLECTION_COLORS[index % COLLECTION_COLORS.length];
    marker.style.setProperty("--marker", `#${color}`);
    item.appendChild(marker);
    item.appendChild(el("span", "sidebar__name", collection.name));
    const count = visibleIdSet
      ? collection.fonts.filter((id) => visibleIdSet.has(id)).length
      : collection.fonts.length;
    item.appendChild(el("span", "sidebar__count sidebar__count--sub", String(count)));
    dom.collections.appendChild(item);
  });
  syncSearchPlaceholder();
}

/** 按当前导航视图同步搜索框占位文案（如「搜索 全部字体」「搜索 收藏字体」）。 */
function syncSearchPlaceholder(): void {
  let scopeName: string;
  if (state.view.kind === "all") {
    scopeName = t("sidebar.allFonts");
  } else if (state.view.kind === "favorites") {
    scopeName = t("sidebar.favorites");
  } else if (state.view.kind === "hidden") {
    scopeName = t("sidebar.hidden");
  } else if (state.view.kind === "missing") {
    scopeName = t("sidebar.missing");
  } else {
    const viewId = state.view.id;
    const collection = state.library.collections.find((c) => c.id === viewId);
    scopeName = collection ? collection.name : t("sidebar.allFonts");
  }
  const text = t("toolbar.search", { name: scopeName });
  dom.searchPlaceholder.textContent = text;
  dom.search.setAttribute("aria-label", text);
  scheduleMarqueeSync();
}

/** 切换前记录「应该保持在中间」的那一行：优先选中项，否则取视口中线所在行。 */
function pickAnchorKey(): string | null {
  if (rowKeys.length === 0) return null;
  const viewport = dom.viewport;
  const viewTop = viewport.scrollTop;
  const viewBottom = viewTop + viewport.clientHeight;

  let candidate: string | null = null;
  const soleFamily = soleSelectedFamily();
  if (soleFamily) candidate = soleFamily.key;
  else if (state.selectedIds.size === 1) candidate = [...state.selectedIds][0];

  if (candidate) {
    const index = unitToRowIndex.get(candidate) ?? rowKeys.indexOf(candidate);
    if (index >= 0) {
      const top = rowOffsets[index] ?? 0;
      const bottom = top + (rowHeights[index] ?? 0);
      // 选中项在视口内才以它为锚点
      if (bottom > viewTop && top < viewBottom) return candidate;
    }
  }

  // 否则取视口中线所在行的首个项目
  const center = viewTop + viewport.clientHeight / 2;
  let low = 0;
  let high = rowKeys.length - 1;
  while (low < high) {
    const mid = (low + high + 1) >> 1;
    if ((rowOffsets[mid] ?? 0) <= center) low = mid;
    else high = mid - 1;
  }
  return rowUnitKeys[low]?.[0] ?? rowKeys[low] ?? null;
}

/** 切换紧凑 / 预览 / 宫格：按行高换算滚动位置，保持选中项（或屏幕中间那一行）居中。 */
function switchViewMode(mode: Settings["viewMode"]): void {
  if (mode === state.settings.viewMode) return;

  const viewport = dom.viewport;
  const atTop = viewport.scrollTop <= 1;
  const atBottom =
    viewport.scrollTop + viewport.clientHeight >= viewport.scrollHeight - 1;
  const anchor = pickAnchorKey();
  state.settings.viewMode = mode;
  if (mode !== "compact" && detailAutoOpened) {
    detailAutoOpened = false;
    if (state.settings.detailOpen) applyDetailOpen(false);
  }
  syncToolbar();
  syncAutoDetail();
  scheduleSave();
  rebuild();
  if (atTop) {
    viewport.scrollTop = 0;
  } else if (atBottom) {
    viewport.scrollTop = viewport.scrollHeight;
  } else if (anchor) {
    list.centerKey(rowKeyForUnit(anchor));
  }
}
/** 展开 / 收起右侧详情面板（持久化到设置）。 */
async function syncMaximizeLabel(): Promise<void> {
  try {
    const maximized = await appWindow.isMaximized();
    document.documentElement.dataset.maximized = String(maximized);
    const label = t(maximized ? "window.restore" : "window.maximize");
    dom.winMax.title = label;
    dom.winMax.setAttribute("aria-label", label);
  } catch {
    /* 查询失败时保持现状 */
  }
}

/** 自动显示侧栏刚把隐藏态展开的时刻，避免同一组双击顺带打开查看器。 */
let autoDetailOpenedAt = 0;
/** 当前显示的右侧侧栏是否由紧凑列表模式自动展开（切换至其他视图时需自动收起）。 */
let detailAutoOpened = false;

/** 紧凑列表模式自动显示侧栏是否当前生效（仅紧凑视图有效）。 */
function isAutoDetailActive(): boolean {
  return state.settings.viewMode === "compact" && state.settings.autoDetail;
}

/** 紧凑列表模式自动显示侧栏开启时，按是否有选中项同步右侧侧栏显隐。 */
function syncAutoDetail(): void {
  syncDetailToggleButton();
  if (!isAutoDetailActive()) return;
  const open = state.selectedIds.size > 0;
  if (state.settings.detailOpen === open) return;
  if (open) autoDetailOpenedAt = Date.now();
  detailAutoOpened = open;
  applyDetailOpen(open);
  scheduleSave();
}

let detailToggleWidthAnimation = 0;
let detailToggleTransitionHandler: ((event: TransitionEvent) => void) | null = null;

function syncDetailToggleButton(): void {
  const button = dom.detailToggle;
  const before = button.getBoundingClientRect().width;
  const active = state.settings.detailOpen;
  const multi = hasBatchSelection();
  const label = t(active ? "toolbar.hideDetail" : "toolbar.showDetail");
  button.setAttribute("aria-pressed", String(active));
  button.classList.toggle("is-active", active);
  button.title = label;
  button.setAttribute("aria-label", label);

  const name = multi
    ? "document-bulk"
    : active
      ? "navigation-right-hide"
      : "navigation-right";
  button.classList.add("icon-btn--labeled");
  button.replaceChildren(
    icon(name),
    multi
      ? el("span", "detail__count", String(selectedEntries().length))
      : el("span", "detail__label", t("toolbar.detailPreview")),
  );

  // 先量出内容宽度，再从当前宽度过渡到目标宽度，推动左侧控件平移。
  if (detailToggleTransitionHandler) {
    button.removeEventListener("transitionend", detailToggleTransitionHandler);
    button.removeEventListener("transitioncancel", detailToggleTransitionHandler);
    detailToggleTransitionHandler = null;
  }
  button.style.width = "";
  const target = button.getBoundingClientRect().width;
  const token = ++detailToggleWidthAnimation;
  if (Math.abs(target - before) < 0.5) {
    button.style.width = "";
    return;
  }
  button.style.width = `${before}px`;
  void button.offsetWidth;
  requestAnimationFrame(() => {
    if (token !== detailToggleWidthAnimation) return;
    button.style.width = `${target}px`;
    const cleanupWidth = (): void => {
      button.removeEventListener("transitionend", clearWidth);
      button.removeEventListener("transitioncancel", clearWidth);
      if (detailToggleTransitionHandler === clearWidth) {
        detailToggleTransitionHandler = null;
      }
      if (token === detailToggleWidthAnimation) {
        button.style.width = "";
      }
    };
    const clearWidth = (event: TransitionEvent): void => {
      if (event.propertyName !== "width") return;
      cleanupWidth();
    };
    detailToggleTransitionHandler = clearWidth;
    button.addEventListener("transitionend", clearWidth);
    button.addEventListener("transitioncancel", clearWidth);
    window.setTimeout(cleanupWidth, 240);
  });
}

function applyDetailOpen(open: boolean): void {
  if (!open) closeAxesPanel();
  state.settings.detailOpen = open;
  document.documentElement.dataset.detail = open ? "open" : "closed";
  dom.detail.toggleAttribute("inert", !open);
  syncDetailToggleButton();
  refreshAllOverlayScrollbars();
}

/** 切换视图并刷新列表。 */
function switchView(view: SidebarView): void {
  state.view = view;
  state.selectedIds.clear();
  state.anchorId = null;
  state.collapsed.clear();
  syncAutoDetail();
  renderSidebar();
  applyFilter();
  rebuild();
  renderDetailPane();
}

function toastEntriesLabel(entries: FontEntry[]): string {
  if (entries.length <= 1) return fontLabel(entries[0]);
  const firstFamily = entries[0].family;
  if (firstFamily && entries.every((entry) => entry.family === firstFamily)) {
    return firstFamily;
  }
  return t("ctx.selectedCount", { count: entries.length });
}

/** 批量收藏 / 取消收藏；整族右键时一起处理。 */
function toggleFavorites(entries: FontEntry[]): void {
  if (entries.length === 0) return;
  const list = state.library.favorites;
  const name = toastEntriesLabel(entries);
  const allFavorite = entries.every((entry) => list.includes(entry.id));
  if (allFavorite) {
    const removing = new Set(entries.map((entry) => entry.id));
    state.library.favorites = list.filter((id) => !removing.has(id));
    toast(t("toast.unfavorited", { name }));
  } else {
    for (const entry of entries) {
      if (!list.includes(entry.id)) list.push(entry.id);
    }
    toast(t("toast.favorited", { name }));
  }
  scheduleLibrarySave();
  renderSidebar();
  applyFilter();
  pruneSelectionToFiltered();
  syncAutoDetail();
  rebuild();
  renderDetailPane();
}

function addEntriesToCollection(entries: FontEntry[], collection: Collection): void {
  const fresh = entries.filter((entry) => !collection.fonts.includes(entry.id));
  if (fresh.length === 0) return;
  for (const entry of fresh) collection.fonts.push(entry.id);
  scheduleLibrarySave();
  renderSidebar();
  const name = toastEntriesLabel(fresh);
  toast(t("toast.addedToCollection", { name, list: collection.name }));
  if (state.view.kind === "collection" && state.view.id === collection.id) {
    applyFilter();
    rebuild();
  }
}

/** 批量把字体从当前字体单移除；整族右键时一起处理。 */
function removeEntriesFromCollection(entries: FontEntry[]): void {
  const collection = currentCollection();
  if (!collection || entries.length === 0) return;
  const removing = new Set(entries.map((entry) => entry.id));
  collection.fonts = collection.fonts.filter((id) => !removing.has(id));
  scheduleLibrarySave();
  renderSidebar();
  const name = toastEntriesLabel(entries);
  toast(t("toast.removedFromCollection", { name, list: collection.name }));
  for (const id of removing) state.selectedIds.delete(id);
  syncAutoDetail();
  applyFilter();
  rebuild();
  renderDetailPane();
}

/** 编辑字体单：改名字 + 选标记色。 */
function openCollectionEditor(collection: Collection): void {
  const shell = buildModal({ title: t("collectionEdit.title"), narrow: true, closable: false });
  const { overlay, body, footer, close } = shell;

  const form = el("div", "collection-edit");

  const markerField = el("div", "collection-edit__field");
  markerField.appendChild(el("span", "collection-edit__label", t("collectionEdit.marker")));
  const swatches = el("div", "collection-edit__swatches");
  let picked = collection.color || COLLECTION_COLORS[0];
  const buttons: HTMLButtonElement[] = [];
  for (const color of COLLECTION_COLORS) {
    const dot = el("button", "color-dot") as HTMLButtonElement;
    dot.type = "button";
    dot.style.setProperty("--dot", `#${color}`);
    dot.setAttribute("aria-label", color);
    dot.classList.toggle("is-active", color === picked);
    dot.addEventListener("click", () => {
      picked = color;
      for (const button of buttons) button.classList.toggle("is-active", button === dot);
    });
    buttons.push(dot);
    swatches.appendChild(dot);
  }
  markerField.appendChild(swatches);
  form.appendChild(markerField);

  const nameField = el("div", "collection-edit__field");
  // 用 span 而不是 <label>：点标题文字不应聚焦/激活输入框
  const nameLabel = el("span", "collection-edit__label", t("collectionEdit.name"));
  nameLabel.id = `collection-name-label-${collection.id}`;
  const input = document.createElement("input");
  input.className = "input";
  input.value = collection.name;
  input.placeholder = t("collectionEdit.placeholder");
  input.id = `collection-name-${collection.id}`;
  input.setAttribute("aria-labelledby", nameLabel.id);
  bindInputMenu(input);
  nameField.append(nameLabel, input);
  form.appendChild(nameField);
  body.appendChild(form);

  const cancel = el("button", "btn btn--soft", t("delete.cancel")) as HTMLButtonElement;
  cancel.type = "button";
  const confirm = el("button", "btn btn--primary", t("collectionEdit.ok")) as HTMLButtonElement;
  confirm.type = "button";
  footer.append(cancel, confirm);

  const dismiss = (): void => dismissModal(overlay);
  const save = (): void => {
    const next = input.value.trim();
    collection.name = next || collection.name;
    collection.color = picked;
    scheduleLibrarySave();
    renderSidebar();
    dismiss();
  };

  cancel.addEventListener("click", dismiss);
  confirm.addEventListener("click", save);
  close?.addEventListener("click", dismiss);
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      save();
    }
  });

  presentModal(overlay, dismiss);
  requestAnimationFrame(() => input.select());
}
function createCollection(): void {
  if (state.library.collections.length >= MAX_COLLECTIONS) {
    showErrorDialog(t("sidebar.maxCollections", { max: MAX_COLLECTIONS }));
    return;
  }
  const index = state.library.collections.length + 1;
  const collection: Collection = {
    id: `c${Date.now().toString(36)}`,
    name: t("sidebar.defaultCollectionName", { n: index }),
    color: pickCollectionColor(),
    fonts: [],
  };
  state.library.collections.push(collection);
  scheduleLibrarySave();
  switchView({ kind: "collection", id: collection.id });
  const item = dom.collections.querySelector<HTMLElement>(`[data-id="${collection.id}"]`);
  if (item) startRename(collection, item);
}

/** 就地重命名；提交后写回 state 并持久化。 */
function startRename(collection: Collection, item: HTMLElement): void {
  const original = collection.name;
  const input = document.createElement("input");
  input.className = "sidebar__rename";
  input.value = original;
  // 只替换名称部分，标记环保持原位，字号与常态一致
  const nameEl = item.querySelector(".sidebar__name");
  if (nameEl) nameEl.replaceWith(input);
  else item.appendChild(input);
  input.focus();
  input.select();

  let settled = false;
  const commit = (save: boolean): void => {
    if (settled) return;
    settled = true;
    const next = save ? input.value.trim() : "";
    collection.name = next || original;
    if (save && next) scheduleLibrarySave();
    renderSidebar();
  };

  bindInputMenu(input);
  input.addEventListener("click", (event) => event.stopPropagation());
  input.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      commit(true);
    } else if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      commit(false);
    }
  });
  input.addEventListener("blur", () => {
    if (isContextMenuOpen(input)) return;
    commit(true);
  });
}

/** 删除字体单并同步侧栏 / 当前视图。 */
function deleteCollection(collection: Collection): void {
  state.library.collections = state.library.collections.filter(
    (c) => c.id !== collection.id,
  );
  scheduleLibrarySave();
  if (state.view.kind === "collection" && state.view.id === collection.id) {
    switchView({ kind: "all" });
  } else {
    renderSidebar();
  }
  toast(t("deleteCollection.done", { name: collection.name }));
}

/** 删除字体单的确认框；空字体单直接删除。 */
function confirmDeleteCollection(collection: Collection): void {
  if (collection.fonts.length === 0) {
    deleteCollection(collection);
    return;
  }
  const shell = buildModal({ title: t("deleteCollection.title"), closable: false });
  const { overlay, body, footer } = shell;

  body.appendChild(el("p", "modal__lead", t("deleteCollection.confirm", { name: collection.name })));

  const note = el("span", "modal__footer-note");
  note.appendChild(icon("about", "modal__footer-info"));
  note.appendChild(document.createTextNode(t("deleteCollection.note")));

  const cancel = el("button", "btn btn--soft", t("delete.cancel")) as HTMLButtonElement;
  cancel.type = "button";
  const remove = el("button", "btn btn--ghost-danger", t("delete.confirm")) as HTMLButtonElement;
  remove.type = "button";
  footer.appendChild(note);
  footer.appendChild(cancel);
  footer.appendChild(remove);

  const dismiss = (): void => dismissModal(overlay);

  cancel.addEventListener("click", dismiss);
  remove.addEventListener("click", () => {
    dismiss();
    deleteCollection(collection);
  });

  presentModal(overlay, dismiss);
  remove.focus();
}

/** 输入框有内容时显示右侧清空按钮，点一下清空并保持聚焦。 */
function bindClearButton(input: HTMLInputElement, button: HTMLButtonElement): void {
  const sync = (): void => {
    button.hidden = input.value.length === 0;
  };
  input.addEventListener("input", sync);
  button.addEventListener("mousedown", (event) => event.preventDefault());
  button.addEventListener("click", () => {
    if (input.value.length === 0) return;
    input.value = "";
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.focus();
  });
  sync();
}

/** 列表行右键菜单：随当前视图变化。 */
function bindRowMenu(): void {
  dom.filter.addEventListener("click", () => toggleFilterMenu());

  // 弹出层打开时，点击空白先关闭弹出层，不连带取消列表选择
  let suppressBlankClear = false;
  window.addEventListener(
    "pointerdown",
    () => {
      suppressBlankClear =
        isContextMenuOpen() ||
        isFilterMenuOpen() ||
        previewPopover !== null ||
        groupMenu !== null ||
        document.querySelector(".axes-popover") !== null;
    },
    true,
  );

  // 点击列表视口内项目之外的空白处取消选择
  dom.viewport.addEventListener("click", (event) => {
    if (suppressBlankClear) {
      suppressBlankClear = false;
      return;
    }
    if (event.button !== 0 || event.ctrlKey || event.metaKey || event.shiftKey) return;
    if (state.selectedIds.size === 0) return;
    const target = event.target as HTMLElement | null;
    if (!target || target.closest(".row, .group, .ovl-scroll")) return;
    clearSelection();
  });

  // 双击：默认直接唤起查看器；开启「双击字体显示详情面板」且侧栏隐藏时先显示侧栏
  dom.rows.addEventListener("dblclick", (event) => {
    if (event.ctrlKey || event.metaKey || event.shiftKey) return;
    const row = (event.target as HTMLElement).closest<HTMLElement>(".row");
    if (!row) return;
    // 字族标题行有自己的双击逻辑（见 activateFamily）；字体行同样带 data-family，按 id 区分
    if (!row.dataset.id) return;
    if ((event.target as HTMLElement).closest(".switch, .row__gutter")) return;
    if (state.settings.dblClickShowDetail) {
      if (!state.settings.detailOpen) {
        detailAutoOpened = false;
        applyDetailOpen(true);
        scheduleSave();
        return;
      }
      if (Date.now() - autoDetailOpenedAt < 500) return;
    }
    const entry = state.fonts.find((f) => f.id === row.dataset.id);
    if (entry) openEntryInViewer(entry);
  });

  dom.rows.addEventListener("contextmenu", (event) => {
    const row = (event.target as HTMLElement).closest<HTMLElement>(".row");
    if (!row) return;
    const entries = entriesOfRow(row);
    if (entries.length === 0) return;
    event.preventDefault();

    const id = row.dataset.id ?? "";
    const family = row.dataset.family ?? "";
    const unitIds = id ? [id] : entries.map((entry) => entry.id);
    const unitSelected = unitIds.length > 0 && unitIds.every((unitId) => state.selectedIds.has(unitId));

    let targets = entries;
    let note: string | undefined;
    if (unitSelected && state.selectedIds.size > unitIds.length) {
      // 多选中右键已选项：保留多选，菜单作用于全部选中项
      targets = selectedEntries();
      note = t("ctx.selectedCount", { count: targets.length });
    } else if (!unitSelected) {
      // 右键未选项：替换为这一项（字族 → 整族）
      state.selectedIds = new Set(unitIds);
      state.anchorId = id || row.dataset.familyKey || `family:${family}`;
      syncAutoDetail();
      syncRowSelection();
      renderDetailPane();
      targets = entries;
    }

    // 字族行始终标注整族的字体数量（等价于选中了该字族的全部字体）
    if (!note && !id) note = t("ctx.selectedCount", { count: targets.length });

    openContextMenu(rowMenuItems(targets), event.clientX, event.clientY, { note });
  });}
/** 右键命中的行对应的字体：字族行 → 整族，普通行 → 单个。 */
function entriesOfRow(row: HTMLElement): FontEntry[] {
  const id = row.dataset.id;
  if (id) {
    const entry = state.fonts.find((f) => f.id === id);
    return entry ? [entry] : [];
  }
  const key = row.dataset.familyKey;
  if (key) return familyMembersOfKey(key);
  const family = row.dataset.family;
  if (!family) return [];
  return familyMembers(family);
}

/** 以单文件模式在字体查看器中打开指定字体。 */
function openEntryInViewer(entry: FontEntry): void {
  if (!entry.exists) return;
  void api
    .launchViewer(entry.path, { single: true, faceIndex: entry.faceIndex ?? 0 })
    .catch((err) => {
      const msg = errorText(err);
      showErrorDialog(
        msg.includes("VIEWER_NOT_FOUND") ? t("viewer.moduleMissing") : msg,
      );
    });
}

/** 统一字体菜单（列表右键与工具栏「操作」按钮共用）：上半区为快捷操作，分割线后为文件操作。 */
function rowMenuItems(entries: FontEntry[], includeEmptyFileSection = false): MenuItem[] {
  const hasEntries = entries.length > 0;
  const togglable = entries.filter((entry) => entry.exists && !entry.protected);
  const allHidden =
    togglable.length > 0
      ? togglable.every((entry) => entry.hidden)
      : hasEntries && entries.every((entry) => entry.hidden);
  const allFavorite = hasEntries && entries.every((entry) => isFavorite(entry.id));
  const familyMatch = matchingFamily(entries);
  const singleOpenable =
    entries.length === 1 && entries[0].exists && !pendingToggleIds.has(entries[0].id)
      ? entries[0]
      : null;
  const exportable = entries.filter(
    (entry) => entry.exists && !pendingToggleIds.has(entry.id),
  );
  const removable = entries.filter(
    (entry) =>
      entry.exists &&
      !entry.protected &&
      !deletingIds.has(entry.id) &&
      !pendingToggleIds.has(entry.id),
  );
  const addToCollection = (): MenuItem => ({
    label: t("ctx.addToCollection"),
    icon: "list-add",
    disabled: !hasEntries || state.library.collections.length === 0,
    children: state.library.collections.map((collection) => ({
      label: collection.name,
      disabled: !hasEntries || entries.every((entry) => collection.fonts.includes(entry.id)),
      run: () => addEntriesToCollection(entries, collection),
    })),
  });
  const primaryItem: MenuItem = familyMatch
    ? (() => {
        const expanded = isFamilyExpanded(familyMatch.key);
        return {
          label: expanded ? t("list.collapseGroup") : t("list.expandGroup"),
          icon: expanded ? "chevron-collapse" : "chevron-expand",
          run: () => toggleFamilyByRowKey(familyMatch.key),
        };
      })()
    : {
        label: t("ctx.open"),
        icon: "open-external",
        disabled: singleOpenable === null,
        run: singleOpenable ? () => openEntryInViewer(singleOpenable) : undefined,
      };
  const items: MenuItem[] = [
    primaryItem,
    {
      label: allHidden ? t("ctx.enable") : t("ctx.disable"),
      icon: allHidden ? "eye-filled" : "eye-cancelled-filled",
      disabled: togglable.length === 0 || isTogglePending(entries),
      run: () => {
        void toggleHidden(entries);
      },
    },
  ];

  if (state.view.kind === "all") {
    items.push({
      label: allFavorite ? t("ctx.unfavorite") : t("ctx.favorite"),
      icon: allFavorite ? "heart-filled" : "heart",
      iconAccent: allFavorite,
      disabled: !hasEntries,
      run: hasEntries ? () => toggleFavorites(entries) : undefined,
    });
    items.push(addToCollection());
  } else if (state.view.kind === "favorites") {
    items.push({
      label: t("ctx.unfavorite"),
      icon: "heart-filled",
      iconAccent: true,
      disabled: !hasEntries,
      run: hasEntries ? () => toggleFavorites(entries) : undefined,
    });
    items.push(addToCollection());
  } else if (state.view.kind === "hidden") {
    items.push(addToCollection());
  } else if (state.view.kind === "collection") {
    items.push(addToCollection());
    items.push({
      label: t("ctx.removeFromCollection"),
      icon: "list-remove",
      disabled: !hasEntries,
      run: hasEntries ? () => removeEntriesFromCollection(entries) : undefined,
    });
  }

  if (includeEmptyFileSection || entries.some((entry) => entry.exists)) {
    const fileItems: MenuItem[] = [
      {
        label: t("detail.exportFont"),
        icon: "export",
        disabled: exportable.length === 0,
        run:
          exportable.length > 0
            ? () => {
                void exportFonts(exportable);
              }
            : undefined,
      },
      {
        label: t("detail.reveal"),
        icon: "folder-open-filled",
        disabled: singleOpenable === null,
        run: singleOpenable
          ? () => {
              void api
                .revealPath(singleOpenable.path)
                .catch((err) => showErrorDialog(errorText(err)));
            }
          : undefined,
      },
      {
        label: t("detail.delete"),
        icon: "trashcan-filled",
        danger: removable.length > 0,
        disabled: removable.length === 0,
        run: removable.length > 0 ? () => openDeleteDialog(removable) : undefined,
      },
    ];
    fileItems[0].dividerBefore = true;
    items.push(...fileItems);
  }
  return items;
}

/** 工具栏「操作」菜单：上方与字体右键菜单一致，下方依次追加选择区与「重新扫描」。 */
function toolbarActionsMenuItems(): MenuItem[] {
  const entries = selectedEntries();
  const items = rowMenuItems(entries, true);
  const filteredCount = state.filtered.length;
  const allSelected =
    filteredCount > 0 && state.filtered.every((entry) => state.selectedIds.has(entry.id));
  items.push(
    {
      label: t("ctx.selectAll"),
      icon: "checkboxes",
      dividerBefore: true,
      disabled: filteredCount === 0 || allSelected,
      run: () => selectAllVisible(),
    },
    {
      label: t("detail.invertSelection"),
      icon: "swap-left-right",
      disabled: filteredCount === 0,
      run: () => invertSelection(),
    },
    {
      label: t("detail.clearSelection"),
      icon: "checkboxes-empty",
      disabled: state.selectedIds.size === 0,
      run: () => clearSelection(),
    },
    {
      label: t("more.refresh"),
      icon: "refresh",
      dividerBefore: true,
      run: () => void rescanWithToast(),
    },
  );
  return items;
}

function toggleActionsMenu(): void {
  if (isContextMenuOpen(dom.actionsBtn)) {
    closeContextMenu();
    return;
  }
  closeAllPopovers();
  const entries = selectedEntries();
  const items = toolbarActionsMenuItems();
  const note = entries.length > 1 ? t("ctx.selectedCount", { count: entries.length }) : undefined;
  const rect = dom.actionsBtn.getBoundingClientRect();
  dom.actionsBtn.classList.add("is-open");
  dom.actionsBtn.setAttribute("aria-expanded", "true");
  openContextMenu(items, rect.left, rect.bottom + 4, {
    anchor: dom.actionsBtn,
    note,
    onClose: () => {
      dom.actionsBtn.classList.remove("is-open");
      dom.actionsBtn.setAttribute("aria-expanded", "false");
    },
  });
}
/** 侧栏：导航点击、字体单新建 / 切换 / 右键菜单。 */
function bindSidebar(): void {
  dom.detailToggle.addEventListener("click", () => {
    detailAutoOpened = false;
    const open = !state.settings.detailOpen;
    applyDetailOpen(open);
    scheduleSave();
  });

  dom.navAll.addEventListener("click", () => switchView({ kind: "all" }));
  dom.navFavorites.addEventListener("click", () => switchView({ kind: "favorites" }));
  dom.navHidden.addEventListener("click", () => switchView({ kind: "hidden" }));
  dom.navMissing.addEventListener("click", () => switchView({ kind: "missing" }));
  dom.collectionAdd.addEventListener("click", createCollection);

  let suppressCollectionClick = false;

  dom.collections.addEventListener("click", (event) => {
    if (suppressCollectionClick) {
      suppressCollectionClick = false;
      return;
    }
    const target = event.target as HTMLElement;
    if (target.closest(".sidebar__rename")) return;
    const item = target.closest<HTMLElement>(".sidebar__item--sub");
    if (!item) return;
    const id = item.dataset.id;
    if (id) switchView({ kind: "collection", id });
  });

  dom.collections.addEventListener("contextmenu", (event) => {
    const target = event.target as HTMLElement;
    if (target.closest(".sidebar__rename")) return;
    const item = target.closest<HTMLElement>(".sidebar__item--sub");
    if (!item) return;
    event.preventDefault();
    const collection = state.library.collections.find((c) => c.id === item.dataset.id);
    if (!collection) return;
    // 右键命中时保持该项高亮，直到菜单关闭
    if (!item.classList.contains("is-active")) item.classList.add("is-ctx");
    openContextMenu(
      [
        { label: t("ctx.edit"), run: () => openCollectionEditor(collection) },
        {
          label: t("ctx.delete"),
          danger: true,
          run: () => confirmDeleteCollection(collection),
        },
      ],
      event.clientX,
      event.clientY,
      { onClose: () => item.classList.remove("is-ctx") },
    );
  });

  let collectionDragId: string | null = null;
  let collectionDropIndex: number | null = null;
  let pendingCollectionDrag: {
    id: string;
    item: HTMLElement;
    startY: number;
    pointerId: number;
  } | null = null;

  const ensureCollectionDropLine = (): HTMLElement => {
    let line = dom.collections.querySelector<HTMLElement>(".collection-drop-line");
    if (!line) {
      line = document.createElement("div");
      line.className = "collection-drop-line";
      line.hidden = true;
      dom.collections.appendChild(line);
    }
    return line;
  };

  const hideCollectionDropLine = (): void => {
    collectionDropIndex = null;
    const line = dom.collections.querySelector<HTMLElement>(".collection-drop-line");
    if (line) line.hidden = true;
  };

  const clearCollectionDropState = (): void => {
    for (const node of dom.collections.querySelectorAll<HTMLElement>(".is-dragging")) {
      node.classList.remove("is-dragging");
    }
    hideCollectionDropLine();
    collectionDragId = null;
    pendingCollectionDrag = null;
  };

  const showCollectionDropLine = (index: number, y: number): void => {
    collectionDropIndex = index;
    const line = ensureCollectionDropLine();
    line.hidden = false;
    line.style.top = `${y}px`;
  };

  // 使用指针事件排序字体单，避免与主窗口的原生系统文件拖放冲突
  dom.collections.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    const target = event.target as HTMLElement;
    if (target.closest(".sidebar__rename, input")) return;
    const item = target.closest<HTMLElement>(".sidebar__item--sub");
    const id = item?.dataset.id;
    if (!item || !id) return;
    pendingCollectionDrag = {
      id,
      item,
      startY: event.clientY,
      pointerId: event.pointerId,
    };
  });

  window.addEventListener("blur", () => {
    if (pendingCollectionDrag) clearCollectionDropState();
  });

  window.addEventListener("pointermove", (event) => {
    if (!pendingCollectionDrag || event.pointerId !== pendingCollectionDrag.pointerId) return;
    // 鼠标在窗口外松开时收不到 pointerup，回到窗口内检测到左键已松即中止拖拽
    if ((event.buttons & 1) === 0) {
      clearCollectionDropState();
      return;
    }
    if (!collectionDragId) {
      if (Math.abs(event.clientY - pendingCollectionDrag.startY) < 4) return;
      collectionDragId = pendingCollectionDrag.id;
      pendingCollectionDrag.item.classList.add("is-dragging");
    }

    const boxRect = dom.collections.getBoundingClientRect();
    if (
      event.clientX < boxRect.left - 24 ||
      event.clientX > boxRect.right + 24 ||
      event.clientY < boxRect.top - 24 ||
      event.clientY > boxRect.bottom + 24
    ) {
      hideCollectionDropLine();
      return;
    }

    const items = [...dom.collections.querySelectorAll<HTMLElement>(".sidebar__item--sub")];
    if (items.length === 0) {
      hideCollectionDropLine();
      return;
    }

    let index = items.length;
    for (let i = 0; i < items.length; i += 1) {
      const rect = items[i].getBoundingClientRect();
      if (event.clientY < rect.top + rect.height / 2) {
        index = i;
        break;
      }
    }
    const last = items[items.length - 1];
    const y =
      index === 0
        ? Math.max(0, items[0].offsetTop - 2)
        : index === items.length
          ? last.offsetTop + last.offsetHeight
          : items[index].offsetTop - 2;
    showCollectionDropLine(index, y);
  });

  const finishCollectionPointerDrag = (event: PointerEvent, commit: boolean): void => {
    if (!pendingCollectionDrag || event.pointerId !== pendingCollectionDrag.pointerId) return;
    const draggedId = collectionDragId;
    const to = collectionDropIndex;
    clearCollectionDropState();
    if (!draggedId) return;
    suppressCollectionClick = true;
    window.setTimeout(() => {
      suppressCollectionClick = false;
    }, 0);
    if (!commit || to === null) return;
    const from = state.library.collections.findIndex(
      (collection) => collection.id === draggedId,
    );
    if (from < 0) return;
    const collections = state.library.collections;
    const [moved] = collections.splice(from, 1);
    if (to > from) {
      collections.splice(to - 1, 0, moved);
    } else {
      collections.splice(to, 0, moved);
    }
    scheduleLibrarySave();
    renderSidebar();
  };

  window.addEventListener("pointerup", (event) => finishCollectionPointerDrag(event, true));
  window.addEventListener("pointercancel", (event) => finishCollectionPointerDrag(event, false));
  renderSidebar();
}

let fileDropOverlay: HTMLElement | null = null;
let fileDropContent: HTMLElement | null = null;
let fileDropIcon: Element | null = null;
let fileDropHeading: HTMLElement | null = null;
let fileDropTitle: HTMLElement | null = null;
let fileDropIconMode: "install" | "view" | null = null;

function syncMainDropEnabled(): void {
  const enabled = state.settings.dropAction !== "none" && modalStack.length === 0 && !isGuideOpen();
  void api.setMainDropEnabled(enabled).catch(() => undefined);
}

function showFileDropOverlay(): void {
  const mode = state.settings.dropAction === "view" ? "view" : "install";
  if (!fileDropOverlay) {
    const overlay = el("div", "drop-overlay");
    overlay.setAttribute("aria-hidden", "true");
    const content = el("div", "drop-overlay__content");
    const glyph = icon(mode === "view" ? "document-info" : "import", "drop-overlay__icon");
    const heading = el("div", "drop-overlay__heading");
    const title = el("div", "drop-overlay__title");
    content.append(glyph, heading, title);
    overlay.appendChild(content);
    document.body.appendChild(overlay);
    fileDropOverlay = overlay;
    fileDropContent = content;
    fileDropIcon = glyph;
    fileDropHeading = heading;
    fileDropTitle = title;
    fileDropIconMode = mode;
    void overlay.offsetWidth;
  } else if (fileDropIconMode !== mode && fileDropContent && fileDropIcon) {
    const nextGlyph = icon(mode === "view" ? "document-info" : "import", "drop-overlay__icon");
    fileDropContent.replaceChild(nextGlyph, fileDropIcon);
    fileDropIcon = nextGlyph;
    fileDropIconMode = mode;
  }
  if (fileDropHeading) {
    fileDropHeading.textContent = t(mode === "view" ? "viewer.dropTitle" : "install.title");
  }
  if (fileDropTitle) {
    fileDropTitle.textContent = t(mode === "view" ? "viewer.dropHint" : "install.dropHint");
  }
  fileDropOverlay.classList.add("is-visible");
}

function hideFileDropOverlay(): void {
  fileDropOverlay?.classList.remove("is-visible");
}

/** 主窗口文件拖放：按设置执行安装字体、查看字体或禁用拖放。 */
function bindFileDropOverlay(): void {
  void listen<{ type: "enter" | "leave" | "drop"; paths: string[] }>(
    "main-file-drop",
    (event) => {
      const payload = event.payload;
      if (payload.type === "enter") {
        if (modalStack.length > 0 || isGuideOpen() || state.settings.dropAction === "none") {
          hideFileDropOverlay();
          return;
        }
        showFileDropOverlay();
        return;
      }
      if (payload.type === "leave") {
        hideFileDropOverlay();
        return;
      }
      if (payload.type === "drop") {
        hideFileDropOverlay();
        if (
          modalStack.length > 0 ||
          isGuideOpen() ||
          payload.paths.length === 0 ||
          state.settings.dropAction === "none"
        ) {
          return;
        }
        if (state.settings.dropAction === "view") {
          void api.launchViewer(payload.paths[0]).catch((err) => {
            const msg = errorText(err);
            showErrorDialog(
              msg.includes("VIEWER_NOT_FOUND") ? t("viewer.moduleMissing") : msg,
            );
          });
          return;
        }
        void api.launchInstaller(payload.paths).catch((err) => {
          const msg = errorText(err);
          showErrorDialog(
            msg.includes("INSTALLER_NOT_FOUND") ? t("install.moduleMissing") : msg,
          );
        });
      }
    },
  );
}

/** 点击标题栏（拖拽区）时让输入框失焦，避免输入状态跟着窗口拖拽走。 */
function bindTitlebarBlur(): void {
  document.addEventListener(
    "mousedown",
    (event) => {
      const target = event.target as HTMLElement | null;
      if (!target || target.closest("input, textarea, select") || !target.closest(".titlebar")) {
        return;
      }
      const active = document.activeElement;
      if (active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement) {
        active.blur();
      }
    },
    true,
  );
}

/** 自绘窗口按钮：最小化 / 最大化 / 关闭，以及双击标题栏切换最大化。 */
function bindWindowControls(): void {
  dom.winMin.addEventListener("click", () => {
    void appWindow.minimize();
  });
  dom.winMax.addEventListener("click", () => {
    void appWindow.toggleMaximize();
  });
  let closingWindow = false;
  void appWindow.onCloseRequested(async (event) => {
    if (closingWindow) {
      event.preventDefault();
      return;
    }
    closingWindow = true;
    try {
      await flushPendingSaves();
    } catch {
      /* 落盘异常不阻塞窗口关闭 */
    }
  });

  dom.winClose.addEventListener("click", () => {
    void appWindow.close();
  });
  dom.titlebar.addEventListener("dblclick", (event) => {
    if ((event.target as HTMLElement | null)?.closest("button, input, select")) return;
    void appWindow.toggleMaximize();
  });

  void syncMaximizeLabel();
  void appWindow.onResized(() => {
    void syncMaximizeLabel();
  });
}

/** 工具栏、菜单、滚动与快捷键。 */
function bindEvents(): void {
  dom.search.addEventListener("input", () => {
    const changed = state.query !== dom.search.value;
    state.query = dom.search.value;
    // 查询变化时展开所有分组，之后的点击折叠照常生效
    if (changed) state.collapsed.clear();
    applyFilter();
    pruneSelectionToFiltered();
    syncAutoDetail();
    rebuild();
    renderDetailPane();
    scheduleMarqueeSync();
  });

  bindClearButton(dom.search, dom.searchClear);

  for (const button of dom.viewButtons) {
    button.addEventListener("click", () => {
      switchViewMode(button.dataset.view as Settings["viewMode"]);
    });
  }

  dom.actionsBtn.addEventListener("click", (event) => {
    event.stopPropagation();
    toggleActionsMenu();
  });
  dom.previewBtn.addEventListener("click", togglePreviewPopover);

  dom.titlebarUpdate.addEventListener("click", () => {
    if (!state.settings.autoCheckUpdates || !startupUpdate) return;
    openUpdateDialog2(startupUpdate);
  });

  // 系统深浅色变化时，只有「跟随系统」需要重绘
  const syncSystemTheme = (): void => {
    if (state.settings.theme === "system") {
      applyTheme();
      if (state.settings.micaMode !== "off") void syncWindowMica();
    }
  };
  void api
    .systemTheme()
    .then((label) => {
      nativeTheme = label === "light" ? "light" : "dark";
      syncSystemTheme();
    })
    .catch(() => syncSystemTheme());
  void listen<string>("system-theme", (event) => {
    nativeTheme = event.payload === "light" ? "light" : "dark";
    syncSystemTheme();
  });
  void listen<string>("app-theme", (event) => {
    const next: ThemeMode =
      event.payload === "light" || event.payload === "dark" ? event.payload : "system";
    if (state.settings.theme === next) return;
    state.settings.theme = next;
    if (state.settings.viewerFollowTheme) {
      state.settings.viewerTheme = next;
    }
    applyTheme();
    if (state.settings.micaMode !== "off") void syncWindowMica();
  });
  void listen<string>("app-viewer-theme", (event) => {
    const next: ThemeMode =
      event.payload === "light" || event.payload === "dark" ? event.payload : "system";
    state.settings.viewerTheme = next;
  });
  void listen<boolean>("app-viewer-sidebar-open", (event) => {
    state.settings.viewerSidebarOpen = Boolean(event.payload);
  });
  // 独立安装模块完成安装并退出时，自动重新扫描字体库
  void listen<boolean>("installer-finished", () => {
    void refresh();
  });
  systemTheme.addEventListener("change", () => {
    if (nativeTheme === null) syncSystemTheme();
  });

  for (const button of dom.sortButtons) {
    button.addEventListener("click", () => {
      applySort(button.dataset.sort as SortKey);
    });
  }

  for (const button of document.querySelectorAll<HTMLButtonElement>(".list-head__select-all")) {
    button.addEventListener("click", () => toggleSelectAll());
  }

  let lastDpr = window.devicePixelRatio || 1;
  window.addEventListener("resize", () => {
    syncSegThumb();
    const nextDpr = window.devicePixelRatio || 1;
    if (Math.abs(nextDpr - lastDpr) > 0.01) {
      lastDpr = nextDpr;
      pool.resetBitmaps();
      pool.clearLive();
      renderAll();
    }
  });
  dom.groupButton.addEventListener("click", (event) => {
    event.stopPropagation();
    toggleGroupMenu();
  });
  dom.more.addEventListener("click", (event) => {
    event.stopPropagation();
    toggleMoreMenu();
  });
  dom.viewport.addEventListener("scroll", onListScroll, { passive: true });
  dom.detail.addEventListener("transitionend", () => refreshAllOverlayScrollbars());
  window.addEventListener("resize", () => updateGroupPin());

  // 宫格视图下监听视口宽度变化（窗口缩放 / 侧栏显隐），跨过列数断点时即时重排并播放补位动画
  new ResizeObserver(() => {
    if (state.settings.viewMode !== "grid") return;
    if (computeGridCols() === currentGridCols && computeGridCols(32) === currentGridChildCols) return;
    const atTop = dom.viewport.scrollTop <= 1;
    const prevRects = captureGridRects();
    const anchor = pickAnchorKey();
    const vpTop = dom.viewport.getBoundingClientRect().top;
    const anchorRect = anchor ? findUnitGridRect(prevRects, anchor) : undefined;
    const anchorRelY = anchorRect ? anchorRect.top - vpTop : null;

    rebuild();
    if (atTop) {
      dom.viewport.scrollTop = 0;
    } else if (anchor) {
      const rowIdx = unitToRowIndex.get(anchor);
      if (rowIdx !== undefined && anchorRelY !== null) {
        const newRowTop = rowOffsets[rowIdx] ?? 0;
        const maxScroll = Math.max(0, dom.spacer.offsetHeight - dom.viewport.clientHeight);
        dom.viewport.scrollTop = Math.max(0, Math.min(newRowTop - anchorRelY, maxScroll));
      } else {
        list.centerKey(rowKeyForUnit(anchor));
      }
    }
    list.flush();
    playGridFlip(prevRects);
  }).observe(dom.viewport);

  // 列表获得焦点后的键盘操作
  dom.viewport.addEventListener("keydown", (event) => {
    if (
      modalStack.length > 0 ||
      isGuideOpen() ||
      document.querySelector(".ctx, .group-menu, .fmenu, .axes-popover, .viewer-preview-popover")
    ) {
      return;
    }
    if (state.settings.viewMode === "grid") {
      if (event.key === "ArrowRight") {
        event.preventDefault();
        moveSelection(1);
      } else if (event.key === "ArrowLeft") {
        event.preventDefault();
        moveSelection(-1);
      } else if (event.key === "ArrowDown") {
        event.preventDefault();
        moveGridVertical(1);
      } else if (event.key === "ArrowUp") {
        event.preventDefault();
        moveGridVertical(-1);
      }
      return;
    }
    if (event.key === "ArrowDown") {
      event.preventDefault();
      moveSelection(1);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      moveSelection(-1);
    }
  });

  // Esc：先取消选择，再清空搜索（在输入框里也生效）。
  // 用捕获阶段：菜单的 Esc 关闭监听多在捕获阶段且晚于这里注册，
  // 只有抢在它们之前才能看到仍然打开的浮层，避免同一次 Esc 顺带清空选择。
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Escape") return;
    if (
      modalStack.length > 0 ||
      document.querySelector(".ctx, .group-menu, .fmenu, .axes-popover, .viewer-preview-popover, .sidebar__rename")
    ) {
      return;
    }
    if (state.selectedIds.size > 0) {
      event.preventDefault();
      clearSelection();
      return;
    }
    if (!state.query) return;
    state.query = "";
    dom.search.value = "";
    dom.searchClear.hidden = true;
    applyFilter();
    pruneSelectionToFiltered();
    syncAutoDetail();
    rebuild();
    renderDetailPane();
    scheduleMarqueeSync();
  }, true);

  // 主界面快捷键：Ctrl+A 全选列表、Delete 等同删除按钮。
  // Ctrl+A 在捕获阶段处理：除输入控件内的文字外，任何地方都不允许选中界面文字。
  // 模态弹窗打开时两个快捷键都不生效；Delete 在菜单或浮层打开时同样不生效。
  document.addEventListener("keydown", (event) => {
    const mod = event.ctrlKey || event.metaKey;
    const isSelectAll = mod && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "a";
    const target = event.target instanceof Element ? event.target : null;
    const editable = target?.closest('input, textarea, select, [contenteditable="true"]');
    if (isSelectAll) {
      // 输入控件内保留原生行为：只选中输入内容
      if (editable) return;
      // 其余位置一律阻止浏览器全选界面文字
      event.preventDefault();
      if (modalStack.length > 0 || isGuideOpen()) return;
      selectAllVisible();
      return;
    }
    if (
      modalStack.length > 0 ||
      isGuideOpen() ||
      document.querySelector(".ctx, .group-menu, .fmenu, .axes-popover, .viewer-preview-popover")
    ) {
      return;
    }
    if (editable) return;
    if (!mod && !event.altKey && !event.shiftKey && event.key === "Delete") {
      const targets = selectedEntries().filter(
        (entry) =>
          entry.exists &&
          !entry.protected &&
          !deletingIds.has(entry.id) &&
          !pendingToggleIds.has(entry.id),
      );
      if (targets.length === 0) return;
      event.preventDefault();
      openDeleteDialog(targets);
    }
  }, true);
}


/** 界面就绪后让启动遮罩淡出并移除（200ms）。 */
function hideSplash(): void {
  const splash = document.getElementById("splash");
  if (!splash) return;
  // 等这一帧画完再淡出，避免和首屏渲染撞在一起
  requestAnimationFrame(() => {
    splash.classList.add("is-hidden");
    window.setTimeout(() => splash.remove(), 220);
  });
}

async function boot(): Promise<void> {
  try {
    state.settings = { ...DEFAULT_SETTINGS, ...(await api.getSettings()) };
  } catch {
    state.settings = { ...DEFAULT_SETTINGS };
  }
  await syncUpdateSourceAvailability();

  // 上次在设置里改的禁用方式：重启后才真正迁移；失败则保留到下次启动
  const pendingMode = state.settings.disableModeNext;
  if (pendingMode && pendingMode !== state.settings.disableMode) {
    try {
      const report = await api.setDisableMode(pendingMode);
      state.settings.disableMode = report.mode as DisableMode;
      state.settings.disableModeNext = "";
      await api.saveSettings(state.settings);
    } catch {
      /* 迁移失败：保留 DisableModeNext，下次启动继续尝试 */
    }
  }

  try {
    const choices = await languageChoices();
    if (
      choices.length > 0 &&
      state.settings.language !== SYSTEM_LANGUAGE &&
      !choices.some((choice) => choice.id === state.settings.language)
    ) {
      state.settings.language = SYSTEM_LANGUAGE;
      void api.saveSettings(state.settings).catch(() => undefined);
    }
    const languageId = await resolveLanguageId(state.settings.language, choices);
    let pack = await api.loadLanguage(languageId);
    if (Object.keys(pack.entries).length === 0 && languageId !== "zh-cn") {
      pack = await api.loadLanguage("zh-cn");
    }
    setLanguagePack(pack);
    document.documentElement.lang = pack.code || "zh-CN";
  } catch {
    /* 语言包读取失败时保留键名，便于发现安装问题 */
  }
  applyStaticTranslations();
  mountIcons();
  initMarquee();
  document.title = t("app.name");

  applyTheme();
  await syncWindowMica();
  syncToolbar();
  void revealWindow();

  try {
    state.library = { ...DEFAULT_LIBRARY, ...(await api.loadLibrary()) };
  } catch {
    state.library = { ...DEFAULT_LIBRARY };
  }

  // 缺少标记色时补一个未占用的颜色并落盘，避免序号变化导致换色
  let colored = false;
  for (const collection of state.library.collections) {
    if (!collection.color) {
      collection.color = pickCollectionColor();
      colored = true;
    }
  }
  if (colored) scheduleLibrarySave();

  list = new VirtualList(dom.viewport, dom.spacer, dom.rows);
  if (isAutoDetailActive()) state.settings.detailOpen = false;
  applyDetailOpen(state.settings.detailOpen);
  applyRowHover();
  applyRowStripes();
  syncGroupButton();

  // 为滚动容器挂载悬浮滚动条：不占轨道，滚动时浮在右侧
  attachOverlayScrollbar(dom.viewport);
  attachOverlayScrollbar(dom.collections);

  bindWindowControls();
  bindSidebar();
  bindRowMenu();
  bindShellBehavior();
  bindInputMenu(dom.search);
  bindTitlebarBlur();
  bindFileDropOverlay();
  syncMainDropEnabled();
  bindEvents();



  // 窗口失去焦点时标题栏按钮变淡
  document.documentElement.dataset.focused = String(document.hasFocus());
  void appWindow.onFocusChanged(({ payload: focused }) => {
    document.documentElement.dataset.focused = String(focused);
  });


  void api
    .registryLocation("system")
    .then((key) => {
      state.registryKeys.system = key;
    })
    .catch(() => undefined);
  void api
    .registryLocation("user")
    .then((key) => {
      state.registryKeys.user = key;
    })
    .catch(() => undefined);

  try {
    await refresh();
  } finally {
    dom.viewport.focus();
    hideSplash();
    requestAnimationFrame(() => {
      requestAnimationFrame(() => {
        document.documentElement.dataset.detailReady = "true";
      });
    });
  }
  // 对账禁用清单与隔离目录（不阻塞首屏）
  void checkDisabledFiles();
  // 启动时静默检查更新；有新版本才弹窗
  if (state.settings.autoCheckUpdates) {
    void checkStartupUpdate();
  }
  // 首次启动展示功能指引（等启动遮罩淡出完成且无其他弹窗时启动）
  if (!state.settings.onboardingDone) {
    window.setTimeout(() => {
      if (modalStack.length === 0 && !state.settings.onboardingDone) {
        launchOnboardingGuide();
      }
    }, 280);
  }
}

window.setTimeout(() => {
  void appWindow.show().catch(() => undefined);
}, 2500);
// 兜底：启动异常时确保遮罩关闭、不长期阻塞窗口
window.setTimeout(hideSplash, 8000);

void boot().catch(() => {
  void appWindow.show().catch(() => undefined);
  hideSplash();
});