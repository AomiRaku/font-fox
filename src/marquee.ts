// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

/**
 * 超长单行文本动态柔边裁切与往复滚动：
 * - 全部超长文本采用 CSS mask-image 柔边裁切（不使用省略号），滚到起/止端时对应侧柔边自动隐藏。
 * - UI 类超长时自动循环：开头停顿 1s → 平滑滚到末尾 → 停顿 1s → 平滑滚回开头。
 * - 项目类未选中时仅展示静态柔边，选中后按同一节奏往复滚动，取消选中立即归位。
 */

interface MarqueeRule {
  selector: string;
  mode: "auto" | "selected" | "static";
  activeSelector?: string;
  /** 超长时是否自动补充完整文本的 title 工具提示（不覆盖元素原有 title）。 */
  tooltip?: boolean;
}

type Phase = "pause-start" | "forward" | "pause-end" | "backward";

interface MarqueeEntry {
  el: HTMLElement;
  rule: MarqueeRule;
  track: HTMLSpanElement | null;
  overflow: number;
  clientWidth: number;
  active: boolean;
  phase: Phase;
  phaseElapsed: number;
  offset: number;
  lastMaskKey: string;
  managedTitle: boolean;
}

const PAUSE_MS = 1000;
const SPEED_PX_PER_SEC = 36;
const MIN_TRAVEL_MS = 450;
const RAMP_FRACTION = 0.15;
const FADE_MAX_PX = 18;
const OVERFLOW_EPSILON = 1.25;

const RULES: MarqueeRule[] = [
  // 项目类：未选中仅柔边裁切，选中后往复滚动；超长时悬停显示全名提示
  {
    selector: ".row--compact .name",
    mode: "selected",
    activeSelector: ".row.row--selected",
    tooltip: true,
  },
  {
    selector: ".row--compact .cell--lang",
    mode: "selected",
    activeSelector: ".row.row--selected",
    tooltip: true,
  },
  {
    selector: ".row--preview .row__family",
    mode: "selected",
    activeSelector: ".row.row--selected",
    tooltip: true,
  },
  {
    selector: ".row--preview .row__preview:not(:has(img))",
    mode: "selected",
    activeSelector: ".row.row--selected",
    tooltip: true,
  },
  {
    selector: ".row.card .card__title",
    mode: "selected",
    activeSelector: ".row.row--selected",
    tooltip: true,
  },
  {
    selector: ".row.card .card__sub",
    mode: "selected",
    activeSelector: ".row.row--selected",
    tooltip: true,
  },
  {
    selector: ".sidebar__item .sidebar__name",
    mode: "selected",
    activeSelector: ".sidebar__item.is-active",
    tooltip: true,
  },
  {
    selector: ".settings-nav .sidebar__item > span:not(.icon-slot)",
    mode: "selected",
    activeSelector: ".sidebar__item.is-active",
    tooltip: true,
  },
  {
    selector: ".viewer-dir-item__name",
    mode: "selected",
    activeSelector: ".viewer-dir-item.is-selected",
  },

  // UI 类：超长时自动停顿 1s 往复滚动
  { selector: ".dropdown__label", mode: "auto" },
  { selector: ".dropdown__item-text", mode: "auto" },
  { selector: ".ctx__label", mode: "auto" },
  { selector: ".batch-bar__title", mode: "auto" },
  { selector: ".batch-bar__sub", mode: "auto" },
  { selector: ".viewer-titlebar__title", mode: "auto" },
  { selector: ".viewer-dir-head__name", mode: "auto" },
  { selector: ".install-progress__current", mode: "auto" },
  { selector: ".btn > span", mode: "auto" },
  { selector: ".icon-btn--labeled > span", mode: "auto" },

  // 静态列表（无选中态）：仅柔边裁切，超长时悬停显示全名提示
  { selector: ".modal__item-name", mode: "static", tooltip: true },
];

const COMBINED_SELECTOR = RULES.map((r) => r.selector).join(", ");

const entries = new Map<HTMLElement, MarqueeEntry>();
const animating = new Set<MarqueeEntry>();

let initialized = false;
let mutating = false;
let syncRaf = 0;
let animRaf = 0;
let lastTick = 0;
let reducedMotion = false;

/** 梯形速度曲线：首尾各 15% 平滑加减速，中段匀速易读。 */
function trapezoidEase(t: number): number {
  const clamped = Math.max(0, Math.min(1, t));
  const a = RAMP_FRACTION;
  const v = 1 / (1 - a);
  if (clamped < a) {
    return (0.5 * v * clamped * clamped) / a;
  }
  if (clamped <= 1 - a) {
    return 0.5 * v * a + v * (clamped - a);
  }
  const u = 1 - clamped;
  return 1 - (0.5 * v * u * u) / a;
}

