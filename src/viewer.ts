// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

/**
 * 独立字体查看器核心界面：多字号不换行瀑布预览、字符样张、可变字体轴浮层、
 * TTC/OTC face 切换、同层目录浏览与可收起详情/目录侧栏。
 */

import { invoke } from "@tauri-apps/api/core";

import { api, errorText } from "./api";
import {
  closeContextMenu,
  isContextMenuOpen,
  openContextMenu,
  type MenuItem,
} from "./contextmenu";
import { closeDropdown, createDropdown, isDropdownOpen } from "./dropdown";
import { icon, type IconName } from "./icons";
import { languageList, t } from "./i18n";
import { toHexColor } from "./preview";
import { el, formatBytes, formatDateTime } from "./rows";
import {
  attachOverlayScrollbar,
  detachOverlayScrollbar,
  refreshAllOverlayScrollbars,
  refreshOverlayScrollbar,
} from "./scrollbar";
import {
  defaultViewerPreviewText,
  formatFontFeatures,
  formatFontFormat,
  formatFontOutline,
  formatFontSignature,
  type FontAxis,
  type ThemeMode,
  type ViewerDirEntry,
  type ViewerFontInfo,
  type ViewerOpenResult,
} from "./types";

/** 96 DPI 基准下 1 pt 对应的 CSS 像素。 */
const PT_TO_PX = 96 / 72;
/** 瀑布预览字号阶梯（pt）。 */
const WATERFALL_SIZES = [12, 18, 24, 36, 48, 60, 72] as const;
/** 顶部字符样张字号（pt）。 */
const SPECIMEN_SIZE_PT = 12;
const SPECIMEN_SIZE_PX = SPECIMEN_SIZE_PT * PT_TO_PX;
/** 已有内容时切换字体的加载提示延迟（ms）：快速字体在此时间内直接无缝整帧切换，不闪加载态。 */
const LOADING_DELAY_MS = 180;
const SPECIMEN_LINES = [
  "abcdefghijklmnopqrstuvwxyz ABCDEFGHIJKLMNOPQRSTUVWXYZ",
  "1234567890 !?@#%^&*()+[]{}<>/,.",
] as const;

export interface ViewerHost {
  setWindowTitle: (title: string) => void;
  showAlert: (title: string, message: string) => void;
  hasOpenModal: () => boolean;
  bindInputMenu: (input: HTMLInputElement) => void;
  getThemeMode: () => ThemeMode;
  setThemeMode: (mode: ThemeMode) => void;
  initialSidebarOpen: boolean;
  onSidebarOpenChange: (open: boolean) => void;
}

export interface ViewerController {
  openPath: (path: string, options?: { single?: boolean; faceIndex?: number }) => Promise<void>;
  showLoading: () => void;
  refreshPreview: () => void;
  isBusy: () => boolean;
  hasFont: () => boolean;
}

type SidebarTab = "detail" | "directory";

function axesOf(font: ViewerFontInfo): FontAxis[] {
  if (font.axes?.length) return font.axes;
  if (font.variable && font.weightMax > font.weightMin) {
    const def =
      font.weightMin <= 400 && 400 <= font.weightMax
        ? 400
        : Math.round((font.weightMin + font.weightMax) / 2);
    return [{ tag: "wght", min: font.weightMin, max: font.weightMax, default: def }];
  }
  return [];
}

function defaultAxes(font: ViewerFontInfo): Record<string, number> {
  const axes = axesOf(font);
  const values: Record<string, number> = {};
  for (const axis of axes) values[axis.tag] = axis.default;
  const weight = axes.find((axis) => axis.tag === "wght");
  if (weight) {
    values.wght =
      weight.min <= 400 && 400 <= weight.max
        ? 400
        : Math.round((weight.min + weight.max) / 2);
  }
  return values;
}

function axisLabel(tag: string): string {
  switch (tag) {
    case "wght":
      return t("detail.weight");
    case "wdth":
      return t("axis.width");
    case "slnt":
      return t("axis.slant");
    case "ital":
      return t("axis.italic");
    case "opsz":
      return t("axis.opticalSize");
    case "GRAD":
      return t("axis.grade");
    default:
      return tag.toUpperCase();
  }
}

function axisStep(axis: FontAxis): number {
  return axis.max - axis.min <= 2 ? 0.1 : 1;
}

function axisText(value: number, step: number): string {
  return step < 1 ? String(Number(value.toFixed(1))) : String(Math.round(value));
}

function kvRow(label: string, value: string, mono = false): HTMLElement {
  const row = el("div", "kv__row");
  row.appendChild(el("div", "kv__k", label));
  row.appendChild(el("div", mono ? "kv__v kv__v--mono" : "kv__v", value || "—"));
  return row;
}

function detailSection(title: string, rows: HTMLElement[]): HTMLElement {
  const box = el("div", "section");
  box.appendChild(el("div", "section__title", title));
  const list = el("div", "kv");
  for (const row of rows) list.appendChild(row);
  box.appendChild(list);
  return box;
}

/** 渲染单行不换行预览 PNG，并按当前 DPR 精确还原物理像素尺寸。 */
function renderLineBitmap(
  path: string,
  faceIndex: number,
  text: string,
  size: number,
  color: string,
  axes: Record<string, number>,
  fresh: boolean,
  fallback: boolean,
  clipWidth: number,
): Promise<{ url: string; dpr: number }> {
  const dpr = window.devicePixelRatio || 1;
  const hasAxes = Object.keys(axes).length > 0;
  return invoke<string>("render_preview", {
    path,
    faceIndex,
    text,
    size,
    color,
    dpr,
    maxWidth: null,
    clipWidth: clipWidth > 0 ? clipWidth : null,
    weight: null,
    axes: hasAxes ? axes : null,
    fresh,
    fallback,
  }).then((url) => ({ url, dpr }));
}

/** 主动清空旧预览图的 src，促使 WebView2 尽快释放已解码位图内存。 */
function releasePreviewImages(root: ParentNode): void {
  for (const img of root.querySelectorAll<HTMLImageElement>("img.viewer-line-img")) {
    img.src = "";
    img.removeAttribute("src");
  }
}

function createBitmapImg(url: string, dpr: number, fallbackHeight: number): {
  img: HTMLImageElement;
  ready: Promise<void>;
} {
  const img = document.createElement("img");
  img.className = "viewer-line-img";
  img.alt = "";
  img.draggable = false;
  const applySize = (): void => {
    if (img.naturalWidth > 0 && img.naturalHeight > 0) {
      img.style.width = `${img.naturalWidth / dpr}px`;
      img.style.height = `${img.naturalHeight / dpr}px`;
    } else {
      img.style.height = `${Math.round(fallbackHeight * 1.3)}px`;
    }
  };
  img.src = url;
  const ready = (
    typeof img.decode === "function"
      ? img.decode().catch(() => undefined)
      : new Promise<void>((resolve) => {
          if (img.complete) {
            resolve();
            return;
          }
          img.addEventListener("load", () => resolve(), { once: true });
          img.addEventListener("error", () => resolve(), { once: true });
        })
  ).then(applySize);
  return { img, ready };
}

