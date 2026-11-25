import { ask } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import "./styles.css";

import {
  addDroppedPaths,
  getSelectedFiles,
  updateFileStatus,
  getConversionHistory,
  addToHistory,
  clearHistory,
  clearQueue,
  removeHistoryItem,
} from "./services/fileService";

import { renderFiles } from "./components/fileQueue";
import { setupUploadArea } from "./components/uploadArea";
import { escapeHTML } from "./utils/formatters";
import type { SelectedFile } from "./types/file";
const app = document.querySelector<HTMLDivElement>("#app");

if (!app) {
  throw new Error("App container not found.");
}

app.innerHTML = `
  <div class="app-layout">
    <aside class="sidebar">
      <div class="brand">
        <div class="brand-icon">U</div>
        <span>Unifyle</span>
      </div>

      <div class="nav-label">WORKSPACE</div>

      <nav>
        <button class="nav-item active" id="converter-nav">
          <span>▦</span> Converter
        </button>
        <button class="nav-item" id="history-nav">
          <span>◷</span> History
        </button>
      </nav>

      <div class="sidebar-bottom">
        <div class="sidebar-divider"></div>
        <div class="version">UNIFYLE DESKTOP <span>v0.1.0</span></div>
      </div>
    </aside>

    <main class="main-content">
      <header class="topbar">
        <span id="breadcrumb">Workspace / <strong>Converter</strong></span>
        <div class="status">
          <span class="status-dot"></span> Ready to convert
        </div>
      </header>

      <!-- CONVERTER VIEW -->
      <section class="dashboard" id="converter-view">
        <div class="heading">
          <div>
            <p class="eyebrow">FILE MANAGEMENT</p>
            <h1>File Converter</h1>
            <p class="subtitle">
              Everything you need to convert your files in one place.
            </p>
          </div>
        </div>

        <section class="upload-section">
          <div class="upload-icon">↑</div>
          <h2>Drop your files here</h2>
          <p>Drag and drop files or browse your computer</p>

          <button class="primary-button" id="browse-button">
            Browse Files
          </button>

          <input type="file" id="file-input" multiple hidden />

          <p class="upload-hint">Select one or multiple files</p>
        </section>

        <section class="formats-section">
          <div class="section-heading">
            <h2>Supported formats</h2>
            <span>POPULAR CATEGORIES</span>
          </div>

          <div class="format-grid">
            <article class="format-card">
              <div class="format-icon document">▤</div>
              <div>
                <h3>Documents</h3>
                <p>PDF, DOCX, TXT</p>
              </div>
            </article>

            <article class="format-card">
              <div class="format-icon image">▧</div>
              <div>
                <h3>Images</h3>
                <p>PNG, JPG, WEBP</p>
              </div>
            </article>

            <article class="format-card">
              <div class="format-icon archive">▣</div>
              <div>
                <h3>Archives</h3>
                <p>ZIP</p>
              </div>
            </article>

            <article class="format-card">
              <div class="format-icon media">♫</div>
              <div>
                <h3>Media</h3>
                <p>MP3, WAV, MP4</p>
              </div>
            </article>
          </div>
        </section>

        <section class="queue-section">
          <div class="section-heading">
            <h2>Conversion queue</h2>
            <span id="file-count">0 FILES</span>
          </div>

          <div id="file-list" class="file-list">
            <div class="empty-state">
              <div class="empty-icon">▤</div>
              <p>No files added yet</p>
              <span>Your selected files will appear here.</span>
            </div>
          </div>

          <div class="queue-actions">
            <div class="output-control">
              <label for="output-format">Convert to</label>
              <select id="output-format">
                <option value="png" selected>PNG</option>
                <option value="jpg">JPG</option>
                <option value="webp">WEBP</option>
                <option value="pdf">PDF (one per image)</option>
                <option value="pdf-combined">PDF (combine images)</option>
                <option value="docx" disabled>DOCX (Coming Soon)</option>
                <option value="txt" disabled>TXT (Coming Soon)</option>
              </select>
            </div>

            <button class="primary-button" id="clear-queue-button" disabled>
                  Clear Queue
            </button>

            <button class="convert-button" id="convert-button" disabled>
                  Convert Files →
            </button>
          </div>
        </section>
      </section>

      <!-- HISTORY VIEW -->
      <section class="dashboard" id="history-view" style="display: none;">
        <div class="heading" style="display: flex; justify-content: space-between; align-items: center;">
          <div>
            <p class="eyebrow">ACTIVITY LOG</p>
            <h1>Conversion History</h1>
            <p class="subtitle">
              View past conversions and locate your saved files.
            </p>
          </div>
          <button class="primary-button" id="clear-history-button">
            Clear History
          </button>
        </div>

        <section class="queue-section">
  <div class="section-heading">
    <h2>Past Conversions</h2>
    <input
      type="text"
      id="history-search"
      placeholder="Search by filename..."
      autocomplete="off"
    />
    <select id="history-format-filter">
  <option value="all">All Formats</option>
  <option value="png">PNG</option>
  <option value="jpg">JPG</option>
  <option value="webp">WEBP</option>
  <option value="jpeg">JPEG</option>
</select>
  </div>

  <div id="history-list" class="file-list"></div>
</section>
      </section>
    </main>
  </div>
`;

