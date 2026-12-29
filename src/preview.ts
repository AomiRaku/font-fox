// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

/**
 * 预览样字由 Rust 栅格化为 PNG，前端负责贴图和缓存。
 */

import { invoke } from "@tauri-apps/api/core";

import { t } from "./i18n";
import type { FontEntry } from "./types";

/** data URL 缓存条数上限 */
const MAX_CACHED = 400;

export interface PreviewRequest {
  entry: FontEntry;
  text: string;
  /** CSS 像素字号 */
  fontSize: number;
  /** `#rrggbb` */
  color: string;
  /** 折行宽度（CSS px）；0 / 缺省表示不折行 */
  maxWidth?: number;
  /** 折行区域最大高度（CSS px）；传入后按高度上限截断行数 */
  maxHeight?: number;
  /** 单行裁剪宽度（CSS px）；传入后仅栅格化可视宽度内字形 */
  clipWidth?: number;
  /** 可变字体的 `wght` 值；0 / 缺省表示不实例化 */
  weight?: number;
  /** 可变字体轴值；键为四字符标签。 */
  axes?: Record<string, number>;
  /**
   * 预览文字缺字时是否回退到字体自身字符集。
   * 默认预览文字为 true；用户手动输入的预览文字为 false（改为显示提示）。
   */
  allowFallback?: boolean;
}

/** 缺字提示的回调标记 */
export type PreviewDone = (url: string | null, noGlyphs?: boolean) => void;

/** 可变字体预览使用的字重。 */
export function previewWeight(entry: FontEntry): number {
  if (!entry.variable) return 0;
  const min = entry.weightMin || 100;
  const max = entry.weightMax || 900;
  if (min <= 400 && 400 <= max) return 400;
  return Math.round((min + max) / 2);
}

/** 列表与详情里显示的样式文案：可变字体统一显示「可变字体」。 */
export function styleLabel(entry: FontEntry): string {
  return entry.variable ? t("list.styleVariable") : entry.style;
}

function keyOf(request: PreviewRequest): string {
  const dpr = window.devicePixelRatio || 1;
  const axes = Object.entries(request.axes ?? {})
    .sort(([a], [b]) => a.localeCompare(b))
    .map(([tag, value]) => `${tag}=${value}`)
    .join(",");
  return `${request.entry.path}|${request.entry.faceIndex ?? 0}|${request.entry.size}|${request.entry.addedAt}|${request.fontSize}|${request.color}|${dpr}|${request.maxWidth ?? 0}|${request.maxHeight ?? 0}|${request.clipWidth ?? 0}|${request.weight ?? 0}|${axes}|${request.allowFallback !== false}|${request.text}`;
}

