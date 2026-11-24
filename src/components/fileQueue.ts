import { revealItemInDir } from "@tauri-apps/plugin-opener";
import type { SelectedFile } from "../types/file";
import { formatSize, escapeHTML } from "../utils/formatters";
import { removeFile } from "../services/fileService";

interface QueueElements {
  fileList: HTMLDivElement;
  fileCount: HTMLSpanElement;
  convertButton: HTMLButtonElement;
}

export function renderFiles(
  elements: QueueElements,
  selectedFiles: SelectedFile[]
): void {
  const { fileList, fileCount, convertButton } = elements;

  fileCount.textContent = `${selectedFiles.length} FILES`;

  convertButton.disabled =
    selectedFiles.length === 0 ||
    selectedFiles.some((file) => file.status === "converting");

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
      converting: "Converting...",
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

    const revealButton =
      file.status === "completed" && file.outputPath
        ? `
          <button
            type="button"
            class="reveal-button"
            data-path="${escapeHTML(file.outputPath)}"
            title="Show converted file in folder"
            style="padding: 4px 10px; font-size: 0.78rem; border-radius: 6px; cursor: pointer;"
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
          ${file.status === "converting" ? "disabled" : ""}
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

  fileList.querySelectorAll<HTMLButtonElement>(".reveal-button")
    .forEach((button) => {
      button.addEventListener("click", async () => {
        const targetPath = button.dataset.path;
        if (targetPath) {
          try {
            await revealItemInDir(targetPath);
          } catch (error) {
            console.error("Failed to open folder:", error);
            alert(`Could not open folder: ${error}`);
          }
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