// Navigation & View Elements
const converterNav = document.querySelector<HTMLButtonElement>("#converter-nav")!;
const historyNav = document.querySelector<HTMLButtonElement>("#history-nav")!;
const converterView = document.querySelector<HTMLElement>("#converter-view")!;
const historyView = document.querySelector<HTMLElement>("#history-view")!;
const breadcrumb = document.querySelector<HTMLSpanElement>("#breadcrumb")!;
const historyList = document.querySelector<HTMLDivElement>("#history-list")!;
const clearHistoryButton = document.querySelector<HTMLButtonElement>("#clear-history-button")!;

// Converter Elements
const browseButton = document.querySelector<HTMLButtonElement>("#browse-button")!;
const uploadSection = document.querySelector<HTMLElement>(".upload-section")!;
const fileList = document.querySelector<HTMLDivElement>("#file-list")!;
const fileCount = document.querySelector<HTMLSpanElement>("#file-count")!;
const convertButton = document.querySelector<HTMLButtonElement>("#convert-button")!;
const clearQueueButton = document.querySelector<HTMLButtonElement>("#clear-queue-button")!;
const outputFormatSelect = document.querySelector<HTMLSelectElement>("#output-format")!;
const queueElements = {
  fileList,
  fileCount,
  convertButton,
  clearQueueButton,
};
function updateQueue(): void {
  renderFiles(queueElements, getSelectedFiles());
}


function renderHistory(): void {
  const history = getConversionHistory();
  const searchInput = document.querySelector<HTMLInputElement>("#history-search");
  const searchTerm = searchInput?.value.trim().toLowerCase() || "";

  const formatFilter = document.querySelector<HTMLSelectElement>(
    "#history-format-filter"
  );

  const selectedFormat = formatFilter?.value || "all";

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

  document.querySelectorAll<HTMLButtonElement>(".open-folder-btn").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const targetPath = btn.getAttribute("data-path");

      if (targetPath) {
        try {
          await revealItemInDir(targetPath);
        } catch (err) {
          alert(`Could not open folder: ${err}`);
        }
      }
    });
  });

  document.querySelectorAll<HTMLButtonElement>(".delete-history-btn").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const id = btn.getAttribute("data-id");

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


const historySearch =
  document.querySelector<HTMLInputElement>("#history-search")!;

historySearch.addEventListener("input", () => {
  renderHistory();
});
const historyFormatFilter =
  document.querySelector<HTMLSelectElement>("#history-format-filter")!;

