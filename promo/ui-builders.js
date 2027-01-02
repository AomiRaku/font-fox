// 1:1 FontFox UI DOM builders reusing src/style.css classes and real icons.
import { ASSOC_FORMATS, DEMO_COLLECTIONS, DEMO_FONTS, INSTALLER_CANDIDATES, VIEWER_DIR_FILES } from "./data.js";
import { iconHtml } from "./icons-data.js";

export const FOX_LOGO_SVG = `<svg class="brand__logo" viewBox="0 0 3591.68 800.94" role="img" aria-label="FontFox"><g><g><path class="logo-paper" d="M410.2,796.45c143.74-47.66,232.76-184.04,203.95-324.96-27.59-103.54-20.94-140.24,31.25-170.34,0,0-78.48-26.29-111.87,34.03,0,0,6.79-126.22,144.34-141.12,0,0-264.43-156.61-431.28,36.91-38.59,44.75-62.18,105.32-66.97,145.79-6.88,58.1-24.69,118.25-69.78,159.37-23.94,23.63-60.27,42.53-96.37,54.26,46.72-10.08,152.11-28.91,209.17-178.97,31.88,49.53,52.93,122.26,11.52,189.16,4.37-6.95,40.51-60.1,127.36-65.09,0,0-52.57,56.38-33.9,126.67,0,0,62.1,25.71,107.81-47.43,0,0,62.22,114.67-25.24,181.71Z"/><path class="logo-mark" d="M55.24,0C24.73,0,0,24.73,0,55.24v690.46c0,30.57,24.83,55.33,55.39,55.24l343.52-.94h345.85c30.51,0,55.24-24.73,55.24-55.24V55.24c0-30.51-24.73-55.24-55.24-55.24H55.24ZM645.4,301.16c-52.19,30.1-58.84,66.8-31.25,170.34,28.81,140.92-60.21,277.3-203.95,324.96,87.46-67.04,25.24-181.71,25.24-181.71-45.71,73.14-107.81,47.43-107.81,47.43-18.67-70.29,33.9-126.67,33.9-126.67-86.86,4.98-123,58.14-127.37,65.09,41.41-66.9,20.36-139.64-11.52-189.16-57.06,150.05-162.44,168.89-209.17,178.97,36.1-11.73,72.43-30.64,96.37-54.26,45.09-41.12,62.9-101.27,69.78-159.37,4.79-40.47,28.39-101.03,66.97-145.79,166.86-193.52,431.28-36.91,431.28-36.91-137.55,14.9-144.34,141.12-144.34,141.12,33.39-60.31,111.87-34.03,111.87-34.03Z"/></g><g><path class="logo-ink" d="M1565.05,649.28c-102.78,0-186.4-83.62-186.4-186.4s83.62-186.4,186.4-186.4,186.4,83.62,186.4,186.4-83.62,186.4-186.4,186.4ZM1565.05,375.32c-48.28,0-87.56,39.28-87.56,87.56s39.28,87.56,87.56,87.56,87.56-39.28,87.56-87.56-39.28-87.56-87.56-87.56Z"/><path class="logo-ink" d="M1968.54,276.03h0c-89.72,0-162.45,73.72-162.45,164.67v200.3h98.84v-200.3c0-36.3,28.54-65.83,63.61-65.83s63.61,29.53,63.61,65.83v200.3h98.84v-200.3c0-90.94-72.73-164.67-162.45-164.67Z"/><path class="logo-ink" d="M2407.94,377.63v-98.84h-113.88v-93.31h-98.84v276.33c0,102.78,83.62,186.4,186.4,186.4h26.32v-98.84h-26.32c-48.28,0-87.56-39.28-87.56-87.56v-84.18h113.88Z"/><polygon class="logo-ink" points="1128.66 145.35 1055.06 145.35 1055.06 641 1154.06 641 1154.06 451.2 1329.98 451.2 1329.98 440.33 1329.98 357.39 1329.98 352.36 1154.06 352.36 1154.06 244.18 1360.08 244.18 1360.08 228.29 1360.08 145.35 1128.66 145.35"/><path class="logo-ink" d="M3021.6,649.28c-102.78,0-186.4-83.62-186.4-186.4s83.62-186.4,186.4-186.4,186.4,83.62,186.4,186.4-83.62,186.4-186.4,186.4ZM3021.6,375.32c-48.28,0-87.56,39.28-87.56,87.56s39.28,87.56,87.56,87.56,87.56-39.28,87.56-87.56-39.28-87.56-87.56-87.56Z"/><polygon class="logo-ink" points="2585.21 145.35 2511.62 145.35 2511.62 641 2610.62 641 2610.62 451.2 2786.54 451.2 2786.54 440.33 2786.54 357.39 2786.54 352.36 2610.62 352.36 2610.62 244.18 2816.64 244.18 2816.64 228.29 2816.64 145.35 2585.21 145.35"/><polygon class="logo-ink" points="3217.74 641 3338.31 641 3404.71 545.96 3471.11 641 3591.68 641 3465 459.67 3589.86 280.94 3469.29 280.94 3404.71 373.38 3340.13 280.94 3219.56 280.94 3344.42 459.67 3217.74 641"/></g></g></svg>`;

function windowButtonsHtml(includeMax = true) {
  return `
    <div class="window-actions">
      <button class="icon-btn icon-btn--window" type="button" aria-label="最小化">${iconHtml("minus")}</button>
      ${includeMax ? `<button class="icon-btn icon-btn--window" type="button" aria-label="最大化">${iconHtml("maximize", "icon-max")}</button>` : ""}
      <button class="icon-btn icon-btn--window icon-btn--close" type="button" aria-label="关闭">${iconHtml("close")}</button>
    </div>
  `;
}

