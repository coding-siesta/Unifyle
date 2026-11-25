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
  removeHistoryItem
} from "./services/fileService";

import { initTheme, setTheme, type ThemeMode } from "./services/themeservice";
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
        <div class="theme-control">
          <label for="theme-select">APPEARANCE</label>
          <select id="theme-select">
            <option value="system">System Default</option>
            <option value="light">Light</option>
            <option value="dark">Dark</option>
          </select>
        </div>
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
                <p>PNG, JPG, WEBP, BMP, GIF, TIFF, ICO</p>
                <small>Animated GIFs and multi-page TIFFs use the first frame or page.</small>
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
                <option value="bmp">BMP</option>
                <option value="gif">GIF</option>
                <option value="tiff">TIFF</option>
                <option value="ico">ICO</option>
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

          <section id="pdf-settings" class="pdf-settings" hidden>
            <h3>PDF settings</h3>
            <div class="pdf-settings-grid">
              <div id="pdf-filename-control" class="pdf-setting" hidden>
                <label for="pdf-filename">Combined PDF filename</label>
                <input id="pdf-filename" type="text" value="combined" maxlength="100" />
              </div>
              <div class="pdf-setting">
                <label for="pdf-page-size">Page size</label>
                <select id="pdf-page-size">
                  <option value="a4" selected>A4</option>
                  <option value="a3">A3</option>
                  <option value="letter">Letter</option>
                  <option value="legal">Legal</option>
                  <option value="original">Original image dimensions (300 DPI)</option>
                </select>
              </div>
              <div class="pdf-setting">
                <label for="pdf-orientation">Page orientation</label>
                <select id="pdf-orientation">
                  <option value="automatic" selected>Automatic</option>
                  <option value="portrait">Portrait</option>
                  <option value="landscape">Landscape</option>
                </select>
              </div>
              <div class="pdf-setting">
                <label for="pdf-scaling">Image scaling</label>
                <select id="pdf-scaling">
                  <option value="fit_to_page" selected>Fit to page</option>
                  <option value="fill_page">Fill page (crop edges)</option>
                  <option value="original_size">Original size</option>
                </select>
              </div>
              <div class="pdf-setting">
                <label for="pdf-margin">Margin (mm, all sides)</label>
                <input id="pdf-margin" type="number" min="0" max="100" step="0.5" value="10" />
              </div>
              <div class="pdf-setting">
                <label for="pdf-dpi">Image quality</label>
                <select id="pdf-dpi">
                  <option value="300" selected>High (300 DPI)</option>
                  <option value="150">Medium (150 DPI)</option>
                  <option value="96">Low (96 DPI)</option>
                </select>
              </div>
              <div class="pdf-setting">
                <label for="pdf-title">Document title</label>
                <input id="pdf-title" type="text" maxlength="200" placeholder="Optional" />
              </div>
              <div class="pdf-setting">
                <label for="pdf-author">Author</label>
                <input id="pdf-author" type="text" maxlength="200" placeholder="Optional" />
              </div>
              <div class="pdf-setting">
                <label for="pdf-subject">Subject</label>
                <input id="pdf-subject" type="text" maxlength="200" placeholder="Optional" />
              </div>
            </div>
          </section>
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
              <option value="bmp">BMP</option>
              <option value="gif">GIF</option>
              <option value="tiff">TIFF</option>
              <option value="ico">ICO</option>
              <option value="pdf">PDF</option>
            </select>
          </div>

          <div id="history-list" class="file-list"></div>
        </section>
      </section>
    </main>
  </div>

  <dialog id="pdf-preview-dialog" class="pdf-preview-dialog" aria-labelledby="pdf-preview-title">
    <div class="pdf-preview-content">
      <header class="pdf-preview-header">
        <h2 id="pdf-preview-title">PDF preview</h2>
        <button id="pdf-preview-close" class="primary-button" type="button" disabled>Close</button>
      </header>
      <p id="pdf-preview-summary" aria-live="polite">Preparing preview…</p>
      <div id="pdf-preview-errors" class="pdf-preview-errors" hidden></div>
      <iframe id="pdf-preview-frame" title="Generated PDF preview"></iframe>
      <footer class="pdf-preview-actions">
        <button id="pdf-preview-cancel" class="primary-button" type="button" disabled>Cancel</button>
        <button id="pdf-preview-save" class="convert-button" type="button" disabled>Save PDF</button>
      </footer>
    </div>
  </dialog>
