import { revealItemInDir } from "@tauri-apps/plugin-opener";
import type { SelectedFile } from "../types/file";
import { formatSize, escapeHTML } from "../utils/formatters";
import { removeFile } from "../services/fileService";
import { setFileOutputFormat } from "../services/fileService";
import {
  formatLabels,
  getSupportedFormatsForFile
} from "../utils/fileFormats";

interface QueueElements {
  fileList: HTMLDivElement;
  fileCount: HTMLSpanElement;
  convertButton: HTMLButtonElement;
  clearQueueButton: HTMLButtonElement;
  activity: HTMLDivElement;
  activityTitle: HTMLElement;
  activityHint: HTMLElement;
  activityCount: HTMLElement;
  outputFormatSelect: HTMLSelectElement;
}

export function renderFiles(
  elements: QueueElements,
  selectedFiles: SelectedFile[]
): void {
  const {
    fileList,
    fileCount,
    convertButton,
    clearQueueButton,
    activity,
    activityTitle,
    activityHint,
    activityCount,
    outputFormatSelect
  } = elements;
  clearQueueButton.disabled =
  selectedFiles.length === 0 ||
  selectedFiles.some((file) => file.status === "converting" || file.status === "queued");
  fileCount.textContent = `${selectedFiles.length} FILES`;

  const activeFiles = selectedFiles.filter((file) => file.status === "converting");
  const queuedFiles = selectedFiles.filter((file) => file.status === "queued");
  activity.hidden = activeFiles.length === 0 && queuedFiles.length === 0;
  if (!activity.hidden) {
    const activeFile = activeFiles[0];
    activityTitle.textContent = activeFile
      ? `Working on ${activeFile.name}`
      : "Preparing conversion";
    activityHint.textContent =
      activeFile?.progressHint ??
      queuedFiles[0]?.progressHint ??
      "Waiting for the next file.";
    activityCount.textContent = activeFiles.length
      ? `${activeFiles.length} active${queuedFiles.length ? ` · ${queuedFiles.length} waiting` : ""}`
      : `${queuedFiles.length} waiting`;
  }

  convertButton.disabled =
    selectedFiles.length === 0 ||
    selectedFiles.some((file) => file.status === "converting" || file.status === "queued");

  if (selectedFiles.length === 0) {
    fileList.innerHTML = `
      <div class="empty-state">
        <div class="empty-icon">▤</div>
        <p>No files added yet</p>
        <span>Your selected files will appear here.</span>
      </div>
    `;
    return;
  }

  fileList.innerHTML = selectedFiles.map((file) => {
    const statusLabels = {
      ready: "Ready",
      queued: "Queued",
      converting: "Working...",
      completed: "Completed",
      failed: "Failed"
    };

    const statusClass = file.status;

    let extraInfo = file.path
      ? "Selected file"
      : formatSize(file.size);

    if (file.status === "completed" && file.outputPath) {
      extraInfo = `Saved: ${escapeHTML(file.outputPath)}`;
    }

    if (file.status === "failed" && file.error) {
      extraInfo = escapeHTML(file.error);
    }
    if ((file.status === "queued" || file.status === "converting") && file.progressHint) {
      extraInfo = escapeHTML(file.progressHint);
    }

    const progressIndicator =
      file.status === "queued" || file.status === "converting" || file.status === "completed"
        ? `
          <div
            class="file-progress-track ${file.status}"
            ${file.status === "converting"
              ? `role="progressbar" aria-label="${escapeHTML(file.progressHint ?? "Processing file")}" aria-valuetext="Processing; exact progress unavailable"`
              : 'aria-hidden="true"'}
          ><span></span></div>
        `
        : "";

    const revealButton =
      file.status === "completed" && file.outputPath
        ? `
          <button
            type="button"
            class="primary-button reveal-button"
            data-path="${escapeHTML(file.outputPath)}"
            title="Show converted file in folder"
            style="padding: 6px 12px; font-size: 0.8rem;"
          >
            Show in Folder
          </button>
        `
        : "";

    const supportedFormats = getSupportedFormatsForFile(file.name);
    const selectedFormat =
      file.outputFormat ??
      (supportedFormats.includes(outputFormatSelect.value)
        ? outputFormatSelect.value
        : supportedFormats[0] ?? "");
    const formatControl =
      supportedFormats.length > 0
        ? `
          <label class="file-format-control">
            <span>Convert to</span>
            <select class="file-format-select" data-id="${file.id}" ${
              file.status === "converting" || file.status === "queued" ? "disabled" : ""
            }>
              ${supportedFormats
                .map((format) => {
                  const option = outputFormatSelect.querySelector<HTMLOptionElement>(
                    `option[value="${format}"]`
                  );
                  const disabled =
                    option?.dataset.unsupported === "true" ? " disabled" : "";
                  return `<option value="${format}" ${
                    format === selectedFormat ? "selected" : ""
                  }${disabled}>${escapeHTML(formatLabels[format] ?? format.toUpperCase())}</option>`;
                })
                .join("")}
            </select>
          </label>
        `
        : '<span class="file-format-unavailable">No supported conversion</span>';

    return `
      <div class="file-row">
        <div class="file-icon">▤</div>

        <div class="file-details">
          <strong>${escapeHTML(file.name)}</strong>
          <span title="${extraInfo}">${extraInfo}</span>
          ${progressIndicator}
        </div>

        ${revealButton}

        ${formatControl}

        <span class="file-status ${statusClass}">
          ${statusLabels[file.status]}
        </span>

        <button
          type="button"
          class="remove-button"
          data-id="${file.id}"
          title="Remove file"
          ${file.status === "converting" || file.status === "queued" ? "disabled" : ""}
        >×</button>
      </div>
    `;
  }).join("");

  fileList.querySelectorAll<HTMLButtonElement>(".reveal-button")
    .forEach((button) => {
      button.addEventListener("click", async () => {
        const targetPath = button.dataset.path;
        if (!targetPath) return;

        try {
          await revealItemInDir(targetPath);
        } catch (error) {
          console.error("Failed to open folder:", error);
          alert(`Could not open folder: ${error}`);
        }
      });
    });

  fileList.querySelectorAll<HTMLButtonElement>(".remove-button")
    .forEach((button) => {
      button.addEventListener("click", () => {
        const id = Number(button.dataset.id);
        removeFile(id);
        window.dispatchEvent(new Event("files-updated"));
      });
    });

  fileList.querySelectorAll<HTMLSelectElement>(".file-format-select")
    .forEach((select) => {
      select.addEventListener("change", () => {
        const id = Number(select.dataset.id);
        setFileOutputFormat(id, select.value);
        window.dispatchEvent(new Event("files-updated"));
      });
    });
}
