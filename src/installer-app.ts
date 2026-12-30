// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

/**
 * 独立字体安装程序（`fontfox-installer.exe`）前端入口：
 * 负责主题 / Mica / 语言包初始化、无边框窗控、原生拖放桥接与弹窗栈管理。
 */

import "./style.css";

import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

import { api } from "./api";
import { icon, mountIcons } from "./icons";
import { initMarquee } from "./marquee";
import { applyStaticTranslations, setLanguagePack, t } from "./i18n";
import {
  mountInstallerApp,
  type DragDropHandler,
  type InstallModalShell,
} from "./install";
import { el } from "./rows";
import { attachOverlayScrollbar, detachOverlayScrollbar } from "./scrollbar";
import { DEFAULT_SETTINGS, type ResolvedTheme, type Settings } from "./types";

const byId = <T extends HTMLElement>(id: string): T =>
  document.getElementById(id) as T;

const appWindow = getCurrentWindow();
const systemTheme = window.matchMedia("(prefers-color-scheme: dark)");

const dom = {
  stage: byId<HTMLElement>("installer-stage"),
  winMin: byId<HTMLButtonElement>("win-min"),
  winClose: byId<HTMLButtonElement>("win-close"),
};

let settings: Settings = { ...DEFAULT_SETTINGS };
let nativeTheme: ResolvedTheme | null = null;
let dragDropHandler: DragDropHandler | null = null;
let externalPathsHandler: ((paths: string[]) => void) | null = null;
let closeIntercept: (() => void) | null = null;

function resolveTheme(): ResolvedTheme {
  if (settings.theme === "system") {
    return nativeTheme ?? (systemTheme.matches ? "dark" : "light");
  }
  return settings.theme;
}