function matchRule(el: HTMLElement): MarqueeRule | null {
  for (const rule of RULES) {
    if (el.matches(rule.selector)) return rule;
  }
  return null;
}

function liveTrackOf(el: HTMLElement): HTMLSpanElement | null {
  const first = el.firstElementChild;
  if (
    el.childNodes.length === 1 &&
    first instanceof HTMLSpanElement &&
    first.classList.contains("mq__track")
  ) {
    return first;
  }
  return null;
}

function ensureTrack(el: HTMLElement): HTMLSpanElement {
  const existing = liveTrackOf(el);
  if (existing) return existing;
  mutating = true;
  try {
    const track = document.createElement("span");
    track.className = "mq__track";
    while (el.firstChild) {
      track.appendChild(el.firstChild);
    }
    el.appendChild(track);
    return track;
  } finally {
    mutating = false;
  }
}

function unwrapTrack(entry: MarqueeEntry): void {
  const track = liveTrackOf(entry.el);
  entry.track = null;
  if (!track) return;
  mutating = true;
  try {
    const frag = document.createDocumentFragment();
    while (track.firstChild) {
      frag.appendChild(track.firstChild);
    }
    entry.el.replaceChild(frag, track);
  } finally {
    mutating = false;
  }
}

function fullTextOf(el: HTMLElement): string {
  if (el.classList.contains("card__title")) {
    const name = el.querySelector(".card__name")?.textContent?.trim() ?? "";
    const style = el.querySelector(".card__style")?.textContent?.trim() ?? "";
    return style ? `${name} ${style}` : name;
  }
  return (el.textContent ?? "").trim();
}

function clearManagedTitle(entry: MarqueeEntry): void {
  if (!entry.managedTitle) return;
  entry.el.removeAttribute("title");
  entry.managedTitle = false;
}

function syncManagedTitle(entry: MarqueeEntry): void {
  if (!entry.rule.tooltip) return;
  if (entry.overflow <= 0) {
    clearManagedTitle(entry);
    return;
  }
  if (!entry.managedTitle && (entry.el.hasAttribute("title") || entry.el.closest("[title]"))) {
    return;
  }
  const text = fullTextOf(entry.el);
  if (!text) {
    clearManagedTitle(entry);
    return;
  }
  if (entry.el.title !== text) entry.el.title = text;
  entry.managedTitle = true;
}

function clearMask(entry: MarqueeEntry): void {
  if (entry.lastMaskKey === "") return;
  entry.el.style.maskImage = "";
  entry.el.style.webkitMaskImage = "";
  entry.lastMaskKey = "";
}

function applyMask(entry: MarqueeEntry, offset: number): void {
  const { el, overflow, clientWidth } = entry;
  if (overflow <= 0 || clientWidth <= 0) {
    clearMask(entry);
    return;
  }
  const fadeMax = Math.min(FADE_MAX_PX, Math.max(8, Math.floor(clientWidth * 0.25)));
  const left = offset <= 0.5 ? 0 : Math.min(fadeMax, Math.round(offset * 1.5));
  const rem = overflow - offset;
  const right = rem <= 0.5 ? 0 : Math.min(fadeMax, Math.round(rem * 1.5));
  const key = `${left}:${right}`;
  if (key === entry.lastMaskKey) return;
  entry.lastMaskKey = key;

  let mask = "";
  if (left > 0 && right > 0) {
    mask = `linear-gradient(to right, transparent 0, #000 ${left}px, #000 calc(100% - ${right}px), transparent 100%)`;
  } else if (right > 0) {
    mask = `linear-gradient(to right, #000 0, #000 calc(100% - ${right}px), transparent 100%)`;
  } else if (left > 0) {
    mask = `linear-gradient(to right, transparent 0, #000 ${left}px, #000 100%)`;
  }
  el.style.maskImage = mask;
  el.style.webkitMaskImage = mask;
}

function measureOverflow(el: HTMLElement, track: HTMLSpanElement | null): {
  overflow: number;
  clientWidth: number;
} {
  const clientWidth = el.clientWidth;
  if (clientWidth <= 0) return { overflow: 0, clientWidth: 0 };

  let rawOverflow: number;
  if (track) {
    const cs = getComputedStyle(el);
    const padX = (parseFloat(cs.paddingLeft) || 0) + (parseFloat(cs.paddingRight) || 0);
    const innerWidth = Math.max(0, el.getBoundingClientRect().width - padX);
    rawOverflow = track.getBoundingClientRect().width - innerWidth;
  } else {
    rawOverflow = el.scrollWidth - clientWidth;
  }
  const overflow = rawOverflow > OVERFLOW_EPSILON ? Math.ceil(rawOverflow) : 0;
  return { overflow, clientWidth };
}

