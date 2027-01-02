// Deterministic 72-second (120 BPM, 36 bars) Editorial Motion Engine with multi-mode architectural transitions.
import { ASSOC_FORMATS, DURATION, INSTALLER_CANDIDATES, VIEWER_DIR_FILES } from "./data.js";
import { iconHtml } from "./icons-data.js";
import {
  FOX_LOGO_SVG,
  buildDetailPanelMarkup,
  buildExplorerMarkup,
  buildInstallerMarkup,
  buildMainWindowMarkup,
  buildSettingsAssocMarkup,
  buildViewerMarkup,
  renderFontListHtml,
} from "./ui-builders.js";

const clamp = (v, lo = 0, hi = 1) => Math.max(lo, Math.min(hi, v));
const lerp = (a, b, t) => a + (b - a) * t;
const progress = (t, a, b) => (b <= a ? (t >= b ? 1 : 0) : clamp((t - a) / (b - a), 0, 1));

function cubicBezier(p1x, p1y, p2x, p2y) {
  const cx = 3 * p1x;
  const bx = 3 * (p2x - p1x) - cx;
  const ax = 1 - cx - bx;
  const cy = 3 * p1y;
  const by = 3 * (p2y - p1y) - cy;
  const ay = 1 - cy - by;
  const sampleX = (u) => ((ax * u + bx) * u + cx) * u;
  const sampleY = (u) => ((ay * u + by) * u + cy) * u;
  const sampleDx = (u) => (3 * ax * u + 2 * bx) * u + cx;
  return (x) => {
    if (x <= 0) return 0;
    if (x >= 1) return 1;
    let u = x;
    for (let i = 0; i < 6; i++) {
      const err = sampleX(u) - x;
      const dx = sampleDx(u);
      if (Math.abs(err) < 1e-5 || Math.abs(dx) < 1e-5) break;
      u -= err / dx;
    }
    return sampleY(clamp(u, 0, 1));
  };
}

const ease = cubicBezier(0.2, 0, 0, 1);
const easeOutQuart = (x) => 1 - Math.pow(1 - clamp(x, 0, 1), 4);
const easeOutQuint = (x) => 1 - Math.pow(1 - clamp(x, 0, 1), 5);
const easeInOut = (x) => (x < 0.5 ? 2 * x * x : 1 - Math.pow(-2 * x + 2, 2) / 2);

function captionAlphaAt(t, cuts, halfDur = 0.13) {
  let a = 1;
  for (const c of cuts) {
    const d = Math.abs(t - c);
    if (d < halfDur) a = Math.min(a, d / halfDur);
  }
  return clamp(a, 0, 1);
}

const STAGE_W = 1920;
const STAGE_H = 1080;
const LIVE_TYPING_TEXT = "FontFox 设计排版";
const VIEWER_TYPING_TEXT = "FontFox 2026";

const GLYPH_TILE_W = 1040;
const GLYPH_TILE_H = 600;
const GLYPH_SCROLL_SPEED = 52; // px/s along the -18deg tilted typographic plane

const GLYPH_MATRIX = [
  [
    { ch: "永", font: '300 50px "Source Han Serif SC", "MiSans", serif', a: 1.0 },
    { ch: "Aa", font: '600 44px "Georgia", serif', a: 0.86 },
    { ch: "한", font: '300 46px "Malgun Gothic", sans-serif', a: 0.74 },
    { ch: "Ω", font: '400 46px "Georgia", "MiSans", serif', a: 0.92 },
    { ch: "あ", font: '300 48px "Yu Gothic UI", "Meiryo", sans-serif', a: 0.8 },
    { ch: "Ж", font: '400 44px "Georgia", "MiSans", serif', a: 0.7 },
    { ch: "ع", font: '400 48px "Segoe UI", "Tahoma", sans-serif', a: 0.84 },
    { ch: "Qq", font: '300 44px "MiSans", sans-serif', a: 0.74 },
  ],
  [
    { ch: "Gg", font: '400 48px "Georgia", serif', a: 0.9 },
    { ch: "字", font: '600 44px "MiSans", sans-serif', a: 0.76 },
    { ch: "अ", font: '400 46px "Nirmala UI", sans-serif', a: 0.8 },
    { ch: "ア", font: '300 46px "Yu Gothic UI", "Meiryo", sans-serif', a: 0.7 },
    { ch: "Д", font: '300 44px "MiSans", sans-serif', a: 0.82 },
    { ch: "글", font: '600 42px "Malgun Gothic", sans-serif', a: 0.74 },
    { ch: "ß", font: '400 48px "Georgia", serif', a: 0.88 },
    { ch: "韵", font: '300 48px "Source Han Serif SC", "MiSans", serif', a: 0.78 },
  ],
  [
    { ch: "Δ", font: '300 46px "MiSans", sans-serif', a: 0.78 },
    { ch: "書", font: '400 48px "Source Han Serif SC", "MiSans", serif', a: 0.95 },
    { ch: "ก", font: '400 46px "Leelawadee UI", sans-serif', a: 0.76 },
    { ch: "Rr", font: '600 44px "MiSans", sans-serif', a: 0.86 },
    { ch: "빛", font: '300 46px "Malgun Gothic", sans-serif', a: 0.72 },
    { ch: "ق", font: '400 48px "Segoe UI", "Tahoma", sans-serif', a: 0.82 },
    { ch: "の", font: '300 48px "Yu Gothic UI", "Meiryo", sans-serif', a: 0.9 },
    { ch: "Ф", font: '400 44px "Georgia", "MiSans", serif', a: 0.74 },
  ],
  [
    { ch: "Æ", font: '400 46px "Georgia", serif', a: 0.86 },
    { ch: "墨", font: '300 48px "MiSans", sans-serif', a: 0.76 },
    { ch: "λ", font: '400 48px "Georgia", "MiSans", serif', a: 0.92 },
    { ch: "カ", font: '600 42px "Yu Gothic UI", "Meiryo", sans-serif', a: 0.72 },
    { ch: "क", font: '400 46px "Nirmala UI", sans-serif', a: 0.78 },
    { ch: "가", font: '400 44px "Malgun Gothic", sans-serif', a: 0.84 },
    { ch: "Я", font: '300 44px "MiSans", sans-serif', a: 0.72 },
    { ch: "文", font: '600 46px "Source Han Serif SC", "MiSans", serif', a: 0.88 },
  ],
  [
    { ch: "Σ", font: '400 46px "Georgia", "MiSans", serif', a: 0.8 },
    { ch: "ن", font: '400 48px "Segoe UI", "Tahoma", sans-serif', a: 0.74 },
    { ch: "明", font: '300 48px "MiSans", sans-serif', a: 0.92 },
    { ch: "Œ", font: '400 46px "Georgia", serif', a: 0.74 },
    { ch: "ข", font: '400 46px "Leelawadee UI", sans-serif', a: 0.82 },
    { ch: "봄", font: '300 46px "Malgun Gothic", sans-serif', a: 0.76 },
    { ch: "Б", font: '600 42px "MiSans", sans-serif', a: 0.74 },
    { ch: "&", font: '400 50px "Georgia", serif', a: 0.94 },
  ],
];

function renderGlyphTileDataUrl(inkColor) {
  const scale = 2;
  const canvas = document.createElement("canvas");
  canvas.width = GLYPH_TILE_W * scale;
  canvas.height = GLYPH_TILE_H * scale;
  const ctx = canvas.getContext("2d");
  ctx.scale(scale, scale);
  ctx.textAlign = "center";
  ctx.textBaseline = "middle";
  ctx.fillStyle = inkColor;

  const rows = GLYPH_MATRIX.length;
  const cols = GLYPH_MATRIX[0].length;
  const cellW = GLYPH_TILE_W / cols;
  const cellH = GLYPH_TILE_H / rows;

  for (let r = 0; r < rows; r++) {
    const rowOffset = r % 2 === 1 ? cellW * 0.5 : 0;
    const y = (r + 0.5) * cellH;
    for (let c = 0; c < cols; c++) {
      const item = GLYPH_MATRIX[r][c];
      const x = (c + 0.5) * cellW + rowOffset;
      ctx.font = item.font;
      ctx.globalAlpha = item.a;
      ctx.fillText(item.ch, x, y);
      // Wrap across horizontal seam so odd-row brick offsets tile seamlessly
      if (x + cellW * 0.5 > GLYPH_TILE_W) {
        ctx.fillText(item.ch, x - GLYPH_TILE_W, y);
      } else if (x - cellW * 0.5 < 0) {
        ctx.fillText(item.ch, x + GLYPH_TILE_W, y);
      }
    }
  }
  return canvas.toDataURL("image/png");
}