`;

// Theme Initialization & Selector
const themeSelect = document.querySelector<HTMLSelectElement>("#theme-select");
if (themeSelect) {
  themeSelect.value = initTheme();
  themeSelect.addEventListener("change", () => {
    setTheme(themeSelect.value as ThemeMode);
  });
}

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
const pdfSettings = document.querySelector<HTMLElement>("#pdf-settings")!;
const pdfFilenameControl = document.querySelector<HTMLElement>("#pdf-filename-control")!;
const pdfFilename = document.querySelector<HTMLInputElement>("#pdf-filename")!;
const pdfPageSize = document.querySelector<HTMLSelectElement>("#pdf-page-size")!;
const pdfOrientation = document.querySelector<HTMLSelectElement>("#pdf-orientation")!;
const pdfScaling = document.querySelector<HTMLSelectElement>("#pdf-scaling")!;
const pdfMargin = document.querySelector<HTMLInputElement>("#pdf-margin")!;
const pdfDpi = document.querySelector<HTMLSelectElement>("#pdf-dpi")!;
const pdfTitle = document.querySelector<HTMLInputElement>("#pdf-title")!;
const pdfAuthor = document.querySelector<HTMLInputElement>("#pdf-author")!;
const pdfSubject = document.querySelector<HTMLInputElement>("#pdf-subject")!;
const pdfPreviewDialog = document.querySelector<HTMLDialogElement>("#pdf-preview-dialog")!;
const pdfPreviewFrame = document.querySelector<HTMLIFrameElement>("#pdf-preview-frame")!;
const pdfPreviewSummary = document.querySelector<HTMLParagraphElement>("#pdf-preview-summary")!;
const pdfPreviewErrors = document.querySelector<HTMLDivElement>("#pdf-preview-errors")!;
const pdfPreviewSaveButton =
  document.querySelector<HTMLButtonElement>("#pdf-preview-save")!;
const pdfPreviewCancelButton =
  document.querySelector<HTMLButtonElement>("#pdf-preview-cancel")!;
const pdfPreviewCloseButton =
  document.querySelector<HTMLButtonElement>("#pdf-preview-close")!;

const queueElements = {
  fileList,
  fileCount,
  convertButton,
  clearQueueButton
};

function updateQueue(): void {
  renderFiles(queueElements, getSelectedFiles());
}

function updatePdfSettingsVisibility(): void {
  const selectedFormat = outputFormatSelect.value;
  const isPdf = selectedFormat === "pdf" || selectedFormat === "pdf-combined";
  pdfSettings.hidden = !isPdf;
  pdfFilenameControl.hidden = selectedFormat !== "pdf-combined";
  convertButton.textContent = isPdf ? "Preview PDF →" : "Convert Files →";
}

outputFormatSelect.addEventListener("change", updatePdfSettingsVisibility);
updatePdfSettingsVisibility();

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

const historySearch = document.querySelector<HTMLInputElement>("#history-search")!;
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

interface PdfInputFailure {
  inputPath: string;
  error: string;
}

interface PdfPreviewResult {
  previewId: string;
  previewBase64: string;
  pageCount: number;
  outputCount: number;
  failedInputs: PdfInputFailure[];
}

interface PdfSavedOutput {
  outputPath: string;
  inputPaths: string[];
}

interface PdfSaveResult {
  savedOutputs: PdfSavedOutput[];
  failedInputs: PdfInputFailure[];
}

interface PdfPreviewSession {
  previewId: string;
  files: Array<SelectedFile & { path: string }>;
  combined: boolean;
  pageCount: number;
  failedInputs: PdfInputFailure[];
}

interface PdfOptions {
  pageSize: string;
  orientation: string;
  scaling: string;
  marginMm: number;
  dpi: number;
  customFilename: string;
  title: string;
  author: string;
  subject: string;
}

let activePdfPreview: PdfPreviewSession | null = null;
let activePdfPreviewUrl: string | null = null;

function getPdfOptions(): PdfOptions | null {
  const marginMm = Number(pdfMargin.value);
  if (!Number.isFinite(marginMm) || marginMm < 0 || marginMm > 100) {
    alert("PDF margins must be between 0 and 100 millimeters.");
    return null;
  }

  return {
    pageSize: pdfPageSize.value,
    orientation: pdfOrientation.value,
    scaling: pdfScaling.value,
    marginMm,
    dpi: Number(pdfDpi.value),
    customFilename: pdfFilename.value,
    title: pdfTitle.value,
    author: pdfAuthor.value,
    subject: pdfSubject.value
  };
}

function showPdfPreviewFailures(failures: PdfInputFailure[]): void {
  pdfPreviewErrors.replaceChildren();
  pdfPreviewErrors.hidden = failures.length === 0;
  if (failures.length === 0) return;

  const heading = document.createElement("strong");
  heading.textContent = `${failures.length} image(s) could not be included:`;
  const list = document.createElement("ul");
  for (const failure of failures) {
    const item = document.createElement("li");
    item.textContent = `${failure.inputPath}: ${failure.error}`;
    list.append(item);
  }
  pdfPreviewErrors.append(heading, list);
}

function releasePdfPreview(): void {
  if (activePdfPreviewUrl) {
    URL.revokeObjectURL(activePdfPreviewUrl);
    activePdfPreviewUrl = null;
  }
  activePdfPreview = null;
  pdfPreviewFrame.removeAttribute("src");
  pdfPreviewErrors.replaceChildren();
  pdfPreviewErrors.hidden = true;
}

async function openPdfPreview(
  files: Array<SelectedFile & { path: string }>,
  combined: boolean,
  options: PdfOptions
): Promise<void> {
  pdfPreviewSummary.textContent = "Preparing PDF preview…";
  pdfPreviewSaveButton.disabled = true;
  pdfPreviewCancelButton.disabled = true;
  pdfPreviewCloseButton.disabled = true;
  pdfPreviewFrame.removeAttribute("src");
  pdfPreviewDialog.showModal();

  try {
    const preview = await invoke<PdfPreviewResult>("prepare_pdf_preview", {
      inputPaths: files.map((file) => file.path),
      combined,
      options
    });
    activePdfPreview = {
      previewId: preview.previewId,
      files,
      combined,
      pageCount: preview.pageCount,
      failedInputs: preview.failedInputs
    };

    const previewBytes = Uint8Array.from(
      atob(preview.previewBase64),
      (character) => character.charCodeAt(0)
    );
    activePdfPreviewUrl = URL.createObjectURL(
      new Blob([previewBytes], { type: "application/pdf" })
    );
    pdfPreviewFrame.src = activePdfPreviewUrl;
    pdfPreviewSummary.textContent = combined
      ? `Previewing ${preview.pageCount} page(s) in one combined PDF.`
      : `Previewing ${preview.pageCount} page(s) across ${preview.outputCount} separate PDF(s).`;
    showPdfPreviewFailures(preview.failedInputs);
    pdfPreviewSaveButton.disabled = false;
  } catch (error) {
    pdfPreviewSummary.textContent = `Could not prepare PDF preview: ${String(error)}`;
    console.error("Could not prepare PDF preview:", error);
  }

  pdfPreviewCancelButton.disabled = false;
  pdfPreviewCloseButton.disabled = false;
}

async function cancelPdfPreview(): Promise<void> {
  pdfPreviewSaveButton.disabled = true;
  pdfPreviewCancelButton.disabled = true;
  pdfPreviewCloseButton.disabled = true;
  const previewId = activePdfPreview?.previewId;
  if (previewId) {
    try {
      await invoke("cancel_pdf_preview", { previewId });
    } catch (error) {
      console.error("Could not discard PDF preview:", error);
      alert(`Could not discard PDF preview: ${String(error)}`);
    }
  }

  releasePdfPreview();
  if (pdfPreviewDialog.open) pdfPreviewDialog.close();
}

async function savePdfPreview(): Promise<void> {
  if (!activePdfPreview) return;
  const preview = activePdfPreview;
  pdfPreviewSaveButton.disabled = true;
  pdfPreviewCancelButton.disabled = true;
  pdfPreviewCloseButton.disabled = true;
  pdfPreviewSummary.textContent = "Saving PDF output…";

  let result: PdfSaveResult;
  try {
    result = await invoke<PdfSaveResult>("save_pdf_preview", {
      previewId: preview.previewId
    });
  } catch (error) {
    pdfPreviewSummary.textContent = `Could not save PDF output: ${String(error)}`;
    console.error("Could not save PDF output:", error);
    pdfPreviewSaveButton.disabled = false;
    pdfPreviewCancelButton.disabled = false;
    pdfPreviewCloseButton.disabled = false;
    return;
  }

  const outputPathByInput = new Map<string, string>();
  for (const output of result.savedOutputs) {
    for (const inputPath of output.inputPaths) {
      outputPathByInput.set(inputPath, output.outputPath);
    }
  }
  const failureByPath = new Map(
    [...preview.failedInputs, ...result.failedInputs].map((failure) => [
      failure.inputPath,
      failure.error
    ])
  );
  const fileNameByPath = new Map(preview.files.map((file) => [file.path, file.name]));

  for (const file of preview.files) {
    const outputPath = outputPathByInput.get(file.path);
    const error = failureByPath.get(file.path);
    if (outputPath) {
      updateFileStatus(file.id, "completed", outputPath);
    } else {
      updateFileStatus(
        file.id,
        "failed",
        null,
        error || "No PDF was saved for this image."
      );
    }
  }

  let historyWarning = "";
  for (const output of result.savedOutputs) {
    try {
      const fileName = preview.combined
        ? `Combined PDF (${output.inputPaths.length} images)`
        : fileNameByPath.get(output.inputPaths[0]) || output.outputPath;
      addToHistory({
        fileName,
        outputFormat: "pdf",
        outputPath: output.outputPath
      });
    } catch (error) {
      historyWarning = `\nHistory could not be updated: ${String(error)}`;
      console.error("Could not save PDF to History:", error);
      break;
    }
  }

  const savedPaths = result.savedOutputs.map((output) => output.outputPath);
  const failures = [...preview.failedInputs, ...result.failedInputs];
  const savedSummary =
    savedPaths.length > 0
      ? `Saved ${savedPaths.length} PDF(s):\n${savedPaths.join("\n")}`
      : "No PDF files were saved.";
  const failureSummary =
    failures.length > 0
      ? `\n\nFailed images:\n${failures
          .map((failure) => `${failure.inputPath}: ${failure.error}`)
          .join("\n")}`
      : "";

  updateQueue();
  releasePdfPreview();
  if (pdfPreviewDialog.open) pdfPreviewDialog.close();
  alert(`${savedSummary}${failureSummary}${historyWarning}`);
}

pdfPreviewSaveButton.addEventListener("click", () => void savePdfPreview());
pdfPreviewCancelButton.addEventListener("click", () => void cancelPdfPreview());
pdfPreviewCloseButton.addEventListener("click", () => void cancelPdfPreview());
pdfPreviewDialog.addEventListener("cancel", (event) => {
  event.preventDefault();
  if (!pdfPreviewCancelButton.disabled) {
    void cancelPdfPreview();
  }
});

async function convertToCombinedPdf(
  files: Array<SelectedFile & { path: string }>,
  options: PdfOptions
): Promise<void> {
  await openPdfPreview(files, true, options);
}

async function convertToSeparatePdfs(
  files: Array<SelectedFile & { path: string }>,
  options: PdfOptions
): Promise<void> {
  await openPdfPreview(files, false, options);
}

// Handle image conversion
convertButton.addEventListener("click", async () => {
  const selectedFiles = getSelectedFiles();
  const selectedOutputFormat = outputFormatSelect.value;
  const isCombinedPdf = selectedOutputFormat === "pdf-combined";
  const outputFormat = isCombinedPdf ? "pdf" : selectedOutputFormat;

  if (!["png", "jpg", "webp", "bmp", "gif", "tiff", "ico", "pdf"].includes(outputFormat)) {
    alert("Please select a supported output format.");
    return;
  }

  const filesWithPaths = selectedFiles.filter(
    (file): file is SelectedFile & { path: string } =>
      typeof file.path === "string" &&
      file.path.length > 0 &&
      (outputFormat === "pdf" || file.status !== "completed")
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

  if (outputFormat === "pdf") {
    const options = getPdfOptions();
    if (!options) return;
    if (isCombinedPdf) {
      await convertToCombinedPdf(filesWithPaths, options);
    } else {
      await convertToSeparatePdfs(filesWithPaths, options);
    }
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
      const outputPath = await invoke<string>("convert_image", {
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