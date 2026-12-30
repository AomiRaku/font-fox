// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

/**
 * 独立字体查看器（`fontfox-viewer.exe`）前端入口：
 * 负责主题 / Mica / 语言包初始化、无边框窗控、剪贴板右键菜单、原生拖放桥接与弹窗栈管理。
 */

import "./style.css";

import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { readText, writeText } from "@tauri-apps/plugin-clipboard-manager";

import { api, errorText } from "./api";
import { openContextMenu, type MenuItem } from "./contextmenu";
import { icon, mountIcons } from "./icons";
import { initMarquee } from "./marquee";
import { applyStaticTranslations, languageCode, setLanguagePack, t } from "./i18n";
import { el } from "./rows";
import { attachOverlayScrollbar, detachOverlayScrollbar } from "./scrollbar";
import {
  DEFAULT_SETTINGS,
  type ResolvedTheme,
  type Settings,
  type ThemeMode,
  type UpdateInfo,
  type UpdateSource,
} from "./types";
import { mountViewer, type ViewerController } from "./viewer";

const byId = <T extends HTMLElement>(id: string): T =>
  document.getElementById(id) as T;

const appWindow = getCurrentWindow();
const systemTheme = window.matchMedia("(prefers-color-scheme: dark)");

const dom = {
  titlebarUpdate: byId<HTMLButtonElement>("titlebar-update"),
  winMin: byId<HTMLButtonElement>("win-min"),
  winMax: byId<HTMLButtonElement>("win-max"),
  winClose: byId<HTMLButtonElement>("win-close"),
};

let settings: Settings = { ...DEFAULT_SETTINGS };
let nativeTheme: ResolvedTheme | null = null;
let viewer: ViewerController | null = null;
let startupUpdate: UpdateInfo | null = null;
let updateCheckPending = false;

function activeThemeMode(): ThemeMode {
  return settings.viewerFollowTheme ? settings.theme : settings.viewerTheme;
}

function resolveTheme(): ResolvedTheme {
  const mode = activeThemeMode();
  if (mode === "system") {
    return nativeTheme ?? (systemTheme.matches ? "dark" : "light");
  }
  return mode;
}

function applyTheme(): void {
  const mode = activeThemeMode();
  const resolved = resolveTheme();
  document.documentElement.dataset.theme = resolved;
  document.documentElement.dataset.themeMode = mode;
  try {
    localStorage.setItem("fontfox.viewerThemeMode", mode);
  } catch {
    /* localStorage 不可用时不影响主题应用 */
  }
  void appWindow.setTheme(resolved).catch(() => undefined);
}

function applyRowHover(): void {
  document.documentElement.dataset.rowHover = settings.rowHover ? "on" : "off";
}

async function syncWindowMica(): Promise<void> {
  const mode = settings.micaMode === "full" ? "full" : "off";
  if (mode === "off") {
    document.documentElement.dataset.mica = "off";
    try {
      await api.setWindowMica("off", resolveTheme() === "dark");
      await appWindow.setBackgroundColor(resolveTheme() === "dark" ? "#111214" : "#F7F7F8");
    } catch {
      /* 平台不支持时保留纯色背景 */
    }
    return;
  }
  try {
    const supported = await api.micaSupported();
    if (!supported) {
      document.documentElement.dataset.mica = "off";
      await appWindow.setBackgroundColor(resolveTheme() === "dark" ? "#111214" : "#F7F7F8");
      return;
    }
    await api.setWindowMica("full", resolveTheme() === "dark");
    document.documentElement.dataset.mica = "full";
    await appWindow.setBackgroundColor("#00000000");
  } catch {
    document.documentElement.dataset.mica = "off";
  }
}

async function syncMaximizeState(): Promise<void> {
  try {
    const max = await appWindow.isMaximized();
    document.documentElement.dataset.maximized = String(max);
    const label = t(max ? "window.restore" : "window.maximize");
    dom.winMax.title = label;
    dom.winMax.setAttribute("aria-label", label);
  } catch {
    /* 忽略窗口状态查询异常 */
  }
}