function collectionsHtml() {
  return DEMO_COLLECTIONS.map(
    (c) => `
      <button class="sidebar__item sidebar__item--sub" type="button">
        <span class="sidebar__marker" style="--marker:${c.color}"></span>
        <span class="sidebar__name">${c.name}</span>
        <span class="sidebar__count sidebar__count--sub" data-ref="col-${c.id}-count">${c.count}</span>
      </button>
    `,
  ).join("");
}

export function buildMainWindowMarkup(prefix, opts = {}) {
  const countAll = opts.countAll ?? 186;
  const countFav = opts.countFav ?? 0;
  const countHidden = opts.countHidden ?? 2;
  const detailOpen = opts.detailOpen ?? false;

  return `
    <div class="app" data-prefix="${prefix}">
      <aside class="sidebar">
        <div class="sidebar__brand">${FOX_LOGO_SVG}</div>
        <div class="sidebar__top">
          <button class="sidebar__item is-active" type="button">
            ${iconHtml("data-type-string")}
            <span>全部字体</span>
            <span class="sidebar__count" data-ref="count-all">${countAll}</span>
          </button>
          <button class="sidebar__item" type="button">
            ${iconHtml("heart-filled")}
            <span>收藏字体</span>
            <span class="sidebar__count" data-ref="count-fav">${countFav}</span>
          </button>
          <button class="sidebar__item" type="button">
            ${iconHtml("eye-cancelled-filled")}
            <span>已停用</span>
            <span class="sidebar__count" data-ref="count-hidden">${countHidden}</span>
          </button>
        </div>

        <div class="sidebar__section">
          <span class="sidebar__section-head">字体单</span>
          <button class="icon-btn sidebar__add" type="button" aria-label="新建字体单">${iconHtml("add")}</button>
        </div>
        <div class="sidebar__collections">${collectionsHtml()}</div>

        <div class="sidebar__bottom">
          <button class="sidebar__item" type="button">
            ${iconHtml("app-menu")}
            <span>更多</span>
          </button>
        </div>
      </aside>

      <div class="main">
        <header class="titlebar">
          <div class="titlebar__spacer"></div>
          ${windowButtonsHtml(true)}
        </header>

        <div class="toolbar">
          <div class="cluster cluster--view" data-ref="view-cluster" data-active="compact">
            <span class="seg-thumb" data-ref="seg-thumb"></span>
            <button class="seg" data-view="compact" aria-pressed="true" type="button">${iconHtml("table-rows")}</button>
            <button class="seg" data-view="preview" aria-pressed="false" type="button">${iconHtml("text-alignment-justified")}</button>
            <button class="seg" data-view="grid" aria-pressed="false" type="button">${iconHtml("tiles")}</button>
          </div>
          <span class="toolbar__sep"></span>
          <button class="icon-btn" type="button">${iconHtml("expand-all")}</button>
          <button class="icon-btn" type="button">${iconHtml("filter")}</button>
          <span class="toolbar__sep"></span>
          <button class="icon-btn" data-ref="preview-btn" type="button">${iconHtml("control-textbox")}</button>
          <button class="icon-btn" data-ref="actions-btn" type="button" aria-haspopup="menu" aria-expanded="false">${iconHtml("more-menu")}</button>
          <div class="toolbar__spacer"></div>
          <button class="icon-btn icon-btn--labeled ${detailOpen ? "is-active" : ""}" data-ref="detail-toggle" type="button">
            <span data-ref="detail-toggle-icon">${iconHtml(detailOpen ? "navigation-right-hide" : "navigation-right")}</span>
            <span class="detail__label">详情预览</span>
          </button>
          <div class="search" data-ref="search-box">
            ${iconHtml("search", "search__icon")}
            <div class="input search__input promo-search-fakeinput" data-ref="search-input">
              <span data-ref="search-val"></span>
              <span class="promo-preview-caret" data-ref="search-caret" style="opacity:0;"></span>
            </div>
            <span class="search__placeholder" data-ref="search-placeholder">搜索 全部字体</span>
            <button class="field__clear" data-ref="search-clear" type="button" hidden>${iconHtml("close")}</button>
          </div>
        </div>

        <main class="workspace">
          <section class="pane pane--list">
            <div class="list-head" data-mode="compact">
              <button class="list-head__select-all" type="button"></button>
              <button class="col col--name col--sort" type="button"><span>字体名称</span><span class="col__mark"></span></button>
              <button class="col col--sort" type="button"><span>语言</span><span class="col__mark"></span></button>
              <button class="col col--size col--sort" type="button"><span>大小</span><span class="col__mark"></span></button>
              <button class="col col--switch col--sort" type="button"><span>状态</span><span class="col__mark"></span></button>
            </div>
            <div class="list-head" data-mode="preview">
              <button class="list-head__select-all" type="button"></button>
              <button class="col col--name col--sort" type="button"><span>字体名称</span><span class="col__mark"></span></button>
              <span class="col">预览</span>
              <button class="col col--switch col--sort" type="button"><span>状态</span><span class="col__mark"></span></button>
            </div>
            <div class="list-head" data-mode="grid">
              <button class="list-head__select-all" type="button"></button>
              <button class="col col--name col--sort" type="button"><span>字体名称</span><span class="col__mark"></span></button>
              <button class="col col--sort" type="button"><span>语言</span><span class="col__mark"></span></button>
              <button class="col col--sort" type="button"><span>大小</span><span class="col__mark"></span></button>
              <button class="col col--sort" type="button"><span>状态</span><span class="col__mark"></span></button>
            </div>

            <div class="viewport" data-ref="viewport" style="overflow:hidden;">
              <div class="promo-rows" data-ref="rows"></div>
              <div class="promo-scrollbar"><div class="promo-scrollbar__thumb"></div></div>
            </div>
          </section>

          <aside class="pane pane--detail" data-ref="detail" style="${detailOpen ? "" : "margin-right:-300px;opacity:0;"}"></aside>
        </main>
      </div>

      <div class="toast-stack" data-ref="toast-stack"></div>

      <div class="ctx promo-ctx-menu" data-ref="actions-menu" role="menu" style="display:none;">
        <div class="ctx__note" data-ref="actions-menu-note">3 个项目</div>
        <button class="ctx__item" type="button" role="menuitem">
          ${iconHtml("eye-cancelled-filled", "ctx__icon")}
          <span class="ctx__label">停用</span>
        </button>
        <button class="ctx__item ctx__item--parent" data-ref="ctx-add-col" type="button" role="menuitem">
          ${iconHtml("list-add", "ctx__icon")}
          <span class="ctx__label">添加到字体单</span>
          <span class="ctx__arrow">›</span>
        </button>
        <div class="ctx__sep" role="separator"></div>
        <button class="ctx__item" type="button" role="menuitem">
          ${iconHtml("export", "ctx__icon")}
          <span class="ctx__label">导出字体</span>
        </button>
        <button class="ctx__item ctx__item--danger" data-ref="ctx-delete" type="button" role="menuitem">
          ${iconHtml("trashcan-filled", "ctx__icon")}
          <span class="ctx__label">删除</span>
        </button>
      </div>

      <div class="modal" data-ref="delete-modal" style="display:none;">
        <div class="modal__panel" role="dialog" aria-modal="true">
          <div class="modal__head">
            <span class="modal__title">删除字体</span>
            <span class="modal__spacer"></span>
          </div>
          <div class="modal__body">
            <p class="modal__lead">要删除这 3 个字体吗？</p>
            <div class="modal__list">
              <div class="modal__item"><span class="modal__item-name">得意黑</span></div>
              <div class="modal__item"><span class="modal__item-name">Bahnschrift</span><span class="modal__item-style">可变字体</span></div>
              <div class="modal__item"><span class="modal__item-name">Cascadia Code</span><span class="modal__item-style">可变字体</span></div>
            </div>
          </div>
          <div class="modal__footer">
            <span class="modal__footer-note modal__footer-note--danger">
              ${iconHtml("about", "modal__footer-info")}将从此设备彻底删除字体。
            </span>
            <button class="btn btn--soft" type="button">取消</button>
            <button class="btn btn--ghost-danger" data-ref="delete-confirm-btn" type="button">删除</button>
          </div>
        </div>
      </div>

      <div class="viewer-preview-popover" data-ref="preview-popover" style="display:none;width:264px;">
        <div class="viewer-preview-popover__field">
          <div class="input viewer-preview-popover__input promo-preview-fakeinput" data-ref="preview-input">
            <span class="promo-preview-fakeinput__placeholder" data-ref="preview-placeholder">输入预览文字</span>
            <span class="promo-preview-fakeinput__val" data-ref="preview-val"></span>
            <span class="promo-preview-caret" data-ref="preview-caret"></span>
          </div>
          <button class="field__clear" data-ref="preview-clear" type="button" hidden>${iconHtml("close")}</button>
        </div>
      </div>

      <div class="drop-overlay" data-ref="drop-overlay">
        <div class="drop-overlay__content">
          ${iconHtml("import", "drop-overlay__icon")}
          <div class="drop-overlay__heading">安装字体</div>
          <div class="drop-overlay__title">拖放字体或包含字体的文件夹</div>
        </div>
      </div>

      <div class="promo-tooltip" data-ref="lock-tooltip">受保护的系统字体</div>
    </div>
  `;
}