/** 挂载字体查看器主逻辑并返回供宿主调用的控制句柄。 */
export function mountViewer(host: ViewerHost): ViewerController {
  const byId = <T extends HTMLElement>(id: string): T =>
    document.getElementById(id) as T;

  const dom = {
    app: byId<HTMLElement>("viewer-app"),
    title: byId<HTMLElement>("viewer-title"),
    sidebarOpenBtn: byId<HTMLButtonElement>("viewer-sidebar-open"),
    sidebarOpenLabel: byId<HTMLElement>("viewer-sidebar-open-label"),
    sidebarCloseBtn: byId<HTMLButtonElement>("viewer-sidebar-close"),
    menuBtn: byId<HTMLButtonElement>("viewer-menu"),
    toolbar: byId<HTMLElement>("viewer-toolbar"),
    installBtn: byId<HTMLButtonElement>("viewer-install"),
    installLabel: byId<HTMLElement>("viewer-install-label"),
    faceSlot: byId<HTMLElement>("viewer-face-slot"),
    axesBtn: byId<HTMLButtonElement>("viewer-axes"),
    previewField: byId<HTMLElement>("viewer-preview-field"),
    previewInput: byId<HTMLInputElement>("viewer-preview-input"),
    previewClear: byId<HTMLButtonElement>("viewer-preview-clear"),
    previewBtn: byId<HTMLButtonElement>("viewer-preview-btn"),
    prevBtn: byId<HTMLButtonElement>("viewer-prev"),
    nextBtn: byId<HTMLButtonElement>("viewer-next"),
    canvas: byId<HTMLElement>("viewer-canvas"),
    sidebar: byId<HTMLElement>("viewer-sidebar"),
    tabDetail: byId<HTMLButtonElement>("tab-detail"),
    tabDir: byId<HTMLButtonElement>("tab-dir"),
    sidebarContent: byId<HTMLElement>("viewer-sidebar-content"),
  };

  let directory = "";
  let directoryName = "";
  let entries: ViewerDirEntry[] = [];
  let activeIndex = -1;
  let committedIndex = -1;
  let currentFont: ViewerFontInfo | null = null;
  let singleMode = false;
  let axisValues: Record<string, number> = {};
  let previewText = "";
  let sidebarOpen = host.initialSidebarOpen;
  let activeTab: SidebarTab = "directory";
  let pickerBusy = false;
  let loadingOverlayVisible = false;
  let loadingTimer = 0;
  let loadSeq = 0;
  let renderSeq = 0;
  let inputDebounce = 0;
  let resizeDebounce = 0;
  let lastClipWidth = 0;
  let hasRenderedFont = false;
  let pendingCommit: (() => void) | null = null;
  let stagedFont: ViewerFontInfo | null = null;
  let stagedAxes: Record<string, number> | null = null;
  const clearPendingRender = (): void => {
    pendingCommit = null;
    stagedFont = null;
    stagedAxes = null;
  };
  const fontNameCache = new Map<string, string>();
  const fontNamePending = new Set<string>();

  let axesPopover: HTMLElement | null = null;
  let axesCleanup: (() => void) | null = null;
  let previewPopover: HTMLElement | null = null;
  let previewPopoverCleanup: (() => void) | null = null;
  let previewCompact = false;

  attachOverlayScrollbar(dom.canvas);

  /** 播放 50ms 淡出动画后移除浮层节点。 */
  const dismissPopover = (panel: HTMLElement, immediate: boolean): void => {
    if (immediate) {
      panel.remove();
      return;
    }
    panel.classList.add("is-closing");
    window.setTimeout(() => panel.remove(), 60);
  };

  const closeAxesPopover = (immediate = false): void => {
    if (!axesPopover) return;
    const panel = axesPopover;
    axesPopover = null;
    detachOverlayScrollbar(panel);
    axesCleanup?.();
    axesCleanup = null;
    dom.axesBtn.classList.remove("is-open");
    dom.axesBtn.setAttribute("aria-expanded", "false");
    dismissPopover(panel, immediate);
  };

  const closePreviewPopover = (immediate = false): void => {
    if (!previewPopover) return;
    const panel = previewPopover;
    previewPopover = null;
    previewPopoverCleanup?.();
    previewPopoverCleanup = null;
    dom.previewBtn.classList.remove("is-open");
    dom.previewBtn.setAttribute("aria-expanded", "false");
    dismissPopover(panel, immediate);
  };

  const syncPreviewButton = (): void => {
    dom.previewBtn.classList.toggle("is-active", previewText.length > 0);
    if (dom.previewInput.value !== previewText) {
      dom.previewInput.value = previewText;
    }
    dom.previewClear.hidden = previewText.length === 0;
  };

  /** 按工具栏可用宽度决定预览文字直接显示文本框还是折叠为图标按钮（带 16px 滞回避免边界抖动）。 */
  const syncPreviewLayout = (): void => {
    const toolbarW = dom.toolbar.clientWidth;
    if (toolbarW <= 0) return;

    const PREVIEW_MIN_W = 160;
    const PREVIEW_EXPAND_W = 176;
    const TOOLBAR_PAD_X = 16;
    const GAP = 8;

    let usedWidth = 0;
    let visibleCount = 0;
    for (const child of Array.from(dom.toolbar.children)) {
      if (!(child instanceof HTMLElement)) continue;
      if (child === dom.previewField || child === dom.previewBtn) continue;
      if (child.hidden) continue;
      visibleCount += 1;
      if (child.classList.contains("toolbar__spacer")) continue;
      if (child === dom.faceSlot) {
        // 使用未挤压时的自然首选宽度（上限 240px），确保空间不足时优先折叠预览框
        const label = child.querySelector<HTMLElement>(".dropdown__label");
        const natural = label ? Math.ceil(label.scrollWidth) + 42 : child.getBoundingClientRect().width;
        usedWidth += Math.min(240, Math.max(88, natural));
      } else {
        usedWidth += Math.ceil(child.getBoundingClientRect().width);
      }
    }
    // 加上预览控件自身占用的 1 个 flex 项
    visibleCount += 1;
    const totalGaps = Math.max(0, visibleCount - 1) * GAP;
    const available = toolbarW - TOOLBAR_PAD_X - totalGaps - usedWidth;

    const nextCompact = previewCompact
      ? available < PREVIEW_EXPAND_W
      : available < PREVIEW_MIN_W;
    if (nextCompact === previewCompact) {
      dom.previewField.hidden = previewCompact;
      dom.previewBtn.hidden = !previewCompact;
      return;
    }

    const popoverInput = previewPopover?.querySelector<HTMLInputElement>("input") ?? null;
    const wasPopoverFocused = popoverInput !== null && document.activeElement === popoverInput;
    const selStart = wasPopoverFocused ? popoverInput.selectionStart : null;
    const selEnd = wasPopoverFocused ? popoverInput.selectionEnd : null;

    previewCompact = nextCompact;
    dom.previewField.hidden = previewCompact;
    dom.previewBtn.hidden = !previewCompact;
    syncPreviewButton();

    if (!previewCompact) {
      closePreviewPopover(true);
      if (wasPopoverFocused && !dom.previewInput.disabled) {
        dom.previewInput.focus();
        if (selStart !== null && selEnd !== null) {
          dom.previewInput.setSelectionRange(selStart, selEnd);
        }
      }
    }
  };

  const syncTitle = (): void => {
    const appTitle = t("viewer.title");
    const fullTitle = currentFont
      ? `${currentFont.displayName} - ${appTitle}`
      : appTitle;
    dom.title.textContent = fullTitle;
    document.title = fullTitle;
    host.setWindowTitle(fullTitle);
  };

  const syncSidebarVisibility = (animate = false): void => {
    dom.sidebar.classList.toggle("is-collapsed", !sidebarOpen);
    dom.sidebar.toggleAttribute("inert", !sidebarOpen);
    dom.sidebarOpenBtn.classList.remove("is-entering");
    dom.sidebarOpenBtn.hidden = sidebarOpen;
    if (!sidebarOpen && animate) {
      void dom.sidebarOpenBtn.offsetWidth;
      dom.sidebarOpenBtn.classList.add("is-entering");
    }
    dom.sidebarOpenBtn.setAttribute("aria-expanded", String(sidebarOpen));
    refreshAllOverlayScrollbars();
  };

  const syncToolbar = (): void => {
    const font = currentFont;
    dom.app.classList.toggle("is-empty", !font);
    if (!font) {
      dom.installBtn.disabled = true;
      dom.installLabel.textContent = t("viewer.install");
      dom.installBtn.title = t("viewer.install");
    } else {
      const isInstalled = singleMode || font.alreadyInstalled;
      const canInstall = font.installable && !isInstalled;
      dom.installBtn.disabled = !canInstall || loadingOverlayVisible;
      dom.installLabel.textContent = isInstalled
        ? t("viewer.installed")
        : !font.installable
          ? t("viewer.notInstallable")
          : t("viewer.install");
      dom.installBtn.title = isInstalled
        ? t("viewer.alreadyInstalled")
        : !font.installable
          ? t(
              font.format === "BMFont"
                ? "viewer.bmfontNotInstallable"
                : "viewer.webFontNotInstallable",
            )
          : t("viewer.install");
    }
    if (!font || loadingOverlayVisible) {
      dom.previewBtn.disabled = true;
      dom.previewInput.disabled = true;
      dom.previewClear.disabled = true;
      if (!font) {
        closeDropdown();
        dom.faceSlot.hidden = true;
        dom.faceSlot.replaceChildren();
        dom.axesBtn.hidden = true;
        closeAxesPopover();
        closePreviewPopover();
      } else {
        closeDropdown();
        for (const btn of dom.faceSlot.querySelectorAll<HTMLButtonElement>("button")) {
          btn.disabled = true;
        }
        dom.axesBtn.disabled = true;
      }
    } else {
      dom.axesBtn.disabled = false;
      dom.previewBtn.disabled = false;
      dom.previewInput.disabled = false;
      dom.previewClear.disabled = false;

      closeDropdown();
      if (font.faces.length > 1) {
        dom.faceSlot.hidden = false;
        const dd = createDropdown(
          font.faces.map((f) => ({ value: String(f.index), label: f.label })),
          String(font.faceIndex),
          (nextVal) => {
            const idx = Number.parseInt(nextVal, 10);
            if (!Number.isNaN(idx) && currentFont) {
              void switchFace(currentFont.path, idx);
            }
          },
        );
        dd.el.classList.add("dropdown--sm", "viewer-face-dropdown");
        dom.faceSlot.replaceChildren(dd.el);
      } else {
        dom.faceSlot.hidden = true;
        dom.faceSlot.replaceChildren();
      }

      const axes = axesOf(font);
      dom.axesBtn.hidden = axes.length === 0;
      if (axes.length === 0) closeAxesPopover();
    }

    dom.prevBtn.hidden = singleMode;
    dom.nextBtn.hidden = singleMode;
    dom.sidebarOpenLabel.textContent = singleMode
      ? t("viewer.sidebarOpenTextSingle")
      : t("viewer.sidebarOpenText");
    const canPrev = !singleMode && entries.length > 1 && activeIndex > 0;
    const canNext =
      !singleMode && entries.length > 1 && activeIndex >= 0 && activeIndex < entries.length - 1;
    dom.prevBtn.disabled = !canPrev;
    dom.nextBtn.disabled = !canNext;
    dom.prevBtn.title = t("viewer.prevHint");
    dom.nextBtn.title = t("viewer.nextHint");
    syncPreviewButton();
    syncPreviewLayout();
  };

  const viewerMain = dom.canvas.parentElement as HTMLElement;
  let loadingOverlayEl: HTMLElement | null = null;

  const createLoadingBlock = (overlay: boolean): HTMLElement => {
    const wrap = el("div", overlay ? "viewer-loading viewer-loading--overlay" : "viewer-loading");
    wrap.setAttribute("role", "status");
    wrap.setAttribute("aria-live", "polite");
    const pill = el("div", overlay ? "viewer-loading__card" : "viewer-loading__inner");
    pill.append(
      el("span", "spinner viewer-loading__spinner"),
      el("span", "viewer-loading__text", t("viewer.loading")),
    );
    wrap.appendChild(pill);
    return wrap;
  };

  const hideLoadingIndicator = (): void => {
    if (loadingTimer) {
      window.clearTimeout(loadingTimer);
      loadingTimer = 0;
    }
    if (loadingOverlayEl) {
      loadingOverlayEl.remove();
      loadingOverlayEl = null;
    }
    if (loadingOverlayVisible) {
      loadingOverlayVisible = false;
      syncToolbar();
    }
  };

  /**
   * 启动加载指示：
   * - 尚无已渲染内容时立即在画布居中显示加载状态；
   * - 已有内容时延迟 180ms 才叠加遮罩加载提示，快速切换时全程无缝不闪烁。
   */
  const beginLoadingIndicator = (immediate: boolean): void => {
    if (loadingTimer) {
      window.clearTimeout(loadingTimer);
      loadingTimer = 0;
    }
    if (immediate || !hasRenderedFont) {
      if (loadingOverlayEl) {
        loadingOverlayEl.remove();
        loadingOverlayEl = null;
      }
      loadingOverlayVisible = true;
      syncToolbar();
      dom.canvas.replaceChildren(createLoadingBlock(false));
      refreshOverlayScrollbar(dom.canvas);
      return;
    }
    loadingTimer = window.setTimeout(() => {
      loadingTimer = 0;
      if (loadingOverlayEl) return;
      loadingOverlayVisible = true;
      syncToolbar();
      const overlay = createLoadingBlock(true);
      viewerMain.appendChild(overlay);
      loadingOverlayEl = overlay;
      void overlay.offsetWidth;
      overlay.classList.add("is-visible");
    }, LOADING_DELAY_MS);
  };

  const showLoadingCanvas = (): void => {
    renderSeq += 1;
    clearPendingRender();
    beginLoadingIndicator(true);
  };

  const renderEmptyCanvas = (): void => {
    clearPendingRender();
    hideLoadingIndicator();
    hasRenderedFont = false;
    releasePreviewImages(dom.canvas);
    dom.canvas.replaceChildren();
    const wrap = el("div", "viewer-empty");
    wrap.append(
      icon("document-info", "viewer-empty__icon"),
      el("div", "viewer-empty__title", t("viewer.emptyTitle")),
      el("div", "viewer-empty__hint", t("viewer.emptyHint")),
    );
    const actions = el("div", "viewer-empty__actions");
    const openFontBtn = el("button", "btn btn--primary", t("viewer.openFont")) as HTMLButtonElement;
    openFontBtn.type = "button";
    openFontBtn.addEventListener("click", () => void pickAndOpenFont());
    const openFolderBtn = el("button", "btn btn--soft", t("viewer.openFolder")) as HTMLButtonElement;
    openFolderBtn.type = "button";
    openFolderBtn.addEventListener("click", () => void pickAndOpenFolder());
    actions.append(openFontBtn, openFolderBtn);
    wrap.appendChild(actions);
    dom.canvas.appendChild(wrap);
    refreshOverlayScrollbar(dom.canvas);
  };

  const buildMetaHeader = (font: ViewerFontInfo): HTMLElement => {
    const header = el("section", "viewer-meta");
    const nameRow = el("div", "viewer-meta__row viewer-meta__row--title");
    nameRow.append(
      el("span", "viewer-meta__label", t("viewer.metaName")),
      el("span", "viewer-meta__val", font.displayName),
    );
    if (font.variable) {
      nameRow.appendChild(el("span", "tag viewer-meta__tag", t("detail.variableTag")));
    } else if (font.format === "Raster") {
      nameRow.appendChild(el("span", "tag viewer-meta__tag", t("detail.rasterTag")));
    }
    header.appendChild(nameRow);

    const versionRow = el("div", "viewer-meta__row");
    versionRow.append(
      el("span", "viewer-meta__label", t("viewer.metaVersion")),
      el("span", "viewer-meta__val", font.version || "—"),
    );
    header.appendChild(versionRow);

    const formatRow = el("div", "viewer-meta__row");
    formatRow.append(
      el("span", "viewer-meta__label", t("viewer.metaFormat")),
      el("span", "viewer-meta__val", formatFontFormat(font.format, font.fileName)),
    );
    header.appendChild(formatRow);
    return header;
  };

  const renderPreviewContent = (
    live = false,
    options: {
      resetScroll?: boolean;
      managedLoading?: boolean;
      onCommit?: () => void;
      font?: ViewerFontInfo;
      axes?: Record<string, number>;
    } = {},
  ): void => {
    if (options.onCommit) pendingCommit = options.onCommit;
    if (options.font) {
      stagedFont = options.font;
      stagedAxes = options.axes ? { ...options.axes } : defaultAxes(options.font);
    }
    const font = options.font ?? stagedFont ?? currentFont;
    if (!font) {
      renderEmptyCanvas();
      return;
    }

    const seq = ++renderSeq;
    const customText = previewText;
    const sampleText = customText || defaultViewerPreviewText();
    const allowFallback = !customText;
    const color = toHexColor(getComputedStyle(document.body).color);
    const axesSnapshot = { ...(options.axes ?? stagedAxes ?? axisValues) };

    // 按当前画布可视宽度裁剪单行栅格化范围（加 64px 缓冲供淡出渐变），减少屏外像素与显存占用
    const clipWidth = Math.max(480, Math.ceil((dom.canvas.clientWidth || 800) + 64));
    lastClipWidth = clipWidth;

    // 拖动可变字体轴时原地替换位图，不重建页面结构、不触发加载遮罩
    const existingSpecimen = dom.canvas.querySelector<HTMLElement>(".viewer-specimen");
    const existingWaterfall = dom.canvas.querySelector<HTMLElement>(".viewer-waterfall");
    if (live && existingSpecimen && existingWaterfall) {
      const specimenEls = Array.from(
        existingSpecimen.querySelectorAll<HTMLElement>(".viewer-specimen__line"),
      );
      for (let idx = 0; idx < specimenEls.length; idx += 1) {
        const target = specimenEls[idx];
        if (!target || target.hidden) continue;
        const lineText = target.dataset.text ?? SPECIMEN_LINES[idx] ?? SPECIMEN_LINES[0];
        const lineFallback = target.dataset.fallback === "true";
        void renderLineBitmap(
          font.path,
          font.faceIndex,
          lineText,
          SPECIMEN_SIZE_PX,
          color,
          axesSnapshot,
          true,
          lineFallback,
          clipWidth,
        )
          .then(async (res) => {
            const { img, ready } = createBitmapImg(res.url, res.dpr, SPECIMEN_SIZE_PX);
            await ready;
            if (seq !== renderSeq || !target.isConnected) return;
            releasePreviewImages(target);
            target.replaceChildren(img);
          })
          .catch(() => undefined);
      }

      const waterfallRows = Array.from(
        existingWaterfall.querySelectorAll<HTMLElement>(".viewer-waterfall__row"),
      );
      for (const row of waterfallRows) {
        const sizePt = Number(row.dataset.size) || 24;
        const sizePx = sizePt * PT_TO_PX;
        const sampleEl = row.querySelector<HTMLElement>(".viewer-waterfall__sample");
        if (!sampleEl) continue;
        void renderLineBitmap(
          font.path,
          font.faceIndex,
          sampleText,
          sizePx,
          color,
          axesSnapshot,
          true,
          allowFallback,
          clipWidth,
        )
          .then(async (res) => {
            const { img, ready } = createBitmapImg(res.url, res.dpr, sizePx);
            await ready;
            if (seq !== renderSeq || !sampleEl.isConnected) return;
            releasePreviewImages(sampleEl);
            sampleEl.replaceChildren(img);
          })
          .catch(() => undefined);
      }
      return;
    }

    // 非 live 渲染：在离屏节点中完整构建并解码所有 PNG，完成后整帧原子替换，
    // 快速字体在 180ms 内直接无缝切换；慢速字体超过 180ms 自动浮现加载提示。
    if (!options.managedLoading) {
      beginLoadingIndicator(false);
    }

    const specimenTask = Promise.all(
      SPECIMEN_LINES.map((lineText, idx) =>
        renderLineBitmap(
          font.path,
          font.faceIndex,
          lineText,
          SPECIMEN_SIZE_PX,
          color,
          axesSnapshot,
          false,
          false,
          clipWidth,
        )
          .then(async (res) => {
            const { img, ready } = createBitmapImg(res.url, res.dpr, SPECIMEN_SIZE_PX);
            await ready;
            return { ok: true as const, idx, img, noOutlines: false };
          })
          .catch((err: unknown) => ({
            ok: false as const,
            idx,
            noOutlines: String(err).includes("NO_VECTOR_OUTLINES"),
          })),
      ),
    ).then(async (results) => {
      if (results.some((item) => item.noOutlines)) {
        return {
          lines: [] as Array<{ img: HTMLImageElement; text: string; fallback: boolean }>,
          noOutlines: true,
        };
      }
      const lines: Array<{ img: HTMLImageElement; text: string; fallback: boolean }> = [];
      for (const item of results) {
        if (item.ok) {
          lines.push({ img: item.img, text: SPECIMEN_LINES[item.idx], fallback: false });
        }
      }
      if (lines.length === 0) {
        // 符号或纯非拉丁字体：回退到 cmap 采样字符
        try {
          const res = await renderLineBitmap(
            font.path,
            font.faceIndex,
            SPECIMEN_LINES[0],
            SPECIMEN_SIZE_PX,
            color,
            axesSnapshot,
            false,
            true,
            clipWidth,
          );
          const { img, ready } = createBitmapImg(res.url, res.dpr, SPECIMEN_SIZE_PX);
          await ready;
          lines.push({ img, text: SPECIMEN_LINES[0], fallback: true });
        } catch (err: unknown) {
          if (String(err).includes("NO_VECTOR_OUTLINES")) {
            return { lines: [], noOutlines: true };
          }
        }
      }
      return { lines, noOutlines: false };
    });

    const waterfallTask = Promise.all(
      WATERFALL_SIZES.map((size) => {
        const sizePx = size * PT_TO_PX;
        return renderLineBitmap(
          font.path,
          font.faceIndex,
          sampleText,
          sizePx,
          color,
          axesSnapshot,
          false,
          allowFallback,
          clipWidth,
        )
          .then(async (res) => {
            const { img, ready } = createBitmapImg(res.url, res.dpr, sizePx);
            await ready;
            return { ok: true as const, size, img };
          })
          .catch((err: unknown) => {
            const textErr = String(err);
            return {
              ok: false as const,
              size,
              noOutlines: textErr.includes("NO_VECTOR_OUTLINES"),
              noGlyphs: textErr.includes("NO_GLYPHS"),
            };
          });
      }),
    );

    void Promise.all([specimenTask, waterfallTask]).then(([specimenRes, waterfallRes]) => {
      if (seq !== renderSeq) return;

      const frag = document.createDocumentFragment();
      frag.appendChild(buildMetaHeader(font));

      const hasNoOutlines =
        specimenRes.noOutlines || waterfallRes.some((item) => !item.ok && item.noOutlines);
      const hasNoGlyphs = !hasNoOutlines && waterfallRes.some((item) => !item.ok && item.noGlyphs);

      if (hasNoOutlines) {
        frag.appendChild(el("div", "viewer-notice", t("viewer.noVectorOutlines")));
      } else {
        if (specimenRes.lines.length > 0) {
          const specimenBox = el("section", "viewer-specimen");
          for (const line of specimenRes.lines) {
            const lineEl = el("div", "viewer-specimen__line");
            lineEl.dataset.text = line.text;
            lineEl.dataset.fallback = String(line.fallback);
            lineEl.appendChild(line.img);
            specimenBox.appendChild(lineEl);
          }
          frag.appendChild(specimenBox);
        }

        const waterfallBox = el("section", "viewer-waterfall");
        if (hasNoGlyphs) {
          waterfallBox.appendChild(el("div", "viewer-notice", t("preview.noChars")));
        } else {
          for (const item of waterfallRes) {
            const row = el("div", "viewer-waterfall__row");
            row.dataset.size = String(item.size);
            const sampleEl = el("div", "viewer-waterfall__sample");
            if (item.ok) {
              sampleEl.appendChild(item.img);
            } else {
              sampleEl.appendChild(
                el("span", "viewer-waterfall__error", t("detail.previewFailedFallback")),
              );
            }
            row.append(el("span", "viewer-waterfall__size", String(item.size)), sampleEl);
            waterfallBox.appendChild(row);
          }
        }
        frag.appendChild(waterfallBox);
      }

      hideLoadingIndicator();
      hasRenderedFont = true;
      const commit = pendingCommit;
      clearPendingRender();
      commit?.();
      releasePreviewImages(dom.canvas);
      dom.canvas.replaceChildren(frag);
      if (options.resetScroll) dom.canvas.scrollTop = 0;
      refreshOverlayScrollbar(dom.canvas);
    });
  };

  const renderSidebarDetail = (): void => {
    const content = dom.sidebarContent;
    for (const sc of content.querySelectorAll<HTMLElement>(".viewer-sidebar__scroll, .viewer-dir-list")) {
      detachOverlayScrollbar(sc);
    }
    content.replaceChildren();

    const font = currentFont;
    if (!font) {
      const empty = el("div", "detail__empty");
      empty.appendChild(el("div", "detail__empty-hint", t("viewer.detailEmpty")));
      content.appendChild(empty);
      return;
    }

    const scroll = el("div", "viewer-sidebar__scroll");

    const fontRows: HTMLElement[] = [
      kvRow(t("detail.family"), font.family || font.fileName),
    ];
    if (font.variable) {
      fontRows.push(kvRow(t("viewer.style"), t("list.styleVariable")));
    } else if (font.style) {
      fontRows.push(kvRow(t("viewer.style"), font.style));
    }
    fontRows.push(
      kvRow(t("detail.fullName"), font.fullName || font.displayName),
      kvRow(t("detail.format"), formatFontFormat(font.format, font.fileName)),
      kvRow(t("detail.outlineType"), formatFontOutline(font.outline)),
      kvRow(
        t("detail.language"),
        font.languages.length > 0 ? languageList(font.languages) : t("language.unknown"),
      ),
      kvRow(t("detail.features"), formatFontFeatures([font])),
    );
    if (font.version) fontRows.push(kvRow(t("detail.version"), font.version));
    if (font.copyright) fontRows.push(kvRow(t("detail.copyright"), font.copyright));
    fontRows.push(kvRow(t("detail.signature"), formatFontSignature(font.signed)));
    if (singleMode || font.alreadyInstalled) {
      fontRows.push(kvRow(t("detail.installedAt"), formatDateTime(font.created || font.modified)));
    }
    scroll.appendChild(detailSection(t("detail.sectionFont"), fontRows));

    scroll.appendChild(
      detailSection(t("detail.sectionFile"), [
        kvRow(t("detail.fileName"), font.fileName, true),
        kvRow(t("detail.path"), font.path, true),
        kvRow(t("detail.size"), formatBytes(font.size)),
        kvRow(t("detail.createdAt"), formatDateTime(font.created)),
        kvRow(t("detail.modifiedAt"), formatDateTime(font.modified)),
      ]),
    );

    const actionWrap = el("div", "viewer-detail-actions");
    const revealBtn = el("button", "btn btn--solid viewer-detail-reveal") as HTMLButtonElement;
    revealBtn.type = "button";
    revealBtn.append(icon("folder-open-filled", "btn__icon"), el("span", "", t("detail.reveal")));
    revealBtn.addEventListener("click", () => {
      void api.revealPath(font.path).catch((err) => {
        host.showAlert(t("dialog.errorTitle"), errorText(err));
      });
    });
    actionWrap.appendChild(revealBtn);
    scroll.appendChild(actionWrap);

    content.appendChild(scroll);
    attachOverlayScrollbar(scroll);
    requestAnimationFrame(() => refreshOverlayScrollbar(scroll));
  };

  const scrollDirRowIntoView = (list: HTMLElement, activeRow: HTMLElement): void => {
    const listRect = list.getBoundingClientRect();
    const rowRect = activeRow.getBoundingClientRect();
    if (listRect.height <= 0) return;
    if (rowRect.top < listRect.top) {
      list.scrollTop += rowRect.top - listRect.top;
    } else if (rowRect.bottom > listRect.bottom) {
      list.scrollTop += rowRect.bottom - listRect.bottom;
    }
  };

  const formatDirectoryCount = (): string =>
    t("viewer.dirCount", {
      current: activeIndex >= 0 ? activeIndex + 1 : 0,
      total: entries.length,
    });

  /** 同文件夹切换字体时原地更新选中项与计数，避免大型文件夹重复重建全部 DOM 与滚动条。 */
  const updateDirectorySelection = (scrollToActive = false): boolean => {
    const list = dom.sidebarContent.querySelector<HTMLElement>(".viewer-dir-list");
    if (!list || list.dataset.directory !== directory) return false;
    const countEl = dom.sidebarContent.querySelector<HTMLElement>(".viewer-dir-head__count");
    if (countEl) {
      countEl.textContent = formatDirectoryCount();
    }
    const items = list.querySelectorAll<HTMLElement>(".viewer-dir-item");
    if (items.length !== entries.length) return false;
    let activeRow: HTMLElement | null = null;
    items.forEach((item, idx) => {
      const selected = idx === activeIndex;
      item.classList.toggle("is-selected", selected);
      if (selected) activeRow = item;
    });
    if (scrollToActive && activeRow) {
      scrollDirRowIntoView(list, activeRow);
      refreshOverlayScrollbar(list);
    }
    return true;
  };

  const renderSidebarDirectory = (scrollToActive = false, forceRebuild = false): void => {
    if (!forceRebuild && updateDirectorySelection(scrollToActive)) return;
    const content = dom.sidebarContent;
    for (const sc of content.querySelectorAll<HTMLElement>(".viewer-sidebar__scroll, .viewer-dir-list")) {
      detachOverlayScrollbar(sc);
    }
    content.replaceChildren();

    if (entries.length === 0) {
      const empty = el("div", "detail__empty");
      empty.appendChild(el("div", "detail__empty-hint", t("viewer.dirEmpty")));
      content.appendChild(empty);
      return;
    }

    const head = el("div", "viewer-dir-head");
    const nameEl = el("span", "viewer-dir-head__name", directoryName || directory);
    nameEl.title = directory;
    const countEl = el(
      "span",
      "viewer-dir-head__count",
      formatDirectoryCount(),
    );
    const openDirBtn = el("button", "icon-btn viewer-dir-head__btn") as HTMLButtonElement;
    openDirBtn.type = "button";
    openDirBtn.title = t("viewer.revealFolder");
    openDirBtn.setAttribute("aria-label", t("viewer.revealFolder"));
    openDirBtn.appendChild(icon("folder-open-filled"));
    openDirBtn.addEventListener("click", () => {
      if (!directory) return;
      void api.revealPath(directory).catch((err) => {
        host.showAlert(t("dialog.errorTitle"), errorText(err));
      });
    });
    head.append(openDirBtn, nameEl, countEl);
    content.appendChild(head);

    const list = el("div", "viewer-dir-list");
    list.dataset.directory = directory;
    let activeRow: HTMLElement | null = null;
    entries.forEach((entry, idx) => {
      const classes = ["viewer-dir-item"];
      if (idx === activeIndex) classes.push("is-selected");
      const item = el("button", classes.join(" ")) as HTMLButtonElement;
      item.type = "button";
      item.dataset.path = entry.path;
      const cachedName = fontNameCache.get(entry.path);
      if (cachedName) {
        item.title = cachedName;
      } else {
        item.addEventListener("mouseenter", () => {
          if (fontNameCache.has(entry.path)) {
            item.title = fontNameCache.get(entry.path)!;
            return;
          }
          if (fontNamePending.has(entry.path)) return;
          fontNamePending.add(entry.path);
          void api
            .peekViewerFontName(entry.path)
            .then((name) => {
              const label = name || entry.fileName;
              fontNameCache.set(entry.path, label);
              if (item.isConnected) item.title = label;
            })
            .catch(() => undefined)
            .finally(() => {
              fontNamePending.delete(entry.path);
            });
        });
      }
      item.append(
        el("span", "viewer-dir-item__name", entry.fileName),
        el("span", "viewer-dir-item__ext", entry.ext),
      );
      item.addEventListener("click", () => {
        if (idx === activeIndex) return;
        void selectDirIndex(idx);
      });
      if (idx === activeIndex) activeRow = item;
      list.appendChild(item);
    });

    content.appendChild(list);
    attachOverlayScrollbar(list);
    requestAnimationFrame(() => {
      if (scrollToActive && activeRow) {
        scrollDirRowIntoView(list, activeRow);
      }
      refreshOverlayScrollbar(list);
    });
  };

  const renderSidebar = (scrollToActive = false, forceRebuild = false): void => {
    dom.tabDir.hidden = singleMode;
    if (singleMode && activeTab === "directory") {
      activeTab = "detail";
    }
    dom.tabDetail.classList.toggle("is-active", activeTab === "detail");
    dom.tabDetail.setAttribute("aria-selected", String(activeTab === "detail"));
    dom.tabDir.classList.toggle("is-active", activeTab === "directory");
    dom.tabDir.setAttribute("aria-selected", String(activeTab === "directory"));

    if (activeTab === "detail") {
      renderSidebarDetail();
    } else {
      renderSidebarDirectory(scrollToActive, forceRebuild);
    }
  };

  const prefetchDirectoryFontNames = (dirEntries: ViewerDirEntry[]): void => {
    // 超大型目录（如 C:\Windows\Fonts）跳过启动批量预读，改为悬停条目时按需读取
    if (dirEntries.length > 80) return;
    const missing = dirEntries
      .map((entry) => entry.path)
      .filter((path) => !fontNameCache.has(path));
    if (missing.length === 0) return;
    void api
      .peekViewerFontNames(missing)
      .then((pairs) => {
        if (pairs.length === 0) return;
        const map = new Map<string, string>(pairs);
        for (const [path, name] of map) {
          fontNameCache.set(path, name);
        }
        for (const item of dom.sidebarContent.querySelectorAll<HTMLElement>(".viewer-dir-item")) {
          const p = item.dataset.path;
          if (!p) continue;
          const label = map.get(p);
          if (label) item.title = label;
        }
      })
      .catch(() => undefined);
  };

  const applyOpenedResult = (result: ViewerOpenResult): void => {
    const nextAxes = defaultAxes(result.font);
    fontNameCache.set(result.font.path, result.font.displayName);
    closeAxesPopover();
    renderPreviewContent(false, {
      resetScroll: true,
      managedLoading: true,
      font: result.font,
      axes: nextAxes,
      onCommit: () => {
        const wasSingle = singleMode;
        singleMode = result.singleMode;
        if (singleMode) {
          activeTab = "detail";
        } else if (wasSingle) {
          activeTab = "directory";
        }
        directory = result.directory;
        directoryName = result.directoryName;
        entries = result.entries;
        activeIndex = result.activeIndex;
        committedIndex = result.activeIndex;
        currentFont = result.font;
        axisValues = nextAxes;
        syncTitle();
        syncToolbar();
        renderSidebar(true, true);
        if (!singleMode) {
          prefetchDirectoryFontNames(result.entries);
        }
      },
    });
  };

  const selectDirIndex = async (idx: number): Promise<void> => {
    if (idx < 0 || idx >= entries.length) return;
    const seq = ++loadSeq;
    renderSeq += 1;
    clearPendingRender();
    window.clearTimeout(inputDebounce);
    window.clearTimeout(resizeDebounce);
    const target = entries[idx];
    activeIndex = idx;
    closeDropdown();
    closeAxesPopover();
    closePreviewPopover();
    if (activeTab === "directory") renderSidebarDirectory(true);
    beginLoadingIndicator(false);

    try {
      const info = await api.inspectViewerFont(target.path, 0);
      if (seq !== loadSeq) return;
      const nextAxes = defaultAxes(info);
      fontNameCache.set(info.path, info.displayName);
      renderPreviewContent(false, {
        resetScroll: true,
        managedLoading: true,
        font: info,
        axes: nextAxes,
        onCommit: () => {
          committedIndex = idx;
          currentFont = info;
          axisValues = nextAxes;
          syncTitle();
          syncToolbar();
          renderSidebar(true);
        },
      });
    } catch (err) {
      if (seq !== loadSeq) return;
      clearPendingRender();
      hideLoadingIndicator();
      activeIndex = committedIndex;
      syncToolbar();
      if (!hasRenderedFont) {
        if (currentFont) renderPreviewContent(false);
        else renderEmptyCanvas();
      }
      renderSidebar(false);
      host.showAlert(t("dialog.errorTitle"), errorText(err));
    }
  };

  const switchFace = async (path: string, faceIndex: number): Promise<void> => {
    const seq = ++loadSeq;
    renderSeq += 1;
    clearPendingRender();
    window.clearTimeout(inputDebounce);
    window.clearTimeout(resizeDebounce);
    closeDropdown();
    closeAxesPopover();
    closePreviewPopover();
    beginLoadingIndicator(false);
    try {
      const info = await api.inspectViewerFont(path, faceIndex);
      if (seq !== loadSeq) return;
      const nextAxes = defaultAxes(info);
      renderPreviewContent(false, {
        resetScroll: false,
        managedLoading: true,
        font: info,
        axes: nextAxes,
        onCommit: () => {
          currentFont = info;
          axisValues = nextAxes;
          syncTitle();
          syncToolbar();
          if (activeTab === "detail") renderSidebarDetail();
        },
      });
    } catch (err) {
      if (seq !== loadSeq) return;
      clearPendingRender();
      hideLoadingIndicator();
      syncToolbar();
      if (!hasRenderedFont) {
        if (currentFont) renderPreviewContent(false);
        else renderEmptyCanvas();
      }
      host.showAlert(t("dialog.errorTitle"), errorText(err));
    }
  };

  const openPath = async (
    path: string,
    options?: { single?: boolean; faceIndex?: number },
  ): Promise<void> => {
    const seq = ++loadSeq;
    renderSeq += 1;
    clearPendingRender();
    window.clearTimeout(inputDebounce);
    window.clearTimeout(resizeDebounce);
    closeDropdown();
    closeAxesPopover();
    closePreviewPopover();
    beginLoadingIndicator(false);
    try {
      const result = await api.openViewerTarget(path, options);
      if (seq !== loadSeq) return;
      applyOpenedResult(result);
    } catch (err) {
      if (seq !== loadSeq) return;
      clearPendingRender();
      hideLoadingIndicator();
      syncToolbar();
      if (!hasRenderedFont) {
        if (currentFont) renderPreviewContent(false);
        else renderEmptyCanvas();
      }
      const msg = errorText(err);
      const readable = msg.includes("VIEWER_EMPTY_FOLDER")
        ? t("viewer.emptyFolderError")
        : msg.includes("VIEWER_UNSUPPORTED_FILE")
          ? t("viewer.unsupportedError")
          : msg;
      host.showAlert(t("dialog.errorTitle"), readable);
    }
  };

  const pickerLabels = () => ({
    fontTitle: t("viewer.dialogFontTitle"),
    folderTitle: t("viewer.dialogFolderTitle"),
    fontFiles: t("viewer.filterFontFiles"),
    allFiles: t("export.allFiles"),
  });

  const pickAndOpenFont = async (): Promise<void> => {
    if (pickerBusy) return;
    pickerBusy = true;
    try {
      const picked = await api.pickViewerFont(pickerLabels());
      if (picked) await openPath(picked);
    } catch (err) {
      host.showAlert(t("dialog.errorTitle"), errorText(err));
    } finally {
      pickerBusy = false;
    }
  };

  const pickAndOpenFolder = async (): Promise<void> => {
    if (pickerBusy) return;
    pickerBusy = true;
    try {
      const picked = await api.pickViewerFolder(pickerLabels());
      if (picked) await openPath(picked);
    } catch (err) {
      host.showAlert(t("dialog.errorTitle"), errorText(err));
    } finally {
      pickerBusy = false;
    }
  };

  const themeIconFor = (mode: ThemeMode): IconName => {
    if (mode === "light") return "sun";
    if (mode === "dark") return "moon";
    return "light-dark";
  };

  const openTopMenu = (): void => {
    if (isContextMenuOpen(dom.menuBtn)) {
      closeContextMenu();
      return;
    }
    closeAxesPopover();
    closePreviewPopover();

    const activeMode = host.getThemeMode();
    const items: MenuItem[] = [
      {
        label: t("viewer.openFont"),
        icon: "document",
        run: () => void pickAndOpenFont(),
      },
      {
        label: t("viewer.openFolder"),
        icon: "folder",
        run: () => void pickAndOpenFolder(),
      },
      {
        label: t("viewer.themeMode"),
        icon: themeIconFor(activeMode),
        dividerBefore: true,
        children: [
          {
            label: t("theme.dark"),
            checked: activeMode === "dark",
            run: () => host.setThemeMode("dark"),
          },
          {
            label: t("theme.light"),
            checked: activeMode === "light",
            run: () => host.setThemeMode("light"),
          },
          {
            label: t("theme.system"),
            checked: activeMode === "system",
            run: () => host.setThemeMode("system"),
          },
        ],
      },
      {
        label: t("viewer.launchMain"),
        icon: "fontfox-mark",
        run: () => {
          void api.launchMainApp().catch((err) => {
            const msg = errorText(err);
            host.showAlert(
              t("dialog.errorTitle"),
              msg.includes("MAIN_APP_NOT_FOUND") ? t("viewer.mainAppMissing") : msg,
            );
          });
        },
      },
    ];

    const rect = dom.menuBtn.getBoundingClientRect();
    dom.menuBtn.classList.add("is-open");
    dom.menuBtn.setAttribute("aria-expanded", "true");
    openContextMenu(items, rect.right, rect.bottom + 4, {
      alignRight: true,
      anchor: dom.menuBtn,
      onClose: () => {
        dom.menuBtn.classList.remove("is-open");
        dom.menuBtn.setAttribute("aria-expanded", "false");
      },
    });
  };

  const buildAxisSlider = (axis: FontAxis): HTMLElement => {
    const row = el("div", "detail__weight");
    const head = el("div", "detail__weight-head");
    const label = axisLabel(axis.tag);
    head.appendChild(el("span", "detail__weight-label", label));

    const min = axis.min;
    const max = axis.max;
    const step = axisStep(axis);
    let current = axisValues[axis.tag] ?? axis.default;
    let frame = 0;
    let dragging = false;

    const slider = el("div", "detail__slider");
    slider.tabIndex = 0;
    slider.setAttribute("role", "slider");
    slider.setAttribute("aria-label", label);
    slider.setAttribute("aria-valuemin", String(min));
    slider.setAttribute("aria-valuemax", String(max));

    const track = el("div", "detail__slider-track");
    const fill = el("div", "detail__slider-fill");
    const thumb = el("div", "detail__slider-thumb");
    track.append(fill, thumb);
    slider.appendChild(track);

    const valueEl = el("span", "detail__weight-value", axisText(current, step));
    head.appendChild(valueEl);
    row.append(head, slider);

    const round = (next: number): number =>
      Math.max(min, Math.min(max, Math.round((next - min) / step) * step + min));

    const syncView = (): void => {
      const percent = max > min ? ((current - min) / (max - min)) * 100 : 0;
      slider.style.setProperty("--fill", `${percent}%`);
      slider.setAttribute("aria-valuenow", String(current));
    };

    const setValue = (next: number, live: boolean): void => {
      const clamped = round(next);
      if (clamped === current && live) return;
      current = clamped;
      axisValues[axis.tag] = current;
      valueEl.textContent = axisText(current, step);
      syncView();
      if (live) {
        if (frame) return;
        frame = requestAnimationFrame(() => {
          frame = 0;
          if (!slider.isConnected || !axesPopover) return;
          renderPreviewContent(true);
        });
      } else {
        if (frame) {
          cancelAnimationFrame(frame);
          frame = 0;
        }
        if (!slider.isConnected || !axesPopover) return;
        renderPreviewContent(false);
      }
    };

    const setFromPointer = (clientX: number, jump: boolean): void => {
      if (!jump) return;
      const rect = track.getBoundingClientRect();
      const ratio = rect.width > 0 ? (clientX - rect.left) / rect.width : 0;
      setValue(min + ratio * (max - min), true);
    };

    const startDrag = (event: PointerEvent, jump: boolean): void => {
      if (event.button !== 0) return;
      event.preventDefault();
      dragging = true;
      slider.classList.add("is-dragging");
      slider.setPointerCapture(event.pointerId);
      setFromPointer(event.clientX, jump);
    };

    const endDrag = (): void => {
      if (!dragging) return;
      dragging = false;
      slider.classList.remove("is-dragging");
      if (frame) {
        cancelAnimationFrame(frame);
        frame = 0;
      }
      if (!slider.isConnected || !axesPopover) return;
      renderPreviewContent(false);
    };

    track.addEventListener("pointerdown", (event) => startDrag(event, true));
    thumb.addEventListener("pointerdown", (event) => {
      event.stopPropagation();
      startDrag(event, false);
    });
    slider.addEventListener("pointermove", (event) => {
      if (dragging) setFromPointer(event.clientX, true);
    });
    slider.addEventListener("pointerup", endDrag);
    slider.addEventListener("pointercancel", endDrag);
    slider.addEventListener("lostpointercapture", endDrag);
    slider.addEventListener("keydown", (event) => {
      let next = current;
      switch (event.key) {
        case "ArrowLeft":
        case "ArrowDown":
          next -= step;
          break;
        case "ArrowRight":
        case "ArrowUp":
          next += step;
          break;
        case "Home":
          next = min;
          break;
        case "End":
          next = max;
          break;
        case "PageDown":
          next -= step * 10;
          break;
        case "PageUp":
          next += step * 10;
          break;
        default:
          return;
      }
      event.preventDefault();
      setValue(next, false);
    });

    current = round(current);
    axisValues[axis.tag] = current;
    valueEl.textContent = axisText(current, step);
    syncView();
    return row;
  };

  const openAxesPopover = (): void => {
    if (!currentFont) return;
    if (axesPopover) {
      closeAxesPopover();
      return;
    }
    closeContextMenu();
    closePreviewPopover();
    const font = currentFont;
    const panel = el("div", "axes-popover");
    panel.setAttribute("role", "dialog");
    panel.setAttribute("aria-label", t("detail.axes"));

    const head = el("div", "axes-popover__head");
    head.appendChild(el("span", "axes-popover__title", t("detail.axes")));
    const reset = el("button", "btn btn--icon axes-popover__reset") as HTMLButtonElement;
    reset.type = "button";
    reset.title = t("detail.resetAxes");
    reset.setAttribute("aria-label", t("detail.resetAxes"));
    reset.appendChild(icon("reset", "btn__icon"));
    reset.addEventListener("click", () => {
      axisValues = defaultAxes(font);
      renderPreviewContent(false);
      closeAxesPopover(true);
      openAxesPopover();
    });
    head.appendChild(reset);
    panel.appendChild(head);

    for (const axis of axesOf(font)) {
      panel.appendChild(buildAxisSlider(axis));
    }

    document.body.appendChild(panel);
    attachOverlayScrollbar(panel);

    const rect = dom.axesBtn.getBoundingClientRect();
    const width = 268;
    panel.style.width = `${width}px`;
    const left = Math.max(8, Math.min(window.innerWidth - width - 8, rect.left));
    const top = Math.round(rect.bottom + 4);
    panel.style.left = `${Math.round(left)}px`;
    panel.style.top = `${top}px`;
    panel.style.maxHeight = `${Math.min(420, Math.max(120, window.innerHeight - top - 8))}px`;

    dom.axesBtn.classList.add("is-open");
    dom.axesBtn.setAttribute("aria-expanded", "true");

    const onOutside = (event: PointerEvent): void => {
      const target = event.target as Node | null;
      if (panel.contains(target) || dom.axesBtn.contains(target)) return;
      if (target instanceof Element && target.closest(".ovl-scroll")) return;
      closeAxesPopover();
    };
    const onKey = (event: KeyboardEvent): void => {
      if (event.key !== "Escape") return;
      event.preventDefault();
      event.stopPropagation();
      closeAxesPopover();
      dom.axesBtn.focus();
    };
    const onResize = (): void => closeAxesPopover();
    document.addEventListener("pointerdown", onOutside, true);
    document.addEventListener("keydown", onKey, true);
    window.addEventListener("resize", onResize);
    axesCleanup = () => {
      document.removeEventListener("pointerdown", onOutside, true);
      document.removeEventListener("keydown", onKey, true);
      window.removeEventListener("resize", onResize);
    };
    axesPopover = panel;
  };

  const openPreviewPopover = (): void => {
    if (!currentFont) return;
    if (previewPopover) {
      closePreviewPopover();
      return;
    }
    closeContextMenu();
    closeAxesPopover();

    const panel = el("div", "viewer-preview-popover");
    panel.setAttribute("role", "dialog");
    panel.setAttribute("aria-label", t("toolbar.previewLabel"));

    const field = el("div", "viewer-preview-popover__field");
    const input = document.createElement("input");
    input.className = "input viewer-preview-popover__input";
    input.type = "text";
    input.placeholder = t("toolbar.previewInput");
    input.maxLength = 512;
    input.spellcheck = false;
    input.setAttribute("aria-label", t("toolbar.previewLabel"));
    input.value = previewText;

    const clearBtn = el("button", "field__clear") as HTMLButtonElement;
    clearBtn.type = "button";
    clearBtn.hidden = previewText.length === 0;
    clearBtn.setAttribute("aria-label", t("toolbar.clearPreview"));
    clearBtn.appendChild(icon("close"));

    host.bindInputMenu(input);

    const syncClear = (): void => {
      clearBtn.hidden = input.value.length === 0;
      syncPreviewButton();
    };

    input.addEventListener("input", () => {
      previewText = input.value;
      syncClear();
      window.clearTimeout(inputDebounce);
      inputDebounce = window.setTimeout(() => renderPreviewContent(false), 100);
    });

    input.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        event.preventDefault();
        if (inputDebounce) {
          window.clearTimeout(inputDebounce);
          inputDebounce = 0;
          renderPreviewContent(false);
        }
        closePreviewPopover();
        dom.previewBtn.focus();
      }
    });

    clearBtn.addEventListener("click", () => {
      previewText = "";
      input.value = "";
      syncClear();
      window.clearTimeout(inputDebounce);
      inputDebounce = 0;
      input.focus();
      renderPreviewContent(false);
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
    const onResize = (): void => closePreviewPopover();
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
  };

  // ── 事件绑定 ─────────────────────────────────────────────────────

  dom.menuBtn.addEventListener("click", openTopMenu);

  // 窗口拉宽或收起侧栏后若画布宽度超过上次栅格化裁剪宽度，补绘新露出的字形
  const scheduleWidthCheck = (): void => {
    if (!currentFont || currentFont.format === "Raster" || !hasRenderedFont) return;
    window.clearTimeout(resizeDebounce);
    resizeDebounce = window.setTimeout(() => {
      const needed = Math.max(480, Math.ceil((dom.canvas.clientWidth || 800) + 64));
      if (needed > lastClipWidth + 32) {
        renderPreviewContent(false, { managedLoading: true });
      }
    }, 180);
  };

  const canvasObserver = new ResizeObserver(scheduleWidthCheck);
  canvasObserver.observe(dom.canvas);

  const toolbarObserver = new ResizeObserver(() => syncPreviewLayout());
  toolbarObserver.observe(dom.toolbar);

  host.bindInputMenu(dom.previewInput);
  dom.previewInput.addEventListener("input", () => {
    previewText = dom.previewInput.value;
    syncPreviewButton();
    window.clearTimeout(inputDebounce);
    inputDebounce = window.setTimeout(() => renderPreviewContent(false), 100);
  });
  dom.previewInput.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      event.preventDefault();
      dom.previewInput.blur();
    } else if (event.key === "Enter") {
      if (inputDebounce) {
        window.clearTimeout(inputDebounce);
        inputDebounce = 0;
        renderPreviewContent(false);
      }
    }
  });
  dom.previewClear.addEventListener("click", () => {
    previewText = "";
    dom.previewInput.value = "";
    syncPreviewButton();
    window.clearTimeout(inputDebounce);
    inputDebounce = 0;
    dom.previewInput.focus();
    renderPreviewContent(false);
  });

  const setSidebarOpen = (open: boolean): void => {
    if (sidebarOpen === open) return;
    sidebarOpen = open;
    syncSidebarVisibility(true);
    syncPreviewLayout();
    host.onSidebarOpenChange(open);
  };

  dom.sidebar.addEventListener("transitionend", () => {
    refreshAllOverlayScrollbars();
  });
  dom.sidebarOpenBtn.addEventListener("animationend", () => {
    dom.sidebarOpenBtn.classList.remove("is-entering");
  });
  dom.sidebarOpenBtn.addEventListener("click", () => setSidebarOpen(true));
  dom.sidebarCloseBtn.addEventListener("click", () => setSidebarOpen(false));

  dom.tabDetail.addEventListener("click", () => {
    if (activeTab === "detail") return;
    activeTab = "detail";
    renderSidebar(false);
  });

  dom.tabDir.addEventListener("click", () => {
    if (singleMode || activeTab === "directory") return;
    activeTab = "directory";
    renderSidebar(true);
  });

  dom.installBtn.addEventListener("click", () => {
    if (!currentFont || !currentFont.installable || singleMode) return;
    void api.launchInstaller([currentFont.path]).catch((err) => {
      const msg = errorText(err);
      host.showAlert(
        t("dialog.errorTitle"),
        msg.includes("INSTALLER_NOT_FOUND") ? t("install.moduleMissing") : msg,
      );
    });
  });

  dom.axesBtn.addEventListener("click", openAxesPopover);
  dom.previewBtn.addEventListener("click", openPreviewPopover);

  dom.prevBtn.addEventListener("click", () => {
    if (activeIndex > 0) void selectDirIndex(activeIndex - 1);
  });

  dom.nextBtn.addEventListener("click", () => {
    if (activeIndex >= 0 && activeIndex < entries.length - 1) {
      void selectDirIndex(activeIndex + 1);
    }
  });

  document.addEventListener("keydown", (event) => {
    if (host.hasOpenModal() || isContextMenuOpen() || isDropdownOpen() || axesPopover || previewPopover) return;
    const mod = event.ctrlKey || event.metaKey;
    if (mod && !event.altKey && event.key.toLowerCase() === "o") {
      event.preventDefault();
      if (event.shiftKey) {
        void pickAndOpenFolder();
      } else {
        void pickAndOpenFont();
      }
      return;
    }

    const activeEl = document.activeElement;
    const inInput =
      activeEl instanceof HTMLInputElement ||
      activeEl instanceof HTMLTextAreaElement ||
      (activeEl instanceof HTMLElement && activeEl.isContentEditable);
    if (inInput) return;

    if (!singleMode && !mod && !event.altKey && !event.shiftKey) {
      if (event.key === "ArrowLeft" && activeIndex > 0) {
        event.preventDefault();
        void selectDirIndex(activeIndex - 1);
      } else if (event.key === "ArrowRight" && activeIndex >= 0 && activeIndex < entries.length - 1) {
        event.preventDefault();
        void selectDirIndex(activeIndex + 1);
      }
    }
  });

  syncTitle();
  syncSidebarVisibility();
  syncToolbar();
  renderEmptyCanvas();
  renderSidebar(false);
  requestAnimationFrame(() => {
    document.documentElement.dataset.detailReady = "true";
  });

  return {
    openPath,
    showLoading: showLoadingCanvas,
    refreshPreview: () => renderPreviewContent(false),
    isBusy: () => pickerBusy,
    hasFont: () => currentFont !== null,
  };
}
