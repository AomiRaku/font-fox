// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

/**
 * 独立字体安装模块界面：拖放区 + 来源选择 → 读取扫描 → 确认清单（含高级选项）→ 进度与冲突/异常/取消交互 → 完成与详情。
 */

import { api, errorText } from "./api";
import { icon, type IconName } from "./icons";
import { t } from "./i18n";
import { el, formatBytes } from "./rows";
import {
  attachOverlayScrollbar,
  detachOverlayScrollbar,
  refreshOverlayScrollbar,
} from "./scrollbar";
import type { InstallCandidate } from "./types";

export interface InstallModalShell {
  overlay: HTMLElement;
  panel: HTMLElement;
  body: HTMLElement;
  head: HTMLElement;
  footer: HTMLElement;
  close: HTMLButtonElement | null;
}

export type DragDropHandler = {
  onEnter: () => void;
  onLeave: () => void;
  onDrop: (paths: string[]) => void;
};

export interface InstallerAppHost {
  buildModal: (options: {
    title: string;
    wide?: boolean;
    narrow?: boolean;
    closable?: boolean;
  }) => InstallModalShell;
  presentModal: (overlay: HTMLElement, onEscape?: () => void) => void;
  dismissModal: (overlay: HTMLElement) => void;
  hasOpenModal: () => boolean;
  showAlert: (title: string, message: string, onClose?: () => void) => void;
  closeApp: () => void;
  setDragDropHandler: (handler: DragDropHandler | null) => void;
  setExternalPathsHandler: (handler: ((paths: string[]) => void) | null) => void;
  setCloseIntercept: (handler: (() => void) | null) => void;
}

type SourceMode = "files" | "folder";

interface FailedItem {
  candidate: InstallCandidate;
  reason: string;
}

interface CheckboxControl {
  box: HTMLSpanElement;
  setState: (checked: boolean, indeterminate?: boolean) => void;
}

/** 统一 Flat 复选框视觉元素（勾选态显示加粗对勾，半选态显示横杠）。 */
function createCheckboxVisual(checked: boolean): CheckboxControl {
  const box = el("span", "checkbox") as HTMLSpanElement;
  box.setAttribute("aria-hidden", "true");
  const setState = (next: boolean, indeterminate = false): void => {
    box.classList.toggle("is-checked", next && !indeterminate);
    box.classList.toggle("is-indeterminate", indeterminate);
    box.replaceChildren();
    if (indeterminate) {
      box.appendChild(icon("minus", "checkbox__icon"));
    } else if (next) {
      box.appendChild(icon("checkbox-check", "checkbox__icon"));
    }
  };
  setState(checked);
  return { box, setState };
}

function candidateLabel(candidate: InstallCandidate): string {
  const family = candidate.family || candidate.displayName || candidate.fileName;
  return candidate.style ? `${family} ${candidate.style}` : family;
}