function cssFont(family) {
  return String(family || "").replace(/"/g, "'");
}

function switchControlHtml(font, enabledVal, switchId) {
  if (font.protected) {
    return `<span class="cell__lock" data-lock-id="${switchId}">${iconHtml("lock", "lock")}</span>`;
  }
  const checked = enabledVal ? "true" : "false";
  return `<button class="switch" type="button" role="switch" aria-checked="${checked}" data-switch-id="${switchId}"><span class="switch__knob"></span></button>`;
}

function sampleStringFor(font, customText) {
  if (customText) {
    return customText;
  }
  return font.sampleFallback || "见字如面 The quick brown fox 1234";
}

export function renderFontListHtml(opts) {
  const {
    viewMode = "compact",
    selectedId = "source-han-sans",
    selectedIds = null,
    excludeIds = null,
    searchQuery = "",
    expandedFamilyId = null,
    previewText = "",
    disabledIds = new Set(),
    cols = 5,
  } = opts;

  const q = String(searchQuery || "").trim().toLowerCase();
  const visibleFonts = DEMO_FONTS.filter((f) => {
    if (excludeIds && excludeIds.has(f.id)) return false;
    if (q && !f.family.toLowerCase().includes(q)) return false;
    return true;
  });

  if (viewMode === "grid") {
    const cards = visibleFonts.slice(0, cols * 5).map((font) => {
      const isDisabled = disabledIds.has(font.id);
      const isSelected = selectedIds ? selectedIds.has(font.id) : font.id === selectedId;
      const cls = ["row", "card"];
      if (font.type === "family") cls.push("card--family", "row--family-head");
      if (isDisabled) cls.push("row--hidden");
      if (isSelected) cls.push("row--selected");

      const badges = [];
      if (font.variable) badges.push(`<span class="card__badge card__badge--variable">V</span>`);
      if (font.type === "family") {
        badges.push(
          `<button class="family__expand card__badge card__badge--family" type="button"><span class="family__expand-label">${font.styleCount}</span>${iconHtml("chevron-down", "family__expand-chevron")}</button>`,
        );
      }

      const sampleStr = sampleStringFor(font, previewText);
      return `
        <div class="${cls.join(" ")}" data-id="${font.id}">
          <span class="row__gutter"></span>
          ${badges.length ? `<div class="card__badges">${badges.join("")}</div>` : ""}
          <div class="card__preview">
            <div class="promo-card-sample" style="font-family:${cssFont(font.cssFamily)};">${sampleStr}</div>
          </div>
          <div class="card__foot">
            <div class="card__meta">
              <div class="card__title">
                <span class="card__name">${font.family}</span>
              </div>
              <div class="card__sub">${font.language} · ${font.size}</div>
            </div>
            <div class="card__switch">${switchControlHtml(font, !isDisabled, font.id)}</div>
          </div>
        </div>
      `;
    });

    const rowsHtml = [];
    for (let i = 0; i < cards.length; i += cols) {
      const slice = cards.slice(i, i + cols);
      const first = i === 0 ? " grid-row--first" : "";
      rowsHtml.push(`<div class="grid-row${first}" style="--grid-cols:${cols};">${slice.join("")}</div>`);
    }
    return rowsHtml.join("");
  }

  let rowIdx = 0;
  const html = [];
  for (const font of visibleFonts) {
    const alt = rowIdx % 2 === 1;
    rowIdx += 1;
    const isDisabled = disabledIds.has(font.id);
    const isSelected = selectedIds ? selectedIds.has(font.id) : font.id === selectedId;
    const isExpanded = font.type === "family" && expandedFamilyId === font.id;

    if (font.type === "family") {
      const cls = ["row", "row--family-head", viewMode === "preview" ? "row--preview" : "row--compact"];
      if (alt) cls.push("row--alt");
      if (isExpanded) cls.push("row--expanded");
      if (isDisabled) cls.push("row--hidden");
      if (isSelected) cls.push("row--selected");

      const chip = `<button class="family__expand" data-expand-id="${font.id}" type="button" aria-expanded="${isExpanded}"><span class="family__expand-label">${font.styleCount} 个样式</span>${iconHtml("chevron-down", "family__expand-chevron")}</button>`;

      if (viewMode === "preview") {
        const sampleStr = sampleStringFor(font, previewText);
        const rowH = isExpanded ? 38 : 76;
        html.push(`
          <div class="${cls.join(" ")}" data-id="${font.id}" style="height:${rowH}px;">
            <span class="row__gutter"></span>
            <div class="cell cell--name"><span class="name">${font.family}</span>${chip}</div>
            <div class="row__preview-slot">
              ${
                isExpanded
                  ? ""
                  : `<div class="row__preview"><div class="promo-preview-text" style="font-family:${cssFont(font.cssFamily)};">${sampleStr}</div></div>`
              }
            </div>
            <div class="cell cell--switch row__switch">${switchControlHtml(font, !isDisabled, font.id)}</div>
          </div>
        `);
      } else {
        html.push(`
          <div class="${cls.join(" ")}" data-id="${font.id}" style="height:38px;">
            <span class="row__gutter"></span>
            <div class="cell cell--name"><span class="name">${font.family}</span>${chip}</div>
            <div class="cell cell--lang">${isExpanded ? "" : font.language}</div>
            <div class="cell cell--size">${isExpanded ? "" : font.size}</div>
            <div class="cell cell--switch">${switchControlHtml(font, !isDisabled, font.id)}</div>
          </div>
        `);
      }

      if (isExpanded && font.styles) {
        font.styles.forEach((st, idx) => {
          const childAlt = rowIdx % 2 === 1;
          rowIdx += 1;
          const cCls = [
            "row",
            viewMode === "preview" ? "row--preview" : "row--compact",
            "row--family",
            "row--family-child",
          ];
          if (childAlt) cCls.push("row--alt");
          if (idx === 0) cCls.push("row--family-start");
          if (idx === font.styles.length - 1) cCls.push("row--family-end");
          if (isDisabled) cCls.push("row--hidden");

          if (viewMode === "preview") {
            const sampleStr = sampleStringFor(font, previewText);
            html.push(`
              <div class="${cCls.join(" ")}" data-id="${st.id}" style="height:76px;">
                <span class="row__gutter"></span>
                <div class="row__meta">
                  <div class="row__title">
                    <span class="row__family">${font.family}</span>
                    <span class="row__style">${st.style}</span>
                  </div>
                </div>
                <div class="row__preview">
                  <div class="promo-preview-text" style="font-family:${cssFont(st.cssFamily)};font-weight:${st.weight};">${sampleStr}</div>
                </div>
                <div class="cell cell--switch row__switch">${switchControlHtml(font, !isDisabled, st.id)}</div>
              </div>
            `);
          } else {
            html.push(`
              <div class="${cCls.join(" ")}" data-id="${st.id}" style="height:38px;">
                <span class="row__gutter"></span>
                <div class="cell cell--name">
                  <span class="name">${font.family}</span>
                  <span class="name__style">${st.style}</span>
                </div>
                <div class="cell cell--lang">${font.language}</div>
                <div class="cell cell--size">${st.size}</div>
                <div class="cell cell--switch">${switchControlHtml(font, !isDisabled, st.id)}</div>
              </div>
            `);
          }
        });
      }
      continue;
    }

    const cls = ["row", viewMode === "preview" ? "row--preview" : "row--compact"];
    if (alt) cls.push("row--alt");
    if (isDisabled) cls.push("row--hidden");
    if (isSelected) cls.push("row--selected");

    if (viewMode === "preview") {
      const sampleStr = sampleStringFor(font, previewText);
      html.push(`
        <div class="${cls.join(" ")}" data-id="${font.id}" style="height:76px;">
          <span class="row__gutter"></span>
          <div class="row__meta">
            <div class="row__title">
              <span class="row__family">${font.family}</span>
              ${font.style ? `<span class="row__style">${font.style}</span>` : ""}
            </div>
          </div>
          <div class="row__preview">
            <div class="promo-preview-text" style="font-family:${cssFont(font.cssFamily)};">${sampleStr}</div>
          </div>
          <div class="cell cell--switch row__switch">${switchControlHtml(font, !isDisabled, font.id)}</div>
        </div>
      `);
    } else {
      html.push(`
        <div class="${cls.join(" ")}" data-id="${font.id}" style="height:38px;">
          <span class="row__gutter"></span>
          <div class="cell cell--name">
            <span class="name">${font.family}</span>
            ${font.style ? `<span class="name__style">${font.style}</span>` : ""}
          </div>
          <div class="cell cell--lang">${font.language}</div>
          <div class="cell cell--size">${font.size}</div>
          <div class="cell cell--switch">${switchControlHtml(font, !isDisabled, font.id)}</div>
        </div>
      `);
    }
  }
  return html.join("");
}

const DETAIL_PRESETS = {
  "source-han-sans": {
    family: "思源黑体",
    sub: "7 个样式 · Regular",
    variable: false,
    sampleHtml: "见字如面<br/>The quick brown",
    sampleFont: "'思源黑体','Noto Sans SC','MiSans',sans-serif",
    fullName: "Source Han Sans SC Regular",
    format: "OpenType 轮廓 (.OTF)",
    outline: "CFF 轮廓",
    language: "简体中文、繁體中文、日本語、拉丁文",
    features: "OpenType 排版、直排替代、字距调整",
    version: "Version 2.004",
    signature: "未签名",
    installedAt: "2026-02-18 14:20:05",
    fileName: "SourceHanSansSC-Regular.otf",
    path: "C:\\Windows\\Fonts\\SourceHanSansSC-Regular.otf",
    size: "9.1 MB",
  },
  "smiley-sans": {
    family: "得意黑",
    sub: "Oblique",
    variable: false,
    sampleHtml: "见字如面<br/>The quick brown",
    sampleFont: "'得意黑','MiSans',sans-serif",
    fullName: "Smiley Sans Oblique",
    format: "OpenType 轮廓 (.OTF)",
    outline: "CFF 轮廓",
    language: "简体中文、拉丁文",
    features: "OpenType 排版、数字样式、连字",
    version: "Version 2.0.1",
    signature: "未签名",
    installedAt: "2026-03-02 21:15:30",
    fileName: "SmileySans-Oblique.otf",
    path: "C:\\Windows\\Fonts\\SmileySans-Oblique.otf",
    size: "1.9 MB",
  },
  "source-han-serif": {
    family: "思源宋体",
    sub: "6 个样式 · Regular",
    variable: false,
    sampleHtml: "见字如面<br/>The quick brown",
    sampleFont: "'思源宋体','Noto Serif SC','SimSun',serif",
    fullName: "Source Han Serif SC Regular",
    format: "OpenType 轮廓 (.OTF)",
    outline: "CFF 轮廓",
    language: "简体中文、繁體中文、日本語、拉丁文",
    features: "OpenType 排版、直排替代、标点挤压",
    version: "Version 2.001",
    signature: "未签名",
    installedAt: "2026-02-18 14:22:41",
    fileName: "SourceHanSerifSC-Regular.otf",
    path: "C:\\Windows\\Fonts\\SourceHanSerifSC-Regular.otf",
    size: "23.4 MB",
  },
  bahnschrift: {
    family: "Bahnschrift",
    sub: "可变字体",
    variable: true,
    sampleHtml: "The quick brown<br/>fox 1234567890",
    sampleFont: "'Bahnschrift','Segoe UI',sans-serif",
    fullName: "Bahnschrift Variable",
    format: "TrueType 轮廓 (.TTF)",
    outline: "TrueType 轮廓",
    language: "拉丁文、希腊文、西里尔文",
    features: "OpenType 排版、字距调整、数字样式、Hinting、可变字体",
    version: "Version 2.07",
    signature: "已数字签名",
    installedAt: "2026-03-14 09:42:18",
    fileName: "bahnschrift.ttf",
    path: "C:\\Windows\\Fonts\\bahnschrift.ttf",
    size: "1.7 MB",
  },
};

export function buildDetailPanelMarkup(fontId = "bahnschrift") {
  const d = DETAIL_PRESETS[fontId] || DETAIL_PRESETS.bahnschrift;
  const varStyle = d.variable ? "font-variation-settings:'wght' 400,'wdth' 100;" : "";
  return `
    <div class="detail__head">
      <div class="detail__title-row">
        <h2 class="detail__title">${d.family}</h2>
        ${d.variable ? '<span class="tag detail__tag">可变</span>' : ""}
      </div>
      <div class="detail__sub"><span>${d.sub}</span></div>
    </div>

    <div class="detail__sample" data-ref="detail-sample">
      <div class="promo-detail-sample-text" data-ref="detail-sample-text" style="font-family:${d.sampleFont};${varStyle}">${d.sampleHtml}</div>
      <button class="btn btn--icon detail__sample-config" data-ref="axes-btn" type="button" aria-expanded="false" style="${d.variable ? "" : "display:none;"}">
        ${iconHtml("configuration", "btn__icon")}
      </button>
    </div>

    <div class="detail__actions">
      <button class="btn btn--solid" type="button">${iconHtml("open-external", "btn__icon")}<span>打开</span></button>
    </div>

    <div class="detail__scroll" data-ref="detail-scroll">
      <div class="section">
        <div class="section__title">字体信息</div>
        <div class="kv">
          <div class="kv__row"><div class="kv__k">完整名称</div><div class="kv__v">${d.fullName}</div></div>
          <div class="kv__row"><div class="kv__k">格式</div><div class="kv__v">${d.format}</div></div>
          <div class="kv__row"><div class="kv__k">类型</div><div class="kv__v">${d.outline}</div></div>
          <div class="kv__row"><div class="kv__k">语言</div><div class="kv__v">${d.language}</div></div>
          <div class="kv__row"><div class="kv__k">特性</div><div class="kv__v">${d.features}</div></div>
          <div class="kv__row"><div class="kv__k">版本</div><div class="kv__v">${d.version}</div></div>
          <div class="kv__row"><div class="kv__k">签名</div><div class="kv__v">${d.signature}</div></div>
          <div class="kv__row"><div class="kv__k">安装时间</div><div class="kv__v">${d.installedAt}</div></div>
        </div>
      </div>

      <button class="detail__toggle" type="button" aria-expanded="true">
        <span>收起</span>
        ${iconHtml("chevron-down", "detail__chev")}
      </button>

      <div class="detail__more is-open">
        <div class="detail__more-inner">
          <div class="section">
            <div class="section__title">文件</div>
            <div class="kv">
              <div class="kv__row"><div class="kv__k">文件名</div><div class="kv__v kv__v--mono">${d.fileName}</div></div>
              <div class="kv__row"><div class="kv__k">位置</div><div class="kv__v kv__v--mono">${d.path}</div></div>
              <div class="kv__row"><div class="kv__k">大小</div><div class="kv__v">${d.size}</div></div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <div class="axes-popover" data-ref="axes-popover" style="display:none;width:268px;right:16px;top:290px;">
      <div class="axes-popover__head">
        <span class="axes-popover__title">可变字体设置</span>
        <button class="btn btn--icon axes-popover__reset" type="button">${iconHtml("reset", "btn__icon")}</button>
      </div>
      <div class="detail__weight">
        <div class="detail__weight-head">
          <span class="detail__weight-label">字重</span>
          <span class="detail__weight-value" data-ref="wght-val">400</span>
        </div>
        <div class="detail__slider" data-ref="wght-slider" style="--fill:25%;">
          <div class="detail__slider-track" data-ref="wght-track">
            <div class="detail__slider-fill"></div>
            <div class="detail__slider-thumb" data-ref="wght-thumb"></div>
          </div>
        </div>
      </div>
      <div class="detail__weight">
        <div class="detail__weight-head">
          <span class="detail__weight-label">字宽</span>
          <span class="detail__weight-value" data-ref="wdth-val">100</span>
        </div>
        <div class="detail__slider" data-ref="wdth-slider" style="--fill:100%;">
          <div class="detail__slider-track">
            <div class="detail__slider-fill"></div>
            <div class="detail__slider-thumb"></div>
          </div>
        </div>
      </div>
    </div>
  `;
}

export function buildSettingsAssocMarkup() {
  const chips = ASSOC_FORMATS.map(
    (fmt) => `
      <button class="settings-assoc__chip ${fmt.initiallyLinked ? "is-associated" : ""}" data-ext="${fmt.ext}" type="button">
        <span class="settings-assoc__badge">
          ${iconHtml("checkbox-check", "settings-assoc__icon-check")}
          ${iconHtml("checkbox-cross", "settings-assoc__icon-cross")}
        </span>
        <span class="settings-assoc__ext">${fmt.ext}</span>
        <span class="settings-assoc__desc">${fmt.desc}</span>
      </button>
    `,
  ).join("");

  return `
    ${buildMainWindowMarkup("s4-bg", { countAll: 186, countFav: 0, countHidden: 2, detailOpen: false })}
    <div class="modal modal--in">
      <div class="modal__panel modal__panel--settings">
        <aside class="settings-sidebar">
          <div class="settings-sidebar__head"><span class="modal__title">设置</span></div>
          <nav class="settings-nav">
            <button class="sidebar__item settings-nav__item" type="button">${iconHtml("workspace")}<span class="sidebar__name">界面</span></button>
            <button class="sidebar__item settings-nav__item" type="button">${iconHtml("mouse-click")}<span class="sidebar__name">交互</span></button>
            <button class="sidebar__item settings-nav__item is-active" type="button">${iconHtml("document-success")}<span class="sidebar__name">文件关联</span></button>
            <button class="sidebar__item settings-nav__item" type="button">${iconHtml("configuration")}<span class="sidebar__name">其他</span></button>
          </nav>
          <div class="settings-sidebar__bottom">
            <button class="sidebar__item settings-nav__item" type="button">${iconHtml("about")}<span class="sidebar__name">关于 FontFox</span></button>
          </div>
        </aside>

        <div class="settings-main">
          <div class="modal__head"><h2 class="modal__title">文件关联</h2></div>
          <div class="modal__body">
            <div class="settings-list">
              <section class="settings-group">
                <div class="settings-group__card">
                  <div class="settings-row settings-row--stacked">
                    <div class="settings-row__label">将 FontFox 字体查看器设为默认打开方式</div>
                    <p class="settings-row__desc">已关联格式的字体文件将使用 FontFox 字体查看器打开。<br/>在下方选择要关联的字体格式：</p>
                    <div class="settings-assoc__grid" data-ref="assoc-grid">${chips}</div>
                    <div class="settings-row__actions">
                      <button class="btn btn--primary btn--sm" data-ref="assoc-all-btn" type="button">全部关联</button>
                      <button class="btn btn--soft btn--sm" type="button">取消全部</button>
                    </div>
                  </div>
                </div>
              </section>
              <section class="settings-group">
                <div class="settings-group__card">
                  <div class="settings-row">
                    <div class="settings-row__info">
                      <div class="settings-row__label">禁用字体文件图标缩略图</div>
                      <p class="settings-row__desc">禁用 Windows 的字体文件图标缩略图。</p>
                    </div>
                    <button class="switch" type="button" role="switch" aria-checked="false"><span class="switch__knob"></span></button>
                  </div>
                </div>
              </section>
            </div>
          </div>
          <div class="modal__footer">
            <button class="btn btn--soft" type="button">关闭</button>
          </div>
        </div>
      </div>
    </div>
  `;
}

export function buildExplorerMarkup() {
  const tiles = VIEWER_DIR_FILES.map(
    (f, idx) => `
      <div class="win-icon-tile" data-exp-idx="${idx}">
        <div class="win-icon-tile__glyph" data-exp-glyph="${idx}">
          <img class="win-icon-tile__img" src="${f.iconSrc}" alt="${f.ext}" />
        </div>
        <div class="win-icon-tile__name">${f.shortName || f.fileName}</div>
      </div>
    `,
  ).join("");

  return `
    <div class="win-explorer">
      <div class="win-explorer__bar">
        <div class="win-explorer__crumb">
          ${iconHtml("folder-open-filled")}
          <span>工作区</span>
          <span class="win-explorer__sep">›</span>
          <span>设计素材</span>
          <span class="win-explorer__sep">›</span>
          <span style="color:#f7f8f8;font-weight:600;">项目字体</span>
        </div>
        ${windowButtonsHtml(true)}
      </div>
      <div class="win-explorer__subbar">
        <span class="win-explorer__view-pill">${iconHtml("tiles")}<span>大图标</span></span>
        <span class="win-explorer__count">6 个项目</span>
      </div>
      <div class="win-explorer__grid">${tiles}</div>
    </div>
  `;
}

export function buildViewerMarkup() {
  const dirItems = VIEWER_DIR_FILES.map(
    (item, idx) => `
      <button class="viewer-dir-item ${idx === 3 ? "is-selected" : ""}" data-viewer-idx="${idx}" type="button">
        <span class="viewer-dir-item__name">${item.fileName}</span>
        <span class="viewer-dir-item__ext">${item.ext}</span>
      </button>
    `,
  ).join("");

  return `
    <div class="viewer-app">
      <header class="titlebar viewer-titlebar">
        <span class="viewer-titlebar__title" data-ref="viewer-title">Outfit - FontFox 字体查看器</span>
        <div class="titlebar__spacer"></div>
        <div class="window-actions">
          <button class="icon-btn viewer-titlebar__menu" type="button">${iconHtml("app-menu")}</button>
          <span class="window-actions__sep"></span>
          <button class="icon-btn icon-btn--window" type="button">${iconHtml("minus")}</button>
          <button class="icon-btn icon-btn--window" type="button">${iconHtml("maximize", "icon-max")}</button>
          <button class="icon-btn icon-btn--window icon-btn--close" type="button">${iconHtml("close")}</button>
        </div>
      </header>

      <div class="viewer-body">
        <div class="viewer-main">
          <div class="toolbar viewer-toolbar">
            <button class="btn btn--solid viewer-toolbar__install" data-ref="viewer-install" type="button" disabled>
              ${iconHtml("import", "btn__icon")}
              <span data-ref="viewer-install-label">不可安装</span>
            </button>
            <div class="viewer-preview-field" data-ref="viewer-preview-field">
              <span class="viewer-preview-field__icon">${iconHtml("control-textbox")}</span>
              <div class="input viewer-preview-field__input promo-viewer-fakeinput" data-ref="viewer-preview-input">
                <span class="promo-preview-fakeinput__placeholder" data-ref="viewer-preview-placeholder">输入预览文字</span>
                <span class="promo-preview-fakeinput__val" data-ref="viewer-preview-val"></span>
                <span class="promo-preview-caret" data-ref="viewer-preview-caret" style="opacity:0;"></span>
              </div>
              <button class="field__clear" data-ref="viewer-preview-clear" type="button" hidden>${iconHtml("close")}</button>
            </div>
            <button class="icon-btn" data-ref="viewer-axes-btn" type="button" aria-expanded="false">${iconHtml("configuration")}</button>
            <div class="toolbar__spacer"></div>
            <button class="icon-btn" data-ref="viewer-prev" type="button">${iconHtml("chevron-left")}</button>
            <button class="icon-btn" data-ref="viewer-next" type="button">${iconHtml("chevron-right")}</button>
          </div>
          <main class="viewer-canvas" data-ref="viewer-canvas">
            <div class="viewer-canvas-page" data-ref="viewer-page-0" style="display:none;">${renderViewerCanvasHtml(0)}</div>
            <div class="viewer-canvas-page" data-ref="viewer-page-1" style="display:none;">${renderViewerCanvasHtml(1)}</div>
            <div class="viewer-canvas-page" data-ref="viewer-page-2" style="display:none;">${renderViewerCanvasHtml(2)}</div>
            <div class="viewer-canvas-page" data-ref="viewer-page-3">${renderViewerCanvasHtml(3)}</div>
            <div class="viewer-canvas-page" data-ref="viewer-page-4" style="display:none;">${renderViewerCanvasHtml(4)}</div>
            <div class="viewer-canvas-page" data-ref="viewer-page-5" style="display:none;">${renderViewerCanvasHtml(5)}</div>
          </main>

          <div class="axes-popover promo-viewer-axes" data-ref="viewer-axes-popover" style="display:none;">
            <div class="axes-popover__head">
              <span class="axes-popover__title">可变字体设置</span>
              <button class="btn btn--icon axes-popover__reset" type="button">${iconHtml("reset", "btn__icon")}</button>
            </div>
            <div class="detail__weight">
              <div class="detail__weight-head">
                <span class="detail__weight-label">字重</span>
                <span class="detail__weight-value" data-ref="viewer-wght-val">400</span>
              </div>
              <div class="detail__slider" data-ref="viewer-wght-slider" style="--fill:37.5%;">
                <div class="detail__slider-track">
                  <div class="detail__slider-fill"></div>
                  <div class="detail__slider-thumb" data-ref="viewer-wght-thumb"></div>
                </div>
              </div>
            </div>
          </div>
        </div>

        <aside class="pane viewer-sidebar">
          <div class="viewer-sidebar__head">
            <div class="viewer-tabs" role="tablist">
              <button class="viewer-tab is-active" type="button" role="tab" aria-selected="true">当前文件夹</button>
              <button class="viewer-tab" type="button" role="tab" aria-selected="false">字体详情</button>
            </div>
            <button class="icon-btn viewer-sidebar__close" type="button">${iconHtml("navigation-right-hide")}</button>
          </div>
          <div class="viewer-sidebar__content">
            <div class="viewer-dir-head">
              <button class="icon-btn viewer-dir-head__btn" type="button">${iconHtml("folder-open-filled")}</button>
              <span class="viewer-dir-head__name">项目字体</span>
              <span class="viewer-dir-head__count" data-ref="viewer-dir-count">4/6 个字体</span>
            </div>
            <div class="viewer-dir-list" data-ref="viewer-dir-list">${dirItems}</div>
          </div>
        </aside>
      </div>
    </div>
  `;
}

export function renderViewerCanvasHtml(fileIdx) {
  const f = VIEWER_DIR_FILES[fileIdx];
  const sizes = [12, 18, 24, 36, 48, 60];
  const pxScale = 96 / 72;

  const waterfallRows = sizes
    .map((pt) => {
      const px = Math.round(pt * pxScale);
      const pixelCls = f.pixel ? " viewer-waterfall__text--pixel" : "";
      return `
        <div class="viewer-waterfall__row">
          <span class="viewer-waterfall__size">${pt}</span>
          <div class="viewer-waterfall__sample">
            <span class="viewer-waterfall__text${pixelCls}" style="font-family:${cssFont(f.cssFamily)};font-size:${px}px;">${f.waterfallText}</span>
          </div>
        </div>
      `;
    })
    .join("");

  return `
    <section class="viewer-meta">
      <div class="viewer-meta__row viewer-meta__row--title">
        <span class="viewer-meta__label">字体名称：</span>
        <span class="viewer-meta__val">${f.displayName}</span>
        ${f.variable ? `<span class="tag viewer-meta__tag">可变</span>` : ""}
      </div>
      <div class="viewer-meta__row">
        <span class="viewer-meta__label">版本：</span>
        <span class="viewer-meta__val">${f.version}</span>
      </div>
      <div class="viewer-meta__row">
        <span class="viewer-meta__label">格式：</span>
        <span class="viewer-meta__val">${f.format}</span>
      </div>
    </section>

    <section class="viewer-specimen">
      <div class="viewer-specimen__line"><div class="viewer-specimen__text${f.pixel ? " viewer-waterfall__text--pixel" : ""}" style="font-family:${cssFont(f.cssFamily)};">${f.specimen1}</div></div>
      <div class="viewer-specimen__line"><div class="viewer-specimen__text${f.pixel ? " viewer-waterfall__text--pixel" : ""}" style="font-family:${cssFont(f.cssFamily)};">${f.specimen2}</div></div>
    </section>

    <section class="viewer-waterfall">${waterfallRows}</section>
  `;
}

export function buildInstallerMarkup() {
  const rows = INSTALLER_CANDIDATES.map(
    (c, idx) => `
      <button class="modal__item install-item" data-cand-idx="${idx}" type="button" role="checkbox" aria-checked="true">
        <span class="checkbox is-checked">${iconHtml("checkbox-check", "checkbox__icon")}</span>
        <span class="modal__item-name">${c.family}</span>
        <span class="modal__item-style">${c.style}</span>
      </button>
    `,
  ).join("");

  return `
    <div class="installer-app">
      <header class="installer-titlebar">
        <span class="installer-titlebar__title">安装字体</span>
        <div class="titlebar__spacer"></div>
        ${windowButtonsHtml(false)}
      </header>
      <main class="installer-stage">
        <div class="installer-view">
          <div class="installer-view__body installer-view__body--list">
            <div class="install-select-bar">
              <span class="install-select-bar__lead">找到 5 个字体（已选 5 个）</span>
              <button class="install-check-inline" type="button" role="checkbox" aria-checked="true">
                <span class="checkbox is-checked">${iconHtml("checkbox-check", "checkbox__icon")}</span>
                <span>全选</span>
              </button>
            </div>
            <div class="modal__list install-list install-list--page">${rows}</div>
          </div>
          <div class="installer-view__footer">
            <button class="link update__link install__advanced" type="button">高级</button>
            <button class="btn btn--soft" type="button">取消</button>
            <button class="btn btn--primary" data-ref="installer-install-btn" type="button">安装</button>
          </div>
        </div>
      </main>

      <!-- Progress Modal -->
      <div class="modal modal--installer" data-ref="inst-progress-modal" style="display:none;">
        <div class="modal__panel">
          <div class="modal__head"><h2 class="modal__title">正在安装字体</h2></div>
          <div class="modal__body">
            <div class="install-progress">
              <div class="install-progress__status">正在安装字体…</div>
              <div class="install-progress__track"><div class="install-progress__fill" data-ref="inst-progress-fill" style="width:0%;"></div></div>
              <div class="install-progress__meta">
                <span class="install-progress__current" data-ref="inst-progress-current">思源黑体 Medium</span>
                <span class="install-progress__count" data-ref="inst-progress-count">0 / 5</span>
              </div>
            </div>
          </div>
          <div class="modal__footer">
            <button class="btn btn--soft" type="button">取消</button>
          </div>
        </div>
      </div>

      <!-- Done Modal -->
      <div class="modal modal--installer" data-ref="inst-done-modal" style="display:none;">
        <div class="modal__panel">
          <div class="modal__head"><h2 class="modal__title">安装完成</h2></div>
          <div class="modal__body">
            <p class="modal__lead">5 个字体已安装。</p>
          </div>
          <div class="modal__footer">
            <button class="btn btn--soft" type="button">查看详情</button>
            <button class="btn btn--primary" type="button">完成</button>
          </div>
        </div>
      </div>
    </div>
  `;
}
