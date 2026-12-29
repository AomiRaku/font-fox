// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

/** 统一弹出菜单：单实例、支持图标 / 分割线 / 选中圆点 / 二级菜单，点击外部 / Esc / 滚动即关闭。 */

import { icon, type IconName } from "./icons";
import { attachOverlayScrollbar, detachOverlayScrollbar } from "./scrollbar";

export interface MenuItem {
  label: string;
  /** 可选的菜单项图标。 */
  icon?: IconName;
  /** 图标使用品牌强调色（--brand），文字保持常规色。 */
  iconAccent?: boolean;
  /** 选中态：同层任一项传入布尔值时统一预留左侧圆点位，为 `true` 时显示品牌色圆点并加粗。 */
  checked?: boolean;
  /** 在此项上方插入一条分割线。 */
  dividerBefore?: boolean;
  /** 置灰不可点。 */
  disabled?: boolean;
  /** 危险项：文字转为 --danger。 */
  danger?: boolean;
  /** 二级菜单：鼠标悬停时向右展开。 */
  children?: MenuItem[];
  run?: () => void | Promise<void>;
}

let openMenu: HTMLElement | null = null;
let openMenuAnchor: HTMLElement | null = null;
let openSubmenuEl: HTMLElement | null = null;
let openSubmenuParent: HTMLElement | null = null;
let closeTimer = 0;
let cleanup: (() => void) | null = null;

function labelNode(text: string): HTMLSpanElement {
  const node = document.createElement("span");
  node.className = "ctx__label";
  node.textContent = text;
  return node;
}

function dismissMenuEl(el: HTMLElement, immediate: boolean): void {
  if (immediate) {
    el.remove();
    return;
  }
  el.classList.add("is-closing");
  window.setTimeout(() => el.remove(), 60);
}

function appendMenuPrefix(button: HTMLButtonElement, item: MenuItem, hasChecks: boolean): void {
  if (hasChecks) {
    button.classList.add("ctx__item--marked");
    button.setAttribute("role", "menuitemradio");
    button.setAttribute("aria-checked", String(Boolean(item.checked)));
    const mark = document.createElement("span");
    mark.className = "dropdown__mark";
    if (item.checked) {
      button.classList.add("ctx__item--checked");
      const dot = document.createElement("span");
      dot.className = "dropdown__dot";
      mark.appendChild(dot);
    }
    button.appendChild(mark);
  } else if (item.icon) {
    button.appendChild(
      icon(item.icon, item.iconAccent ? "ctx__icon ctx__icon--accent" : "ctx__icon"),
    );
  }
}

function closeSubmenu(immediate = false): void {
  window.clearTimeout(closeTimer);
  closeTimer = 0;
  openSubmenuParent?.classList.remove("is-open");
  openSubmenuParent = null;
  if (!openSubmenuEl) return;
  const sub = openSubmenuEl;
  openSubmenuEl = null;
  detachOverlayScrollbar(sub);
  dismissMenuEl(sub, immediate);
}

function scheduleCloseSubmenu(): void {
  window.clearTimeout(closeTimer);
  closeTimer = window.setTimeout(() => closeSubmenu(), 120);
}

/** 当前是否存在展开的弹出菜单；传入 `anchor` 时判断是否为该锚点对应的菜单。 */
export function isContextMenuOpen(anchor?: HTMLElement): boolean {
  if (!openMenu) return false;
  if (anchor) return openMenuAnchor === anchor;
  return true;
}

/** 关闭当前弹出菜单；传入 `within` 时仅关闭锚点位于该容器内的菜单。 */
export function closeContextMenu(within?: HTMLElement, immediate = false): void {
  if (within && (!openMenuAnchor || !within.contains(openMenuAnchor))) return;
  window.clearTimeout(closeTimer);
  closeTimer = 0;
  closeSubmenu(immediate);
  if (openMenu) {
    const menu = openMenu;
    openMenu = null;
    dismissMenuEl(menu, immediate);
  }
  openMenuAnchor = null;
  const onCleanup = cleanup;
  cleanup = null;
  onCleanup?.();
}