/** 挂载独立安装程序的主界面到指定容器。 */
export function mountInstallerApp(stage: HTMLElement, host: InstallerAppHost): void {
  // 高级选项不持久化，每次安装会话默认关闭
  let asSystem = false;
  // 扫描、原生对话框或安装进行中时，不接收外部转发的新路径
  let working = false;
  // 启动时已携带待安装路径（查看器点安装 / 主程序拖入 / 拖文件到 exe）：结束或取消后直接退出
  let launchedWithPaths = false;

  const clearStage = (): void => {
    for (const listEl of stage.querySelectorAll<HTMLElement>(".modal__list")) {
      detachOverlayScrollbar(listEl);
    }
    stage.replaceChildren();
  };

  function showReadingView(): void {
    working = true;
    host.setDragDropHandler(null);
    clearStage();
    const view = el("div", "installer-view installer-view--center");
    const box = el("div", "install-loading");
    box.append(
      el("span", "spinner install-loading__spinner"),
      el("span", "install-loading__text", t("install.reading")),
    );
    view.appendChild(box);
    stage.appendChild(view);
  }

  async function processDroppedPaths(paths: string[]): Promise<void> {
    if (paths.length === 0) return;
    showReadingView();
    let candidates: InstallCandidate[] = [];
    try {
      candidates = await api.scanDroppedPaths(paths);
    } catch (err) {
      const msg = errorText(err);
      const alertMsg = msg.includes("DROP_MIXED_OR_MULTI_FOLDER") ? t("install.dropInvalid") : msg;
      working = false;
      if (launchedWithPaths) {
        clearStage();
        host.showAlert(t("dialog.errorTitle"), alertMsg, () => host.closeApp());
      } else {
        showSourceView();
        host.showAlert(t("dialog.errorTitle"), alertMsg);
      }
      return;
    }
    if (candidates.length === 0) {
      working = false;
      if (launchedWithPaths) {
        clearStage();
        host.showAlert(t("dialog.errorTitle"), t("install.emptyFound"), () => host.closeApp());
      } else {
        showSourceView();
        host.showAlert(t("dialog.errorTitle"), t("install.emptyFound"));
      }
      return;
    }
    working = false;
    showConfirmView(candidates);
  }

  function showSourceView(): void {
    working = false;
    clearStage();
    let busy = false;

    const view = el("div", "installer-view");
    const body = el("div", "installer-view__body");
    const footer = el("div", "installer-view__footer");

    // 上方虚线拖放区：与下方按钮等宽且更高，接受多个字体文件或单个文件夹
    const dropzone = el("div", "install-dropzone");
    dropzone.append(
      icon("import", "install-dropzone__icon"),
      el("div", "install-dropzone__title", t("install.dropHint")),
      el("div", "install-dropzone__sub", t("install.dropSubHint")),
    );
    body.appendChild(dropzone);

    const group = el("div", "install-options");

    const optionSpecs: Array<{
      mode: SourceMode;
      iconName: IconName;
      title: string;
      desc: string;
    }> = [
      {
        mode: "files",
        iconName: "document",
        title: t("install.pickFiles"),
        desc: t("install.pickFilesDesc"),
      },
      {
        mode: "folder",
        iconName: "folder",
        title: t("install.pickFolder"),
        desc: t("install.pickFolderDesc"),
      },
    ];

    const cancelBtn = el("button", "btn btn--soft", t("install.cancel")) as HTMLButtonElement;
    cancelBtn.type = "button";
    footer.appendChild(cancelBtn);

    const actionButtons: HTMLButtonElement[] = [];
    const setBusy = (next: boolean): void => {
      busy = next;
      working = next;
      cancelBtn.disabled = next;
      for (const btn of actionButtons) btn.disabled = next;
    };

    const runPicker = (mode: SourceMode): void => {
      if (busy) return;
      setBusy(true);
      void (async () => {
        const labels = {
          filesTitle: t("install.dialogFilesTitle"),
          folderTitle: t("install.dialogFolderTitle"),
          fontFiles: t("export.fontFiles"),
          allFiles: t("export.allFiles"),
        };
        let picked: string[] | null = null;
        try {
          if (mode === "files") {
            picked = await api.pickInstallFiles(labels);
          } else {
            const folder = await api.pickInstallFolder(labels);
            picked = folder ? [folder] : null;
          }
        } catch (err) {
          setBusy(false);
          host.showAlert(t("dialog.errorTitle"), errorText(err));
          return;
        }

        if (!picked || picked.length === 0) {
          setBusy(false);
          return;
        }

        showReadingView();
        let candidates: InstallCandidate[] = [];
        try {
          candidates = await api.scanInstallSources(picked, mode === "folder");
        } catch (err) {
          showSourceView();
          host.showAlert(t("dialog.errorTitle"), errorText(err));
          return;
        }

        if (candidates.length === 0) {
          showSourceView();
          host.showAlert(t("dialog.errorTitle"), t("install.emptyFound"));
          return;
        }

        showConfirmView(candidates);
      })();
    };

    for (const spec of optionSpecs) {
      const btn = el("button", "install-option") as HTMLButtonElement;
      btn.type = "button";
      const iconWrap = el("span", "install-option__icon");
      iconWrap.appendChild(icon(spec.iconName));
      const textWrap = el("span", "install-option__text");
      textWrap.append(
        el("span", "install-option__name", spec.title),
        el("span", "install-option__desc", spec.desc),
      );
      btn.append(iconWrap, textWrap);
      btn.addEventListener("click", () => runPicker(spec.mode));
      actionButtons.push(btn);
      group.appendChild(btn);
    }
    body.appendChild(group);

    view.append(body, footer);
    stage.appendChild(view);

    host.setDragDropHandler({
      onEnter: () => {
        if (busy || host.hasOpenModal()) return;
        dropzone.classList.add("is-dragover");
      },
      onLeave: () => {
        dropzone.classList.remove("is-dragover");
      },
      onDrop: (paths) => {
        dropzone.classList.remove("is-dragover");
        if (busy || host.hasOpenModal() || paths.length === 0) return;
        setBusy(true);
        void processDroppedPaths(paths);
      },
    });

    cancelBtn.addEventListener("click", () => {
      if (busy) return;
      host.closeApp();
    });
  }

  function openAdvancedModal(): void {
    const shell = host.buildModal({
      title: t("install.advancedTitle"),
      narrow: true,
      closable: false,
    });
    const { overlay, body, footer } = shell;

    let draft = asSystem;
    const visual = createCheckboxVisual(draft);
    const checkBtn = el("button", "install-check-box") as HTMLButtonElement;
    checkBtn.type = "button";
    checkBtn.setAttribute("role", "checkbox");
    checkBtn.setAttribute("aria-checked", String(draft));
    checkBtn.setAttribute("aria-label", t("install.asSystem"));
    checkBtn.appendChild(visual.box);
    checkBtn.addEventListener("click", () => {
      draft = !draft;
      checkBtn.setAttribute("aria-checked", String(draft));
      visual.setState(draft);
    });

    const toggleRow = el("div", "install-check-row");
    const textWrap = el("div", "install-check-row__text");
    textWrap.append(
      el("span", "install-check-row__label", t("install.asSystem")),
      el("span", "install-check-row__hint", t("install.asSystemHint")),
    );
    toggleRow.append(checkBtn, textWrap);
    body.appendChild(toggleRow);

    const cancel = el("button", "btn btn--soft", t("install.cancel")) as HTMLButtonElement;
    cancel.type = "button";
    const ok = el("button", "btn btn--primary", t("install.ok")) as HTMLButtonElement;
    ok.type = "button";
    footer.append(cancel, ok);

    const dismiss = (): void => host.dismissModal(overlay);
    cancel.addEventListener("click", dismiss);
    ok.addEventListener("click", () => {
      asSystem = draft;
      dismiss();
    });

    host.presentModal(overlay, dismiss);
    ok.focus();
  }

  function showConfirmView(candidates: InstallCandidate[]): void {
    working = false;
    host.setDragDropHandler(null);
    clearStage();

    const checked = new Set<number>(candidates.map((_, idx) => idx));

    const view = el("div", "installer-view");
    const body = el("div", "installer-view__body installer-view__body--list");
    const footer = el("div", "installer-view__footer");

    const selectBar = el("div", "install-select-bar");
    const lead = el("span", "install-select-bar__lead");
    const selectAllBtn = el("button", "install-check-inline") as HTMLButtonElement;
    selectAllBtn.type = "button";
    selectAllBtn.setAttribute("role", "checkbox");
    const allVisual = createCheckboxVisual(true);
    selectAllBtn.append(allVisual.box, el("span", "", t("install.selectAll")));
    selectBar.append(lead, selectAllBtn);
    body.appendChild(selectBar);

    const listEl = el("div", "modal__list install-list install-list--page");
    const rowControls: Array<{ row: HTMLButtonElement; visual: CheckboxControl }> = [];

    const advancedLink = el(
      "button",
      "link update__link install__advanced",
      t("install.advanced"),
    ) as HTMLButtonElement;
    advancedLink.type = "button";
    const backBtn = el(
      "button",
      "btn btn--soft",
      t(launchedWithPaths ? "install.cancel" : "install.prev"),
    ) as HTMLButtonElement;
    backBtn.type = "button";
    const installBtn = el("button", "btn btn--primary", t("install.install")) as HTMLButtonElement;
    installBtn.type = "button";
    footer.append(advancedLink, backBtn, installBtn);

    const syncSummary = (): void => {
      const count = checked.size;
      const total = candidates.length;
      lead.textContent = t("install.foundLead", { total, selected: count });
      const all = count === total && total > 0;
      const mixed = count > 0 && count < total;
      allVisual.setState(all, mixed);
      selectAllBtn.setAttribute("aria-checked", mixed ? "mixed" : String(all));
      installBtn.disabled = count === 0;
    };

    candidates.forEach((candidate, idx) => {
      const row = el("button", "modal__item install-item") as HTMLButtonElement;
      row.type = "button";
      row.setAttribute("role", "checkbox");
      row.setAttribute("aria-checked", "true");
      row.title = candidate.fileName;
      const visual = createCheckboxVisual(true);
      row.appendChild(visual.box);
      row.appendChild(
        el("span", "modal__item-name", candidate.family || candidate.displayName || candidate.fileName),
      );
      if (candidate.style) {
        row.appendChild(el("span", "modal__item-style", candidate.style));
      }
      row.addEventListener("click", () => {
        if (checked.has(idx)) {
          checked.delete(idx);
          row.setAttribute("aria-checked", "false");
          visual.setState(false);
        } else {
          checked.add(idx);
          row.setAttribute("aria-checked", "true");
          visual.setState(true);
        }
        syncSummary();
      });
      rowControls.push({ row, visual });
      listEl.appendChild(row);
    });

    selectAllBtn.addEventListener("click", () => {
      const selectAll = checked.size < candidates.length;
      checked.clear();
      rowControls.forEach(({ row, visual }, idx) => {
        if (selectAll) checked.add(idx);
        row.setAttribute("aria-checked", String(selectAll));
        visual.setState(selectAll);
      });
      syncSummary();
    });

    body.appendChild(listEl);
    view.append(body, footer);
    stage.appendChild(view);

    attachOverlayScrollbar(listEl)?.setInset(2).setPinned(true);
    window.requestAnimationFrame(() => refreshOverlayScrollbar(listEl));

    let installing = false;
    advancedLink.addEventListener("click", () => {
      if (!installing) openAdvancedModal();
    });
    backBtn.addEventListener("click", () => {
      if (installing) return;
      if (launchedWithPaths) {
        host.closeApp();
        return;
      }
      showSourceView();
    });
    installBtn.addEventListener("click", () => {
      if (installing) return;
      const selectedList = candidates.filter((_, idx) => checked.has(idx));
      if (selectedList.length === 0) return;
      installing = true;
      installBtn.disabled = true;
      backBtn.disabled = true;
      void runInstall(selectedList).then((started) => {
        if (!started) {
          installing = false;
          backBtn.disabled = false;
          syncSummary();
        }
      });
    });

    syncSummary();
    installBtn.focus();
  }

  function askDuplicate(
    candidate: InstallCandidate,
    existing: { existingName: string; existingVersion: string; existingSize: number },
    onRegisterDismiss?: (dismiss: () => void) => void,
  ): Promise<{ overwrite: boolean; applyAll: boolean; cancelled?: boolean }> {
    return new Promise((resolve) => {
      const shell = host.buildModal({ title: t("install.duplicateTitle"), closable: false });
      const { overlay, body, footer } = shell;

      const name = candidateLabel(candidate);
      body.appendChild(el("p", "modal__lead", t("install.duplicateLead", { name })));

      const compare = el("div", "install-compare");
      const buildCard = (heading: string, version: string, size: number): HTMLElement => {
        const card = el("div", "install-compare__card");
        card.appendChild(el("div", "install-compare__title", heading));
        const rows = el("div", "install-compare__rows");
        const addRow = (k: string, v: string, mono = false): void => {
          const line = el("div", "install-compare__row");
          line.append(
            el("span", "install-compare__k", k),
            el("span", mono ? "install-compare__v install-compare__v--mono" : "install-compare__v", v),
          );
          rows.appendChild(line);
        };
        addRow(t("install.versionLabel"), version || t("install.unknownVersion"));
        addRow(t("install.sizeLabel"), formatBytes(size), true);
        card.appendChild(rows);
        return card;
      };

      compare.append(
        buildCard(t("install.incoming"), candidate.version, candidate.size),
        buildCard(t("install.existing"), existing.existingVersion, existing.existingSize),
      );
      body.appendChild(compare);

      let applyAll = false;
      const checkBtn = el("button", "install-check-inline install-footer-check") as HTMLButtonElement;
      checkBtn.type = "button";
      checkBtn.setAttribute("role", "checkbox");
      checkBtn.setAttribute("aria-checked", "false");
      const visual = createCheckboxVisual(false);
      checkBtn.append(visual.box, el("span", "", t("install.applyAll")));
      checkBtn.addEventListener("click", () => {
        applyAll = !applyAll;
        checkBtn.setAttribute("aria-checked", String(applyAll));
        visual.setState(applyAll);
      });

      const noBtn = el("button", "btn btn--soft", t("install.no")) as HTMLButtonElement;
      noBtn.type = "button";
      const yesBtn = el("button", "btn btn--primary", t("install.yes")) as HTMLButtonElement;
      yesBtn.type = "button";
      footer.append(checkBtn, noBtn, yesBtn);

      let settled = false;
      const finish = (overwrite: boolean, cancelled = false): void => {
        if (settled) return;
        settled = true;
        host.dismissModal(overlay);
        resolve({ overwrite, applyAll: cancelled ? false : applyAll, cancelled });
      };

      onRegisterDismiss?.(() => finish(false, true));
      noBtn.addEventListener("click", () => finish(false));
      yesBtn.addEventListener("click", () => finish(true));
      host.presentModal(overlay, () => finish(false));
      yesBtn.focus();
    });
  }

  function askError(
    candidate: InstallCandidate,
    message: string,
    onRegisterDismiss?: (dismiss: () => void) => void,
  ): Promise<{ retry: boolean; applyAll: boolean; cancelled?: boolean }> {
    return new Promise((resolve) => {
      const shell = host.buildModal({ title: t("install.errorTitle"), closable: false });
      const { overlay, body, footer } = shell;

      const name = candidateLabel(candidate);
      body.appendChild(el("p", "modal__lead", t("install.errorLead", { name })));
      body.appendChild(el("div", "install-error-msg", message));

      let applyAll = false;
      const checkBtn = el("button", "install-check-inline install-footer-check") as HTMLButtonElement;
      checkBtn.type = "button";
      checkBtn.setAttribute("role", "checkbox");
      checkBtn.setAttribute("aria-checked", "false");
      const visual = createCheckboxVisual(false);
      checkBtn.append(visual.box, el("span", "", t("install.applyAll")));
      checkBtn.addEventListener("click", () => {
        applyAll = !applyAll;
        checkBtn.setAttribute("aria-checked", String(applyAll));
        visual.setState(applyAll);
      });

      const skipBtn = el("button", "btn btn--soft", t("install.skip")) as HTMLButtonElement;
      skipBtn.type = "button";
      const retryBtn = el("button", "btn btn--primary", t("install.retry")) as HTMLButtonElement;
      retryBtn.type = "button";
      footer.append(checkBtn, skipBtn, retryBtn);

      let settled = false;
      const finish = (retry: boolean, cancelled = false): void => {
        if (settled) return;
        settled = true;
        host.dismissModal(overlay);
        resolve({ retry, applyAll: cancelled ? false : applyAll, cancelled });
      };

      onRegisterDismiss?.(() => finish(false, true));
      skipBtn.addEventListener("click", () => finish(false));
      retryBtn.addEventListener("click", () => finish(true));
      host.presentModal(overlay, () => finish(false));
      retryBtn.focus();
    });
  }

  function openDetailModal(installed: InstallCandidate[], failed: FailedItem[]): void {
    const shell = host.buildModal({ title: t("install.detailTitle"), closable: false });
    const { overlay, panel, body, footer } = shell;
    const hasFailed = failed.length > 0;
    if (hasFailed) {
      panel.classList.add("modal__panel--install-detail");
    }

    const columns = el(
      "div",
      hasFailed ? "install-columns" : "install-columns install-columns--single",
    );
    const buildColumn = (
      heading: string,
      items: Array<{ family: string; style: string; tooltip: string }>,
    ): HTMLElement => {
      const col = el("div", "install-column");
      col.appendChild(el("div", "install-column__head", heading));
      const list = el("div", "modal__list install-column__list");
      if (items.length === 0) {
        list.appendChild(el("div", "install-column__empty", t("install.detailEmpty")));
      } else {
        for (const item of items) {
          const row = el("div", "modal__item");
          row.title = item.tooltip;
          row.appendChild(el("span", "modal__item-name", item.family));
          if (item.style) {
            row.appendChild(el("span", "modal__item-style", item.style));
          }
          list.appendChild(row);
        }
      }
      col.appendChild(list);
      attachOverlayScrollbar(list)?.setInset(2).setPinned(true);
      window.requestAnimationFrame(() => refreshOverlayScrollbar(list));
      return col;
    };

    columns.append(
      buildColumn(
        t("install.detailInstalled", { count: installed.length }),
        installed.map((c) => ({
          family: c.family || c.displayName || c.fileName,
          style: c.style,
          tooltip: c.fileName,
        })),
      ),
    );
    if (hasFailed) {
      columns.append(
        buildColumn(
          t("install.detailFailed", { count: failed.length }),
          failed.map((f) => ({
            family: f.candidate.family || f.candidate.displayName || f.candidate.fileName,
            style: f.candidate.style,
            tooltip: f.reason ? `${f.candidate.fileName}\n${f.reason}` : f.candidate.fileName,
          })),
        ),
      );
    }
    body.appendChild(columns);

    const closeBtn = el("button", "btn btn--soft", t("install.close")) as HTMLButtonElement;
    closeBtn.type = "button";
    const dismiss = (): void => host.dismissModal(overlay);
    closeBtn.addEventListener("click", dismiss);
    footer.appendChild(closeBtn);

    host.presentModal(overlay, dismiss);
    closeBtn.focus();
  }

  function openDoneModal(installed: InstallCandidate[], failed: FailedItem[]): void {
    const shell = host.buildModal({ title: t("install.doneTitle"), closable: false });
    const { overlay, body, footer } = shell;

    const summary =
      failed.length > 0
        ? t("install.doneSummary", { installed: installed.length, failed: failed.length })
        : t("install.doneSummaryAllInstalled", { installed: installed.length });
    body.appendChild(el("p", "modal__lead", summary));

    const detailBtn = el("button", "btn btn--soft", t("install.viewDetails")) as HTMLButtonElement;
    detailBtn.type = "button";
    const doneBtn = el("button", "btn btn--primary", t("install.done")) as HTMLButtonElement;
    doneBtn.type = "button";
    footer.append(detailBtn, doneBtn);

    let closed = false;
    const finish = (): void => {
      if (closed) return;
      closed = true;
      host.dismissModal(overlay);
      const notify =
        installed.length > 0
          ? api.notifyInstallDone().catch(() => undefined)
          : Promise.resolve();
      if (launchedWithPaths) {
        void notify.finally(() => host.closeApp());
      }
    };

    detailBtn.addEventListener("click", () => openDetailModal(installed, failed));
    doneBtn.addEventListener("click", finish);

    host.presentModal(overlay, finish);
    doneBtn.focus();
  }

  function askCancelInstall(
    onRegisterDismiss?: (dismiss: () => void) => void,
  ): Promise<boolean> {
    return new Promise((resolve) => {
      const shell = host.buildModal({ title: t("install.cancelTitle"), closable: false });
      const { overlay, body, footer } = shell;
      body.appendChild(el("p", "modal__lead", t("install.cancelBody")));

      const keepBtn = el(
        "button",
        "btn btn--soft",
        t("install.continueInstall"),
      ) as HTMLButtonElement;
      keepBtn.type = "button";
      const stopBtn = el(
        "button",
        "btn btn--ghost-danger",
        t("install.confirmCancel"),
      ) as HTMLButtonElement;
      stopBtn.type = "button";
      footer.append(keepBtn, stopBtn);

      let settled = false;
      const finish = (confirmCancel: boolean): void => {
        if (settled) return;
        settled = true;
        host.dismissModal(overlay);
        resolve(confirmCancel);
      };
      onRegisterDismiss?.(() => finish(false));
      keepBtn.addEventListener("click", () => finish(false));
      stopBtn.addEventListener("click", () => finish(true));
      host.presentModal(overlay, () => finish(false));
      keepBtn.focus();
    });
  }

  async function runInstall(selectedList: InstallCandidate[]): Promise<boolean> {
    working = true;
    const shell = host.buildModal({ title: t("install.progressTitle"), closable: false });
    const { overlay: progressOverlay, body, footer } = shell;

    const statusLine = el(
      "div",
      "install-progress__status",
      asSystem ? t("install.waitingElevation") : t("install.preparing"),
    );
    const track = el("div", "install-progress__track");
    const fill = el("div", "install-progress__fill");
    track.appendChild(fill);
    const metaRow = el("div", "install-progress__meta");
    const currentLabel = el("span", "install-progress__current");
    const countLabel = el("span", "install-progress__count", `0 / ${selectedList.length}`);
    metaRow.append(currentLabel, countLabel);

    const wrap = el("div", "install-progress");
    wrap.append(statusLine, track, metaRow);
    body.appendChild(wrap);

    const cancelBtn = el("button", "btn btn--soft", t("install.cancel")) as HTMLButtonElement;
    cancelBtn.type = "button";
    cancelBtn.disabled = true;
    footer.appendChild(cancelBtn);

    let sessionStarted = false;
    let finished = false;
    let cancelled = false;
    let cancelConfirmPromise: Promise<boolean> | null = null;
    let dismissCancelConfirm: (() => void) | null = null;
    let dismissActivePrompt: (() => void) | null = null;
    let onCancelConfirmed: (() => void) | null = null;
    const closeCancelConfirm = (): void => {
      const fn = dismissCancelConfirm;
      dismissCancelConfirm = null;
      fn?.();
    };
    const closeActivePrompt = (): void => {
      const fn = dismissActivePrompt;
      dismissActivePrompt = null;
      fn?.();
    };
    const notifyCancelConfirmed = (): void => {
      closeActivePrompt();
      const fn = onCancelConfirmed;
      onCancelConfirmed = null;
      fn?.();
    };

    const requestCancel = (): void => {
      if (!sessionStarted || finished || cancelled || cancelConfirmPromise) return;
      cancelConfirmPromise = askCancelInstall((dismissFn) => {
        dismissCancelConfirm = dismissFn;
      }).then((confirmed) => {
        dismissCancelConfirm = null;
        cancelConfirmPromise = null;
        if (confirmed) {
          cancelled = true;
          notifyCancelConfirmed();
        }
        return confirmed;
      });
    };

    const waitCancelGate = async (): Promise<boolean> => {
      if (cancelled) return true;
      if (cancelConfirmPromise) {
        await cancelConfirmPromise;
      }
      return cancelled;
    };

    cancelBtn.addEventListener("click", requestCancel);
    host.presentModal(progressOverlay, requestCancel);
    host.setCloseIntercept(requestCancel);

    try {
      await api.beginInstallSession(asSystem);
    } catch (err) {
      working = false;
      host.setCloseIntercept(null);
      host.dismissModal(progressOverlay);
      const msg = errorText(err);
      if (msg.includes("ELEVATION_CANCELLED")) {
        host.showAlert(t("install.cancelledAlertTitle"), t("install.elevationCancelled"));
      } else {
        host.showAlert(t("dialog.errorTitle"), msg);
      }
      return false;
    }

    sessionStarted = true;
    cancelBtn.disabled = false;
    statusLine.textContent = t("install.preparing");

    const total = selectedList.length;
    const installed: InstallCandidate[] = [];
    const failed: FailedItem[] = [];
    let processed = 0;

    let duplicatePolicy: "overwrite" | "skip" | null = null;
    let errorPolicy: "retry" | "skip" | null = null;

    const updateProgress = (current?: InstallCandidate): void => {
      const pct = total > 0 ? Math.min(100, Math.round((processed / total) * 100)) : 100;
      fill.style.width = `${pct}%`;
      countLabel.textContent = `${installed.length} / ${total}`;
      if (current) {
        statusLine.textContent = t("install.installing");
        currentLabel.textContent = candidateLabel(current);
      }
    };

    try {
      // 展示进度窗口后再开始首项安装，避免首个字体即弹窗时遮掩安装上下文
      await new Promise<void>((resolve) => {
        const timer = window.setTimeout(() => {
          onCancelConfirmed = null;
          resolve();
        }, 800);
        onCancelConfirmed = () => {
          window.clearTimeout(timer);
          resolve();
        };
      });

      for (let i = 0; i < selectedList.length; i += 1) {
        if (await waitCancelGate()) {
          for (let j = i; j < selectedList.length; j += 1) {
            failed.push({
              candidate: selectedList[j],
              reason: t("install.reasonCancelled"),
            });
          }
          break;
        }

        const candidate = selectedList[i];
        updateProgress(candidate);
        let overwrite = duplicatePolicy === "overwrite";
        let autoRetried = false;

        for (;;) {
          let result;
          try {
            result = await api.installFontItem(candidate, asSystem, overwrite);
          } catch (err) {
            result = { status: "error" as const, message: errorText(err) };
          }

          if (result.status === "installed") {
            installed.push(candidate);
            processed += 1;
            updateProgress();
            break;
          }

          if (await waitCancelGate()) {
            for (let j = i; j < selectedList.length; j += 1) {
              failed.push({
                candidate: selectedList[j],
                reason: t("install.reasonCancelled"),
              });
            }
            break;
          }

          if (result.status === "duplicate") {
            if (duplicatePolicy === "overwrite") {
              overwrite = true;
              continue;
            }
            if (duplicatePolicy === "skip") {
              failed.push({ candidate, reason: t("install.reasonDuplicateSkipped") });
              processed += 1;
              updateProgress();
              break;
            }
            const choice = await askDuplicate(candidate, result, (dismissFn) => {
              dismissActivePrompt = dismissFn;
            });
            dismissActivePrompt = null;
            if (choice.cancelled || (await waitCancelGate())) {
              for (let j = i; j < selectedList.length; j += 1) {
                failed.push({
                  candidate: selectedList[j],
                  reason: t("install.reasonCancelled"),
                });
              }
              break;
            }
            if (choice.applyAll) {
              duplicatePolicy = choice.overwrite ? "overwrite" : "skip";
            }
            if (choice.overwrite) {
              overwrite = true;
              continue;
            }
            failed.push({ candidate, reason: t("install.reasonDuplicateSkipped") });
            processed += 1;
            updateProgress();
            break;
          }

          if (errorPolicy === "skip") {
            failed.push({ candidate, reason: result.message });
            processed += 1;
            updateProgress();
            break;
          }
          if (errorPolicy === "retry" && !autoRetried) {
            autoRetried = true;
            await new Promise((r) => window.setTimeout(r, 250));
            continue;
          }
          if (errorPolicy === "retry" && autoRetried) {
            errorPolicy = null;
          }

          const choice = await askError(candidate, result.message, (dismissFn) => {
            dismissActivePrompt = dismissFn;
          });
          dismissActivePrompt = null;
          if (choice.cancelled || (await waitCancelGate())) {
            for (let j = i; j < selectedList.length; j += 1) {
              failed.push({
                candidate: selectedList[j],
                reason: t("install.reasonCancelled"),
              });
            }
            break;
          }
          if (choice.applyAll) {
            errorPolicy = choice.retry ? "retry" : "skip";
          }
          if (choice.retry) {
            autoRetried = false;
            continue;
          }
          failed.push({ candidate, reason: result.message });
          processed += 1;
          updateProgress();
          break;
        }

        if (cancelled) break;
      }
    } finally {
      finished = true;
      host.setCloseIntercept(null);
      closeActivePrompt();
      closeCancelConfirm();
      await api.endInstallSession(installed.length).catch(() => undefined);
    }

    host.dismissModal(progressOverlay);
    working = false;
    asSystem = false;
    if (cancelled && launchedWithPaths) {
      if (installed.length > 0) {
        await api.notifyInstallDone().catch(() => undefined);
      }
      host.closeApp();
      return true;
    }
    if (!launchedWithPaths) {
      showSourceView();
    }
    openDoneModal(installed, failed);
    return true;
  }

  host.setExternalPathsHandler((paths) => {
    if (working || host.hasOpenModal() || paths.length === 0) return;
    void processDroppedPaths(paths);
  });

  // 启动时若携带待安装路径，进入一次性会话；否则进入来源选择主界面
  void api
    .takeInitialInstallPaths()
    .then((initialPaths) => {
      if (initialPaths.length > 0) {
        launchedWithPaths = true;
        void processDroppedPaths(initialPaths);
      } else {
        launchedWithPaths = false;
        showSourceView();
      }
    })
    .catch(() => {
      launchedWithPaths = false;
      showSourceView();
    });
}
