import { ask } from "@tauri-apps/plugin-dialog";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  clearHistory,
  getConversionHistory,
  removeHistoryItem
} from "../services/fileService";
import { escapeHTML } from "../utils/formatters";

interface HistoryViewElements {
  historyList: HTMLDivElement;
  historySearch: HTMLInputElement;
  historyFormatFilter: HTMLSelectElement;
  clearHistoryButton: HTMLButtonElement;
}

export function setupHistoryView(elements: HistoryViewElements): () => void {
  const { historyList, historySearch, historyFormatFilter, clearHistoryButton } =
    elements;

  function renderHistory(): void {
    const history = getConversionHistory();
    const searchTerm = historySearch.value.trim().toLowerCase();
    const selectedFormat = historyFormatFilter.value || "all";

    const filteredHistory = history.filter((item) => {
      const matchesName = item.fileName.toLowerCase().includes(searchTerm);
      const matchesFormat =
        selectedFormat === "all" ||
        item.outputFormat.toLowerCase() === selectedFormat;

      return matchesName && matchesFormat;
    });

    if (history.length === 0) {
      historyList.innerHTML = `
        <div class="empty-state">
          <div class="empty-icon">◷</div>
          <p>No conversion history yet</p>
          <span>Completed conversions will appear here.</span>
        </div>
      `;
      return;
    }

    if (filteredHistory.length === 0) {
      historyList.innerHTML = `
        <div class="empty-state">
          <div class="empty-icon">⌕</div>
          <p>No matching conversions</p>
          <span>Try searching for a different filename.</span>
        </div>
      `;
      return;
    }

    historyList.innerHTML = filteredHistory
      .map(
        (item) => `
          <div class="file-row" style="justify-content: space-between; padding: 14px 16px;">
            <div class="file-details">
              <strong>
                ${escapeHTML(item.fileName)} →
                <span style="text-transform: uppercase;">
                  ${escapeHTML(item.outputFormat)}
                </span>
              </strong>
              <span>Saved to: ${escapeHTML(item.outputPath)}</span>
              <span style="font-size: 0.75rem; opacity: 0.65;">
                ${escapeHTML(item.timestamp)}
              </span>
            </div>

            <div style="display: flex; gap: 8px;">
              <button
                type="button"
                class="primary-button open-folder-btn"
                data-path="${escapeHTML(item.outputPath)}"
              >
                Show in Folder
              </button>

              <button
                type="button"
                class="primary-button delete-history-btn"
                data-id="${escapeHTML(item.id)}"
              >
                Delete
              </button>
            </div>
          </div>
        `
      )
      .join("");

    historyList
      .querySelectorAll<HTMLButtonElement>(".open-folder-btn")
      .forEach((button) => {
        button.addEventListener("click", async () => {
          const targetPath = button.getAttribute("data-path");

          if (targetPath) {
            try {
              await revealItemInDir(targetPath);
            } catch (error) {
              alert(`Could not open folder: ${error}`);
            }
          }
        });
      });

    historyList
      .querySelectorAll<HTMLButtonElement>(".delete-history-btn")
      .forEach((button) => {
        button.addEventListener("click", async () => {
          const id = button.getAttribute("data-id");

          if (!id) return;

          const confirmed = await ask(
            "Are you sure you want to remove this record from History? The converted file will not be deleted.",
            {
              title: "Delete History Record",
              kind: "warning",
              okLabel: "Delete",
              cancelLabel: "Cancel"
            }
          );

          if (!confirmed) return;

          removeHistoryItem(id);
          renderHistory();
        });
      });
  }

  historySearch.addEventListener("input", renderHistory);
  historyFormatFilter.addEventListener("change", renderHistory);
  clearHistoryButton.addEventListener("click", async () => {
    const confirmed = await ask(
      "Are you sure you want to clear all conversion history? Your converted files will not be deleted.",
      {
        title: "Clear Conversion History",
        kind: "warning",
        okLabel: "Clear History",
        cancelLabel: "Cancel"
      }
    );

    if (!confirmed) return;

    clearHistory();
    renderHistory();
  });

  return renderHistory;
}
