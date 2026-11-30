import { revealItemInDir } from "@tauri-apps/plugin-opener";
import type { SelectedFile } from "../types/file";
import { formatSize, escapeHTML } from "../utils/formatters";
import { removeFile } from "../services/fileService";

interface QueueElements {
  fileList: HTMLDivElement;
  fileCount: HTMLSpanElement;
  convertButton: HTMLButtonElement;
  clearQueueButton: HTMLButtonElement;
  activity: HTMLDivElement;
  activityTitle: HTMLElement;
  activityHint: HTMLElement;
  activityCount: HTMLElement;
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
    activityCount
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

    return `
      <div class="file-row">
        <div class="file-icon">▤</div>

        <div class="file-details">
          <strong>${escapeHTML(file.name)}</strong>
          <span title="${extraInfo}">${extraInfo}</span>
          ${progressIndicator}
        </div>

        ${revealButton}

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
}