let windowRevealed = false;
let revealFallbackTimer = 0;

async function revealWindow(): Promise<void> {
  if (windowRevealed) return;
  windowRevealed = true;
  if (revealFallbackTimer) {
    window.clearTimeout(revealFallbackTimer);
    revealFallbackTimer = 0;
  }
  try {
    const mica = document.documentElement.dataset.mica;
    await appWindow.setBackgroundColor(
      mica === "full"
        ? "#00000000"
        : resolveTheme() === "dark"
          ? "#111214"
          : "#F7F7F8",
    );
  } catch {
    /* 忽略首帧底色设置失败 */
  }
  // 等浏览器提交一帧 DOM 画面后再显示并同步 Win32 窗口尺寸，避免 WebView2 透明空白帧
  await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
  try {
    await api.revealWindow();
  } catch {
    try {
      await appWindow.show();
    } catch {
      /* 窗口已显示 */
    }
  }
}

function hideSplash(): void {
  const splash = document.getElementById("splash");
  if (!splash) return;
  requestAnimationFrame(() => {
    splash.classList.add("is-hidden");
    window.setTimeout(() => splash.remove(), 220);
  });
}

const modalStack: Array<{ overlay: HTMLElement; onEscape?: () => void; prevFocus: HTMLElement | null }> = [];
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

function dismissModal(overlay: HTMLElement): void {
  const idx = modalStack.findIndex((entry) => entry.overlay === overlay);
  const removed = idx >= 0 ? modalStack.splice(idx, 1)[0] : null;
  detachOverlayScrollbar(overlay.querySelector<HTMLElement>(".modal__body"));
  overlay.inert = true;
  overlay.classList.remove("modal--in");
  window.setTimeout(() => overlay.remove(), 140);
  if (removed?.prevFocus?.isConnected) removed.prevFocus.focus();
}

function showAlert(title: string, message: string): void {
  const overlay = el("div", "modal");
  const panel = el("div", "modal__panel");
  const titleId = `viewer-modal-title-${++modalTitleSeq}`;
  panel.setAttribute("role", "dialog");
  panel.setAttribute("aria-modal", "true");
  panel.setAttribute("aria-labelledby", titleId);
  const head = el("div", "modal__head");
  const titleEl = el("span", "modal__title", title);
  titleEl.id = titleId;
  head.appendChild(titleEl);
  panel.appendChild(head);

  const body = el("div", "modal__body");
  attachOverlayScrollbar(body);
  body.appendChild(el("p", "modal__lead", message));
  panel.appendChild(body);

  const footer = el("div", "modal__footer");
  const ok = el("button", "btn btn--primary", t("dialog.ok")) as HTMLButtonElement;
  ok.type = "button";
  const dismiss = (): void => dismissModal(overlay);
  ok.addEventListener("click", dismiss);
  footer.appendChild(ok);
  panel.appendChild(footer);

  overlay.appendChild(panel);
  const dragRegion = el("div", "modal__drag-region");
  dragRegion.setAttribute("data-tauri-drag-region", "");
  overlay.appendChild(dragRegion);

  const prevFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  modalStack.push({ overlay, onEscape: dismiss, prevFocus });
  overlay.style.zIndex = String(100 + (modalStack.length - 1) * 2);
  document.body.appendChild(overlay);
  void overlay.offsetWidth;
  requestAnimationFrame(() => overlay.classList.add("modal--in"));
  ok.focus();
}

