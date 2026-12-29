// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

/** 设置里的自定义下拉：按钮外观与菜单一致，展开层复用 `.ctx` 的描边 / 圆角 / 阴影 / 淡入。 */

import { icon } from "./icons";
import {
  attachOverlayScrollbar,
  detachOverlayScrollbar,
  refreshOverlayScrollbar,
} from "./scrollbar";

export interface DropdownOption {
  value: string;
  label: string;
}

export interface DropdownHandle {
  readonly el: HTMLElement;
  readonly value: string;
  setOptions(options: DropdownOption[]): void;
  setValue(value: string): void;
}

let closeOpen: (() => void) | null = null;

export function isDropdownOpen(): boolean {
  return closeOpen !== null;
}

export function closeDropdown(): void {
  closeOpen?.();
}

export function createDropdown(
  options: DropdownOption[],
  initial: string,
  onChange: (value: string) => void,
): DropdownHandle {
  let current = initial;
  let items = [...options];

  const wrap = document.createElement("div");
  wrap.className = "dropdown";
  const button = document.createElement("button");
  button.type = "button";
  button.className = "dropdown__button";
  button.setAttribute("aria-haspopup", "listbox");
  button.setAttribute("aria-expanded", "false");
  const label = document.createElement("span");
  label.className = "dropdown__label";
  button.append(label, icon("chevron-down", "dropdown__chev"));
  wrap.appendChild(button);

  const labelFor = (value: string): string =>
    items.find((item) => item.value === value)?.label ?? value;

  const syncLabel = (): void => {
    label.textContent = labelFor(current);
  };

  let menu: HTMLElement | null = null;

  const close = (): void => {
    if (!menu) return;
    const closing = menu;
    menu = null;
    detachOverlayScrollbar(closing);
    button.setAttribute("aria-expanded", "false");
    document.removeEventListener("pointerdown", onOutside, true);
    document.removeEventListener("keydown", onKey, true);
    document.removeEventListener("scroll", onScroll, true);
    window.removeEventListener("resize", close);
    window.removeEventListener("blur", close);
    closeOpen = null;
    closing.classList.add("is-closing");
    window.setTimeout(() => closing.remove(), 60);
  };

  const onOutside = (event: PointerEvent): void => {
    const target = event.target as Node | null;
    if (target instanceof Element && target.closest(".ovl-scroll")) return;
    if (target && (menu?.contains(target) || wrap.contains(target))) return;
    close();
  };

  const onScroll = (event: Event): void => {
    const target = event.target as Node | null;
    if (target && menu?.contains(target)) return;
    close();
  };

  const onKey = (event: KeyboardEvent): void => {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      close();
      button.focus();
    }
  };

  const choose = (value: string): void => {
    if (value === current) {
      close();
      return;
    }
    current = value;
    syncLabel();
    close();
    onChange(value);
  };

  const open = (): void => {
    if (menu) {
      close();
      return;
    }
    closeOpen?.();
    const box = document.createElement("div");
    box.className = "ctx dropdown__menu";
    box.setAttribute("role", "listbox");
    for (const option of items) {
      const item = document.createElement("button");
      item.type = "button";
      item.className = "ctx__item dropdown__item";
      item.setAttribute("role", "option");
      item.setAttribute("aria-selected", String(option.value === current));
      const selected = option.value === current;
      const mark = document.createElement("span");
      mark.className = "dropdown__mark";
      if (selected) {
        item.classList.add("dropdown__item--selected");
        const dot = document.createElement("span");
        dot.className = "dropdown__dot";
        mark.appendChild(dot);
      }
      const text = document.createElement("span");
      text.className = "dropdown__item-text";
      text.textContent = option.label;
      item.append(mark, text);
      item.addEventListener("mouseenter", () => {
        item.title = text.scrollWidth > text.clientWidth ? option.label : "";
      });
      item.addEventListener("click", () => choose(option.value));
      box.appendChild(item);
    }
    document.body.appendChild(box);
    const rect = button.getBoundingClientRect();
    box.style.minWidth = `${Math.max(168, Math.round(rect.width))}px`;
    const spaceBelow = window.innerHeight - rect.bottom - 8;
    const spaceAbove = rect.top - 8;
    const openBelow = box.scrollHeight <= spaceBelow || spaceBelow >= spaceAbove;
    const maxHeight = Math.min(360, Math.max(120, openBelow ? spaceBelow : spaceAbove));
    box.style.maxHeight = `${Math.round(maxHeight)}px`;
    const maxLeft = Math.max(4, window.innerWidth - box.offsetWidth - 4);
    box.style.left = `${Math.min(maxLeft, Math.max(4, Math.round(rect.left)))}px`;
    const top = openBelow
      ? Math.round(rect.bottom + 2)
      : Math.max(4, Math.round(rect.top - box.offsetHeight - 2));
    box.style.top = `${top}px`;
    attachOverlayScrollbar(box);
    const selectedItem = box.querySelector<HTMLElement>(".dropdown__item--selected");
    if (selectedItem) {
      const boxRect = box.getBoundingClientRect();
      const itemRect = selectedItem.getBoundingClientRect();
      if (itemRect.top < boxRect.top) {
        box.scrollTop += itemRect.top - boxRect.top;
      } else if (itemRect.bottom > boxRect.bottom) {
        box.scrollTop += itemRect.bottom - boxRect.bottom;
      }
    }
    requestAnimationFrame(() => refreshOverlayScrollbar(box));
    menu = box;
    button.setAttribute("aria-expanded", "true");
    document.addEventListener("pointerdown", onOutside, true);
    document.addEventListener("keydown", onKey, true);
    document.addEventListener("scroll", onScroll, true);
    window.addEventListener("resize", close);
    window.addEventListener("blur", close);
    closeOpen = close;
  };

  button.addEventListener("mouseenter", () => {
    button.title = label.scrollWidth > label.clientWidth ? (label.textContent ?? "") : "";
  });
  button.addEventListener("click", () => (menu ? close() : open()));

  syncLabel();
  return {
    el: wrap,
    get value() {
      return current;
    },
    setOptions(next: DropdownOption[]): void {
      items = [...next];
      if (!items.some((item) => item.value === current) && items.length > 0) {
        current = items[0].value;
      }
      syncLabel();
      if (menu) {
        close();
        open();
      }
    },
    setValue(value: string): void {
      current = value;
      syncLabel();
    },
  };
}