function stopAnimation(entry: MarqueeEntry, unwrap: boolean): void {
  animating.delete(entry);
  entry.active = false;
  entry.phase = "pause-start";
  entry.phaseElapsed = 0;
  entry.offset = 0;
  if (entry.track) {
    entry.track.classList.remove("mq__track--moving");
    entry.track.style.transform = "";
  }
  if (unwrap) unwrapTrack(entry);
}

function shouldScroll(el: HTMLElement, rule: MarqueeRule): boolean {
  if (reducedMotion || rule.mode === "static") return false;
  if (rule.mode === "auto") return true;
  return Boolean(rule.activeSelector && el.closest(rule.activeSelector));
}

function startAnimLoop(): void {
  if (animRaf || animating.size === 0 || document.hidden) return;
  lastTick = performance.now();
  animRaf = requestAnimationFrame(stepAnimations);
}

function stopAnimLoop(): void {
  if (!animRaf) return;
  cancelAnimationFrame(animRaf);
  animRaf = 0;
}

function stepAnimations(now: number): void {
  animRaf = 0;
  if (document.hidden || animating.size === 0) return;

  const dt = Math.min(64, Math.max(0, now - lastTick));
  lastTick = now;

  for (const entry of Array.from(animating)) {
    if (!entry.el.isConnected || !entry.track || entry.track.parentElement !== entry.el) {
      stopAnimation(entry, false);
      clearMask(entry);
      clearManagedTitle(entry);
      entries.delete(entry.el);
      continue;
    }

    const overflow = entry.overflow;
    if (overflow <= 0) {
      stopAnimation(entry, true);
      clearMask(entry);
      clearManagedTitle(entry);
      continue;
    }

    const travelMs = Math.max(MIN_TRAVEL_MS, (overflow / SPEED_PX_PER_SEC) * 1000);
    entry.phaseElapsed += dt;

    let moving = false;
    while (true) {
      if (entry.phase === "pause-start") {
        if (entry.phaseElapsed < PAUSE_MS) {
          entry.offset = 0;
          break;
        }
        entry.phaseElapsed -= PAUSE_MS;
        entry.phase = "forward";
      } else if (entry.phase === "forward") {
        if (entry.phaseElapsed < travelMs) {
          entry.offset = overflow * trapezoidEase(entry.phaseElapsed / travelMs);
          moving = true;
          break;
        }
        entry.phaseElapsed -= travelMs;
        entry.phase = "pause-end";
      } else if (entry.phase === "pause-end") {
        if (entry.phaseElapsed < PAUSE_MS) {
          entry.offset = overflow;
          break;
        }
        entry.phaseElapsed -= PAUSE_MS;
        entry.phase = "backward";
      } else {
        if (entry.phaseElapsed < travelMs) {
          entry.offset = overflow * (1 - trapezoidEase(entry.phaseElapsed / travelMs));
          moving = true;
          break;
        }
        entry.phaseElapsed -= travelMs;
        entry.phase = "pause-start";
      }
    }

    entry.track.classList.toggle("mq__track--moving", moving);
    entry.track.style.transform = `translate3d(${-entry.offset.toFixed(2)}px, 0, 0)`;
    applyMask(entry, entry.offset);
  }

  if (animating.size > 0 && !document.hidden) {
    animRaf = requestAnimationFrame(stepAnimations);
  }
}