historyFormatFilter.addEventListener("change", () => {
  renderHistory();
});

// Switch to Converter View
converterNav.addEventListener("click", () => {
  converterNav.classList.add("active");
  historyNav.classList.remove("active");
  converterView.style.display = "block";
  historyView.style.display = "none";
  breadcrumb.innerHTML = `Workspace / <strong>Converter</strong>`;
});

// Switch to History View
historyNav.addEventListener("click", () => {
  historyNav.classList.add("active");
  converterNav.classList.remove("active");
  converterView.style.display = "none";
  historyView.style.display = "block";
  breadcrumb.innerHTML = `Workspace / <strong>History</strong>`;
  renderHistory();
});

// Clear History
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

// Initialize file browsing and drag and drop
setupUploadArea(uploadSection, browseButton, {
  onDroppedPaths: (paths) => {
    addDroppedPaths(paths);
    updateQueue();
  }
});

window.addEventListener("files-updated", updateQueue);
updateQueue();

// Handle clearing the queue
clearQueueButton.addEventListener("click", async () => {
  if (getSelectedFiles().length === 0) return;

  const confirmed = await ask(
    "Are you sure you want to remove all files from the conversion queue?",
    {
      title: "Clear Conversion Queue",
      kind: "warning",
      okLabel: "Clear Queue",
      cancelLabel: "Cancel"
    }
  );

  if (!confirmed) return;

  clearQueue();
  updateQueue();
});

interface CombinedPdfResult {
  outputPath: string;
  includedInputPaths: string[];
  failedInputs: Array<{ inputPath: string; error: string }>;
}

async function convertToCombinedPdf(
  files: Array<SelectedFile & { path: string }>
): Promise<void> {
  for (const file of files) {
    updateFileStatus(file.id, "converting");
  }
  updateQueue();

  let result: CombinedPdfResult;
  try {
    result = await invoke<CombinedPdfResult>("convert_images_to_pdf", {
      inputPaths: files.map((file) => file.path)
    });
  } catch (error) {
    for (const file of files) {
      updateFileStatus(file.id, "failed", null, String(error));
    }
    console.error("Failed to create combined PDF:", error);
    alert(`Could not create combined PDF: ${String(error)}`);
    updateQueue();
    return;
  }

  if (result.includedInputPaths.length === 0) {
    const message = "No images were added to the combined PDF.";
    for (const file of files) {
      updateFileStatus(file.id, "failed", null, message);
    }
    alert(message);
    updateQueue();
    return;
  }

  const includedPaths = new Set(result.includedInputPaths);
  const failureByPath = new Map(
    result.failedInputs.map((failure) => [failure.inputPath, failure.error])
  );
  const failedInputs = [...result.failedInputs];

  for (const file of files) {
    const error = failureByPath.get(file.path);

    if (error) {
      updateFileStatus(file.id, "failed", null, error);
    } else if (includedPaths.has(file.path)) {
      updateFileStatus(file.id, "completed", result.outputPath);
    } else {
      const message = "This image was not included in the combined PDF.";
      failedInputs.push({ inputPath: file.path, error: message });
      updateFileStatus(file.id, "failed", null, message);
    }
  }

  const pageCount = result.includedInputPaths.length;
  let historyWarning = "";
  try {
    addToHistory({
      fileName: `Combined PDF (${pageCount} ${pageCount === 1 ? "image" : "images"})`,
      outputFormat: "pdf",
      outputPath: result.outputPath
    });
  } catch (error) {
    historyWarning = `\n\nThe PDF was saved, but could not be added to History: ${String(error)}`;
    console.error("Could not save combined PDF to History:", error);
  }

  const skippedSummary =
    failedInputs.length > 0
      ? `\n\nSkipped ${failedInputs.length} image(s):\n${failedInputs
          .map((failure) => `${failure.inputPath}: ${failure.error}`)
          .join("\n")}`
      : "";

  alert(
    `Combined PDF created!\n\nPages: ${pageCount}\n\nSaved to:\n${result.outputPath}${skippedSummary}${historyWarning}`
  );

  updateQueue();
}