function presentViewerModal(
  title: string,
  message: string,
  buildFooter: (
    footer: HTMLElement,
    dismiss: () => void,
    setEscapeGuard: (guard: () => boolean) => void,
  ) => HTMLElement,
): void {
  const overlay = el("div", "modal");
  const panel = el("div", "modal__panel");
  const titleId = `viewer-modal-title-${++modalTitleSeq}`;
  panel.setAttribute("role", "dialog");
  panel.setAttribute("aria-modal", "true");
  panel.setAttribute("aria-labelledby", titleId);
  const head = el("div", "modal__head");
  const titleEl = el("span", "modal__title", title);
  titleEl.id = titleId;
  head.appendChild(titleEl);
  panel.appendChild(head);

  const body = el("div", "modal__body");
  attachOverlayScrollbar(body);
  body.appendChild(el("p", "modal__lead", message));
  panel.appendChild(body);

  const footer = el("div", "modal__footer");
  let canDismiss = (): boolean => true;
  const dismiss = (): void => dismissModal(overlay);
  const focusTarget = buildFooter(footer, dismiss, (guard) => {
    canDismiss = guard;
  });
  panel.appendChild(footer);

  overlay.appendChild(panel);
  const dragRegion = el("div", "modal__drag-region");
  dragRegion.setAttribute("data-tauri-drag-region", "");
  overlay.appendChild(dragRegion);

  const prevFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  modalStack.push({
    overlay,
    onEscape: () => {
      if (canDismiss()) dismiss();
    },
    prevFocus,
  });
  overlay.style.zIndex = String(100 + (modalStack.length - 1) * 2);
  document.body.appendChild(overlay);
  void overlay.offsetWidth;
  requestAnimationFrame(() => overlay.classList.add("modal--in"));
  focusTarget.focus();
}

function showAssocOverriddenDialog(formats: string[]): void {
  const message = t("settings.assocOverriddenHint", { formats: formats.join(" ") });
  presentViewerModal(t("settings.tabFileAssociation"), message, (footer, dismiss) => {
    const openBtn = el(
      "button",
      "btn btn--primary",
      t("settings.assocOpenSystemButton"),
    ) as HTMLButtonElement;
    openBtn.type = "button";
    let settled = false;
    openBtn.addEventListener("click", () => {
      if (settled) return;
      settled = true;
      dismiss();
      void api.openDefaultAppsSettings().catch((err) => {
        showAlert(t("dialog.errorTitle"), errorText(err));
      });
    });
    footer.appendChild(openBtn);
    return openBtn;
  });
}

function showDefaultViewerPrompt(): void {
  presentViewerModal(
    t("viewer.defaultPromptTitle"),
    t("viewer.defaultPromptBody"),
    (footer, dismiss, setEscapeGuard) => {
      let busy = false;
      setEscapeGuard(() => !busy);
      const laterBtn = el(
        "button",
        "btn btn--soft",
        t("viewer.defaultPromptLater"),
      ) as HTMLButtonElement;
      laterBtn.type = "button";
      laterBtn.addEventListener("click", () => {
        if (!busy) dismiss();
      });

      const setBtn = el(
        "button",
        "btn btn--primary",
        t("viewer.defaultPromptSet"),
      ) as HTMLButtonElement;
      setBtn.type = "button";
      setBtn.addEventListener("click", () => {
        if (busy) return;
        busy = true;
        laterBtn.disabled = true;
        setBtn.disabled = true;
        void api
          .setViewerAssociations(t("viewer.title"))
          .then((status) => {
            dismiss();
            if (status.overriddenExts.length > 0) {
              showAssocOverriddenDialog(status.overriddenExts);
            }
          })
          .catch((err) => {
            dismiss();
            showAlert(t("dialog.errorTitle"), errorText(err));
          });
      });

      footer.append(laterBtn, setBtn);
      return setBtn;
    },
  );
}

async function maybePromptDefaultViewer(): Promise<void> {
  const count = await api.recordViewerLaunch().catch(() => 0);
  if (count !== 3) return;
  const status = await api.viewerAssociationStatus().catch(() => null);
  if (!status || status.associatedExts.length > 0) return;
  window.setTimeout(() => {
    if (modalStack.length === 0) {
      showDefaultViewerPrompt();
    }
  }, 220);
}