/** 在触发项右侧展开二级菜单，右侧放不下就翻到左边。 */
function openSubmenu(parent: HTMLElement, items: MenuItem[]): void {
  window.clearTimeout(closeTimer);
  if (openSubmenuEl && openSubmenuParent === parent) return;
  closeSubmenu(true);
  openSubmenuParent = parent;
  parent.classList.add("is-open");

  const menu = document.createElement("div");
  menu.className = "ctx ctx--submenu";
  if (parent.closest(".ctx--more")) menu.classList.add("ctx--more");
  menu.setAttribute("role", "menu");
  const hasChecks = items.some((item) => item.checked !== undefined);
  for (const item of items) {
    if (item.dividerBefore) {
      const sep = document.createElement("div");
      sep.className = "ctx__sep";
      sep.setAttribute("role", "separator");
      menu.appendChild(sep);
    }
    const button = document.createElement("button");
    button.type = "button";
    button.className = "ctx__item";
    button.setAttribute("role", "menuitem");
    appendMenuPrefix(button, item, hasChecks);
    button.appendChild(labelNode(item.label));
    if (item.danger) button.classList.add("ctx__item--danger");
    if (item.disabled) {
      button.disabled = true;
    } else {
      button.addEventListener("click", () => {
        closeContextMenu();
        void item.run?.();
      });
    }
    menu.appendChild(button);
  }
  menu.addEventListener("mouseenter", () => window.clearTimeout(closeTimer));
  menu.addEventListener("mouseleave", scheduleCloseSubmenu);
  document.body.appendChild(menu);

  const maxH = Math.max(120, window.innerHeight - 8);
  menu.style.maxHeight = `${maxH}px`;
  attachOverlayScrollbar(menu)?.setInset(4).setPinned(true);

  const rect = parent.getBoundingClientRect();
  const hostRect = parent.closest(".ctx")?.getBoundingClientRect() ?? rect;
  const size = menu.getBoundingClientRect();
  const gap = 4;
  let left = hostRect.right + gap;
  if (left + size.width > window.innerWidth - 4) {
    left = Math.max(4, hostRect.left - size.width - gap);
  }
  const top = Math.min(rect.top - 5, window.innerHeight - size.height - 4);
  menu.style.left = `${Math.round(left)}px`;
  menu.style.top = `${Math.round(Math.max(4, top))}px`;
  openSubmenuEl = menu;
}

/** 重新定位当前展开的弹出菜单（供窗口缩放时同步静态展示菜单位置）。 */
export function repositionContextMenu(
  x: number,
  y: number,
  options: { above?: boolean; alignRight?: boolean } = {},
): HTMLElement | null {
  if (!openMenu) return null;
  const rect = openMenu.getBoundingClientRect();
  const gap = 4;
  const left = options.alignRight
    ? x - rect.width
    : Math.min(x, window.innerWidth - rect.width - gap);
  const top = options.above
    ? Math.max(gap, y - rect.height)
    : Math.min(y, window.innerHeight - rect.height - gap);
  openMenu.style.left = `${Math.round(Math.max(gap, left))}px`;
  openMenu.style.top = `${Math.round(Math.max(gap, top))}px`;
  return openMenu;
}

