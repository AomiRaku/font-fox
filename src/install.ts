// SPDX-License-Identifier: Apache-2.0
// Copyright (c) 2026 羽梦千景 Raku Inkyetta

/**
 * 字体安装向导：来源选择 → 扫描读取 → 确认清单（含高级选项）→ 进度与冲突/异常交互 → 完成与详情。
 */

import { api, errorText } from "./api";
import { icon, type IconName } from "./icons";
import { t } from "./i18n";
import { el, formatBytes } from "./rows";
import { attachOverlayScrollbar, refreshOverlayScrollbar } from "./scrollbar";
import type { InstallCandidate } from "./types";

export interface InstallModalShell {
  overlay: HTMLElement;
  panel: HTMLElement;
  body: HTMLElement;
  head: HTMLElement;
  footer: HTMLElement;
  close: HTMLButtonElement | null;
}

export interface InstallWizardHost {
  buildModal: (options: {
    title: string;
    wide?: boolean;
    narrow?: boolean;
    closable?: boolean;
  }) => InstallModalShell;
  presentModal: (overlay: HTMLElement, onEscape?: () => void) => void;
  dismissModal: (overlay: HTMLElement) => void;
  toast: (message: string, danger?: boolean) => void;
  refresh: () => Promise<boolean>;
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

/** 统一 Flat 复选框视觉元素（勾选态显示 check 图标，半选态显示 minus 图标）。 */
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

let wizardActive = false;

/** 打开字体安装向导；同一时间只允许一个安装会话。 */
export function openInstallWizard(host: InstallWizardHost): void {
  if (wizardActive) return;
  wizardActive = true;

  // 高级选项不持久化，每次打开向导重置为默认关闭
  let asSystem = false;
  let lastMode: SourceMode | null = null;

  const endWizard = (): void => {
    wizardActive = false;
  };

  function openSourceModal(): void {
    const shell = host.buildModal({ title: t("install.title"), closable: false });
    const { overlay, body, footer } = shell;

    let selected: SourceMode | null = lastMode;
    let busy = false;

    const renderSourcePicker = (): void => {
      body.replaceChildren();
      footer.hidden = false;

      const group = el("div", "install-options");
      group.setAttribute("role", "radiogroup");
      group.setAttribute("aria-label", t("install.title"));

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

      const buttons = new Map<SourceMode, HTMLButtonElement>();
      const syncSelection = (): void => {
        for (const [mode, btn] of buttons) {
          const active = selected === mode;
          btn.classList.toggle("is-selected", active);
          btn.setAttribute("aria-checked", String(active));
        }
        nextBtn.disabled = !selected || busy;
        nextBtn.className = selected ? "btn btn--primary" : "btn btn--soft";
      };

      for (const spec of optionSpecs) {
        const btn = el("button", "install-option") as HTMLButtonElement;
        btn.type = "button";
        btn.setAttribute("role", "radio");
        btn.setAttribute("aria-checked", "false");
        const iconWrap = el("span", "install-option__icon");
        iconWrap.appendChild(icon(spec.iconName));
        const textWrap = el("span", "install-option__text");
        textWrap.append(
          el("span", "install-option__name", spec.title),
          el("span", "install-option__desc", spec.desc),
        );
        btn.append(iconWrap, textWrap);
        btn.addEventListener("click", () => {
          if (busy) return;
          selected = spec.mode;
          lastMode = spec.mode;
          syncSelection();
        });
        buttons.set(spec.mode, btn);
        group.appendChild(btn);
      }
      body.appendChild(group);
      syncSelection();
    };

    const renderReadingState = (): void => {
      body.replaceChildren();
      footer.hidden = true;
      const box = el("div", "install-loading");
      box.append(el("span", "spinner install-loading__spinner"), el("span", "install-loading__text", t("install.reading")));
      body.appendChild(box);
    };

    const cancelBtn = el("button", "btn btn--soft", t("install.cancel")) as HTMLButtonElement;
    cancelBtn.type = "button";
    const nextBtn = el("button", "btn btn--soft", t("install.next")) as HTMLButtonElement;
    nextBtn.type = "button";
    footer.append(cancelBtn, nextBtn);

    const closeSource = (): void => {
      if (busy) return;
      host.dismissModal(overlay);
      endWizard();
    };

    cancelBtn.addEventListener("click", closeSource);
    nextBtn.addEventListener("click", () => {
      if (busy || !selected) return;
      const mode = selected;
      busy = true;
      cancelBtn.disabled = true;
      nextBtn.disabled = true;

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
          host.toast(errorText(err), true);
          busy = false;
          cancelBtn.disabled = false;
          nextBtn.disabled = false;
          return;
        }

        if (!picked || picked.length === 0) {
          busy = false;
          cancelBtn.disabled = false;
          nextBtn.disabled = false;
          return;
        }

        renderReadingState();
        let candidates: InstallCandidate[] = [];
        try {
          candidates = await api.scanInstallSources(picked, mode === "folder");
        } catch (err) {
          host.toast(errorText(err), true);
          busy = false;
          cancelBtn.disabled = false;
          renderSourcePicker();
          return;
        }

        if (candidates.length === 0) {
          host.toast(t("install.emptyFound"), true);
          busy = false;
          cancelBtn.disabled = false;
          renderSourcePicker();
          return;
        }

        host.dismissModal(overlay);
        openConfirmModal(candidates);
      })();
    });

    renderSourcePicker();
    host.presentModal(overlay, closeSource);
    cancelBtn.focus();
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

  function openConfirmModal(candidates: InstallCandidate[]): void {
    const shell = host.buildModal({ title: t("install.title"), closable: false });
    const { overlay, body, footer } = shell;

    const checked = new Set<number>(candidates.map((_, idx) => idx));

    const selectBar = el("div", "install-select-bar");
    const lead = el("span", "install-select-bar__lead");
    const selectAllBtn = el("button", "install-check-inline") as HTMLButtonElement;
    selectAllBtn.type = "button";
    selectAllBtn.setAttribute("role", "checkbox");
    const allVisual = createCheckboxVisual(true);
    selectAllBtn.append(allVisual.box, el("span", "", t("install.selectAll")));
    selectBar.append(lead, selectAllBtn);
    body.appendChild(selectBar);

    const listEl = el("div", "modal__list install-list");
    const rowControls: Array<{ row: HTMLButtonElement; visual: CheckboxControl }> = [];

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
    attachOverlayScrollbar(listEl)?.setInset(2).setPinned(true);
    window.requestAnimationFrame(() => refreshOverlayScrollbar(listEl));

    const advancedLink = el(
      "button",
      "link update__link install__advanced",
      t("install.advanced"),
    ) as HTMLButtonElement;
    advancedLink.type = "button";
    const backBtn = el("button", "btn btn--soft", t("install.prev")) as HTMLButtonElement;
    backBtn.type = "button";
    const installBtn = el("button", "btn btn--primary", t("install.install")) as HTMLButtonElement;
    installBtn.type = "button";
    footer.append(advancedLink, backBtn, installBtn);

    const closeAll = (): void => {
      host.dismissModal(overlay);
      endWizard();
    };

    let installing = false;
    advancedLink.addEventListener("click", () => {
      if (!installing) openAdvancedModal();
    });
    backBtn.addEventListener("click", () => {
      if (installing) return;
      host.dismissModal(overlay);
      openSourceModal();
    });
    installBtn.addEventListener("click", () => {
      if (installing) return;
      const selectedList = candidates.filter((_, idx) => checked.has(idx));
      if (selectedList.length === 0) return;
      installing = true;
      installBtn.disabled = true;
      backBtn.disabled = true;
      void runInstall(selectedList, overlay).then((started) => {
        if (!started) {
          installing = false;
          backBtn.disabled = false;
          syncSummary();
        }
      });
    });

    syncSummary();
    host.presentModal(overlay, closeAll);
    installBtn.focus();
  }

  function askDuplicate(
    candidate: InstallCandidate,
    existing: { existingName: string; existingVersion: string; existingSize: number },
  ): Promise<{ overwrite: boolean; applyAll: boolean }> {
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
      const finish = (overwrite: boolean): void => {
        if (settled) return;
        settled = true;
        host.dismissModal(overlay);
        resolve({ overwrite, applyAll });
      };

      noBtn.addEventListener("click", () => finish(false));
      yesBtn.addEventListener("click", () => finish(true));
      host.presentModal(overlay, () => finish(false));
      yesBtn.focus();
    });
  }

  function askError(
    candidate: InstallCandidate,
    message: string,
  ): Promise<{ retry: boolean; applyAll: boolean }> {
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
      const finish = (retry: boolean): void => {
        if (settled) return;
        settled = true;
        host.dismissModal(overlay);
        resolve({ retry, applyAll });
      };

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

    const finish = (): void => {
      host.dismissModal(overlay);
      endWizard();
      void host.refresh();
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

  async function runInstall(
    selectedList: InstallCandidate[],
    confirmOverlay: HTMLElement,
  ): Promise<boolean> {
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
    const closeCancelConfirm = (): void => {
      const fn = dismissCancelConfirm;
      dismissCancelConfirm = null;
      fn?.();
    };

    const requestCancel = (): void => {
      if (!sessionStarted || finished || cancelled || cancelConfirmPromise) return;
      cancelConfirmPromise = askCancelInstall((dismissFn) => {
        dismissCancelConfirm = dismissFn;
      }).then((confirmed) => {
        dismissCancelConfirm = null;
        cancelConfirmPromise = null;
        if (confirmed) cancelled = true;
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

    try {
      await api.beginInstallSession(asSystem);
    } catch (err) {
      host.dismissModal(progressOverlay);
      const msg = errorText(err);
      if (msg.includes("ELEVATION_CANCELLED")) {
        host.toast(t("install.elevationCancelled"), false);
      } else {
        host.toast(msg, true);
      }
      return false;
    }

    sessionStarted = true;
    cancelBtn.disabled = false;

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

          // 若当前未落盘且用户在等待期间确认取消，不再弹出重复/异常框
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
            const choice = await askDuplicate(candidate, result);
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

          // status === "error"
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
            // 自动重试一次仍失败，暂停交由用户决定，避免死循环
            errorPolicy = null;
          }

          const choice = await askError(candidate, result.message);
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
      closeCancelConfirm();
      await api.endInstallSession(installed.length).catch(() => undefined);
    }

    host.dismissModal(progressOverlay);
    host.dismissModal(confirmOverlay);
    openDoneModal(installed, failed);
    return true;
  }

  openSourceModal();
}