function localizedUpdateNotes(raw: string): string {
  const log = raw.split(/^\s*\*\*\*\s*$/m)[0] ?? "";
  const parts = log.split(/^\s*---\s*$/m);
  const zh = (parts[0] ?? "").replace(/^\s*中文\s*[:：]\s*/, "").trim();
  const en = (parts[1] ?? "").replace(/^\s*English\s*[:：]\s*/i, "").trim();
  return languageCode().toLowerCase().startsWith("zh") ? zh || en : en || zh;
}

function syncTitlebarUpdate(): void {
  const visible = settings.autoCheckUpdates && startupUpdate !== null;
  dom.titlebarUpdate.hidden = !visible;
  if (!visible || !startupUpdate) return;
  const label = t("update.foundTitle", { version: startupUpdate.latestVersion });
  dom.titlebarUpdate.textContent = label;
  dom.titlebarUpdate.title = t("update.viewHint");
  dom.titlebarUpdate.setAttribute("aria-label", label);
}

async function launchUpdateDownload(update: UpdateInfo): Promise<void> {
  try {
    await api.startUpdateDownload(settings.updateSource, update.latestVersion);
  } catch (err) {
    const msg = errorText(err);
    showAlert(
      t("update.failedTitle"),
      msg.includes("ELEVATOR_NOT_FOUND") ? t("update.elevatorMissing") : msg,
    );
  }
}

function openUpdateDialog2(update: UpdateInfo): void {
  const overlay = el("div", "modal");
  const panel = el("div", "modal__panel");
  const titleId = `viewer-modal-title-${++modalTitleSeq}`;
  panel.setAttribute("role", "dialog");
  panel.setAttribute("aria-modal", "true");
  panel.setAttribute("aria-labelledby", titleId);

  const head = el("div", "modal__head");
  const titleEl = el("span", "modal__title", t("update.newTitle", { version: update.latestVersion }));
  titleEl.id = titleId;
  head.appendChild(titleEl);
  panel.appendChild(head);

  const body = el("div", "modal__body");
  attachOverlayScrollbar(body);
  const notes = el("div", "update__notes");
  notes.textContent = localizedUpdateNotes(update.notes) || t("update.emptyNotes");
  body.appendChild(notes);
  panel.appendChild(body);

  const footer = el("div", "modal__footer");
  const close = el("button", "btn btn--soft", t("update.close")) as HTMLButtonElement;
  close.type = "button";
  const download = el("button", "btn btn--primary", t("update.download")) as HTMLButtonElement;
  download.type = "button";
  footer.append(close, download);
  panel.appendChild(footer);

  overlay.appendChild(panel);
  const dragRegion = el("div", "modal__drag-region");
  dragRegion.setAttribute("data-tauri-drag-region", "");
  overlay.appendChild(dragRegion);

  let settled = false;
  const dismiss = (): void => {
    if (settled) return;
    settled = true;
    dismissModal(overlay);
  };
  close.addEventListener("click", dismiss);
  download.addEventListener("click", () => {
    if (settled) return;
    settled = true;
    dismissModal(overlay);
    void launchUpdateDownload(update);
  });

  const prevFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  modalStack.push({ overlay, onEscape: dismiss, prevFocus });
  overlay.style.zIndex = String(100 + (modalStack.length - 1) * 2);
  document.body.appendChild(overlay);
  void overlay.offsetWidth;
  requestAnimationFrame(() => overlay.classList.add("modal--in"));
  close.focus();
}

async function checkViewerUpdate(): Promise<void> {
  if (!settings.autoCheckUpdates || updateCheckPending) return;
  updateCheckPending = true;
  try {
    const update = await api.checkUpdate(settings.updateSource);
    if (!update) return;
    startupUpdate = update;
    syncTitlebarUpdate();
  } catch {
    /* 启动静默检查失败不提示 */
  } finally {
    updateCheckPending = false;
  }
}

function normalizeLocale(value: string): string {
  return value.trim().toLowerCase().replace(/_/g, "-");
}