/** 在 (x, y) 处弹出菜单；越界时自动翻转，保证完整可见。 */
export function openContextMenu(
  items: MenuItem[],
  x: number,
  y: number,
  options: {
    above?: boolean;
    alignRight?: boolean;
    onClose?: () => void;
    note?: string;
    anchor?: HTMLElement;
    menuClass?: string;
    /** 静态展示模式：禁止点击与自动关闭监听，仅由调用方显式关闭。 */
    inert?: boolean;
    /** 静态展示时高亮指定索引的菜单项。 */
    highlightIndex?: number;
  } = {},
): HTMLElement | null {
  closeContextMenu(undefined, true);
  if (items.length === 0) return null;

  const menu = document.createElement("div");
  const classes = ["ctx"];
  if (options.menuClass) classes.push(options.menuClass);
  if (options.inert) classes.push("ctx--inert");
  menu.className = classes.join(" ");
  menu.setAttribute("role", "menu");

  if (options.note) {
    const note = document.createElement("div");
    note.className = "ctx__note";
    note.textContent = options.note;
    menu.appendChild(note);
  }

  const hasChecks = items.some((item) => item.checked !== undefined);
  for (let i = 0; i < items.length; i++) {
    const item = items[i];
    if (item.dividerBefore) {
      const sep = document.createElement("div");
      sep.className = "ctx__sep";
      sep.setAttribute("role", "separator");
      menu.appendChild(sep);
    }
    const button = document.createElement("button");
    button.type = "button";
    button.className = "ctx__item";
    button.setAttribute("role", "menuitem");
    appendMenuPrefix(button, item, hasChecks);
    button.appendChild(labelNode(item.label));
    if (item.children && item.children.length > 0) {
      button.classList.add("ctx__item--parent");
      button.setAttribute("aria-haspopup", "menu");
      const arrow = document.createElement("span");
      arrow.className = "ctx__arrow";
      arrow.textContent = "›";
      button.appendChild(arrow);
    }
    if (item.danger) button.classList.add("ctx__item--danger");
    if (options.highlightIndex === i) button.classList.add("is-open");
    if (options.inert) {
      button.tabIndex = -1;
    } else if (item.disabled) {
      button.disabled = true;
      button.addEventListener("mouseenter", () => closeSubmenu());
    } else if (item.children && item.children.length > 0) {
      const children = item.children ?? [];
      button.addEventListener("mouseenter", () => openSubmenu(button, children));
      button.addEventListener("mouseleave", scheduleCloseSubmenu);
      button.addEventListener("click", () => openSubmenu(button, children));
    } else {
      button.addEventListener("mouseenter", () => closeSubmenu());
      button.addEventListener("click", () => {
        closeContextMenu();
        void item.run?.();
      });
    }
    menu.appendChild(button);
  }

  if (!options.inert) menu.addEventListener("mouseleave", scheduleCloseSubmenu);
  document.body.appendChild(menu);

  // 先量尺寸再落位，避免贴边溢出
  openMenu = menu;
  openMenuAnchor = options.anchor ?? null;
  repositionContextMenu(x, y, options);

  if (options.inert) {
    cleanup = () => {
      options.onClose?.();
    };
    return menu;
  }

  const onPointerDown = (event: PointerEvent): void => {
    const target = event.target as Node | null;
    // 二级菜单及其悬浮滚动条是独立节点，命中时不能关掉整组菜单
    if (
      menu.contains(target) ||
      openSubmenuEl?.contains(target) ||
      (options.anchor &&
        !(options.anchor instanceof HTMLInputElement || options.anchor instanceof HTMLTextAreaElement) &&
        options.anchor.contains(target)) ||
      (target instanceof Element && target.closest(".ovl-scroll"))
    ) {
      return;
    }
    closeContextMenu();
  };
  const onKeyDown = (event: KeyboardEvent): void => {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopImmediatePropagation();
      const anchor = options.anchor;
      closeContextMenu();
      anchor?.focus();
    }
  };
  const onScroll = (event: Event): void => {
    const target = event.target as Node | null;
    if (target && openSubmenuEl?.contains(target)) return;
    closeContextMenu();
  };

  const onDismiss = (): void => closeContextMenu();

  document.addEventListener("pointerdown", onPointerDown, true);
  document.addEventListener("keydown", onKeyDown, true);
  window.addEventListener("blur", onDismiss);
  window.addEventListener("resize", onDismiss);
  document.addEventListener("scroll", onScroll, true);

  cleanup = () => {
    options.onClose?.();
    document.removeEventListener("pointerdown", onPointerDown, true);
    document.removeEventListener("keydown", onKeyDown, true);
    window.removeEventListener("blur", onDismiss);
    window.removeEventListener("resize", onDismiss);
    document.removeEventListener("scroll", onScroll, true);
  };
  return menu;
}
