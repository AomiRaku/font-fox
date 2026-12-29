// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

/**
 * 首次使用分步指引：SVG 镂空聚光灯、品牌红定位框与锚定说明卡。
 */

import { icon, type IconName } from "./icons";
import { t } from "./i18n";

export interface GuideRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export type GuidePlacement =
  | "bottom-start"
  | "bottom"
  | "bottom-end"
  | "top"
  | "left"
  | "right-start"
  | "right-end";

export interface GuideStep {
  id: string;
  icon: IconName;
  title: string;
  body: string;
  tip?: { icon: IconName; text: string };
  placement: GuidePlacement;
  getRect: () => GuideRect | null;
  /** 进入本步骤前执行（可用于展开辅助展示层）。 */
  onEnter?: () => void;
  /** 离开本步骤或结束指引时执行（清理辅助展示层）。 */
  onLeave?: () => void;
  /** 窗口缩放重排前执行（同步辅助展示层位置）。 */
  onLayout?: () => void;
}

export interface GuideOptions {
  steps: GuideStep[];
  onFinish: (reason: "complete" | "skip") => void;
  onToggleMaximize?: () => void;
}

interface ActiveGuide {
  root: HTMLElement;
  cleanup: () => void;
  finish: (reason: "complete" | "skip") => void;
}

const SVG_NS = "http://www.w3.org/2000/svg";
const TRANSITION_MS = 240;
const CARD_GAP = 14;
const VIEWPORT_MARGIN = 16;
const ARROW_HALF = 5;
const ARROW_EDGE_INSET = 16;

let activeGuide: ActiveGuide | null = null;
let maskSeq = 0;

/** 与 CSS `cubic-bezier(.2, 0, 0, 1)` 一致的缓动求解器。 */
function easeStandard(tVal: number): number {
  if (tVal <= 0) return 0;
  if (tVal >= 1) return 1;
  const x1 = 0.2;
  const y1 = 0.0;
  const x2 = 0.0;
  const y2 = 1.0;
  const sampleX = (u: number): number =>
    3 * (1 - u) * (1 - u) * u * x1 + 3 * (1 - u) * u * u * x2 + u * u * u;
  const sampleY = (u: number): number =>
    3 * (1 - u) * (1 - u) * u * y1 + 3 * (1 - u) * u * u * y2 + u * u * u;
  let lo = 0;
  let hi = 1;
  for (let i = 0; i < 12; i++) {
    const mid = (lo + hi) * 0.5;
    if (sampleX(mid) < tVal) lo = mid;
    else hi = mid;
  }
  return sampleY((lo + hi) * 0.5);
}

function clamp(v: number, min: number, max: number): number {
  return Math.max(min, Math.min(max, v));
}