async function resolveLanguageId(setting: string): Promise<string> {
  if (setting !== "system") return setting;
  const list = await api.listLanguages().catch(() => []);
  if (list.length === 0) return "zh-cn";

  const locale = (await api.systemLocale().catch(() => "")) || navigator.language;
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

function bindInputMenu(input: HTMLInputElement): void {
  input.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    event.stopPropagation();
    input.focus();
    const start = input.selectionStart ?? 0;
    const end = input.selectionEnd ?? 0;
    const hasSelection = end > start;
    const selectedText = hasSelection ? input.value.slice(start, end) : "";

    const items: MenuItem[] = [
      {
        label: t("ctx.copy"),
        disabled: !hasSelection,
        run: () => {
          if (selectedText) void writeText(selectedText).catch(() => undefined);
        },
      },
      {
        label: t("ctx.cut"),
        disabled: !hasSelection,
        run: () => {
          if (!selectedText) return;
          void writeText(selectedText).catch(() => undefined);
          input.setRangeText("", start, end, "end");
          input.dispatchEvent(new Event("input", { bubbles: true }));
        },
      },
      {
        label: t("ctx.paste"),
        run: () => {
          void readText()
            .then((clip) => {
              if (!clip || !input.isConnected) return;
              const from = Math.min(start, input.value.length);
              const to = Math.min(end, input.value.length);
              const max = input.maxLength > 0 ? input.maxLength : Infinity;
              const remaining = Math.max(0, max - (input.value.length - (to - from)));
              const text = Number.isFinite(remaining) ? clip.slice(0, remaining) : clip;
              input.focus();
              input.setRangeText(text, from, to, "end");
              input.dispatchEvent(new Event("input", { bubbles: true }));
            })
            .catch(() => undefined);
        },
      },
    ];
    openContextMenu(items, event.clientX, event.clientY, { anchor: input });
  });
}

let dropOverlay: HTMLElement | null = null;
let dropHeading: HTMLElement | null = null;
let dropTitle: HTMLElement | null = null;

function showDropOverlay(): void {
  if (!dropOverlay) {
    const overlay = el("div", "drop-overlay");
    overlay.setAttribute("aria-hidden", "true");
    const content = el("div", "drop-overlay__content");
    const heading = el("div", "drop-overlay__heading");
    const title = el("div", "drop-overlay__title");
    content.append(icon("document-info", "drop-overlay__icon"), heading, title);
    overlay.appendChild(content);
    document.body.appendChild(overlay);
    dropOverlay = overlay;
    dropHeading = heading;
    dropTitle = title;
    void overlay.offsetWidth;
  }
  if (dropHeading) dropHeading.textContent = t("viewer.dropTitle");
  if (dropTitle) dropTitle.textContent = t("viewer.dropHint");
  dropOverlay.classList.add("is-visible");
}

function hideDropOverlay(): void {
  dropOverlay?.classList.remove("is-visible");
}