// Handle image conversion
convertButton.addEventListener("click", async () => {
  const selectedFiles = getSelectedFiles();
  const selectedOutputFormat = outputFormatSelect.value;
  const isCombinedPdf = selectedOutputFormat === "pdf-combined";
  const outputFormat = isCombinedPdf ? "pdf" : selectedOutputFormat;

  if (!["png", "jpg", "webp", "pdf"].includes(outputFormat)) {
    alert("Please select a supported output format.");
    return;
  }

  const filesWithPaths = selectedFiles.filter(
    (file): file is SelectedFile & { path: string } =>
      typeof file.path === "string" &&
      file.path.length > 0 &&
      (isCombinedPdf || file.status !== "completed")
  );

  if (filesWithPaths.length === 0) {
    alert(
      isCombinedPdf
        ? "Select at least one image with a file path to combine into a PDF."
        : "Please add files using Browse Files or drag and drop."
    );
    return;
  }

  const normalizedOutputFormat =
    outputFormat.toLowerCase() === "jpeg" ? "jpg" : outputFormat.toLowerCase();

  const sameFormatFiles =
    outputFormat === "pdf"
      ? []
      : filesWithPaths.filter((file) => {
          const fileExtension = file.name.split(".").pop()?.toLowerCase();
          const normalizedFileExtension =
            fileExtension === "jpeg" ? "jpg" : fileExtension;

          return normalizedFileExtension === normalizedOutputFormat;
        });

  if (sameFormatFiles.length > 0) {
    const sameFormatCount = sameFormatFiles.length;

    const message =
      `${sameFormatCount} ${sameFormatCount === 1 ? "file is" : "files are"} already in ${outputFormat.toUpperCase()} format.\n\n` +
      `Converting ${sameFormatCount === 1 ? "this file" : "these files"} may not provide any benefit.\n\n` +
      `If you continue, separate copies will be created with "_converted" in their filenames.\n\n` +
      "Do you want to continue?";

    const confirmed = await ask(message, {
      title: "Same-format conversion",
      kind: "warning",
      okLabel: "Convert anyway",
      cancelLabel: "Cancel"
    });

    if (!confirmed) return;
  }

  if (isCombinedPdf) {
    await convertToCombinedPdf(filesWithPaths);
    return;
  }

  for (const file of filesWithPaths) {
    updateFileStatus(file.id, "converting");
  }
  updateQueue();

  let successful = 0;
  let failed = 0;
  const savedPaths: string[] = [];
  const errorMessages: string[] = [];

  for (const file of filesWithPaths) {
    try {
      const outputPath =
        outputFormat === "pdf"
          ? await invoke<string>("convert_image_to_pdf", {
              inputPath: file.path
            })
          : await invoke<string>("convert_image", {
              inputPath: file.path,
              outputFormat
            });

      updateFileStatus(file.id, "completed", outputPath);
      addToHistory({
        fileName: file.name,
        outputFormat,
        outputPath
      });
      savedPaths.push(outputPath);
      successful++;
    } catch (error) {
      updateFileStatus(file.id, "failed", null, String(error));
      failed++;

      errorMessages.push(`${file.name}: ${String(error)}`);
      console.error(`Failed to convert ${file.name}:`, error);
    }
    updateQueue();
  }

  const pathsSummary =
    savedPaths.length > 0 ? `\n\nSaved to:\n${savedPaths.join("\n")}` : "";

  const errorsSummary =
    errorMessages.length > 0
      ? `\n\nErrors:\n${errorMessages.join("\n")}`
      : "";

  alert(
    `Conversion finished!\n\nSuccessful: ${successful}\nFailed: ${failed}${pathsSummary}${errorsSummary}`
  );
});