/** 批量读写分离：先测量当前视口内的候选元素，再统一应用柔边遮罩与滚动状态。 */
function syncAll(): void {
  syncRaf = 0;

  // 1) 清理已移除或不再匹配规则的旧条目
  for (const [el, entry] of Array.from(entries)) {
    if (!el.isConnected || !el.matches(entry.rule.selector)) {
      stopAnimation(entry, false);
      clearMask(entry);
      clearManagedTitle(entry);
      entries.delete(el);
    }
  }

  const matched = Array.from(document.querySelectorAll<HTMLElement>(COMBINED_SELECTOR));

  // 2) 读阶段：集中读取几何与状态，避免读写交错触发回流
  const snapshots: Array<{
    el: HTMLElement;
    rule: MarqueeRule;
    existing: MarqueeEntry | undefined;
    trackLost: boolean;
    overflow: number;
    clientWidth: number;
    wantScroll: boolean;
  }> = [];

  for (const el of matched) {
    const existing = entries.get(el);
    const rule = existing?.rule ?? matchRule(el);
    if (!rule) continue;
    const currentTrack = liveTrackOf(el);
    const trackLost = Boolean(existing?.track && currentTrack !== existing.track);
    const { overflow, clientWidth } = measureOverflow(el, currentTrack);
    const wantScroll = overflow > 0 && shouldScroll(el, rule);
    snapshots.push({
      el,
      rule,
      existing,
      trackLost,
      overflow,
      clientWidth,
      wantScroll,
    });
  }

  // 3) 写阶段：更新 DOM 包装、遮罩与动画集合
  const newlyWrapped: MarqueeEntry[] = [];

  for (const snap of snapshots) {
    const { el, rule, existing, trackLost, overflow, clientWidth, wantScroll } = snap;

    if (overflow <= 0 || clientWidth <= 0) {
      if (existing) {
        stopAnimation(existing, true);
        clearMask(existing);
        clearManagedTitle(existing);
        entries.delete(el);
      }
      continue;
    }

    const entry: MarqueeEntry = existing ?? {
      el,
      rule,
      track: liveTrackOf(el),
      overflow,
      clientWidth,
      active: false,
      phase: "pause-start",
      phaseElapsed: 0,
      offset: 0,
      lastMaskKey: "",
      managedTitle: false,
    };

    if (trackLost) {
      animating.delete(entry);
      entry.track = null;
      entry.active = false;
      entry.phase = "pause-start";
      entry.phaseElapsed = 0;
      entry.offset = 0;
    }

    entry.overflow = overflow;
    entry.clientWidth = clientWidth;
    entries.set(el, entry);
    syncManagedTitle(entry);

    if (!wantScroll) {
      if (entry.active || entry.track) {
        stopAnimation(entry, true);
      }
      applyMask(entry, 0);
      continue;
    }

    const hadTrack = Boolean(liveTrackOf(el));
    entry.track = ensureTrack(el);
    if (!hadTrack) newlyWrapped.push(entry);

    if (!entry.active) {
      entry.active = true;
      entry.phase = "pause-start";
      entry.phaseElapsed = 0;
      entry.offset = 0;
      entry.track.style.transform = "translate3d(0, 0, 0)";
      applyMask(entry, 0);
      animating.add(entry);
    } else {
      entry.offset = Math.min(entry.offset, entry.overflow);
      entry.track.style.transform = `translate3d(${-entry.offset.toFixed(2)}px, 0, 0)`;
      applyMask(entry, entry.offset);
    }
  }

  // 新包入 .mq__track 的元素按精确亚像素宽度复测一次，保证滚到末尾刚好贴齐右边缘
  if (newlyWrapped.length > 0) {
    const remeasured = newlyWrapped.map((entry) => ({
      entry,
      ...measureOverflow(entry.el, entry.track),
    }));
    for (const { entry, overflow, clientWidth } of remeasured) {
      entry.overflow = overflow;
      entry.clientWidth = clientWidth;
      if (overflow <= 0) {
        stopAnimation(entry, true);
        clearMask(entry);
        clearManagedTitle(entry);
        entries.delete(entry.el);
      } else {
        syncManagedTitle(entry);
        applyMask(entry, entry.offset);
      }
    }
  }

  if (animating.size > 0) {
    startAnimLoop();
  } else {
    stopAnimLoop();
  }
}

export function scheduleMarqueeSync(): void {
  if (!initialized || syncRaf) return;
  syncRaf = requestAnimationFrame(syncAll);
}

/** 启动全局超长文本柔边裁切与往复滚动引擎（幂等，每个窗口入口调用一次）。 */
export function initMarquee(): void {
  if (initialized) return;
  initialized = true;

  const media = window.matchMedia("(prefers-reduced-motion: reduce)");
  reducedMotion = media.matches;
  media.addEventListener("change", (event) => {
    reducedMotion = event.matches;
    scheduleMarqueeSync();
  });

  const mo = new MutationObserver(() => {
    if (mutating) return;
    scheduleMarqueeSync();
  });
  mo.observe(document.body, {
    subtree: true,
    childList: true,
    characterData: true,
    attributes: true,
    attributeFilter: ["class", "hidden", "data-view", "data-mode"],
  });

  const ro = new ResizeObserver(() => scheduleMarqueeSync());
  ro.observe(document.body);
  for (const sel of [".pane--list", ".sidebar", ".viewer-main", ".viewer-sidebar"]) {
    const node = document.querySelector<HTMLElement>(sel);
    if (node) ro.observe(node);
  }

  window.addEventListener("resize", scheduleMarqueeSync);
  document.body.addEventListener("transitionend", (event) => {
    if (event.propertyName === "margin-right" || event.propertyName === "width") {
      scheduleMarqueeSync();
    }
  });
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      stopAnimLoop();
    } else if (animating.size > 0) {
      startAnimLoop();
    }
  });

  scheduleMarqueeSync();
}