async function boot(): Promise<void> {
  try {
    settings = { ...DEFAULT_SETTINGS, ...(await api.getSettings()) };
  } catch {
    settings = { ...DEFAULT_SETTINGS };
  }

  try {
    const langId = await resolveLanguageId(settings.language);
    let pack = await api.loadLanguage(langId);
    if (Object.keys(pack.entries).length === 0 && langId !== "zh-cn") {
      pack = await api.loadLanguage("zh-cn");
    }
    setLanguagePack(pack);
    document.documentElement.lang = pack.code || "zh-CN";
  } catch {
    /* 缺失语言包时显示键名 */
  }

  applyStaticTranslations();
  mountIcons();
  initMarquee();

  try {
    const label = await api.systemTheme();
    nativeTheme = label === "light" ? "light" : "dark";
  } catch {
    nativeTheme = null;
  }
  applyTheme();
  applyRowHover();
  await syncWindowMica();
  await syncMaximizeState();

  const syncEffectiveTheme = (): void => {
    const prevResolved =
      document.documentElement.dataset.theme === "dark" ? "dark" : "light";
    applyTheme();
    const resolvedChanged = resolveTheme() !== prevResolved;
    if (settings.micaMode === "full" || resolvedChanged) {
      void syncWindowMica();
    }
    if (resolvedChanged) {
      viewer?.refreshPreview();
    }
  };

  const applyThemeChange = (next: ThemeMode, persist: boolean): void => {
    if (settings.viewerFollowTheme) {
      settings.theme = next;
    }
    settings.viewerTheme = next;
    syncEffectiveTheme();
    if (persist) {
      void api.setTheme(next).catch(() => undefined);
    }
  };

  const onSystemThemeUpdated = (): void => {
    applyTheme();
    if (settings.micaMode === "full") void syncWindowMica();
    viewer?.refreshPreview();
  };

  void listen<string>("system-theme", (event) => {
    nativeTheme = event.payload === "light" ? "light" : "dark";
    if (activeThemeMode() === "system") onSystemThemeUpdated();
  });
  void listen<string>("app-theme", (event) => {
    const next: ThemeMode =
      event.payload === "light" || event.payload === "dark" ? event.payload : "system";
    if (settings.theme === next) return;
    settings.theme = next;
    if (settings.viewerFollowTheme) {
      syncEffectiveTheme();
    }
  });
  void listen<string>("app-viewer-theme", (event) => {
    const next: ThemeMode =
      event.payload === "light" || event.payload === "dark" ? event.payload : "system";
    if (settings.viewerTheme === next) return;
    settings.viewerTheme = next;
    if (!settings.viewerFollowTheme) {
      syncEffectiveTheme();
    }
  });
  void listen<boolean>("app-viewer-follow-theme", (event) => {
    const next = Boolean(event.payload);
    if (settings.viewerFollowTheme === next) return;
    settings.viewerFollowTheme = next;
    syncEffectiveTheme();
  });
  void listen<boolean>("app-row-hover", (event) => {
    const next = Boolean(event.payload);
    if (settings.rowHover === next) return;
    settings.rowHover = next;
    applyRowHover();
  });
  void listen<boolean>("app-auto-check-updates", (event) => {
    const next = Boolean(event.payload);
    if (settings.autoCheckUpdates === next) return;
    settings.autoCheckUpdates = next;
    syncTitlebarUpdate();
    if (next && !startupUpdate) {
      void checkViewerUpdate();
    }
  });
  void listen<string>("app-update-source", (event) => {
    const raw = event.payload;
    const next: UpdateSource =
      raw === "mirror1" || raw === "mirror2" || raw === "mirror3" ? raw : "github";
    settings.updateSource = next;
  });
  systemTheme.addEventListener("change", () => {
    if (nativeTheme === null && activeThemeMode() === "system") onSystemThemeUpdated();
  });

  // 监测屏幕缩放变化（跨 DPI 屏幕拖动窗口时重绘清晰位图）
  let lastDpr = window.devicePixelRatio || 1;
  window.addEventListener("resize", () => {
    const nextDpr = window.devicePixelRatio || 1;
    if (Math.abs(nextDpr - lastDpr) > 0.01) {
      lastDpr = nextDpr;
      viewer?.refreshPreview();
    }
  });

  document.documentElement.dataset.focused = String(document.hasFocus());
  void appWindow.onFocusChanged(({ payload: focused }) => {
    document.documentElement.dataset.focused = String(focused);
  });
  void appWindow.onResized(() => {
    void syncMaximizeState();
  });

  dom.titlebarUpdate.addEventListener("click", () => {
    if (!settings.autoCheckUpdates || !startupUpdate) return;
    openUpdateDialog2(startupUpdate);
  });
  dom.winMin.addEventListener("click", () => void appWindow.minimize());
  dom.winMax.addEventListener("click", () => {
    void appWindow.toggleMaximize().then(syncMaximizeState);
  });
  dom.winClose.addEventListener("click", () => void appWindow.close());

  // 点击标题栏拖拽区时让输入框失焦
  document.addEventListener(
    "pointerdown",
    (event) => {
      const target = event.target as HTMLElement | null;
      if (!target?.closest("[data-tauri-drag-region]")) return;
      if (target.closest("button, input")) return;
      if (document.activeElement instanceof HTMLInputElement) {
        document.activeElement.blur();
      }
    },
    true,
  );

  // 可选中正文右键复制；其余区域阻止原生右键菜单
  document.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    const target = event.target as HTMLElement | null;
    if (!target?.closest(".kv__v, .viewer-meta__val, .update__notes")) return;
    const selection = window.getSelection()?.toString().trim() ?? "";
    if (!selection) return;
    openContextMenu(
      [
        {
          label: t("ctx.copy"),
          run: () => void writeText(selection),
        },
      ],
      event.clientX,
      event.clientY,
    );
  });

  document.addEventListener(
    "keydown",
    (event) => {
      if (event.key === "Tab" && modalStack.length > 0) {
        trapModalTab(event, modalStack[modalStack.length - 1].overlay);
        return;
      }
      if (event.key === "Escape" && modalStack.length > 0) {
        event.preventDefault();
        modalStack[modalStack.length - 1].onEscape?.();
        return;
      }
      const mod = event.ctrlKey || event.metaKey;
      const inInput =
        document.activeElement instanceof HTMLInputElement ||
        document.activeElement instanceof HTMLTextAreaElement;
      if (mod && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "a" && !inInput) {
        event.preventDefault();
        return;
      }
      if (settings.devTools) {
        if (event.key === "F5" || (mod && event.key.toLowerCase() === "r")) {
          event.preventDefault();
          window.location.reload();
          return;
        }
        if (event.key === "F12" || event.key === "F15") {
          event.preventDefault();
          void api.openDevTools();
        }
      } else if (event.key === "F5" || event.key === "F12" || (mod && event.key.toLowerCase() === "r")) {
        event.preventDefault();
      }
    },
    true,
  );

  viewer = mountViewer({
    setWindowTitle: (title) => {
      void appWindow.setTitle(title).catch(() => undefined);
    },
    showAlert,
    hasOpenModal: () => modalStack.length > 0,
    bindInputMenu,
    getThemeMode: () => activeThemeMode(),
    setThemeMode: (mode) => {
      if (activeThemeMode() === mode) return;
      applyThemeChange(mode, true);
    },
    initialSidebarOpen: settings.viewerSidebarOpen,
    onSidebarOpenChange: (open) => {
      settings.viewerSidebarOpen = open;
      void api.setViewerSidebarOpen(open).catch(() => undefined);
    },
  });

  void appWindow.onDragDropEvent((event) => {
    const payload = event.payload;
    if (payload.type === "enter" || payload.type === "over") {
      if (modalStack.length > 0 || viewer?.isBusy() || !viewer?.hasFont()) {
        hideDropOverlay();
        return;
      }
      showDropOverlay();
      return;
    }
    if (payload.type === "leave") {
      hideDropOverlay();
      return;
    }
    if (payload.type === "drop") {
      hideDropOverlay();
      if (modalStack.length > 0 || viewer?.isBusy() || payload.paths.length === 0) return;
      void viewer?.openPath(payload.paths[0]);
    }
  });

  const initialLaunch = await api.takeInitialViewerLaunch().catch(() => null);
  if (initialLaunch) {
    viewer.showLoading();
  }

  await revealWindow();
  hideSplash();

  if (initialLaunch) {
    void viewer.openPath(initialLaunch.path, {
      single: initialLaunch.single,
      faceIndex: initialLaunch.faceIndex,
    });
  }
  void maybePromptDefaultViewer();
  if (settings.autoCheckUpdates) {
    void checkViewerUpdate();
  }
}

revealFallbackTimer = window.setTimeout(() => {
  revealFallbackTimer = 0;
  void revealWindow().finally(hideSplash);
}, 2500);

void boot().catch(async () => {
  await revealWindow();
  hideSplash();
});