/** 把 `rgb(r, g, b)` / `#rrggbb` 统一成 `#rrggbb`。 */
export function toHexColor(color: string): string {
  const text = color.trim();
  if (text.startsWith("#")) {
    return text.length >= 7 ? text.slice(0, 7) : text;
  }
  const match = text.match(/rgba?\(\s*(\d+)[,\s]+(\d+)[,\s]+(\d+)/i);
  if (!match) return "#000000";
  const hex = (value: string) =>
    Math.min(255, Number(value)).toString(16).padStart(2, "0");
  return `#${hex(match[1])}${hex(match[2])}${hex(match[3])}`;
}

export class PreviewPool {
  private readonly cache = new Map<string, string>();
  private readonly order: string[] = [];
  private readonly waiters = new Map<string, PreviewDone[]>();
  private readonly retryAt = new Map<string, number>();
  /** 预览文字在该字体里「完全不存在对应字符」的 key：结果确定，后续直接提示 */
  private readonly noGlyphsKeys = new Set<string>();
  /** 缓存代次：resetBitmaps() 递增，丢弃重置前发出的在途渲染回写。 */
  private epoch = 0;
  /** 实时预览槽：只保留一张，切字体时清掉（不写缓存） */
  private liveSeq = 0;
  private liveUrl: string | null = null;
  private liveKey = "";

  /** 释放实时预览图（切换字体 / 关闭详情时调用）。 */
  clearLive(): void {
    this.liveSeq += 1;
    this.liveUrl = null;
    this.liveKey = "";
  }

  /** 主题 / 缩放变化后清空缓存（颜色或像素密度变了，旧图作废）。 */
  resetBitmaps(): void {
    this.epoch += 1;
    this.cache.clear();
    this.order.length = 0;
    this.waiters.clear();
    this.retryAt.clear();
    this.noGlyphsKeys.clear();
  }


  /**
   * 请求一张样字图。命中缓存时同步回调，否则异步回调；
   * 失败回调 `null`，5 秒内不重试，之后再次渲染会重新请求。
   */
  request(
    request: PreviewRequest,
    done: PreviewDone,
    options: { live?: boolean } = {},
  ): void {
    if (options.live) {
      this.requestLive(request, done);
      return;
    }
    const key = keyOf(request);
    const cached = this.cache.get(key);
    if (cached) {
      this.touch(key);
      done(cached);
      return;
    }
    if (this.noGlyphsKeys.has(key)) {
      done(null, true);
      return;
    }
    const retry = this.retryAt.get(key);
    if (retry && Date.now() < retry) {
      done(null);
      return;
    }

    const queue = this.waiters.get(key);
    if (queue) {
      queue.push(done);
      return;
    }
    this.waiters.set(key, [done]);
    const epoch = this.epoch;

    void this.render(request, false)
      .then((url) => {
        if (epoch !== this.epoch) return;
        const waiting = this.waiters.get(key) ?? [];
        this.waiters.delete(key);
        this.retryAt.delete(key);
        this.store(key, url);
        for (const callback of waiting) callback(url);
      })
      .catch((error: unknown) => {
        if (epoch !== this.epoch) return;
        const waiting = this.waiters.get(key) ?? [];
        this.waiters.delete(key);
        const noGlyphs = String(error).includes("NO_GLYPHS");
        if (noGlyphs) {
          this.noGlyphsKeys.add(key);
        } else {
          this.retryAt.set(key, Date.now() + 5000);
        }
        for (const callback of waiting) callback(null, noGlyphs);
      });
  }

  /** 拖动字重滑块时的单槽预览：不读缓存、不写缓存，只保留最后一张。 */
  private requestLive(request: PreviewRequest, done: PreviewDone): void {
    const key = keyOf(request);
    if (this.liveKey === key && this.liveUrl) {
      done(this.liveUrl);
      return;
    }
    const seq = ++this.liveSeq;
    void this.render(request, true)
      .then((url) => {
        if (seq !== this.liveSeq) return;
        this.liveUrl = url;
        this.liveKey = key;
        done(url);
      })
      .catch((error: unknown) => {
        if (seq !== this.liveSeq) return;
        done(null, String(error).includes("NO_GLYPHS"));
      });
  }

  private render(request: PreviewRequest, fresh: boolean): Promise<string> {
    const dpr = window.devicePixelRatio || 1;
    return invoke<string>("render_preview", {
      path: request.entry.path,
      faceIndex: request.entry.faceIndex ?? 0,
      text: request.text,
      size: request.fontSize,
      color: request.color,
      dpr,
      maxWidth: request.maxWidth && request.maxWidth > 0 ? request.maxWidth : null,
      maxHeight: request.maxHeight && request.maxHeight > 0 ? request.maxHeight : null,
      clipWidth: request.clipWidth && request.clipWidth > 0 ? request.clipWidth : null,
      weight: request.weight && request.weight > 0 ? request.weight : null,
      axes: request.axes ?? null,
      fresh,
      fallback: request.allowFallback !== false,
    });
  }

  private store(key: string, url: string): void {
    this.cache.set(key, url);
    this.order.push(key);
    while (this.order.length > MAX_CACHED) {
      const oldest = this.order.shift();
      if (!oldest) break;
      this.cache.delete(oldest);
    }
  }

  private touch(key: string): void {
    const index = this.order.indexOf(key);
    if (index >= 0) {
      this.order.splice(index, 1);
      this.order.push(key);
    }
  }
}