export function initPromoTimeline() {
  const stageEl = document.getElementById("stage");
  const byId = (id) => document.getElementById(id);

  function rebuildGlyphBackdrop() {
    const darkInkUrl = renderGlyphTileDataUrl("#1a1a1c");
    const lightInkUrl = renderGlyphTileDataUrl("#ffffff");
    stageEl.style.setProperty("--glyph-tile-dark-ink", `url("${darkInkUrl}")`);
    stageEl.style.setProperty("--glyph-tile-light-ink", `url("${lightInkUrl}")`);
  }
  rebuildGlyphBackdrop();

  byId("intro-logo-slot").innerHTML = FOX_LOGO_SVG;
  byId("outro-logo-slot").innerHTML = FOX_LOGO_SVG;
  document.querySelectorAll(".icon-slot").forEach((el) => {
    el.innerHTML = iconHtml(el.dataset.icon);
  });

  // Mount 1:1 FontFox windows (248-font catalog)
  const s1Win = byId("s1-window");
  s1Win.dataset.theme = "light";
  s1Win.innerHTML = buildMainWindowMarkup("s1", { countAll: 248, countFav: 0, countHidden: 2 });

  const s2Win = byId("s2-window");
  s2Win.dataset.theme = "light";
  s2Win.innerHTML = buildMainWindowMarkup("s2", { countAll: 248, countFav: 0, countHidden: 2, detailOpen: true });
  const s2Detail = s2Win.querySelector('[data-ref="detail"]');
  s2Detail.innerHTML = buildDetailPanelMarkup();

  const s3Win = byId("s3-window");
  s3Win.dataset.theme = "light";
  s3Win.innerHTML = buildMainWindowMarkup("s3", { countAll: 248, countFav: 0, countHidden: 2 });

  const s5MainWin = byId("s5-main-window");
  s5MainWin.dataset.theme = "light";
  s5MainWin.innerHTML = buildMainWindowMarkup("s5", { countAll: 248, countFav: 0, countHidden: 2 });

  const s5InstWin = byId("s5-installer-window");
  s5InstWin.dataset.theme = "light";
  s5InstWin.innerHTML = buildInstallerMarkup();

  const s4AssocWin = byId("s4-assoc-window");
  s4AssocWin.dataset.theme = "dark";
  s4AssocWin.innerHTML = buildSettingsAssocMarkup();
  const s4BgCount = s4AssocWin.querySelector('[data-ref="count-all"]');
  if (s4BgCount) s4BgCount.textContent = "248";
  const s4BgRows = s4AssocWin.querySelector('[data-ref="rows"]');
  if (s4BgRows) s4BgRows.innerHTML = renderFontListHtml({ viewMode: "compact", selectedId: "source-han-sans" });

  const s4ExpWin = byId("s4-exp-window");
  s4ExpWin.dataset.theme = "dark";
  s4ExpWin.innerHTML = buildExplorerMarkup();

  const s4ViewerWin = byId("s4-viewer-window");
  s4ViewerWin.dataset.theme = "dark";
  s4ViewerWin.innerHTML = buildViewerMarkup();

  const scenes = {
    intro: byId("scene-intro"),
    legacy: byId("scene-legacy"),
    trio: byId("scene-trio"),
    views: byId("scene-views"),
    detail: byId("scene-detail"),
    toggle: byId("scene-toggle"),
    installer: byId("scene-installer"),
    dark: byId("scene-dark"),
    overview: byId("scene-overview"),
    outro: byId("scene-outro"),
    beat: byId("scene-beat"),
  };

  const bladeEl = byId("curtain-blade");
  const blade2El = byId("curtain-blade-2");
  const bladeHEl = byId("curtain-blade-h");
  const cursorEl = byId("promo-cursor");
  const cursorRing = byId("promo-cursor-ring");

  const trioCards = document.querySelectorAll("[data-trio]");
  const bentoCards = document.querySelectorAll("[data-bento]");

  const s1Rows = s1Win.querySelector('[data-ref="rows"]');
  const s1ViewCluster = s1Win.querySelector('[data-ref="view-cluster"]');
  const s1SegThumb = s1Win.querySelector('[data-ref="seg-thumb"]');
  const s1SegBtns = s1Win.querySelectorAll(".seg");
  const s1PreviewBtn = s1Win.querySelector('[data-ref="preview-btn"]');
  const s1PreviewPop = s1Win.querySelector('[data-ref="preview-popover"]');
  const s1PreviewPh = s1Win.querySelector('[data-ref="preview-placeholder"]');
  const s1PreviewVal = s1Win.querySelector('[data-ref="preview-val"]');
  const s1PreviewCaret = s1Win.querySelector('[data-ref="preview-caret"]');
  const s1PreviewClear = s1Win.querySelector('[data-ref="preview-clear"]');
  const s1ActionsBtn = s1Win.querySelector('[data-ref="actions-btn"]');
  const s1ActionsMenu = s1Win.querySelector('[data-ref="actions-menu"]');
  const s1CtxDelete = s1Win.querySelector('[data-ref="ctx-delete"]');
  const s1DeleteModal = s1Win.querySelector('[data-ref="delete-modal"]');
  const s1DeleteConfirm = s1Win.querySelector('[data-ref="delete-confirm-btn"]');
  const s1CountAll = s1Win.querySelector('[data-ref="count-all"]');
  const s1SearchBox = s1Win.querySelector('[data-ref="search-box"]');
  const s1SearchInput = s1Win.querySelector('[data-ref="search-input"]');
  const s1SearchVal = s1Win.querySelector('[data-ref="search-val"]');
  const s1SearchPh = s1Win.querySelector('[data-ref="search-placeholder"]');
  const s1SearchCaret = s1Win.querySelector('[data-ref="search-caret"]');
  const s1SearchClear = s1Win.querySelector('[data-ref="search-clear"]');
  const s1ToastStack = s1Win.querySelector('[data-ref="toast-stack"]');
  const s1Title = byId("s1-title");
  const s1ModeChips = document.querySelectorAll("[data-mode-pill]");

  const s2Rows = s2Win.querySelector('[data-ref="rows"]');
  const s2DetailToggleBtn = s2Win.querySelector('[data-ref="detail-toggle"]');
  const s2DetailToggleIcon = s2Win.querySelector('[data-ref="detail-toggle-icon"]');
  const s2WghtNum = byId("s2-wght-num");
  const s2WghtFill = byId("s2-wght-fill");

  const s3Rows = s3Win.querySelector('[data-ref="rows"]');
  const s3CountHidden = s3Win.querySelector('[data-ref="count-hidden"]');
  const s3ToastStack = s3Win.querySelector('[data-ref="toast-stack"]');
  const s3Tooltip = s3Win.querySelector('[data-ref="lock-tooltip"]');
  const s3Title = byId("s3-title");
  const s3Sub = byId("s3-sub");

  const s5Title = byId("s5-title");
  const s5Rows = s5MainWin.querySelector('[data-ref="rows"]');
  const s5DropOverlay = s5MainWin.querySelector('[data-ref="drop-overlay"]');
  const s5DragFolder = byId("s5-drag-folder");
  const s5InstLayer = byId("s5-inst-layer");
  const s5ProgModal = s5InstWin.querySelector('[data-ref="inst-progress-modal"]');
  const s5ProgFill = s5InstWin.querySelector('[data-ref="inst-progress-fill"]');
  const s5ProgCurr = s5InstWin.querySelector('[data-ref="inst-progress-current"]');
  const s5ProgCount = s5InstWin.querySelector('[data-ref="inst-progress-count"]');
  const s5DoneModal = s5InstWin.querySelector('[data-ref="inst-done-modal"]');

  const s4Title = byId("s4-title");
  const s4Badge = byId("s4-badge");
  const s4AssocLayer = byId("s4-assoc-layer");
  const s4ExpLayer = byId("s4-exp-layer");
  const s4ViewerLayer = byId("s4-viewer-layer");
  const s4IconPulse = byId("s4-icon-pulse");
  const s4ViewerPages = {
    0: s4ViewerWin.querySelector('[data-ref="viewer-page-0"]'),
    1: s4ViewerWin.querySelector('[data-ref="viewer-page-1"]'),
    2: s4ViewerWin.querySelector('[data-ref="viewer-page-2"]'),
    3: s4ViewerWin.querySelector('[data-ref="viewer-page-3"]'),
    4: s4ViewerWin.querySelector('[data-ref="viewer-page-4"]'),
    5: s4ViewerWin.querySelector('[data-ref="viewer-page-5"]'),
  };
  const s4ViewerTitle = s4ViewerWin.querySelector('[data-ref="viewer-title"]');
  const s4ViewerDirCount = s4ViewerWin.querySelector('[data-ref="viewer-dir-count"]');
  const s4ViewerDirItems = s4ViewerWin.querySelectorAll(".viewer-dir-item");
  const s4ViewerInstallBtn = s4ViewerWin.querySelector('[data-ref="viewer-install"]');
  const s4ViewerInstallLabel = s4ViewerWin.querySelector('[data-ref="viewer-install-label"]');
  const s4ViewerPrevBtn = s4ViewerWin.querySelector('[data-ref="viewer-prev"]');
  const s4ViewerNextBtn = s4ViewerWin.querySelector('[data-ref="viewer-next"]');
  const s4ViewerPrevField = s4ViewerWin.querySelector('[data-ref="viewer-preview-field"]');
  const s4ViewerPrevInput = s4ViewerWin.querySelector('[data-ref="viewer-preview-input"]');
  const s4ViewerPrevPh = s4ViewerWin.querySelector('[data-ref="viewer-preview-placeholder"]');
  const s4ViewerPrevVal = s4ViewerWin.querySelector('[data-ref="viewer-preview-val"]');
  const s4ViewerPrevCaret = s4ViewerWin.querySelector('[data-ref="viewer-preview-caret"]');
  const s4ViewerPrevClear = s4ViewerWin.querySelector('[data-ref="viewer-preview-clear"]');
  const s4ViewerAxesBtn = s4ViewerWin.querySelector('[data-ref="viewer-axes-btn"]');
  const s4ViewerAxesPop = s4ViewerWin.querySelector('[data-ref="viewer-axes-popover"]');
  const s4ViewerWghtSlider = s4ViewerWin.querySelector('[data-ref="viewer-wght-slider"]');
  const s4ViewerWghtVal = s4ViewerWin.querySelector('[data-ref="viewer-wght-val"]');
  const s4ViewerWghtThumb = s4ViewerWin.querySelector('[data-ref="viewer-wght-thumb"]');
  const s4WoffWaterfallTexts = s4ViewerPages[3].querySelectorAll(".viewer-waterfall__text");
  const s4WoffDefaultWaterfall = VIEWER_DIR_FILES[3].waterfallText;

  // Pre-populate static font lists immediately so initial layout & glyph shaping happen before playback
  s1Rows.innerHTML = renderFontListHtml({ viewMode: "compact", selectedId: "source-han-sans" });
  s2Rows.innerHTML = renderFontListHtml({ viewMode: "compact", selectedId: "bahnschrift" });
  s3Rows.innerHTML = renderFontListHtml({ viewMode: "compact", selectedId: "" });
  s5Rows.innerHTML = renderFontListHtml({ viewMode: "compact", selectedId: "source-han-sans" });

  const initAssocMap = new Map(ASSOC_FORMATS.map((f) => [f.ext, f.initiallyLinked]));

  const anchors = {
    famClickPt: null,
    woffIconRestPt: null,
    fntIconRestPt: null,
  };

  const cache = {
    s1ListKey: "compact:false:::",
    s1ToastKey: "",
    s3ListKey: "",
    s3ToastKey: "",
    s4ViewerIdx: 3,
    s4ViewerTyped: "",
    s4ViewerWght: 400,
    s2DetailOpenIcon: null,
  };

  function showOnly(activeKeys) {
    for (const [k, el] of Object.entries(scenes)) {
      el.classList.toggle("is-visible", activeKeys.includes(k));
    }
  }

  function clearBlades() {
    bladeEl.style.opacity = "0";
    blade2El.style.opacity = "0";
    bladeHEl.style.opacity = "0";
  }

  function setVBlade(el, xNorm, visible) {
    if (!visible || xNorm <= 0.005 || xNorm >= 0.995) {
      el.style.opacity = "0";
      return;
    }
    el.style.opacity = "1";
    el.style.transform = `translate3d(${(xNorm * STAGE_W - 3.5).toFixed(1)}px, 0, 0)`;
  }

  function setHBlade(yNorm, visible) {
    if (!visible || yNorm <= 0.005 || yNorm >= 0.995) {
      bladeHEl.style.opacity = "0";
      return;
    }
    bladeHEl.style.opacity = "1";
    bladeHEl.style.transform = `translate3d(0, ${(yNorm * STAGE_H - 3.5).toFixed(1)}px, 0)`;
  }

  function stagePointOf(el, rx = 0.5, ry = 0.5) {
    if (!el) return { x: STAGE_W / 2, y: STAGE_H / 2 };
    const sr = stageEl.getBoundingClientRect();
    const er = el.getBoundingClientRect();
    if (!sr.width || !sr.height || !er.width || !er.height) {
      return { x: STAGE_W / 2, y: STAGE_H / 2 };
    }
    return {
      x: ((er.left + er.width * rx - sr.left) / sr.width) * STAGE_W,
      y: ((er.top + er.height * ry - sr.top) / sr.height) * STAGE_H,
    };
  }

  function setRig(
    rigEl,
    tiltEl,
    winW,
    winH,
    { scale = 1, anchorX = winW / 2, anchorY = winH / 2, screenX = STAGE_W / 2, screenY = STAGE_H / 2, ry = 0, rx = 0, opacity = 1, blur = 0 },
  ) {
    const tx = screenX - anchorX * scale;
    const ty = screenY - anchorY * scale;
    rigEl.style.transform = `translate3d(${tx.toFixed(2)}px, ${ty.toFixed(2)}px, 0) scale(${scale.toFixed(4)})`;
    rigEl.style.opacity = opacity.toFixed(3);
    rigEl.style.filter = blur > 0.05 ? `blur(${blur.toFixed(2)}px)` : "";
    if (tiltEl) {
      if (Math.abs(ry) > 0.01 || Math.abs(rx) > 0.01) {
        tiltEl.style.transform = `perspective(2200px) rotateY(${ry.toFixed(2)}deg) rotateX(${rx.toFixed(2)}deg)`;
      } else {
        tiltEl.style.transform = "none";
      }
    }
  }

  function setCursor(x, y, opacity = 1, clickProgress = 0) {
    if (opacity <= 0.01) {
      cursorEl.style.opacity = "0";
      return;
    }
    const pressScale = clickProgress > 0 && clickProgress < 0.35 ? 1 - 0.14 * Math.sin((clickProgress / 0.35) * Math.PI) : 1;
    cursorEl.style.opacity = opacity.toFixed(3);
    cursorEl.style.transform = `translate3d(${x.toFixed(2)}px, ${y.toFixed(2)}px, 0) scale(${pressScale.toFixed(3)})`;
    if (clickProgress > 0 && clickProgress < 1) {
      const rp = easeOutQuart(clickProgress);
      cursorRing.style.opacity = ((1 - rp) * 0.85).toFixed(3);
      cursorRing.style.transform = `scale(${(0.32 + rp * 1.4).toFixed(3)})`;
    } else {
      cursorRing.style.opacity = "0";
    }
  }

  function hideCursor() {
    cursorEl.style.opacity = "0";
  }

  // Multi-mode architectural beat card: "v-split" | "h-ltr" | "v-btu" | "h-rtl" | "h-split"
  function renderBeatCard(t, start, end, { tone, kicker, title, sub = "", mode = "h-ltr" }) {
    const beatEl = scenes.beat;
    beatEl.dataset.tone = tone;

    const pIn = easeOutQuint(progress(t, start, start + 0.3));
    const pTitleIn = easeOutQuint(progress(t, start + 0.08, start + 0.46));
    const pOut = easeOutQuint(progress(t, end - 0.3, end));

    byId("beat-kicker").textContent = kicker;
    const beatTitleEl = byId("beat-title");
    beatTitleEl.textContent = title;
    beatTitleEl.style.fontSize = title.length >= 13 ? "108px" : "";
    byId("beat-sub").textContent = sub;
    byId("beat-sub").style.display = sub ? "block" : "none";
    byId("beat-rule").style.display = sub ? "block" : "none";

    clearBlades();

    if (pIn < 1) {
      if (mode === "h-ltr") {
        beatEl.style.clipPath = `inset(0 ${((1 - pIn) * 100).toFixed(2)}% 0 0)`;
        setVBlade(bladeEl, pIn, true);
      } else if (mode === "h-rtl") {
        beatEl.style.clipPath = `inset(0 0 0 ${((1 - pIn) * 100).toFixed(2)}%)`;
        setVBlade(bladeEl, 1 - pIn, true);
      } else if (mode === "v-btu") {
        beatEl.style.clipPath = `inset(${((1 - pIn) * 100).toFixed(2)}% 0 0 0)`;
        setHBlade(1 - pIn, true);
      } else if (mode === "v-split") {
        const half = (1 - pIn) * 50;
        beatEl.style.clipPath = `inset(${half.toFixed(2)}% 0 ${half.toFixed(2)}% 0)`;
        setHBlade(0.5 - pIn * 0.5, true);
      } else if (mode === "h-split") {
        const half = (1 - pIn) * 50;
        beatEl.style.clipPath = `inset(0 ${half.toFixed(2)}% 0 ${half.toFixed(2)}%)`;
        setVBlade(bladeEl, 0.5 - pIn * 0.5, true);
        setVBlade(blade2El, 0.5 + pIn * 0.5, true);
      }
    } else if (pOut > 0) {
      if (mode === "h-ltr") {
        beatEl.style.clipPath = `inset(0 0 0 ${(pOut * 100).toFixed(2)}%)`;
        setVBlade(bladeEl, pOut, true);
      } else if (mode === "h-rtl") {
        beatEl.style.clipPath = `inset(0 ${(pOut * 100).toFixed(2)}% 0 0)`;
        setVBlade(bladeEl, 1 - pOut, true);
      } else if (mode === "v-btu") {
        beatEl.style.clipPath = `inset(0 0 ${(pOut * 100).toFixed(2)}% 0)`;
        setHBlade(1 - pOut, true);
      } else if (mode === "v-split") {
        beatEl.style.clipPath = `inset(0 0 ${(pOut * 100).toFixed(2)}% 0)`;
        setHBlade(1 - pOut, true);
      } else if (mode === "h-split") {
        const half = pOut * 50;
        beatEl.style.clipPath = `inset(0 ${half.toFixed(2)}% 0 ${half.toFixed(2)}%)`;
        setVBlade(bladeEl, half / 100, true);
        setVBlade(blade2El, 1 - half / 100, true);
      }
    } else {
      beatEl.style.clipPath = "inset(0 0 0 0)";
    }

    beatEl.style.opacity = "1";
    beatEl.style.transform = "none";

    byId("beat-wipe").style.transform = `scaleX(${easeOutQuart(progress(t, start + 0.04, start + 0.65)).toFixed(4)})`;
    byId("beat-bar").style.transform = `scaleY(${easeOutQuart(progress(t, start + 0.1, start + 0.38)).toFixed(4)})`;

    const yTitle = (1 - pTitleIn) * 120;
    byId("beat-title").style.transform = `translate3d(0, ${yTitle.toFixed(1)}px, 0)`;
    byId("beat-kicker").style.transform = `translate3d(0, ${((1 - pTitleIn) * 44).toFixed(1)}px, 0)`;
    byId("beat-kicker").style.opacity = pTitleIn.toFixed(3);

    if (sub) {
      const pSub = easeOutQuart(progress(t, start + 0.24, start + 0.62));
      byId("beat-rule").style.transform = `scaleX(${pSub.toFixed(4)})`;
      byId("beat-sub").style.transform = `translate3d(0, ${((1 - pSub) * 48).toFixed(1)}px, 0)`;
      byId("beat-sub").style.opacity = pSub.toFixed(3);
    }
  }

  // ==================== SCENE RENDERERS ====================

  // Intro: 0.0 - 5.0s (+1.0s hold)
  function renderIntro(t) {
    const pGrid = easeOutQuart(progress(t, 0.0, 0.8));
    const pBlock = easeOutQuart(progress(t, 0.06, 0.38));
    const pLine = ease(progress(t, 0.36, 0.96));
    const pLogo = easeOutQuint(progress(t, 0.56, 1.48));
    const pSub = easeOutQuart(progress(t, 1.24, 1.98));
    const pMeta = easeOutQuart(progress(t, 1.56, 2.22));
    const pDrift = progress(t, 1.4, 5.0);

    byId("intro-grid").style.opacity = pGrid.toFixed(3);

    const redBlock = byId("intro-red-block");
    redBlock.style.opacity = (pBlock * (1 - clamp(pLine * 1.4, 0, 1))).toFixed(3);
    redBlock.style.transform = `scaleY(${pBlock.toFixed(3)})`;

    byId("intro-hairline").style.transform = `scaleX(${pLine.toFixed(4)})`;
    byId("intro-hairline-accent").style.transform = `scaleX(${ease(progress(t, 0.48, 1.05)).toFixed(4)})`;

    const logoSlot = byId("intro-logo-slot");
    logoSlot.style.opacity = pLogo.toFixed(3);
    logoSlot.style.transform = `translate3d(0, ${((1 - pLogo) * 120).toFixed(1)}px, 0) scale(${lerp(1, 1.02, pDrift).toFixed(4)})`;

    const sub = byId("intro-subtitle");
    sub.style.opacity = pSub.toFixed(3);
    sub.style.transform = `translate3d(0, ${((1 - pSub) * 68).toFixed(1)}px, 0)`;

    const meta = byId("intro-meta");
    meta.style.opacity = pMeta.toFixed(3);
    meta.style.transform = `translate3d(0, ${((1 - pMeta) * 18).toFixed(1)}px, 0)`;

    scenes.intro.style.opacity = "1";
    scenes.intro.style.transform = "none";
    hideCursor();
  }

  // Legacy Windows Comparison Hook: 4.0 - 8.5s (Snappy 4.5s)
  function renderLegacy(t) {
    const pWipe = easeOutQuint(progress(t, 4.0, 4.38));
    if (pWipe < 1) {
      scenes.legacy.style.clipPath = `inset(${((1 - pWipe) * 100).toFixed(2)}% 0 0 0)`;
      setHBlade(1 - pWipe, true);
    } else {
      scenes.legacy.style.clipPath = "inset(0 0 0 0)";
    }

    const pHead = easeOutQuint(progress(t, 4.14, 4.62));
    const pCard0 = easeOutQuint(progress(t, 4.26, 4.78));
    const pCard1 = easeOutQuint(progress(t, 4.56, 5.08));
    const pDrift = progress(t, 4.7, 7.0);
    const pPivot = easeOutQuint(progress(t, 7.0, 7.48));

    const stageWrapEl = byId("legacy-stage");
    const dimOpacity = lerp(1, 0.14, pPivot);
    const dimScale = lerp(1 + pDrift * 0.018, 0.92, pPivot);
    stageWrapEl.style.opacity = dimOpacity.toFixed(3);
    stageWrapEl.style.transform = `scale(${dimScale.toFixed(4)})`;
    stageWrapEl.style.filter = pPivot > 0.01 ? `blur(${(pPivot * 6).toFixed(2)}px)` : "";

    const headEl = byId("legacy-head");
    headEl.style.opacity = pHead.toFixed(3);
    headEl.style.transform = `translate3d(0, ${((1 - pHead) * 34).toFixed(1)}px, 0)`;

    const c0 = byId("legacy-card-0");
    c0.style.opacity = pCard0.toFixed(3);
    c0.style.transform = `perspective(1800px) translate3d(${((1 - pCard0) * -42).toFixed(1)}px, ${((1 - pCard0) * 44).toFixed(1)}px, 0) rotateY(${((1 - pCard0) * 4).toFixed(2)}deg)`;

    const c1 = byId("legacy-card-1");
    c1.style.opacity = pCard1.toFixed(3);
    c1.style.transform = `perspective(1800px) translate3d(${((1 - pCard1) * 42).toFixed(1)}px, ${((1 - pCard1) * 44).toFixed(1)}px, 0) rotateY(${((1 - pCard1) * -4).toFixed(2)}deg)`;

    const pivotEl = byId("legacy-pivot");
    if (pPivot > 0.005) {
      const pMark = easeOutQuint(progress(t, 7.02, 7.44));
      const pBar = easeOutQuart(progress(t, 7.06, 7.36));
      const pTitle = easeOutQuint(progress(t, 7.06, 7.52));
      const pRule = easeOutQuart(progress(t, 7.18, 7.62));
      const pSub = easeOutQuart(progress(t, 7.22, 7.68));
      pivotEl.style.opacity = easeOutQuart(progress(t, 7.0, 7.2)).toFixed(3);
      byId("legacy-pivot-mark").style.transform = `scale(${lerp(0.76, 1, pMark).toFixed(4)})`;
      byId("legacy-pivot-mark").style.opacity = pMark.toFixed(3);
      byId("legacy-pivot-bar").style.transform = `scaleY(${pBar.toFixed(4)})`;
      byId("legacy-pivot-title").style.transform = `translate3d(0, ${((1 - pTitle) * 116).toFixed(1)}px, 0)`;
      byId("legacy-pivot-rule").style.transform = `scaleX(${pRule.toFixed(4)})`;
      byId("legacy-pivot-sub").style.transform = `translate3d(0, ${((1 - pSub) * 44).toFixed(1)}px, 0)`;
      byId("legacy-pivot-sub").style.opacity = pSub.toFixed(3);
    } else {
      pivotEl.style.opacity = "0";
    }

    hideCursor();
  }

  // Dedicated Trio Positioning Act: 8.5 - 13.0s (Crisp 4.5s)
  function renderTrio(t) {
    const pWipe = easeOutQuint(progress(t, 8.5, 8.84));
    if (pWipe < 1) {
      scenes.trio.style.clipPath = `inset(0 ${((1 - pWipe) * 100).toFixed(2)}% 0 0)`;
      setVBlade(bladeEl, pWipe, true);
    } else {
      scenes.trio.style.clipPath = "inset(0 0 0 0)";
      clearBlades();
    }

    const pHead = easeOutQuint(progress(t, 8.6, 9.04));
    const headEl = byId("trio-head");
    headEl.style.opacity = pHead.toFixed(3);
    headEl.style.transform = `translate3d(0, ${((1 - pHead) * 34).toFixed(1)}px, 0)`;

    const focusIdx = t < 9.35 ? -1 : t < 10.55 ? 0 : t < 11.75 ? 1 : 2;

    trioCards.forEach((card, idx) => {
      const pCard = easeOutQuint(progress(t, 8.76 + idx * 0.11, 9.24 + idx * 0.11));
      card.classList.toggle("is-focus", idx === focusIdx);

      const focusStart = 9.35 + idx * 1.2;
      const focusEnd = focusStart + 1.2;
      const liftIn = ease(progress(t, focusStart, focusStart + 0.24));
      const liftOut = idx < 2 ? ease(progress(t, focusEnd - 0.1, focusEnd + 0.14)) : 0;
      const lift = (liftIn - liftOut) * -12;

      card.style.opacity = pCard.toFixed(3);
      card.style.transform = `translate3d(0, ${((1 - pCard) * 54 + lift).toFixed(1)}px, 0) scale(${lerp(0.95, 1, pCard).toFixed(4)})`;
    });

    const row1Off = t >= 9.85 && t < 10.48;
    byId("trio-m-row1").classList.toggle("is-dim", row1Off);
    byId("trio-m-sw1").classList.toggle("is-on", !row1Off);
    byId("trio-m-row0").classList.toggle("mini-row--sel", !row1Off);
    byId("trio-m-row1").classList.toggle("mini-row--sel", row1Off);
    byId("trio-m-mark").style.transform = `translateY(${row1Off ? 48 : 0}px)`;

    const pBar = easeOutQuart(progress(t, 10.62, 11.5));
    const pFolderShift = Math.sin(progress(t, 10.55, 11.05) * Math.PI) * 10;
    byId("trio-i-folder").style.transform = `translateX(${pFolderShift.toFixed(1)}px)`;
    byId("trio-i-bar").style.width = `${lerp(28, 96, pBar).toFixed(1)}%`;

    const pFan = easeOutQuart(progress(t, 11.8, 12.35));
    byId("trio-v-otf").style.transform = `translateX(${(-pFan * 8).toFixed(1)}px) rotate(${(-pFan * 4).toFixed(2)}deg)`;
    byId("trio-v-woff2").style.transform = `translateY(${(-pFan * 8).toFixed(1)}px) scale(${lerp(1, 1.08, pFan).toFixed(3)})`;
    byId("trio-v-fnt").style.transform = `translateX(${(pFan * 8).toFixed(1)}px) rotate(${(pFan * 4).toFixed(2)}deg)`;

    hideCursor();
  }

  // Act I: Fast 3-View Switch -> Live Typing -> Live Search -> Batch Delete (real 15.2 - 31.5s)
  function renderViews(t) {
    const viewMode = t < 16.2 ? "compact" : t < 17.1 ? "preview" : t < 18.35 ? "grid" : t < 24.85 ? "preview" : "compact";

    // Live preview-text typing: popover opens at 18.95s, types "FontFox 设计排版", closes at 21.3s
    const popOpen = t >= 18.95 && t < 21.3;
    let typedText = "";
    if (t >= 19.15 && t < 24.85) {
      const chars = Math.min(LIVE_TYPING_TEXT.length, Math.floor((t - 19.15) / 0.095) + 1);
      typedText = LIVE_TYPING_TEXT.slice(0, chars);
    }

    // Real-time search demo: focuses at 22.1s, types "思源" (22.3s, 22.48s), clears at 24.85s
    const searchQuery = t >= 22.3 && t < 24.85 ? (t < 22.48 ? "思" : "思源") : "";
    const searchFocused = t >= 22.1 && t < 24.85;

    // Batch delete demo: rapid multi-select 3 fonts (25.65 / 25.92 / 26.18s) -> toolbar ... (26.55s) -> click 删除 (27.4s) -> 1:1 Delete Modal (27.45 - 29.02s) -> Confirm Delete (28.9s) -> Row Collapse & Reflow (29.12 - 29.58s) -> Toast (29.15s+)
    const deletePhase = t < 29.02 ? "pre" : t < 29.58 ? "collapsing" : "done";
    const deletedDone = t >= 29.12;
    const batchSel = [];
    if (deletePhase === "pre") {
      if (t >= 25.65) batchSel.push("smiley-sans");
      if (t >= 25.92) batchSel.push("bahnschrift");
      if (t >= 26.18) batchSel.push("cascadia-code");
    } else if (deletePhase === "collapsing") {
      batchSel.push("smiley-sans", "bahnschrift", "cascadia-code");
    }
    const batchMenuOpen = t >= 26.55 && t < 27.42;
    const deleteModalOpen = t >= 27.45 && t < 29.02;

    s1Win.dataset.view = viewMode;
    document.documentElement.dataset.view = viewMode;
    s1ViewCluster.dataset.active = viewMode;
    const viewIdx = viewMode === "compact" ? 0 : viewMode === "preview" ? 1 : 2;
    const thumbStep =
      t < 16.2
        ? 0
        : t < 16.38
          ? ease(progress(t, 16.2, 16.38))
          : t < 17.1
            ? 1
            : t < 17.28
              ? 1 + ease(progress(t, 17.1, 17.28))
              : t < 18.35
                ? 2
                : t < 18.53
                  ? 2 - ease(progress(t, 18.35, 18.53))
                  : t < 24.85
                    ? 1
                    : t < 25.03
                      ? 1 - ease(progress(t, 24.85, 25.03))
                      : 0;
    s1SegThumb.style.transform = `translateX(calc(${(thumbStep * 100).toFixed(3)}% + var(--seg-inset) * ${(thumbStep * 2).toFixed(3)}))`;
    s1SegBtns.forEach((b, i) => b.setAttribute("aria-pressed", String(i === viewIdx)));

    s1PreviewBtn.classList.toggle("is-open", popOpen);
    s1PreviewBtn.classList.toggle("is-active", typedText.length > 0);
    s1PreviewBtn.setAttribute("aria-expanded", String(popOpen));
    if (popOpen) {
      const pIn = easeOutQuart(progress(t, 18.95, 19.13));
      const pOut = 1 - progress(t, 21.12, 21.3);
      const winRect = s1Win.getBoundingClientRect();
      const btnRect = s1PreviewBtn.getBoundingClientRect();
      const btnLeft = winRect.width > 0 ? ((btnRect.left - winRect.left) / winRect.width) * 1280 : 398;
      s1PreviewPop.style.display = "block";
      s1PreviewPop.style.left = `${btnLeft.toFixed(1)}px`;
      s1PreviewPop.style.top = "86px";
      s1PreviewPop.style.opacity = (pIn * pOut).toFixed(3);
      s1PreviewPop.style.transform = `translateY(${((1 - pIn) * -6).toFixed(1)}px)`;
      s1PreviewPh.style.display = typedText.length > 0 ? "none" : "inline";
      s1PreviewVal.textContent = typedText;
      s1PreviewClear.hidden = typedText.length === 0;
      const caretVis = Math.floor(t * 2.6) % 2 === 0 || (t >= 19.15 && t < 20.45);
      s1PreviewCaret.style.opacity = caretVis ? "1" : "0";
    } else {
      s1PreviewPop.style.display = "none";
    }

    // Authentic FontFox search box state (3px bottom focus bar, zero box outline)
    s1SearchInput.classList.toggle("is-focused", searchFocused);
    s1SearchVal.textContent = searchQuery;
    s1SearchPh.hidden = searchQuery.length > 0;
    s1SearchClear.hidden = searchQuery.length === 0;
    const sCaretVis = searchFocused && (Math.floor(t * 2.6) % 2 === 0 || (t >= 22.3 && t < 22.75));
    s1SearchCaret.style.opacity = sCaretVis ? "1" : "0";

    // Batch actions menu state
    s1ActionsBtn.classList.toggle("is-open", batchMenuOpen);
    s1ActionsBtn.setAttribute("aria-expanded", String(batchMenuOpen));
    if (batchMenuOpen) {
      const mIn = easeOutQuart(progress(t, 26.55, 26.72));
      const winRect = s1Win.getBoundingClientRect();
      const btnRect = s1ActionsBtn.getBoundingClientRect();
      const btnLeft = winRect.width > 0 ? ((btnRect.left - winRect.left) / winRect.width) * 1280 : 434;
      s1ActionsMenu.style.display = "block";
      s1ActionsMenu.style.left = `${btnLeft.toFixed(1)}px`;
      s1ActionsMenu.style.top = "86px";
      s1ActionsMenu.style.opacity = mIn.toFixed(3);
      s1ActionsMenu.style.transform = `translateY(${((1 - mIn) * -6).toFixed(1)}px)`;
      s1CtxDelete.classList.toggle("is-open", t >= 27.05);
    } else {
      s1ActionsMenu.style.display = "none";
    }

    // 1:1 FontFox Batch Delete Confirmation Dialog
    if (deleteModalOpen) {
      const dIn = easeOutQuart(progress(t, 27.45, 27.68));
      s1DeleteModal.style.display = "flex";
      s1DeleteModal.classList.add("modal--in");
      s1DeleteModal.style.opacity = dIn.toFixed(3);
      s1DeleteConfirm.classList.toggle("is-pressed", t >= 28.86 && t < 29.02);
    } else {
      s1DeleteModal.style.display = "none";
      s1DeleteModal.classList.remove("modal--in");
      s1DeleteConfirm.classList.remove("is-pressed");
    }

    if (s1CountAll) {
      s1CountAll.textContent = deletedDone ? "245" : "248";
    }

    // Batch Delete Toast feedback
    let toastHtml = "";
    let toastKey = "";
    if (t >= 29.05 && t < 31.5) {
      const pIn = easeOutQuart(progress(t, 29.05, 29.32));
      toastKey = pIn.toFixed(2);
      toastHtml = `<div class="toast" style="opacity:${pIn.toFixed(3)};transform:translateX(${((1 - pIn) * 20).toFixed(1)}px);">已删除 3 个字体</div>`;
    }
    if (cache.s1ToastKey !== toastKey) {
      cache.s1ToastKey = toastKey;
      s1ToastStack.innerHTML = toastHtml;
    }

    const titleStr =
      t < 18.7
        ? "紧凑、预览、宫格，随需切换"
        : t < 21.75
          ? "输入任意文字，实时预览对比"
          : t < 25.25
            ? "输入关键词，实时搜索定位字体"
            : "多选批量管理，一键删除、停用或归类";
    if (s1Title.textContent !== titleStr) s1Title.textContent = titleStr;
    s1Title.style.opacity = captionAlphaAt(t, [18.7, 21.75, 25.25], 0.12).toFixed(3);
    s1ModeChips.forEach((el) => el.classList.toggle("is-active", el.dataset.modePill === viewMode));

    const batchKey = `${batchSel.join(",")}:${deletePhase}`;
    const listKey = `${viewMode}:${typedText}:${searchQuery}:${batchKey}`;
    if (cache.s1ListKey !== listKey) {
      cache.s1ListKey = listKey;
      s1Rows.innerHTML = renderFontListHtml({
        viewMode,
        selectedId: viewMode === "grid" ? "bahnschrift" : "source-han-sans",
        selectedIds: t >= 24.85 ? new Set(batchSel) : null,
        excludeIds: deletePhase === "done" ? new Set(["smiley-sans", "bahnschrift", "cascadia-code"]) : null,
        searchQuery,
        previewText: typedText,
      });
    }

    // Smooth S-curve collapse & reflow animation for deleted rows (29.12 - 29.58s)
    if (deletePhase === "collapsing") {
      const u = progress(t, 29.12, 29.58);
      const pDel = u < 0.5 ? 4 * u * u * u : 1 - Math.pow(-2 * u + 2, 3) / 2;
      const h = (38 * (1 - pDel)).toFixed(2);
      const op = Math.max(0, 1 - Math.min(1, u * 1.35)).toFixed(3);
      const tx = (-22 * pDel).toFixed(1);
      s1Rows
        .querySelectorAll('.row[data-id="smiley-sans"], .row[data-id="bahnschrift"], .row[data-id="cascadia-code"]')
        .forEach((row) => {
          row.style.height = `${h}px`;
          row.style.minHeight = "0px";
          row.style.opacity = op;
          row.style.overflow = "hidden";
          row.style.transform = `translate3d(${tx}px, 0, 0)`;
          row.style.borderBottomWidth = pDel > 0.7 ? "0px" : "";
        });
    }

    const barIn = easeOutQuart(progress(t, 15.28, 15.68));
    const s1Bar = byId("s1-bar");
    s1Bar.style.opacity = barIn.toFixed(3);
    s1Bar.style.transform = `translate3d(0, ${((1 - barIn) * 28).toFixed(1)}px, 0)`;

    const modesEl = byId("s1-modes");
    modesEl.style.display = t < 18.7 ? "inline-flex" : "none";

    // Smooth camera choreography across 4 clean sub-beats (hold briefly after clicking Grid at 17.1s before zooming out!)
    const pRise = easeOutQuint(progress(t, 15.2, 15.85));
    const pSquare1 = ease(progress(t, 15.85, 16.18));
    const pToolZoom = ease(progress(t, 15.85, 16.25)) - ease(progress(t, 17.36, 17.8));
    const pGridTilt = easeOutQuart(progress(t, 17.42, 17.92)) - ease(progress(t, 18.02, 18.35));
    const pTypeZoom = ease(progress(t, 18.8, 19.3)) - ease(progress(t, 21.1, 21.55));
    const pSearchZoom = ease(progress(t, 21.85, 22.38)) - ease(progress(t, 24.55, 24.98));
    const pBatchZoom = ease(progress(t, 25.2, 25.75)) - ease(progress(t, 27.38, 27.85));
    const pModalZoom = ease(progress(t, 27.45, 27.95)) - ease(progress(t, 29.0, 29.55));

    const scale =
      lerp(1.08, 1.22, pRise) +
      pToolZoom * 0.24 +
      pGridTilt * 0.02 +
      pTypeZoom * 0.26 +
      pSearchZoom * 0.22 +
      pBatchZoom * 0.18 +
      pModalZoom * 0.12;
    const anchorX = 640 - pToolZoom * 150 - pTypeZoom * 95 + pSearchZoom * 125 - pBatchZoom * 145;
    const anchorY = 400 - pToolZoom * 185 - pTypeZoom * 165 - pSearchZoom * 155 - pBatchZoom * 115;
    const screenX = 960;
    const screenY = lerp(586, 540, pRise) - pToolZoom * 24 - pTypeZoom * 20 - pSearchZoom * 18 - pBatchZoom * 14;
    const ry = lerp(-8.0, -2.0, pRise) * (1 - pSquare1) + pGridTilt * 4.5 + pSearchZoom * 2.0 - pBatchZoom * 1.6;
    const rx = lerp(5.2, 1.0, pRise) * (1 - pSquare1) + pGridTilt * 2.0;

    setRig(byId("s1-rig"), byId("s1-tilt"), 1280, 800, { scale, anchorX, anchorY, screenX, screenY, ry, rx });

    const previewBtnSeg = s1Win.querySelector('.seg[data-view="preview"]');
    const gridBtnSeg = s1Win.querySelector('.seg[data-view="grid"]');

    const pPrev = stagePointOf(previewBtnSeg, 0.5, 0.5);
    const pGrid = stagePointOf(gridBtnSeg, 0.5, 0.5);
    const pTextBtn = stagePointOf(s1PreviewBtn, 0.5, 0.5);
    const pSearchPt = stagePointOf(s1SearchBox, 0.45, 0.5);
    const pSearchClr = stagePointOf(s1SearchClear, 0.5, 0.5);
    const pActionsPt = stagePointOf(s1ActionsBtn, 0.5, 0.5);

    const rowB1 = s1Win.querySelector('.row[data-id="smiley-sans"]');
    const rowB2 = s1Win.querySelector('.row[data-id="bahnschrift"]');
    const rowB3 = s1Win.querySelector('.row[data-id="cascadia-code"]');
    const pB1 = stagePointOf(rowB1, 0.22, 0.5);
    const pB2 = stagePointOf(rowB2, 0.22, 0.5);
    const pB3 = stagePointOf(rowB3, 0.22, 0.5);

    if (t >= 15.72 && t < 16.55) {
      const m = ease(progress(t, 15.75, 16.12));
      setCursor(lerp(pPrev.x + 110, pPrev.x, m), lerp(pPrev.y + 78, pPrev.y, m), ease(progress(t, 15.72, 15.88)), progress(t, 16.2, 16.48));
    } else if (t >= 16.55 && t < 17.55) {
      const m = ease(progress(t, 16.62, 17.02));
      setCursor(lerp(pPrev.x, pGrid.x, m), lerp(pPrev.y, pGrid.y, m), 1 - progress(t, 17.36, 17.55), progress(t, 17.1, 17.4));
    } else if (t >= 17.98 && t < 18.62) {
      const m = ease(progress(t, 18.0, 18.3));
      setCursor(lerp(pGrid.x, pPrev.x, m), lerp(pGrid.y, pPrev.y, m), ease(progress(t, 17.98, 18.12)), progress(t, 18.35, 18.6));
    } else if (t >= 18.62 && t < 19.38) {
      const m = ease(progress(t, 18.64, 18.9));
      setCursor(lerp(pPrev.x, pTextBtn.x, m), lerp(pPrev.y, pTextBtn.y, m), 1 - progress(t, 19.16, 19.38), progress(t, 18.95, 19.22));
    } else if (t >= 21.74 && t < 22.62) {
      const m = ease(progress(t, 21.78, 22.06));
      setCursor(lerp(pSearchPt.x - 130, pSearchPt.x, m), lerp(pSearchPt.y + 84, pSearchPt.y, m), ease(progress(t, 21.74, 21.88)) * (1 - progress(t, 22.36, 22.62)), progress(t, 22.1, 22.38));
    } else if (t >= 24.52 && t < 25.18) {
      const m = ease(progress(t, 24.55, 24.81));
      setCursor(lerp(pSearchClr.x - 80, pSearchClr.x, m), lerp(pSearchClr.y + 48, pSearchClr.y, m), ease(progress(t, 24.52, 24.66)) * (1 - progress(t, 25.02, 25.18)), progress(t, 24.85, 25.1));
    } else if (t >= 25.32 && t < 25.86) {
      const m = ease(progress(t, 25.35, 25.61));
      setCursor(lerp(pB1.x + 90, pB1.x, m), lerp(pB1.y + 64, pB1.y, m), ease(progress(t, 25.32, 25.46)), progress(t, 25.65, 25.86));
    } else if (t >= 25.86 && t < 26.12) {
      const m = ease(progress(t, 25.86, 25.91));
      setCursor(lerp(pB1.x, pB2.x, m), lerp(pB1.y, pB2.y, m), 1, progress(t, 25.92, 26.12));
    } else if (t >= 26.12 && t < 26.36) {
      const m = ease(progress(t, 26.12, 26.17));
      setCursor(lerp(pB2.x, pB3.x, m), lerp(pB2.y, pB3.y, m), 1, progress(t, 26.18, 26.36));
    } else if (t >= 26.36 && t < 26.86) {
      const m = ease(progress(t, 26.36, 26.53));
      setCursor(lerp(pB3.x, pActionsPt.x, m), lerp(pB3.y, pActionsPt.y, m), 1, progress(t, 26.55, 26.8));
    } else if (t >= 26.86 && t < 27.65) {
      const pDelItem = batchMenuOpen ? stagePointOf(s1CtxDelete, 0.5, 0.5) : { x: pActionsPt.x + 56, y: pActionsPt.y + 165 };
      const m = ease(progress(t, 26.86, 27.2));
      setCursor(lerp(pActionsPt.x, pDelItem.x, m), lerp(pActionsPt.y, pDelItem.y, m), 1, progress(t, 27.4, 27.65));
    } else if (t >= 27.65 && t < 29.38) {
      const pDelBtn = deleteModalOpen ? stagePointOf(s1DeleteConfirm, 0.5, 0.5) : { x: 1140, y: 690 };
      const m = ease(progress(t, 27.95, 28.58));
      const pStart = { x: pActionsPt.x + 56, y: pActionsPt.y + 165 };
      setCursor(lerp(pStart.x, pDelBtn.x, m), lerp(pStart.y, pDelBtn.y, m), 1 - progress(t, 29.12, 29.38), progress(t, 28.88, 29.22));
    } else {
      hideCursor();
    }
  }

  // Act II: Open Detail Panel (25.5s) -> Rapid 3-Font Preview (26.35/26.75/27.15s) -> Scroll Metadata -> Variable Font Focus (24.7 - 34.5s)
  function renderDetail(t) {
    const activeFontId =
      t < 26.35
        ? "source-han-sans"
        : t < 26.75
          ? "smiley-sans"
          : t < 27.15
            ? "source-han-serif"
            : "bahnschrift";

    if (cache.s2FontId !== activeFontId) {
      cache.s2FontId = activeFontId;
      s2Rows.innerHTML = renderFontListHtml({ viewMode: "compact", selectedId: activeFontId });
      s2Detail.innerHTML = buildDetailPanelMarkup(activeFontId);
    }

    const detailOpenP = ease(progress(t, 25.5, 26.05));
    s2Detail.style.marginRight = `${(-300 * (1 - detailOpenP)).toFixed(1)}px`;
    s2Detail.style.opacity = detailOpenP.toFixed(3);
    const openBool = detailOpenP > 0.04;
    s2DetailToggleBtn.classList.toggle("is-active", openBool);
    if (cache.s2DetailOpenIcon !== openBool) {
      cache.s2DetailOpenIcon = openBool;
      s2DetailToggleIcon.innerHTML = iconHtml(openBool ? "navigation-right-hide" : "navigation-right");
    }

    let wght = 400;
    if (t >= 30.05 && t < 31.25) {
      wght = lerp(400, 700, ease(progress(t, 30.05, 31.15)));
    } else if (t >= 31.25 && t < 32.45) {
      wght = lerp(700, 300, ease(progress(t, 31.3, 32.35)));
    } else if (t >= 32.45 && t < 33.7) {
      wght = lerp(300, 600, ease(progress(t, 32.5, 33.55)));
    } else if (t >= 33.7) {
      wght = 600;
    }
    const wghtInt = Math.round(wght);
    const wdthInt = 100;
    const wPct = ((wghtInt - 300) / 400) * 100;

    s2WghtNum.textContent = String(wghtInt);
    s2WghtFill.style.width = `${wPct.toFixed(1)}%`;

    const sampleText = s2Detail.querySelector('[data-ref="detail-sample-text"]');
    if (activeFontId === "bahnschrift") {
      sampleText.style.fontWeight = String(wghtInt);
      sampleText.style.fontVariationSettings = `'wght' ${wghtInt}, 'wdth' ${wdthInt}`;
    }

    const axesBtn = s2Detail.querySelector('[data-ref="axes-btn"]');
    const axesPop = s2Detail.querySelector('[data-ref="axes-popover"]');
    const sampleBox = s2Detail.querySelector('[data-ref="detail-sample"]');

    const popOpen = activeFontId === "bahnschrift" && t >= 29.65 && t < 34.45;
    axesBtn.setAttribute("aria-expanded", String(popOpen));
    if (popOpen) {
      const popIn = easeOutQuart(progress(t, 29.65, 29.9));
      axesPop.style.display = "block";
      axesPop.style.top = `${sampleBox.offsetTop + sampleBox.offsetHeight + 4}px`;
      axesPop.style.opacity = popIn.toFixed(3);
      axesPop.style.transform = `translateY(${((1 - popIn) * -8).toFixed(1)}px)`;
    } else {
      axesPop.style.display = "none";
    }

    const wghtSlider = s2Detail.querySelector('[data-ref="wght-slider"]');
    const wdthSlider = s2Detail.querySelector('[data-ref="wdth-slider"]');
    const wghtValEl = s2Detail.querySelector('[data-ref="wght-val"]');
    const wdthValEl = s2Detail.querySelector('[data-ref="wdth-val"]');
    const wghtThumb = s2Detail.querySelector('[data-ref="wght-thumb"]');
    wghtSlider.style.setProperty("--fill", `${wPct.toFixed(2)}%`);
    wdthSlider.style.setProperty("--fill", "100%");
    wghtValEl.textContent = String(wghtInt);
    wdthValEl.textContent = String(wdthInt);

    // Scroll the Detail Panel cleanly down (27.4 - 28.55s) after rapid font browsing, then back up (28.65 - 29.25s)
    const detailScrollEl = s2Detail.querySelector('[data-ref="detail-scroll"]');
    if (detailScrollEl) {
      const maxScroll = Math.max(0, detailScrollEl.scrollHeight - detailScrollEl.clientHeight);
      const pScrollDown = easeInOut(progress(t, 27.4, 28.55));
      const pScrollUp = easeInOut(progress(t, 28.65, 29.25));
      const scrollRatio = pScrollDown * (1 - pScrollUp);
      detailScrollEl.scrollTop = Math.round(scrollRatio * maxScroll);
    }

    // Part A floating lower-left caption during full Detail Panel showcase, fades cleanly as Variable Focus enters
    const floatCard = byId("s2-float-card");
    const floatIn = easeOutQuint(progress(t, 25.0, 25.55));
    const floatOut = ease(progress(t, 28.85, 29.25));
    floatCard.style.opacity = (floatIn * (1 - floatOut)).toFixed(3);
    floatCard.style.transform = `translate3d(0, ${((1 - floatIn) * 28 + floatOut * 20).toFixed(1)}px, 0)`;

    // Part B left Graphite kinetic weight sculpture slides in cleanly when focusing on Variable Font (28.95s+)
    const metricIn = easeOutQuint(progress(t, 28.95, 29.65));
    const metricEl = byId("s2-metric-stage");
    metricEl.style.opacity = metricIn.toFixed(3);
    metricEl.style.transform = `translate3d(${((1 - metricIn) * -72).toFixed(1)}px, 0, 0)`;

    // Cumulative smooth C1 camera: Full-frame Detail Panel (1.20x) -> macro detail scroll (1.32x) -> tight Variable Font zoom (1.56x)
    const pEnter = easeOutQuart(progress(t, 24.7, 25.4));
    const pDetailPeek = ease(progress(t, 27.3, 28.0));
    const pVarFocus = ease(progress(t, 28.85, 29.65));

    const scale = lerp(1.1, 1.2, pEnter) + pDetailPeek * 0.12 + pVarFocus * 0.24;
    const anchorX = lerp(640, 880, pDetailPeek) + pVarFocus * 255;
    const anchorY = lerp(400, 445, pDetailPeek) - pVarFocus * 125;
    const screenX = lerp(960, 1110, pDetailPeek) + pVarFocus * 235;
    const screenY = lerp(540, 536, pDetailPeek) - pVarFocus * 26;
    const ry = lerp(5.0, 0, pEnter) - pDetailPeek * 2.2 * (1 - pVarFocus);
    const rx = pDetailPeek * 0.8 * (1 - pVarFocus);

    setRig(byId("s2-rig"), byId("s2-tilt"), 1280, 800, { scale, anchorX, anchorY, screenX, screenY, ry, rx });

    const pToggle = stagePointOf(s2DetailToggleBtn, 0.5, 0.5);
    const pAxes = stagePointOf(axesBtn, 0.5, 0.5);
    const pRowSmiley = stagePointOf(s2Win.querySelector('.row[data-id="smiley-sans"]'), 0.24, 0.5);
    const pRowSerif = stagePointOf(s2Win.querySelector('.row[data-id="source-han-serif"]'), 0.24, 0.5);
    const pRowBahn = stagePointOf(s2Win.querySelector('.row[data-id="bahnschrift"]'), 0.24, 0.5);

    if (t >= 25.1 && t < 25.95) {
      const m = ease(progress(t, 25.14, 25.46));
      setCursor(lerp(pToggle.x - 115, pToggle.x, m), lerp(pToggle.y + 72, pToggle.y, m), ease(progress(t, 25.1, 25.25)), progress(t, 25.5, 25.84));
    } else if (t >= 25.95 && t < 26.58) {
      const m = ease(progress(t, 25.98, 26.32));
      setCursor(lerp(pToggle.x, pRowSmiley.x, m), lerp(pToggle.y, pRowSmiley.y, m), 1, progress(t, 26.35, 26.58));
    } else if (t >= 26.58 && t < 26.98) {
      const m = ease(progress(t, 26.58, 26.73));
      setCursor(lerp(pRowSmiley.x, pRowSerif.x, m), lerp(pRowSmiley.y, pRowSerif.y, m), 1, progress(t, 26.75, 26.98));
    } else if (t >= 26.98 && t < 27.62) {
      const m = ease(progress(t, 26.98, 27.13));
      setCursor(
        lerp(pRowSerif.x, pRowBahn.x, m),
        lerp(pRowSerif.y, pRowBahn.y, m),
        1 - progress(t, 27.38, 27.62),
        progress(t, 27.15, 27.42),
      );
    } else if (t >= 29.2 && t < 29.9) {
      const m = ease(progress(t, 29.24, 29.6));
      setCursor(lerp(pAxes.x - 95, pAxes.x, m), lerp(pAxes.y + 56, pAxes.y, m), ease(progress(t, 29.2, 29.36)), progress(t, 29.65, 29.9));
    } else if (t >= 29.9 && t < 34.15) {
      const pThumb = stagePointOf(wghtThumb, 0.5, 0.5);
      const m = ease(progress(t, 29.9, 30.06));
      setCursor(lerp(pAxes.x, pThumb.x, m), lerp(pAxes.y, pThumb.y, m), 1 - progress(t, 33.85, 34.15), 0);
    } else {
      hideCursor();
    }
  }

  // Act III: Macro Quick Toggle — 2 single fonts briskly + 1 multi-style family -> Protected System Lock (d = 35.7 - 42.5s)
  function renderToggle(t) {
    const dis1 = t >= 36.85;
    const dis2 = t >= 37.55;
    const dis3 = t >= 38.55;
    const disabledArr = [];
    if (dis1) disabledArr.push("smiley-sans");
    if (dis2) disabledArr.push("bahnschrift");
    if (dis3) disabledArr.push("source-han-serif");

    const listKey = disabledArr.join(",");
    if (cache.s3ListKey !== listKey) {
      cache.s3ListKey = listKey;
      s3Rows.innerHTML = renderFontListHtml({
        viewMode: "compact",
        disabledIds: new Set(disabledArr),
        selectedId: dis3 ? "source-han-serif" : dis2 ? "bahnschrift" : dis1 ? "smiley-sans" : "",
      });
      s3CountHidden.textContent = String(2 + disabledArr.length);
    }

    const toastItems = [];
    if (t >= 36.9 && t < 39.6) toastItems.push({ text: "已停用 得意黑", pIn: easeOutQuart(progress(t, 36.9, 37.16)), pOut: progress(t, 39.2, 39.6) });
    if (t >= 37.6 && t < 40.35) toastItems.push({ text: "已停用 Bahnschrift", pIn: easeOutQuart(progress(t, 37.6, 37.86)), pOut: progress(t, 39.95, 40.35) });
    if (t >= 38.6 && t < 41.35) toastItems.push({ text: "已停用 思源宋体（6 个样式）", pIn: easeOutQuart(progress(t, 38.6, 38.86)), pOut: progress(t, 40.95, 41.35) });
    const toastKey = toastItems.map((x) => `${x.text}:${x.pIn.toFixed(2)}:${x.pOut.toFixed(2)}`).join("|");
    if (cache.s3ToastKey !== toastKey) {
      cache.s3ToastKey = toastKey;
      s3ToastStack.innerHTML = toastItems
        .map(
          (item) => `
          <div class="toast" style="opacity:${(item.pIn * (1 - item.pOut)).toFixed(3)};transform:translateX(${((1 - item.pIn) * 20).toFixed(1)}px);">
            ${item.text}
          </div>
        `,
        )
        .join("");
    }

    const capText = t < 39.7 ? "随时停用单个字体或整个字族" : "系统核心字体自动锁定，防止误关";
    const capSub = t < 39.7 ? "Ps、Ai、Pr、Figma 等软件内实时生效，无需重启" : "隔离保存不删源文件，需要时随时恢复启用";
    if (s3Title.textContent !== capText) s3Title.textContent = capText;
    if (s3Sub.textContent !== capSub) s3Sub.textContent = capSub;
    const capFade = captionAlphaAt(t, [39.7], 0.13).toFixed(3);
    s3Title.style.opacity = capFade;
    s3Sub.style.opacity = capFade;
    const capEl = byId("s3-float-card");
    const capIn = easeOutQuint(progress(t, 35.9, 36.42));
    capEl.style.opacity = capIn.toFixed(3);
    capEl.style.transform = `translate3d(0, ${((1 - capIn) * 28).toFixed(1)}px, 0)`;

    const pSettle = easeOutQuint(progress(t, 35.7, 36.5));
    const pPan = ease(progress(t, 39.4, 40.65));
    const scale = lerp(1.48, 1.62, pSettle) + pPan * 0.08;
    const anchorX = 815 + pPan * 18;
    const anchorY = 235 + pPan * 270;
    const screenX = 990;
    const screenY = 470 + pPan * 10;
    const ry = lerp(-6.0, -3.5, pSettle) + pPan * 2.0;
    const rx = lerp(2.5, 1.4, pSettle) - pPan * 0.8;

    setRig(byId("s3-rig"), byId("s3-tilt"), 1280, 800, { scale, anchorX, anchorY, screenX, screenY, ry, rx });

    const lockEl = s3Win.querySelector('.cell__lock[data-lock-id="msyahei"]');
    if (t >= 40.8 && lockEl) {
      const tipIn = easeOutQuart(progress(t, 40.8, 41.1));
      const winRect = s3Win.getBoundingClientRect();
      const lockRect = lockEl.getBoundingClientRect();
      const relX = ((lockRect.left + lockRect.width * 0.5 - winRect.left) / winRect.width) * 1280;
      const relY = ((lockRect.top - winRect.top) / winRect.height) * 800;
      s3Tooltip.style.display = "block";
      s3Tooltip.style.opacity = tipIn.toFixed(3);
      s3Tooltip.style.left = `${(relX - 96).toFixed(1)}px`;
      s3Tooltip.style.top = `${(relY - 34).toFixed(1)}px`;
    } else {
      s3Tooltip.style.display = "none";
    }

    const sw1 = s3Win.querySelector('.switch[data-switch-id="smiley-sans"]');
    const sw2 = s3Win.querySelector('.switch[data-switch-id="bahnschrift"]');
    const sw3 = s3Win.querySelector('.switch[data-switch-id="source-han-serif"]');
    const pSw1 = stagePointOf(sw1, 0.5, 0.5);
    const pSw2 = stagePointOf(sw2, 0.5, 0.5);
    const pSw3 = stagePointOf(sw3, 0.5, 0.5);
    const pLock = stagePointOf(lockEl, 0.5, 0.5);

    if (t >= 36.4 && t < 37.25) {
      const m = ease(progress(t, 36.44, 36.8));
      setCursor(lerp(pSw1.x - 110, pSw1.x, m), lerp(pSw1.y + 62, pSw1.y, m), ease(progress(t, 36.4, 36.56)), progress(t, 36.85, 37.16));
    } else if (t >= 37.25 && t < 38.05) {
      const m = ease(progress(t, 37.28, 37.5));
      setCursor(lerp(pSw1.x, pSw2.x, m), lerp(pSw1.y, pSw2.y, m), 1, progress(t, 37.55, 37.86));
    } else if (t >= 38.05 && t < 39.25) {
      const m = ease(progress(t, 38.12, 38.48));
      setCursor(lerp(pSw2.x, pSw3.x, m), lerp(pSw2.y, pSw3.y, m), 1, progress(t, 38.55, 38.9));
    } else if (t >= 39.25 && t < 42.2) {
      const m = ease(progress(t, 40.05, 40.65));
      setCursor(lerp(pSw3.x, pLock.x, m), lerp(pSw3.y, pLock.y, m), 1 - progress(t, 41.9, 42.2), 0);
    } else {
      hideCursor();
    }
  }

  // Act IV: Unhurried Drag Folder (+1.0s) -> Visible Candidate List -> Explicit Click on 安装 -> Progress -> Done (int 50.7 - 57.0s)
  function renderInstaller(t) {
    const dropped = t >= 53.05;
    const hText = !dropped ? "拖入字体文件或包含字体的文件夹" : "自动识别字体，选择安装";
    if (s5Title.textContent !== hText) s5Title.textContent = hText;
    s5Title.style.opacity = captionAlphaAt(t, [53.05], 0.12).toFixed(3);

    const s5Bar = byId("s5-bar");
    const s5BarIn = easeOutQuint(progress(t, 50.82, 51.28));
    s5Bar.style.opacity = s5BarIn.toFixed(3);
    s5Bar.style.transform = `translate3d(0, ${((1 - s5BarIn) * 28).toFixed(1)}px, 0)`;

    const pMainIn = easeOutQuint(progress(t, 50.7, 51.36));
    const pRecede = easeOutQuart(progress(t, 53.05, 53.55));
    setRig(byId("s5-main-rig"), byId("s5-main-tilt"), 1280, 800, {
      scale: lerp(1.1, 1.22, pMainIn) * lerp(1, 0.9, pRecede),
      anchorX: 640,
      anchorY: 400,
      screenX: 960,
      screenY: 540,
      rx: lerp(5, 0, pMainIn),
      opacity: pMainIn * lerp(1, 0.25, pRecede),
      blur: pRecede * 5,
    });

    const releaseX = 960 + 285;
    const releaseY = 540 + 135;

    if (t < 53.18) {
      // Deliberate 1.12s drag + 0.53s clear hover over drop overlay before release
      const pDrag = ease(progress(t, 51.4, 52.52));
      const fx = lerp(260, releaseX, pDrag);
      const fy = lerp(380, releaseY, pDrag);
      const fIn = ease(progress(t, 51.28, 51.5));
      const fOut = 1 - progress(t, 53.05, 53.18);
      const fScale = lerp(1, 0.72, progress(t, 53.05, 53.18));
      s5DragFolder.style.opacity = (fIn * fOut).toFixed(3);
      s5DragFolder.style.transform = `translate3d(${(fx - 92).toFixed(1)}px, ${(fy - 78).toFixed(1)}px, 0) rotate(${lerp(-6, 0, pDrag).toFixed(2)}deg) scale(${fScale.toFixed(3)})`;

      const ovIn = ease(progress(t, 51.82, 52.18));
      const ovOut = 1 - progress(t, 53.05, 53.18);
      const ovOp = ovIn * ovOut;
      s5DropOverlay.style.display = ovOp > 0.02 ? "flex" : "none";
      s5DropOverlay.style.opacity = ovOp.toFixed(3);

      setCursor(fx + 14, fy + 16, !dropped ? fIn : fOut, 0);
    } else {
      s5DragFolder.style.opacity = "0";
      s5DropOverlay.style.display = "none";
    }

    s5InstLayer.classList.toggle("is-active", dropped);
    if (dropped) {
      const pPop = easeOutQuint(progress(t, 53.05, 53.52));
      const pBtnZoom = ease(progress(t, 53.65, 54.32));
      setRig(byId("s5-inst-rig"), byId("s5-inst-tilt"), 560, 520, {
        scale: lerp(0.18, 1.52, pPop) + pBtnZoom * 0.1,
        anchorX: 280,
        anchorY: 260,
        screenX: lerp(releaseX, 960, pPop),
        screenY: lerp(releaseY, 510, pPop),
        rx: lerp(10, 0, pPop),
        opacity: easeOutQuart(progress(t, 53.05, 53.26)),
      });

      const instBtn = s5InstWin.querySelector('[data-ref="installer-install-btn"]');
      if (instBtn) instBtn.classList.toggle("is-pressed", t >= 54.55 && t < 54.72);

      // Progress modal opens ONLY AFTER cursor visibly clicks 安装 at 54.55s
      if (t >= 54.68 && t < 55.68) {
        const pp = ease(progress(t, 54.68, 55.6));
        s5ProgModal.style.display = "flex";
        s5ProgModal.classList.add("modal--in");
        s5DoneModal.style.display = "none";
        s5DoneModal.classList.remove("modal--in");
        s5ProgFill.style.width = `${(pp * 100).toFixed(1)}%`;
        const idx = Math.min(4, Math.floor(pp * 5));
        const cand = INSTALLER_CANDIDATES[idx];
        s5ProgCurr.textContent = `${cand.family} ${cand.style}`;
        s5ProgCount.textContent = `${Math.min(5, Math.ceil(pp * 5))} / 5`;
      } else if (t >= 55.68) {
        s5ProgModal.style.display = "none";
        s5ProgModal.classList.remove("modal--in");
        s5DoneModal.style.display = "flex";
        s5DoneModal.classList.add("modal--in");
      } else {
        s5ProgModal.style.display = "none";
        s5ProgModal.classList.remove("modal--in");
        s5DoneModal.style.display = "none";
        s5DoneModal.classList.remove("modal--in");
      }

      if (t >= 53.88 && t < 55.02) {
        const pBtn = stagePointOf(instBtn, 0.5, 0.5);
        const m = ease(progress(t, 53.92, 54.45));
        setCursor(
          lerp(pBtn.x - 135, pBtn.x, m),
          lerp(pBtn.y - 95, pBtn.y, m),
          ease(progress(t, 53.88, 54.05)) * (1 - progress(t, 54.8, 55.02)),
          progress(t, 54.55, 54.88),
        );
      } else if (t >= 53.18) {
        hideCursor();
      }
    }
  }

  // Act V: Pitch Dark Mode Climax (u = 53.7 - 73.0s)
  // Unhurried Assoc (+1.0s) with disabled 已全部关联 -> Explorer Format Pause -> Double-Click WOFF2 -> Viewer -> Explorer #2 -> Tighter BMFont (-0.6s) -> Snappy 5-Click Toolbar Switch
  function renderDark(t) {
    const isAssoc = t < 57.15;
    const isExp1 = t >= 56.98 && t < 60.88;
    const isExp2 = t >= 65.65 && t < 68.18;
    const isExp = isExp1 || isExp2;
    const isViewer1 = t >= 60.1 && t < 66.15;
    const isViewer2 = t >= 67.32;
    const isViewer = isViewer1 || isViewer2;

    const barEl = byId("s4-bar");
    const barIn = easeOutQuint(progress(t, 53.85, 54.32));
    barEl.style.opacity = barIn.toFixed(3);
    barEl.style.transform = `translate3d(0, ${((1 - barIn) * 28).toFixed(1)}px, 0)`;

    const hText =
      t < 57.15
        ? "一键关联，设为默认字体查看器"
        : t < 59.15
          ? "支持 TTF · OTF · WOFF · WOFF2 · BMFont 等格式"
          : t < 61.35
            ? "WOFF2 网页字体可直接打开预览"
            : t < 63.35
              ? "查看器内直接输入试字，全字号同步更新"
              : t < 65.85
                ? "查看器内支持实时拖动可变字体字重"
                : t < 69.92
                  ? "BMFont (.fnt) 位图字体同样可直接打开预览"
                  : "一键切换同文件夹字体，连续浏览";
    if (s4Title.textContent !== hText) s4Title.textContent = hText;
    const cuts = [57.15, 59.15, 61.35, 63.35, 65.85, 69.92];
    s4Title.style.opacity = captionAlphaAt(t, cuts, 0.12).toFixed(3);

    const bText =
      t < 57.15
        ? "TTF · OTF · TTC · OTC · WOFF · WOFF2 · FNT · FON"
        : t < 59.15
          ? "覆盖桌面、网页与游戏位图 8 种常用字体格式"
          : t < 61.35
            ? "无需转换格式，双击即可查看多字号效果"
            : t < 63.35
              ? "自定义中英文样字，直观对比各字号清晰度"
              : t < 65.85
                ? "免安装即可拖动轴参，实时预览不同字重表现"
                : t < 69.92
                  ? "支持游戏开发常用的图集位图字体，像素锐利还原"
                  : "点击工具栏上一个 / 下一个，快速翻看整个文件夹";
    if (s4Badge.textContent !== bText) s4Badge.textContent = bText;
    s4Badge.style.opacity = captionAlphaAt(t, cuts, 0.12).toFixed(3);

    s4AssocLayer.classList.toggle("is-active", isAssoc);
    if (isAssoc) {
      const pIn = easeOutQuint(progress(t, 53.75, 54.4));
      const pAssocZoom = ease(progress(t, 54.4, 55.2));
      const pOut = ease(progress(t, 56.82, 57.15));
      setRig(byId("s4-assoc-rig"), byId("s4-assoc-tilt"), 1280, 800, {
        scale: (lerp(1.16, 1.28, pIn) + pAssocZoom * 0.24) * (1 - pOut * 0.08),
        anchorX: 640 + pAssocZoom * 35,
        anchorY: 400 - pAssocZoom * 20,
        screenX: 960,
        screenY: 530,
        ry: lerp(-5, 0, pIn),
        rx: lerp(4, 0, pIn),
        opacity: pIn * (1 - pOut),
      });

      const linkAllBtn = s4AssocWin.querySelector('[data-ref="assoc-all-btn"]');
      const chips = s4AssocWin.querySelectorAll(".settings-assoc__chip");
      chips.forEach((chip) => {
        const ext = chip.dataset.ext;
        const init = initAssocMap.get(ext) === true;
        let on = init;
        if (!init && t >= 55.4) {
          const delay = ext === ".woff" ? 0 : ext === ".woff2" ? 0.11 : 0.22;
          on = t >= 55.44 + delay;
        }
        chip.classList.toggle("is-associated", on);
      });

      // Authentic FontFox state: button turns disabled "已全部关联" after all formats associate
      const allLinked = t >= 55.7;
      if (linkAllBtn) {
        linkAllBtn.textContent = allLinked ? "已全部关联" : "全部关联";
        linkAllBtn.disabled = allLinked;
        linkAllBtn.classList.toggle("is-pressed", t >= 55.4 && t < 55.56);
      }

      if (t >= 54.78 && t < 56.15) {
        const pBtn = stagePointOf(linkAllBtn, 0.5, 0.5);
        const m = ease(progress(t, 54.82, 55.34));
        setCursor(
          lerp(pBtn.x - 135, pBtn.x, m),
          lerp(pBtn.y + 92, pBtn.y, m),
          ease(progress(t, 54.78, 54.96)) * (1 - progress(t, 55.82, 56.15)),
          progress(t, 55.4, 55.74),
        );
      } else {
        hideCursor();
      }
    }

    s4ExpLayer.classList.toggle("is-active", isExp);
    if (isExp) {
      const woffGlyph = s4ExpWin.querySelector('[data-exp-glyph="3"]');
      const fntGlyph = s4ExpWin.querySelector('[data-exp-glyph="5"]');

      if (isExp1) {
        const pIn = easeOutQuint(progress(t, 57.0, 57.48));
        const pRecede = ease(progress(t, 60.1, 60.85));
        setRig(byId("s4-exp-rig"), byId("s4-exp-tilt"), 1060, 660, {
          scale: lerp(1.18, 1.32, pIn) * lerp(1, 0.88, pRecede),
          anchorX: 530,
          anchorY: 330,
          screenX: 960,
          screenY: 506,
          ry: lerp(4, 0, pIn),
          rx: lerp(3, 0, pIn),
          opacity: pIn * (1 - pRecede),
          blur: pRecede * 6,
        });

        const waveIdx = t >= 57.5 && t < 59.12 ? Math.min(5, Math.floor((t - 57.5) / 0.27)) : -1;
        s4ExpWin.querySelectorAll(".win-icon-tile").forEach((tile) => {
          const idx = Number(tile.dataset.expIdx);
          tile.classList.toggle("is-highlight", waveIdx === idx);
          tile.classList.toggle("is-selected", idx === 3 && t >= 59.65);
        });

        let glyphScale = 1;
        if (t >= 59.8 && t < 59.95) {
          glyphScale = 1 - 0.1 * Math.sin(((t - 59.8) / 0.15) * Math.PI);
        } else if (t >= 59.98 && t < 60.18) {
          glyphScale = 1 - 0.12 * Math.sin(((t - 59.98) / 0.2) * Math.PI);
        }
        woffGlyph.style.transform = `scale(${glyphScale.toFixed(3)})`;
        fntGlyph.style.transform = "scale(1)";

        if (pIn >= 0.99 && pRecede === 0) {
          anchors.woffIconRestPt = stagePointOf(woffGlyph, 0.5, 0.5);
          anchors.fntIconRestPt = stagePointOf(fntGlyph, 0.5, 0.5);
        }
        const launchPt = anchors.woffIconRestPt || stagePointOf(woffGlyph, 0.5, 0.5);

        if (t >= 59.98 && t < 60.52) {
          const rp = easeOutQuart(progress(t, 59.98, 60.52));
          s4IconPulse.style.left = `${launchPt.x.toFixed(1)}px`;
          s4IconPulse.style.top = `${launchPt.y.toFixed(1)}px`;
          s4IconPulse.style.opacity = ((1 - rp) * 0.9).toFixed(3);
          s4IconPulse.style.transform = `scale(${(0.95 + rp * 1.45).toFixed(3)})`;
        } else {
          s4IconPulse.style.opacity = "0";
        }

        if (t >= 59.22 && t < 60.38) {
          const m = ease(progress(t, 59.25, 59.64));
          const x = lerp(launchPt.x + 190, launchPt.x, m);
          const y = lerp(launchPt.y - 95, launchPt.y + 6, m);
          const c1 = progress(t, 59.8, 59.98);
          const c2 = progress(t, 59.98, 60.3);
          setCursor(x, y, ease(progress(t, 59.22, 59.38)) * (1 - progress(t, 60.15, 60.38)), t >= 59.98 ? c2 : c1);
        } else if (t >= 57.15 && t < 59.22) {
          hideCursor();
        }
      } else {
        // Explorer Pass #2 (65.65 - 68.18s): Return -> brisk zip & double-click PixelUI_16.fnt (index 5)
        const pReturn = easeOutQuint(progress(t, 65.65, 66.18));
        const pRecede2 = ease(progress(t, 67.32, 68.1));
        setRig(byId("s4-exp-rig"), byId("s4-exp-tilt"), 1060, 660, {
          scale: lerp(0.9, 1.32, pReturn) * lerp(1, 0.88, pRecede2),
          anchorX: 530,
          anchorY: 330,
          screenX: 960,
          screenY: 506,
          ry: 0,
          rx: 0,
          opacity: pReturn * (1 - pRecede2),
          blur: (1 - pReturn) * 5 + pRecede2 * 6,
        });

        s4ExpWin.querySelectorAll(".win-icon-tile").forEach((tile) => {
          const idx = Number(tile.dataset.expIdx);
          tile.classList.toggle("is-highlight", false);
          tile.classList.toggle("is-selected", idx === 5 && t >= 66.82);
        });

        let fntScale = 1;
        if (t >= 67.0 && t < 67.15) {
          fntScale = 1 - 0.1 * Math.sin(((t - 67.0) / 0.15) * Math.PI);
        } else if (t >= 67.18 && t < 67.38) {
          fntScale = 1 - 0.12 * Math.sin(((t - 67.18) / 0.2) * Math.PI);
        }
        woffGlyph.style.transform = "scale(1)";
        fntGlyph.style.transform = `scale(${fntScale.toFixed(3)})`;

        if (pReturn >= 0.99 && pRecede2 === 0) {
          anchors.fntIconRestPt = stagePointOf(fntGlyph, 0.5, 0.5);
        }
        const fntPt = anchors.fntIconRestPt || stagePointOf(fntGlyph, 0.5, 0.5);
        const woffPt = anchors.woffIconRestPt || { x: 560, y: 615 };

        if (t >= 67.18 && t < 67.72) {
          const rp = easeOutQuart(progress(t, 67.18, 67.72));
          s4IconPulse.style.left = `${fntPt.x.toFixed(1)}px`;
          s4IconPulse.style.top = `${fntPt.y.toFixed(1)}px`;
          s4IconPulse.style.opacity = ((1 - rp) * 0.9).toFixed(3);
          s4IconPulse.style.transform = `scale(${(0.95 + rp * 1.45).toFixed(3)})`;
        } else {
          s4IconPulse.style.opacity = "0";
        }

        if (t >= 66.32 && t < 67.62) {
          const m = ease(progress(t, 66.35, 66.82));
          const x = lerp(woffPt.x + 140, fntPt.x, m);
          const y = lerp(woffPt.y - 50, fntPt.y + 6, m);
          const c1 = progress(t, 67.0, 67.18);
          const c2 = progress(t, 67.18, 67.52);
          setCursor(x, y, ease(progress(t, 66.32, 66.48)) * (1 - progress(t, 67.4, 67.62)), t >= 67.18 ? c2 : c1);
        } else if (t >= 65.8 && t < 66.32) {
          hideCursor();
        }
      }
    } else {
      s4IconPulse.style.opacity = "0";
    }

    s4ViewerLayer.classList.toggle("is-active", isViewer);
    if (isViewer) {
      // Session #1: WOFF2 (idx 3); Session #2: Tighter BMFont FNT (idx 5, 2.2s settled hold) -> 5-click toolbar switching (0.52s cadence)
      const vIdx = isViewer1
        ? 3
        : t < 70.2
          ? 5
          : t < 70.72
            ? 0
            : t < 71.24
              ? 1
              : t < 71.76
                ? 2
                : t < 72.32
                  ? 3
                  : 2;
      if (cache.s4ViewerIdx !== vIdx) {
        cache.s4ViewerIdx = vIdx;
        const f = VIEWER_DIR_FILES[vIdx];
        for (const [k, el] of Object.entries(s4ViewerPages)) {
          el.style.display = Number(k) === vIdx ? "block" : "none";
        }
        s4ViewerTitle.textContent = `${f.displayName} - FontFox 字体查看器`;
        s4ViewerDirCount.textContent = `${vIdx + 1}/${VIEWER_DIR_FILES.length} 个字体`;
        s4ViewerDirItems.forEach((el) => el.classList.toggle("is-selected", Number(el.dataset.viewerIdx) === vIdx));
        s4ViewerAxesBtn.style.display = f.variable ? "inline-flex" : "none";
        if (s4ViewerInstallBtn && s4ViewerInstallLabel) {
          s4ViewerInstallBtn.disabled = !f.installable;
          s4ViewerInstallLabel.textContent = f.installable ? "安装" : "不可安装";
        }
      }

      // Live inline typing inside .viewer-preview-field during Session #1 (61.5 - 63.25s, brisk 0.085s/char)
      const isFocusedInput = isViewer1 && t >= 61.5 && t < 63.25;
      let vTyped = "";
      if (isViewer1 && t >= 61.65) {
        const chars = Math.min(VIEWER_TYPING_TEXT.length, Math.floor((t - 61.65) / 0.085) + 1);
        vTyped = VIEWER_TYPING_TEXT.slice(0, chars);
      }
      s4ViewerPrevInput.classList.toggle("is-focused", isFocusedInput);
      s4ViewerPrevPh.style.display = vTyped.length > 0 ? "none" : "inline";
      s4ViewerPrevVal.textContent = vTyped;
      s4ViewerPrevClear.hidden = vTyped.length === 0;
      const vCaretVis = isFocusedInput && (Math.floor(t * 2.6) % 2 === 0 || (t >= 61.65 && t < 62.75));
      s4ViewerPrevCaret.style.opacity = vCaretVis ? "1" : "0";

      if (cache.s4ViewerTyped !== vTyped) {
        cache.s4ViewerTyped = vTyped;
        const txt = vTyped || s4WoffDefaultWaterfall;
        s4WoffWaterfallTexts.forEach((el) => {
          el.textContent = txt;
        });
      }

      // Variable Font Axes Popover & wght drag inside Viewer Session #1 (63.45 - 65.65s)
      let vWght = 400;
      if (isViewer1) {
        if (t >= 63.75 && t < 64.3) {
          vWght = lerp(400, 800, ease(progress(t, 63.75, 64.28)));
        } else if (t >= 64.3 && t < 64.88) {
          vWght = lerp(800, 200, ease(progress(t, 64.32, 64.84)));
        } else if (t >= 64.88) {
          vWght = lerp(200, 600, ease(progress(t, 64.88, 65.38)));
        }
      }
      const vWghtInt = Math.round(vWght);
      const vPct = ((vWghtInt - 100) / 800) * 100;
      s4ViewerWghtSlider.style.setProperty("--fill", `${vPct.toFixed(2)}%`);
      s4ViewerWghtVal.textContent = String(vWghtInt);

      if (cache.s4ViewerWght !== vWghtInt) {
        cache.s4ViewerWght = vWghtInt;
        s4WoffWaterfallTexts.forEach((el) => {
          el.style.fontWeight = String(vWghtInt);
          el.style.fontVariationSettings = `'wght' ${vWghtInt}`;
        });
      }

      const vAxesOpen = isViewer1 && t >= 63.45 && t < 65.62;
      s4ViewerAxesBtn.classList.toggle("is-active", vAxesOpen);
      s4ViewerAxesBtn.setAttribute("aria-expanded", String(vAxesOpen));
      if (vAxesOpen) {
        const popIn = easeOutQuart(progress(t, 63.45, 63.64));
        const popOut = 1 - progress(t, 65.46, 65.62);
        const winRect = s4ViewerWin.getBoundingClientRect();
        const btnRect = s4ViewerAxesBtn.getBoundingClientRect();
        const btnLeft = winRect.width > 0 ? ((btnRect.left - winRect.left) / winRect.width) * 1220 : 344;
        s4ViewerAxesPop.style.display = "block";
        s4ViewerAxesPop.style.left = `${btnLeft.toFixed(1)}px`;
        s4ViewerAxesPop.style.opacity = (popIn * popOut).toFixed(3);
        s4ViewerAxesPop.style.transform = `translateY(${((1 - popIn) * -6).toFixed(1)}px)`;
      } else {
        s4ViewerAxesPop.style.display = "none";
      }

      if (isViewer1) {
        const origin1 = anchors.woffIconRestPt || { x: 560, y: 615 };
        const pLaunch1 = easeOutQuint(progress(t, 60.1, 60.75));
        const pAlpha1 = easeOutQuart(progress(t, 60.1, 60.32));
        const pWorkZoom = ease(progress(t, 61.3, 61.82));
        const pWorkUnzoom = ease(progress(t, 65.38, 65.7));
        const pClose1 = ease(progress(t, 65.65, 66.12));
        const workW = pWorkZoom - pWorkUnzoom;

        setRig(byId("s4-viewer-rig"), byId("s4-viewer-tilt"), 1220, 760, {
          scale: lerp(0.06, 1.26, pLaunch1) * lerp(1, 0.08, pClose1) + workW * 0.2 * (1 - pClose1),
          anchorX: 610 - workW * 165 * (1 - pClose1),
          anchorY: 380 - workW * 135 * (1 - pClose1),
          screenX: lerp(lerp(origin1.x, 960, pLaunch1), origin1.x, pClose1),
          screenY: lerp(lerp(origin1.y, 536, pLaunch1), origin1.y, pClose1) - workW * 18 * (1 - pClose1),
          rx: lerp(12, 0, pLaunch1) + pClose1 * 10,
          ry: lerp(-4, 0, pLaunch1),
          opacity: pAlpha1 * (1 - pClose1),
        });

        const pInput = stagePointOf(s4ViewerPrevField, 0.45, 0.5);
        const pAxesBtn = stagePointOf(s4ViewerAxesBtn, 0.5, 0.5);

        if (t >= 61.15 && t < 61.96) {
          const m = ease(progress(t, 61.18, 61.45));
          setCursor(
            lerp(pInput.x + 100, pInput.x, m),
            lerp(pInput.y + 68, pInput.y, m),
            ease(progress(t, 61.15, 61.3)) * (1 - progress(t, 61.74, 61.96)),
            progress(t, 61.5, 61.78),
          );
        } else if (t >= 63.12 && t < 63.65) {
          const m = ease(progress(t, 63.15, 63.4));
          setCursor(
            lerp(pAxesBtn.x + 82, pAxesBtn.x, m),
            lerp(pAxesBtn.y + 58, pAxesBtn.y, m),
            ease(progress(t, 63.12, 63.25)),
            progress(t, 63.45, 63.65),
          );
        } else if (t >= 63.65 && t < 65.55) {
          const pThumb = stagePointOf(s4ViewerWghtThumb, 0.5, 0.5);
          const m = ease(progress(t, 63.65, 63.78));
          setCursor(lerp(pAxesBtn.x, pThumb.x, m), lerp(pAxesBtn.y, pThumb.y, m), 1 - progress(t, 65.35, 65.55), 0);
        } else if (t >= 60.38) {
          hideCursor();
        }
      } else {
        // Viewer Session #2 (67.32 - 73.0s): Tighter BMFont -> Lightning-snappy 5-click toolbar Next/Prev switching (0.52s cadence)
        const origin2 = anchors.fntIconRestPt || { x: 1360, y: 615 };
        const pLaunch2 = easeOutQuint(progress(t, 67.32, 67.92));
        const pAlpha2 = easeOutQuart(progress(t, 67.32, 67.54));
        const pNavZoom = ease(progress(t, 69.85, 70.2));
        const pNavRelax = ease(progress(t, 72.65, 73.15));
        const navW = pNavZoom * (1 - pNavRelax * 0.45);

        setRig(byId("s4-viewer-rig"), byId("s4-viewer-tilt"), 1220, 760, {
          scale: lerp(0.06, 1.26, pLaunch2) + navW * 0.12,
          anchorX: 610 + navW * 85,
          anchorY: 380 - navW * 115,
          screenX: lerp(origin2.x, 960, pLaunch2),
          screenY: lerp(origin2.y, 536, pLaunch2) - navW * 14,
          rx: lerp(12, 0, pLaunch2),
          ry: lerp(4, 0, pLaunch2),
          opacity: pAlpha2,
        });

        const nextPressed =
          (t >= 70.2 && t < 70.38) ||
          (t >= 70.72 && t < 70.9) ||
          (t >= 71.24 && t < 71.42) ||
          (t >= 71.76 && t < 71.94);
        const prevPressed = t >= 72.32 && t < 72.5;
        if (s4ViewerNextBtn) s4ViewerNextBtn.classList.toggle("is-pressed", nextPressed);
        if (s4ViewerPrevBtn) s4ViewerPrevBtn.classList.toggle("is-pressed", prevPressed);

        const pNext = stagePointOf(s4ViewerNextBtn, 0.5, 0.5);
        const pPrev = stagePointOf(s4ViewerPrevBtn, 0.5, 0.5);

        if (t >= 69.88 && t < 70.6) {
          const m = ease(progress(t, 69.9, 70.16));
          setCursor(lerp(pNext.x - 105, pNext.x, m), lerp(pNext.y + 72, pNext.y, m), ease(progress(t, 69.88, 70.0)), progress(t, 70.2, 70.48));
        } else if (t >= 70.6 && t < 71.12) {
          setCursor(pNext.x, pNext.y, 1, progress(t, 70.72, 70.98));
        } else if (t >= 71.12 && t < 71.64) {
          setCursor(pNext.x, pNext.y, 1, progress(t, 71.24, 71.5));
        } else if (t >= 71.64 && t < 72.12) {
          setCursor(pNext.x, pNext.y, 1, progress(t, 71.76, 72.02));
        } else if (t >= 72.12 && t < 72.92) {
          const m = ease(progress(t, 72.12, 72.28));
          setCursor(lerp(pNext.x, pPrev.x, m), lerp(pNext.y, pPrev.y, m), 1 - progress(t, 72.68, 72.92), progress(t, 72.32, 72.58));
        } else if (t >= 67.62) {
          hideCursor();
        }
      }
    }
  }

  // Act VI: Generous 4.5s Architectural 3-Row Vertical Feature List on Bright Paper (75.7 - 80.5s)
  function renderOverview(t) {
    scenes.overview.style.clipPath = "inset(0 0 0 0)";
    scenes.overview.style.opacity = "1";

    bentoCards.forEach((row, idx) => {
      const p = easeOutQuint(progress(t, 75.88 + idx * 0.13, 76.42 + idx * 0.13));
      row.style.opacity = p.toFixed(3);
      row.style.transform = `translate3d(${((1 - p) * -48).toFixed(1)}px, 0, 0)`;
      const edge = row.querySelector(".spec-row__edge");
      if (edge) {
        const pEdge = easeOutQuart(progress(t, 76.12 + idx * 0.13, 76.72 + idx * 0.13));
        edge.style.transform = `scaleY(${pEdge.toFixed(4)})`;
      }
    });
    hideCursor();
  }

  // Act VII: Smooth Upward-Reveal Minimalist Outro (80.5 - 84.0s)
  function renderOutro(t) {
    const pWipe = easeOutQuint(progress(t, 80.5, 80.92));
    if (pWipe < 1) {
      scenes.outro.style.clipPath = `inset(${((1 - pWipe) * 100).toFixed(2)}% 0 0 0)`;
      setHBlade(1 - pWipe, true);
    } else {
      scenes.outro.style.clipPath = "inset(0 0 0 0)";
      clearBlades();
    }

    const pLogo = easeOutQuint(progress(t, 80.68, 81.42));
    const pTag = easeOutQuart(progress(t, 81.02, 81.52));
    const pBadges = easeOutQuart(progress(t, 81.14, 81.64));
    const pRule = easeOutQuart(progress(t, 81.24, 81.74));
    const pUrl = easeOutQuart(progress(t, 81.38, 81.88));
    const pCredit = easeOutQuart(progress(t, 81.52, 82.02));

    const stackAlpha = 1;

    const logo = byId("outro-logo-slot");
    logo.style.opacity = (pLogo * stackAlpha).toFixed(3);
    logo.style.transform = `translate3d(0, ${((1 - pLogo) * 90).toFixed(1)}px, 0)`;

    const tag = byId("outro-tagline");
    tag.style.opacity = (pTag * stackAlpha).toFixed(3);
    tag.style.transform = `translate3d(0, ${((1 - pTag) * 22).toFixed(1)}px, 0)`;

    const badges = byId("outro-badges");
    badges.style.opacity = (pBadges * stackAlpha).toFixed(3);
    badges.style.transform = `translate3d(0, ${((1 - pBadges) * 16).toFixed(1)}px, 0)`;

    const rule = byId("outro-rule");
    rule.style.opacity = stackAlpha.toFixed(3);
    rule.style.transform = `scaleX(${pRule.toFixed(4)})`;

    const url = byId("outro-url");
    url.style.opacity = (pUrl * stackAlpha).toFixed(3);
    url.style.transform = `translate3d(0, ${((1 - pUrl) * 16).toFixed(1)}px, 0)`;

    const credit = byId("outro-credit");
    credit.style.opacity = (pCredit * stackAlpha).toFixed(3);
    credit.style.transform = `translate3d(0, ${((1 - pCredit) * 14).toFixed(1)}px, 0)`;

    hideCursor();
  }

  // ==================== MASTER DETERMINISTIC SEEK(t) ====================
  function seek(rawTime) {
    const t = clamp(Number(rawTime) || 0, 0, DURATION);

    // Deterministic seamless diagonal multilingual glyph drift (wraps exactly at GLYPH_TILE_W)
    const glyphTx = GLYPH_TILE_W * 0.5 - ((t * GLYPH_SCROLL_SPEED) % GLYPH_TILE_W);
    stageEl.style.setProperty("--glyph-tx", `${glyphTx.toFixed(2)}px`);

    // Intro extends +1.0s (0.0 - 5.0s); Legacy..Beat 02 run on m1 = t - 1.0; Act II absorbs +1.0s (32.0 - 41.5s); Beat 03..Outro run on m = t - 2.0
    const m1 = t - 1.0;
    const m = t - 2.0;

    const desiredTheme = m >= 55.0 && m < 76.35 ? "dark" : "light";
    if (document.documentElement.dataset.theme !== desiredTheme) {
      document.documentElement.dataset.theme = desiredTheme;
    }
    if (m1 < 14.2 || m1 >= 29.5) {
      if (document.documentElement.dataset.view !== "compact") {
        document.documentElement.dataset.view = "compact";
      }
    }

    clearBlades();

    if (t < 5.0) {
      showOnly(["intro"]);
      renderIntro(t);
    } else if (m1 < 8.5) {
      if (m1 < 4.38) {
        showOnly(["intro", "legacy"]);
        renderIntro(t);
      } else {
        showOnly(["legacy"]);
      }
      renderLegacy(m1);
    } else if (m1 < 13.0) {
      if (m1 < 8.84) {
        showOnly(["legacy", "trio"]);
        renderLegacy(m1);
      } else {
        showOnly(["trio"]);
      }
      renderTrio(m1);
    } else if (m1 < 14.5) {
      if (m1 < 13.32) {
        showOnly(["trio", "beat"]);
        renderTrio(m1);
      } else if (m1 >= 14.2) {
        showOnly(["views", "beat"]);
        renderViews(m1 + 1.0);
      } else {
        showOnly(["beat"]);
        hideCursor();
      }
      renderBeatCard(m1, 13.0, 14.5, {
        tone: "light",
        kicker: "01 · 浏览、搜索与管理",
        title: "三种视图，高效管理",
        mode: "v-split",
      });
    } else if (m1 < 29.5) {
      showOnly(["views"]);
      renderViews(m1 + 1.0);
    } else if (m1 < 31.0) {
      if (m1 < 29.82) {
        showOnly(["views", "beat"]);
        renderViews(m1 + 1.0);
      } else if (m1 >= 30.7) {
        showOnly(["detail", "beat"]);
        renderDetail(t - 7.0);
      } else {
        showOnly(["beat"]);
        hideCursor();
      }
      renderBeatCard(m1, 29.5, 31.0, {
        tone: "dark",
        kicker: "02 · 字体详情",
        title: "完整详情与可变预览",
        mode: "h-ltr",
      });
    } else if (t < 41.5) {
      showOnly(["detail"]);
      renderDetail(t - 7.0);
    } else if (m < 41.0) {
      if (m < 39.82) {
        showOnly(["detail", "beat"]);
        renderDetail(t - 7.0);
      } else if (m >= 40.7) {
        showOnly(["toggle", "beat"]);
        renderToggle(m - 5.0);
      } else {
        showOnly(["beat"]);
        hideCursor();
      }
      renderBeatCard(m, 39.5, 41.0, {
        tone: "light",
        kicker: "03 · 轻量启停",
        title: "一键启停，实时生效",
        sub: "Ps · Ai · Pr · Figma 无需重启",
        mode: "v-btu",
      });
    } else if (m < 47.5) {
      showOnly(["toggle"]);
      renderToggle(m - 5.0);
    } else if (m < 49.0) {
      if (m < 47.82) {
        showOnly(["toggle", "beat"]);
        renderToggle(m - 5.0);
      } else if (m >= 48.7) {
        showOnly(["installer", "beat"]);
        renderInstaller(m + 2.0);
      } else {
        showOnly(["beat"]);
        hideCursor();
      }
      renderBeatCard(m, 47.5, 49.0, {
        tone: "light",
        kicker: "04 · 批量安装",
        title: "拖进来，直接批量安装",
        mode: "h-rtl",
      });
    } else if (m < 55.0) {
      showOnly(["installer"]);
      renderInstaller(m + 2.0);
    } else if (m < 57.0) {
      if (m < 55.32) {
        showOnly(["installer", "beat"]);
        renderInstaller(m + 2.0);
      } else if (m >= 56.7) {
        showOnly(["dark", "beat"]);
        renderDark(m - 3.0);
      } else {
        showOnly(["beat"]);
        hideCursor();
      }
      renderBeatCard(m, 55.0, 57.0, {
        tone: "pitch",
        kicker: "05 · 更好的字体文件查看器",
        title: "替代系统字体查看器，支持全格式",
        sub: "TTF · OTF · WOFF · WOFF2 · BMFont (.FNT)",
        mode: "h-split",
      });
    } else if (m < 76.0) {
      showOnly(["dark"]);
      renderDark(m - 3.0);
    } else if (m < 77.5) {
      if (m < 76.32) {
        showOnly(["dark", "beat"]);
        renderDark(m - 3.0);
      } else if (m >= 77.2) {
        showOnly(["overview", "beat"]);
        renderOverview(m - 1.5);
      } else {
        showOnly(["beat"]);
        hideCursor();
      }
      renderBeatCard(m, 76.0, 77.5, {
        tone: "light",
        kicker: "06 · 更多特性",
        title: "更多实用细节，同样顺手",
        mode: "h-ltr",
      });
    } else if (m < 82.0) {
      showOnly(["overview"]);
      renderOverview(m - 1.5);
    } else {
      if (m < 82.44) {
        showOnly(["overview", "outro"]);
        renderOverview(m - 1.5);
      } else {
        showOnly(["outro"]);
      }
      renderOutro(m - 1.5);
    }

    return t;
  }

  return { seek, duration: DURATION, rebuildGlyphBackdrop };
}