function prefersReducedMotion(): boolean {
  return window.matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function defaultCenterRect(): GuideRect {
  const w = Math.min(360, Math.max(120, window.innerWidth - 64));
  const h = 48;
  return {
    x: Math.round((window.innerWidth - w) / 2),
    y: Math.round((window.innerHeight - h) / 2),
    w,
    h,
  };
}

function clampSpotlightRect(rect: GuideRect): GuideRect {
  const vw = window.innerWidth;
  const vh = window.innerHeight;
  const x = clamp(rect.x, 4, Math.max(4, vw - 12));
  const y = clamp(rect.y, 4, Math.max(4, vh - 12));
  const w = clamp(rect.w, 8, Math.max(8, vw - x - 4));
  const h = clamp(rect.h, 8, Math.max(8, vh - y - 4));
  return { x, y, w, h };
}

/** 合并多个元素的外接矩形并施加内边距。 */
export function unionElementRects(
  elements: Array<HTMLElement | null | undefined>,
  padX = 4,
  padY = 4,
): GuideRect | null {
  let left = Infinity;
  let top = Infinity;
  let right = -Infinity;
  let bottom = -Infinity;
  for (const el of elements) {
    if (!el || el.hidden) continue;
    const r = el.getBoundingClientRect();
    if (r.width <= 0 || r.height <= 0) continue;
    left = Math.min(left, r.left);
    top = Math.min(top, r.top);
    right = Math.max(right, r.right);
    bottom = Math.max(bottom, r.bottom);
  }
  if (!Number.isFinite(left)) return null;
  return {
    x: left - padX,
    y: top - padY,
    w: right - left + padX * 2,
    h: bottom - top + padY * 2,
  };
}

export function isGuideOpen(): boolean {
  return activeGuide !== null;
}

export function closeGuide(reason: "complete" | "skip" = "skip"): void {
  activeGuide?.finish(reason);
}

/** 启动首次使用指引；已打开时忽略重复调用。 */
export function openGuide(options: GuideOptions): void {
  if (activeGuide || options.steps.length === 0) return;

  const { steps, onFinish, onToggleMaximize } = options;
  const prevFocus = document.activeElement instanceof HTMLElement ? document.activeElement : null;

  const root = document.createElement("div");
  root.className = "guide";
  root.setAttribute("role", "dialog");
  root.setAttribute("aria-modal", "true");
  root.setAttribute("aria-label", t("guide.dialogLabel"));

  // 全视口 SVG 遮罩：镂空目标区域
  const maskId = `guide-mask-${++maskSeq}`;
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("class", "guide__backdrop");
  svg.setAttribute("aria-hidden", "true");

  const defs = document.createElementNS(SVG_NS, "defs");
  const mask = document.createElementNS(SVG_NS, "mask");
  mask.setAttribute("id", maskId);

  const maskBg = document.createElementNS(SVG_NS, "rect");
  maskBg.setAttribute("x", "0");
  maskBg.setAttribute("y", "0");
  maskBg.setAttribute("width", "100%");
  maskBg.setAttribute("height", "100%");
  maskBg.setAttribute("fill", "#ffffff");

  const cutout = document.createElementNS(SVG_NS, "rect");
  cutout.setAttribute("rx", "2");
  cutout.setAttribute("ry", "2");
  cutout.setAttribute("fill", "#000000");

  mask.append(maskBg, cutout);
  defs.appendChild(mask);

  const shade = document.createElementNS(SVG_NS, "rect");
  shade.setAttribute("class", "guide__shade");
  shade.setAttribute("x", "0");
  shade.setAttribute("y", "0");
  shade.setAttribute("width", "100%");
  shade.setAttribute("height", "100%");
  shade.setAttribute("mask", `url(#${maskId})`);

  svg.append(defs, shade);
  root.appendChild(svg);

  // 顶部标题栏可拖动区
  const dragRegion = document.createElement("div");
  dragRegion.className = "guide__drag-region";
  dragRegion.setAttribute("data-tauri-drag-region", "");
  dragRegion.addEventListener("dblclick", (event) => {
    if ((event.target as HTMLElement | null)?.closest("button")) return;
    onToggleMaximize?.();
  });
  root.appendChild(dragRegion);

  // 目标品牌红定位框：点击框出区域同样进入下一步（末步完成）
  const ring = document.createElement("div");
  ring.className = "guide__ring";
  ring.setAttribute("aria-hidden", "true");
  ring.addEventListener("click", () => {
    if (index < steps.length - 1) goTo(index + 1, true);
    else finish("complete");
  });
  root.appendChild(ring);

  // 锚定说明卡片
  const card = document.createElement("div");
  card.className = "guide__card";
  card.tabIndex = -1;

  const arrow = document.createElement("div");
  arrow.className = "guide__arrow";
  arrow.setAttribute("aria-hidden", "true");
  card.appendChild(arrow);

  const head = document.createElement("div");
  head.className = "guide__head";
  const badge = document.createElement("span");
  badge.className = "guide__badge";
  const titleEl = document.createElement("span");
  titleEl.className = "guide__title";
  const counterEl = document.createElement("span");
  counterEl.className = "guide__counter";
  head.append(badge, titleEl, counterEl);
  card.appendChild(head);

  const progress = document.createElement("div");
  progress.className = "guide__progress";
  progress.setAttribute("role", "tablist");
  progress.setAttribute("aria-label", t("guide.progressLabel"));
  const segButtons: HTMLButtonElement[] = [];
  for (let i = 0; i < steps.length; i++) {
    const seg = document.createElement("button");
    seg.type = "button";
    seg.className = "guide__seg";
    seg.title = steps[i].title;
    seg.setAttribute("aria-label", `${i + 1} / ${steps.length}: ${steps[i].title}`);
    seg.appendChild(document.createElement("span"));
    const idx = i;
    seg.addEventListener("click", () => goTo(idx, true));
    segButtons.push(seg);
    progress.appendChild(seg);
  }
  card.appendChild(progress);

  const content = document.createElement("div");
  content.className = "guide__content";
  const descEl = document.createElement("p");
  descEl.className = "guide__desc";
  const tipEl = document.createElement("div");
  tipEl.className = "guide__tip";
  tipEl.hidden = true;
  content.append(descEl, tipEl);
  card.appendChild(content);

  const footer = document.createElement("div");
  footer.className = "guide__footer";

  const skipBtn = document.createElement("button");
  skipBtn.type = "button";
  skipBtn.className = "btn btn--sm guide__skip";
  skipBtn.textContent = t("guide.skip");
  skipBtn.addEventListener("click", () => finish("skip"));

  const spacer = document.createElement("span");
  spacer.className = "guide__spacer";

  const prevBtn = document.createElement("button");
  prevBtn.type = "button";
  prevBtn.className = "btn btn--soft btn--sm";
  prevBtn.textContent = t("guide.prev");
  prevBtn.addEventListener("click", () => {
    if (index > 0) goTo(index - 1, true);
  });

  const nextBtn = document.createElement("button");
  nextBtn.type = "button";
  nextBtn.className = "btn btn--primary btn--sm";
  nextBtn.addEventListener("click", () => {
    if (index < steps.length - 1) goTo(index + 1, true);
    else finish("complete");
  });

  footer.append(skipBtn, spacer, prevBtn, nextBtn);
  card.appendChild(footer);
  root.appendChild(card);

  let index = 0;
  let activeStepIndex = -1;
  let closed = false;
  let currentRect: GuideRect | null = null;
  let tweenRaf = 0;
  let layoutRaf = 0;

  function applySpotlightRect(r: GuideRect): void {
    cutout.setAttribute("x", String(r.x));
    cutout.setAttribute("y", String(r.y));
    cutout.setAttribute("width", String(r.w));
    cutout.setAttribute("height", String(r.h));
    ring.style.transform = `translate3d(${r.x}px, ${r.y}px, 0)`;
    ring.style.width = `${r.w}px`;
    ring.style.height = `${r.h}px`;
  }

  function animateSpotlightTo(target: GuideRect, animate: boolean): void {
    if (tweenRaf) {
      cancelAnimationFrame(tweenRaf);
      tweenRaf = 0;
    }
    if (!animate || !currentRect || prefersReducedMotion()) {
      currentRect = target;
      applySpotlightRect(target);
      return;
    }
    const from = { ...currentRect };
    const start = performance.now();
    const tick = (now: number): void => {
      if (closed) return;
      const elapsed = now - start;
      const p = clamp(elapsed / TRANSITION_MS, 0, 1);
      const k = easeStandard(p);
      const next: GuideRect = {
        x: from.x + (target.x - from.x) * k,
        y: from.y + (target.y - from.y) * k,
        w: from.w + (target.w - from.w) * k,
        h: from.h + (target.h - from.h) * k,
      };
      currentRect = next;
      applySpotlightRect(next);
      if (p < 1) {
        tweenRaf = requestAnimationFrame(tick);
      } else {
        tweenRaf = 0;
      }
    };
    tweenRaf = requestAnimationFrame(tick);
  }

  function positionCard(rect: GuideRect, placement: GuidePlacement, animate: boolean): void {
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const cw = card.offsetWidth;
    const ch = card.offsetHeight;
    const cx = rect.x + rect.w * 0.5;
    const cy = rect.y + rect.h * 0.5;

    type ArrowSide = "top" | "bottom" | "left" | "right";
    let side: ArrowSide = "top";
    let left = VIEWPORT_MARGIN;
    let top = VIEWPORT_MARGIN;

    const placeBelow = (desiredLeft: number): { side: ArrowSide; left: number; top: number } => ({
      side: "top",
      left: clamp(desiredLeft, VIEWPORT_MARGIN, Math.max(VIEWPORT_MARGIN, vw - cw - VIEWPORT_MARGIN)),
      top: rect.y + rect.h + CARD_GAP,
    });

    const placeAbove = (desiredLeft: number): { side: ArrowSide; left: number; top: number } => ({
      side: "bottom",
      left: clamp(desiredLeft, VIEWPORT_MARGIN, Math.max(VIEWPORT_MARGIN, vw - cw - VIEWPORT_MARGIN)),
      top: rect.y - CARD_GAP - ch,
    });

    const fitsBelow = rect.y + rect.h + CARD_GAP + ch <= vh - VIEWPORT_MARGIN;
    const fitsAbove = rect.y - CARD_GAP - ch >= VIEWPORT_MARGIN;
    const fitsRight = rect.x + rect.w + CARD_GAP + cw <= vw - VIEWPORT_MARGIN;
    const fitsLeft = rect.x - CARD_GAP - cw >= VIEWPORT_MARGIN;

    if (placement === "right-end") {
      if (fitsRight) {
        side = "left";
        left = rect.x + rect.w + CARD_GAP;
        top = clamp(
          rect.y + rect.h - ch,
          VIEWPORT_MARGIN,
          Math.max(VIEWPORT_MARGIN, vh - ch - VIEWPORT_MARGIN),
        );
      } else {
        ({ side, left, top } = fitsAbove ? placeAbove(rect.x) : placeBelow(rect.x));
      }
    } else if (placement === "right-start") {
      if (fitsRight) {
        side = "left";
        left = rect.x + rect.w + CARD_GAP;
        top = clamp(
          rect.y,
          VIEWPORT_MARGIN,
          Math.max(VIEWPORT_MARGIN, vh - ch - VIEWPORT_MARGIN),
        );
      } else {
        ({ side, left, top } = fitsBelow ? placeBelow(rect.x) : placeAbove(rect.x));
      }
    } else if (placement === "left") {
      if (fitsLeft) {
        side = "right";
        left = rect.x - CARD_GAP - cw;
        top = clamp(
          cy - ch * 0.5,
          VIEWPORT_MARGIN,
          Math.max(VIEWPORT_MARGIN, vh - ch - VIEWPORT_MARGIN),
        );
      } else {
        ({ side, left, top } = fitsBelow ? placeBelow(rect.x + rect.w - cw) : placeAbove(rect.x + rect.w - cw));
      }
    } else if (placement === "top") {
      ({ side, left, top } = fitsAbove || !fitsBelow ? placeAbove(cx - cw * 0.5) : placeBelow(cx - cw * 0.5));
    } else {
      const desiredLeft =
        placement === "bottom-start"
          ? rect.x
          : placement === "bottom-end"
            ? rect.x + rect.w - cw
            : cx - cw * 0.5;
      ({ side, left, top } = fitsBelow || !fitsAbove ? placeBelow(desiredLeft) : placeAbove(desiredLeft));
    }

    // 最终兜底夹紧在可视区域内
    left = Math.round(clamp(left, VIEWPORT_MARGIN, Math.max(VIEWPORT_MARGIN, vw - cw - VIEWPORT_MARGIN)));
    top = Math.round(clamp(top, VIEWPORT_MARGIN, Math.max(VIEWPORT_MARGIN, vh - ch - VIEWPORT_MARGIN)));

    if (!animate || prefersReducedMotion()) {
      card.classList.add("is-instant");
    } else {
      card.classList.remove("is-instant");
    }
    card.style.transform = `translate3d(${left}px, ${top}px, 0)`;

    arrow.dataset.side = side;
    arrow.style.left = "";
    arrow.style.top = "";
    if (side === "top" || side === "bottom") {
      const arrowLeft = clamp(
        Math.round(cx - left - ARROW_HALF),
        ARROW_EDGE_INSET,
        Math.max(ARROW_EDGE_INSET, cw - ARROW_EDGE_INSET - ARROW_HALF * 2),
      );
      arrow.style.left = `${arrowLeft}px`;
    } else {
      const arrowTop = clamp(
        Math.round(cy - top - ARROW_HALF),
        ARROW_EDGE_INSET,
        Math.max(ARROW_EDGE_INSET, ch - ARROW_EDGE_INSET - ARROW_HALF * 2),
      );
      arrow.style.top = `${arrowTop}px`;
    }
  }

  function resolveStepRect(step: GuideStep): GuideRect {
    return clampSpotlightRect(step.getRect() ?? defaultCenterRect());
  }

  function renderStep(animate: boolean): void {
    if (activeStepIndex >= 0 && activeStepIndex !== index) {
      steps[activeStepIndex].onLeave?.();
    }
    const step = steps[index];
    if (activeStepIndex !== index) {
      activeStepIndex = index;
      step.onEnter?.();
    }
    const isFirst = index === 0;
    const isLast = index === steps.length - 1;

    badge.replaceChildren(icon(step.icon));
    titleEl.textContent = step.title;
    counterEl.textContent = `${index + 1} / ${steps.length}`;
    descEl.textContent = step.body;

    if (step.tip) {
      tipEl.hidden = false;
      tipEl.replaceChildren(icon(step.tip.icon, "guide__tip-icon"), document.createTextNode(step.tip.text));
    } else {
      tipEl.hidden = true;
      tipEl.replaceChildren();
    }

    for (let i = 0; i < segButtons.length; i++) {
      const seg = segButtons[i];
      seg.classList.toggle("is-current", i === index);
      seg.classList.toggle("is-done", i < index);
      seg.setAttribute("aria-selected", String(i === index));
    }

    skipBtn.hidden = isLast;
    prevBtn.hidden = isFirst;
    nextBtn.textContent = isLast ? t("guide.done") : t("guide.next");
    nextBtn.className = isLast ? "btn btn--brand btn--sm" : "btn btn--primary btn--sm";

    if (animate && !prefersReducedMotion()) {
      content.classList.remove("is-swap");
      void content.offsetWidth;
      content.classList.add("is-swap");
    }

    const rect = resolveStepRect(step);
    animateSpotlightTo(rect, animate);
    positionCard(rect, step.placement, animate);
  }

  function goTo(nextIdx: number, animate: boolean): void {
    if (closed || nextIdx === index) return;
    index = clamp(nextIdx, 0, steps.length - 1);
    renderStep(animate);
  }

  function syncLayout(): void {
    if (closed) return;
    if (layoutRaf) cancelAnimationFrame(layoutRaf);
    layoutRaf = requestAnimationFrame(() => {
      layoutRaf = 0;
      if (closed) return;
      const step = steps[index];
      step.onLayout?.();
      const rect = resolveStepRect(step);
      animateSpotlightTo(rect, false);
      positionCard(rect, step.placement, false);
    });
  }

  function trapTab(event: KeyboardEvent): void {
    const focusables = Array.from(
      card.querySelectorAll<HTMLElement>("button:not([disabled]):not([hidden])"),
    );
    if (focusables.length === 0) return;
    const first = focusables[0];
    const last = focusables[focusables.length - 1];
    const active = document.activeElement as HTMLElement | null;
    if (event.shiftKey) {
      if (!active || active === first || !card.contains(active)) {
        event.preventDefault();
        last.focus();
      }
    } else if (!active || active === last || !card.contains(active)) {
      event.preventDefault();
      first.focus();
    }
  }

  function onKeyDown(event: KeyboardEvent): void {
    if (closed) return;
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      finish("skip");
      return;
    }
    if (event.key === "Tab") {
      event.stopPropagation();
      trapTab(event);
      return;
    }
    if (event.key === "ArrowRight") {
      event.preventDefault();
      event.stopPropagation();
      if (index < steps.length - 1) goTo(index + 1, true);
      else finish("complete");
      return;
    }
    if (event.key === "ArrowLeft") {
      event.preventDefault();
      event.stopPropagation();
      if (index > 0) goTo(index - 1, true);
      return;
    }
    if ((event.key === "Enter" || event.key === " ") && !(event.target instanceof HTMLButtonElement)) {
      event.preventDefault();
      event.stopPropagation();
      if (index < steps.length - 1) goTo(index + 1, true);
      else finish("complete");
    }
  }

  const ro = new ResizeObserver(() => syncLayout());
  const appEl = document.getElementById("app");
  if (appEl) ro.observe(appEl);
  window.addEventListener("resize", syncLayout);
  window.addEventListener("keydown", onKeyDown, true);

  const cleanup = (): void => {
    if (tweenRaf) cancelAnimationFrame(tweenRaf);
    if (layoutRaf) cancelAnimationFrame(layoutRaf);
    ro.disconnect();
    window.removeEventListener("resize", syncLayout);
    window.removeEventListener("keydown", onKeyDown, true);
  };

  const finish = (reason: "complete" | "skip"): void => {
    if (closed) return;
    closed = true;
    activeGuide = null;
    if (activeStepIndex >= 0) {
      steps[activeStepIndex].onLeave?.();
      activeStepIndex = -1;
    }
    cleanup();
    root.classList.remove("guide--in");
    root.classList.add("guide--out");
    window.setTimeout(() => root.remove(), 140);
    if (prevFocus?.isConnected) prevFocus.focus();
    onFinish(reason);
  };

  activeGuide = { root, cleanup, finish };

  document.body.appendChild(root);
  renderStep(false);
  void root.offsetWidth;
  requestAnimationFrame(() => {
    if (!closed) root.classList.add("guide--in");
  });
  card.focus();
}