function applyTheme(): void {
  const resolved = resolveTheme();
  document.documentElement.dataset.theme = resolved;
  document.documentElement.dataset.themeMode = settings.theme;
  void appWindow.setTheme(resolved).catch(() => undefined);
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

function showAlert(title: string, message: string, onClose?: () => void): void {
  const shell = buildModal({ title, closable: false });
  const { overlay, body, footer } = shell;
  body.appendChild(el("p", "modal__lead", message));

  const ok = el("button", "btn btn--primary", t("dialog.ok")) as HTMLButtonElement;
  ok.type = "button";
  let dismissed = false;
  const dismiss = (): void => {
    if (dismissed) return;
    dismissed = true;
    dismissModal(overlay);
    onClose?.();
  };
  ok.addEventListener("click", dismiss);
  footer.appendChild(ok);

  presentModal(overlay, dismiss);
  ok.focus();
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

document.addEventListener("keydown", (event) => {
  if (event.key === "Tab" && modalStack.length > 0) {
    trapModalTab(event, modalStack[modalStack.length - 1].overlay);
    return;
  }
  if (event.key !== "Escape") return;
  if (modalStack.length > 0) {
    event.preventDefault();
    modalStack[modalStack.length - 1].onEscape?.();
    return;
  }
  if (closeIntercept) {
    event.preventDefault();
    closeIntercept();
  }
});

function buildModal(options: {
  title: string;
  wide?: boolean;
  narrow?: boolean;
  closable?: boolean;
}): InstallModalShell {
  const overlay = el("div", "modal modal--installer");
  const panelClass = options.wide
    ? "modal__panel modal__panel--wide"
    : options.narrow
      ? "modal__panel modal__panel--narrow"
      : "modal__panel";
  const panel = el("div", panelClass);
  const titleId = `installer-modal-title-${++modalTitleSeq}`;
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
    close.setAttribute("aria-label", t("install.close"));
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
  const dragRegion = el("div", "modal__drag-region");
  dragRegion.setAttribute("data-tauri-drag-region", "");
  overlay.appendChild(dragRegion);

  return { overlay, panel, body, head, footer, close };
}

function presentModal(overlay: HTMLElement, onEscape?: () => void): void {
  const prevFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;
  modalStack.push({ overlay, onEscape, prevFocus });
  overlay.style.zIndex = String(100 + (modalStack.length - 1) * 2);
  document.body.appendChild(overlay);
  void overlay.offsetWidth;
  requestAnimationFrame(() => overlay.classList.add("modal--in"));
}

function dismissModal(overlay: HTMLElement): void {
  const idx = modalStack.findIndex((entry) => entry.overlay === overlay);
  const removed = idx >= 0 ? modalStack.splice(idx, 1)[0] : null;
  detachOverlayScrollbar(overlay.querySelector<HTMLElement>(".modal__body"));
  for (const listEl of overlay.querySelectorAll<HTMLElement>(".modal__list")) {
    detachOverlayScrollbar(listEl);
  }
  overlay.inert = true;
  overlay.classList.remove("modal--in");
  window.setTimeout(() => overlay.remove(), 140);
  if (removed?.prevFocus?.isConnected) removed.prevFocus.focus();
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
  const title = t("install.title");
  document.title = title;
  void appWindow.setTitle(title).catch(() => undefined);

  try {
    const label = await api.systemTheme();
    nativeTheme = label === "light" ? "light" : "dark";
  } catch {
    nativeTheme = null;
  }
  applyTheme();
  await syncWindowMica();

  void listen<string>("system-theme", (event) => {
    nativeTheme = event.payload === "light" ? "light" : "dark";
    if (settings.theme === "system") {
      applyTheme();
      if (settings.micaMode === "full") void syncWindowMica();
    }
  });
  void listen<string>("app-theme", (event) => {
    const next = event.payload === "light" || event.payload === "dark" ? event.payload : "system";
    if (settings.theme === next) return;
    settings.theme = next;
    applyTheme();
    void syncWindowMica();
  });
  systemTheme.addEventListener("change", () => {
    if (nativeTheme === null && settings.theme === "system") {
      applyTheme();
      if (settings.micaMode === "full") void syncWindowMica();
    }
  });

  document.documentElement.dataset.focused = String(document.hasFocus());
  void appWindow.onFocusChanged(({ payload: focused }) => {
    document.documentElement.dataset.focused = String(focused);
  });

  document.addEventListener("contextmenu", (event) => event.preventDefault());
  document.addEventListener(
    "wheel",
    (event) => {
      if (event.ctrlKey || event.metaKey) event.preventDefault();
    },
    { passive: false },
  );
  document.addEventListener(
    "keydown",
    (event) => {
      const mod = event.ctrlKey || event.metaKey;
      if (mod && !event.shiftKey && !event.altKey && event.key.toLowerCase() === "a") {
        event.preventDefault();
        return;
      }
      const isReload = event.key === "F5" || (mod && event.key.toLowerCase() === "r");
      const isDevTools = event.key === "F12" || event.key === "F15";
      if (isReload) {
        event.preventDefault();
        if (settings.devTools && !closeIntercept) {
          window.location.reload();
        }
        return;
      }
      if (isDevTools) {
        event.preventDefault();
        if (settings.devTools) {
          void api.openDevTools();
        }
      }
    },
    true,
  );

  dom.winMin.addEventListener("click", () => {
    void appWindow.minimize();
  });
  dom.winClose.addEventListener("click", () => {
    if (closeIntercept) {
      closeIntercept();
      return;
    }
    void appWindow.close();
  });
  void appWindow.onCloseRequested((event) => {
    if (closeIntercept) {
      event.preventDefault();
      closeIntercept();
    }
  });

  void appWindow.onDragDropEvent((event) => {
    const payload = event.payload;
    if (payload.type === "enter" || payload.type === "over") {
      dragDropHandler?.onEnter();
    } else if (payload.type === "leave") {
      dragDropHandler?.onLeave();
    } else if (payload.type === "drop") {
      dragDropHandler?.onDrop(payload.paths);
    }
  });

  await listen<string[]>("installer-open-paths", (event) => {
    if (Array.isArray(event.payload) && event.payload.length > 0) {
      externalPathsHandler?.(event.payload);
    }
  }).catch(() => undefined);

  mountInstallerApp(dom.stage, {
    buildModal,
    presentModal,
    dismissModal,
    hasOpenModal: () => modalStack.length > 0,
    showAlert,
    closeApp: () => {
      void appWindow.close();
    },
    setDragDropHandler: (handler) => {
      dragDropHandler = handler;
    },
    setExternalPathsHandler: (handler) => {
      externalPathsHandler = handler;
    },
    setCloseIntercept: (handler) => {
      closeIntercept = handler;
    },
  });

  await revealWindow();
  hideSplash();
}

revealFallbackTimer = window.setTimeout(() => {
  revealFallbackTimer = 0;
  void revealWindow().finally(hideSplash);
}, 2500);

void boot().catch(async () => {
  await revealWindow();
  hideSplash();
});
