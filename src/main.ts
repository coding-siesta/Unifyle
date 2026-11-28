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
        <div class="version">UNIFYLE DESKTOP <span>v0.1.7.2</span></div>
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
              <div class="output-control-selection">
                <span id="output-format-label" class="output-control-label">Convert to</span>
                <div id="output-format-widget" class="output-format-widget">
                  <button
                    id="output-format-trigger"
                    class="output-format-trigger"
                    type="button"
                    aria-haspopup="dialog"
                    aria-expanded="false"
                    aria-controls="output-format-dialog"
                    aria-labelledby="output-format-label output-format-current"
                    aria-describedby="output-format-hint"
                  >
                    <span id="output-format-current">PNG</span>
                    <span class="output-format-chevron" aria-hidden="true">▾</span>
                  </button>
                  <select id="output-format" hidden tabindex="-1" aria-hidden="true">
                    <optgroup label="Image conversion">
                      <option value="png" selected>PNG</option>
                      <option value="jpg">JPG</option>
                      <option value="webp">WEBP</option>
                      <option value="avif">AVIF</option>
                      <option value="heic" id="heic-option">HEIC</option>
                      <option value="bmp">BMP</option>
                      <option value="gif">GIF</option>
                      <option value="tiff">TIFF</option>
                      <option value="ico">ICO</option>
                    </optgroup>
                    <optgroup label="PDF tools">
                      <option value="pdf">PDF (one per image)</option>
                      <option value="pdf-combined">PDF (combine images)</option>
                      <option value="pdf-optimize">Optimize PDF (Compress)</option>
                    </optgroup>
                    <optgroup label="Document &amp; web conversion">
                      <option value="pdf-doc">PDF (from DOCX / MD / HTML / TXT)</option>
                      <option value="docx">DOCX (from TXT / Best-Effort PDF)</option>
                      <option value="html">HTML (from Markdown)</option>
                      <option value="txt">TXT (from DOCX)</option>
                    </optgroup>
                    <optgroup label="Audio conversion">
                      <option value="mp3">MP3</option>
                      <option value="wav">WAV</option>
                      <option value="flac">FLAC</option>
                      <option value="aac">AAC</option>
                      <option value="ogg">OGG (Vorbis)</option>
                    </optgroup>
                    <optgroup label="Archive tools">
                      <option value="archive-zip">Create ZIP archive</option>
                      <option value="archive-tar">Create TAR archive</option>
                      <option value="archive-extract">Extract ZIP / TAR</option>
                      <option value="archive-preview">Preview ZIP / TAR contents</option>
                    </optgroup>
                  </select>
                </div>
              </div>
              <p id="output-format-hint" class="output-format-hint" aria-live="polite"></p>
            </div>

            <button class="primary-button" id="clear-queue-button" disabled>
              Clear Queue
            </button>

            <button class="convert-button" id="convert-button" disabled>
              Convert Files →
            </button>
          </div>

          <!-- IMAGE-TO-PDF SETTINGS -->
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

          <!-- PDF-TO-IMAGES SETTINGS -->
          <section id="pdf-to-img-settings" class="pdf-settings" hidden>
            <h3>PDF to image settings</h3>
            <div class="pdf-settings-grid">
              <div class="pdf-setting">
                <label for="pdf-render-dpi">Render resolution</label>
                <select id="pdf-render-dpi">
                  <option value="96">Screen (96 DPI — Fast &amp; Compact)</option>
                  <option value="150" selected>Standard (150 DPI — Recommended)</option>
                  <option value="300">Print Quality (300 DPI — Crisp Text)</option>
                </select>
              </div>
            </div>
          </section>

          <!-- PDF OPTIMIZE SETTINGS -->
          <section id="pdf-optimize-settings" class="pdf-settings" hidden>
            <h3>PDF optimization settings</h3>
            <div class="pdf-settings-grid">
              <div class="pdf-setting">
                <label for="pdf-opt-preset">Compression &amp; quality</label>
                <select id="pdf-opt-preset">
                  <option value="light">Light — High Quality (2200px max, 85% quality)</option>
                  <option value="balanced" selected>Balanced — Recommended (1500px max, 70% quality)</option>
                  <option value="strong">Strong — Smallest Size (1000px max, 50% quality)</option>
                </select>
              </div>
              <div class="pdf-setting">
                <label for="pdf-opt-strip-meta">Document metadata</label>
                <select id="pdf-opt-strip-meta">
                  <option value="false" selected>Keep title, author &amp; subject</option>
                  <option value="true">Strip document metadata</option>
                </select>
              </div>
            </div>
          </section>

          <section id="audio-settings" class="pdf-settings" hidden>
            <h3>Audio settings</h3>
            <div class="pdf-settings-grid">
              <div class="pdf-setting">
                <label for="audio-bitrate">Bitrate</label>
                <select id="audio-bitrate">
                  <option value="64">64 kbps</option>
                  <option value="96">96 kbps</option>
                  <option value="128">128 kbps</option>
                  <option value="160">160 kbps</option>
                  <option value="192" selected>192 kbps</option>
                  <option value="256">256 kbps</option>
                  <option value="320">320 kbps</option>
                </select>
                <p id="audio-bitrate-hint" class="audio-setting-hint"></p>
              </div>
            </div>
          </section>

          <!-- BEST-EFFORT PDF -> DOCX NOTICE -->
          <section id="docx-best-effort-notice" class="pdf-settings" hidden>
            <h3>Best-effort conversion notice</h3>
            <p style="margin: 0; font-size: 11px; color: var(--text-secondary); line-height: 1.55;">
              <strong>PDF → DOCX Fidelity Limitations:</strong> Unifyle extracts selectable text and page breaks into an editable Word document. Multi-column layouts, custom fonts, complex tables, scanned pages without OCR, and embedded vector graphics will not match the original PDF layout and may require manual cleanup.
            </p>
          </section>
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
                <p>PDF, DOCX, MD, HTML, TXT</p>
                <small>PDF to DOCX uses best-effort text extraction.</small>
              </div>
            </article>

            <article class="format-card">
              <div class="format-icon image">▧</div>
              <div>
                <h3>Images</h3>
                <p>PNG, JPG, WEBP, AVIF, HEIC, BMP, GIF, TIFF, ICO</p>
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
                <p>MP3, WAV, FLAC, AAC, OGG</p>
              </div>
            </article>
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
              <optgroup label="Images">
                <option value="png">PNG</option>
                <option value="jpg">JPG</option>
                <option value="webp">WEBP</option>
                <option value="avif">AVIF</option>
                <option value="heic">HEIC</option>
                <option value="jpeg">JPEG</option>
                <option value="bmp">BMP</option>
                <option value="gif">GIF</option>
                <option value="tiff">TIFF</option>
                <option value="ico">ICO</option>
              </optgroup>
              <optgroup label="Documents &amp; Web">
                <option value="pdf">PDF</option>
                <option value="html">HTML</option>
                <option value="docx">DOCX</option>
                <option value="txt">TXT</option>
              </optgroup>
              <optgroup label="Audio">
                <option value="mp3">MP3</option>
                <option value="wav">WAV</option>
                <option value="flac">FLAC</option>
                <option value="aac">AAC</option>
                <option value="ogg">OGG</option>
              </optgroup>
              <optgroup label="Archives">
                <option value="zip">ZIP</option>
                <option value="tar">TAR</option>
              </optgroup>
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

  <dialog id="archive-preview-dialog" class="archive-preview-dialog" aria-labelledby="archive-preview-title">
    <div class="archive-preview-content">
      <header class="pdf-preview-header">
        <h2 id="archive-preview-title">Archive contents</h2>
        <button id="archive-preview-close" class="primary-button" type="button">Close</button>
      </header>
      <p id="archive-preview-summary" aria-live="polite"></p>
      <div id="archive-preview-list" class="archive-preview-list"></div>
    </div>
  </dialog>

  <dialog id="output-format-dialog" class="output-format-dialog" aria-labelledby="output-format-dialog-title">
    <div class="output-format-dialog-content">
      <header class="output-format-dialog-header">
        <div>
          <p class="eyebrow">FILE ACTION</p>
          <h2 id="output-format-dialog-title">Choose what to do</h2>
        </div>
        <button id="output-format-dialog-close" class="output-format-dialog-close" type="button" aria-label="Close">×</button>
      </header>
      <div id="output-format-categories" class="output-format-categories" role="tablist" aria-label="File categories"></div>
      <section class="output-format-panel" role="tabpanel">
        <h3 id="output-format-category-title"></h3>
        <div id="output-format-options" class="output-format-options" role="listbox" aria-label="Available actions"></div>
      </section>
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

// Disable HEIC output option automatically if libheif feature was not compiled in
void invoke<boolean>("is_heic_supported")
  .then((supported) => {
    const heicOption = document.querySelector<HTMLOptionElement>("#heic-option");
    if (heicOption && !supported) {
      heicOption.disabled = true;
      heicOption.dataset.unsupported = "true";
      heicOption.textContent = "HEIC (Requires libheif)";
      syncOutputFormatMenu();
    }
  })
  .catch(() => {
    // Ignore if invoked before backend init
  });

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
const outputFormatLabel =
  document.querySelector<HTMLSpanElement>("#output-format-label")!;
const outputFormatTrigger =
  document.querySelector<HTMLButtonElement>("#output-format-trigger")!;
const outputFormatCurrent =
  document.querySelector<HTMLSpanElement>("#output-format-current")!;
const outputFormatDialog =
  document.querySelector<HTMLDialogElement>("#output-format-dialog")!;
const outputFormatCategories =
  document.querySelector<HTMLDivElement>("#output-format-categories")!;
const outputFormatCategoryTitle =
  document.querySelector<HTMLHeadingElement>("#output-format-category-title")!;
const outputFormatOptions =
  document.querySelector<HTMLDivElement>("#output-format-options")!;
const outputFormatHint =
  document.querySelector<HTMLParagraphElement>("#output-format-hint")!;

// Image-to-PDF Settings Elements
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

// PDF-to-Images, PDF-Optimize & Document Notice Elements
const pdfToImgSettings = document.querySelector<HTMLElement>("#pdf-to-img-settings")!;
const pdfRenderDpi = document.querySelector<HTMLSelectElement>("#pdf-render-dpi")!;
const pdfOptimizeSettings = document.querySelector<HTMLElement>("#pdf-optimize-settings")!;
const pdfOptPreset = document.querySelector<HTMLSelectElement>("#pdf-opt-preset")!;
const pdfOptStripMeta = document.querySelector<HTMLSelectElement>("#pdf-opt-strip-meta")!;
const audioSettings = document.querySelector<HTMLElement>("#audio-settings")!;
const audioBitrate = document.querySelector<HTMLSelectElement>("#audio-bitrate")!;
const audioBitrateHint =
  document.querySelector<HTMLParagraphElement>("#audio-bitrate-hint")!;
const docxBestEffortNotice =
  document.querySelector<HTMLElement>("#docx-best-effort-notice")!;

// PDF Preview Dialog Elements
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

const audioFormats = ["mp3", "wav", "flac", "aac", "ogg"];

function isAudioFileName(name: string): boolean {
  return /\.(mp3|wav|flac|aac|ogg)$/i.test(name);
}

function hasPdfFilesInQueue(): boolean {
  return getSelectedFiles().some((file) => file.name.toLowerCase().endsWith(".pdf"));
}

function getOutputFormatGroups(): HTMLOptGroupElement[] {
  return Array.from(outputFormatSelect.children).filter(
    (child): child is HTMLOptGroupElement => child instanceof HTMLOptGroupElement
  );
}

function syncOutputFormatMenu(): void {
  const selectedOption = outputFormatSelect.selectedOptions[0];
  if (selectedOption) {
    outputFormatCurrent.textContent = selectedOption.textContent?.trim() ?? "";
  }

  outputFormatOptions.querySelectorAll<HTMLButtonElement>("[data-format]").forEach((item) => {
    const option = Array.from(outputFormatSelect.options).find(
      (candidate) => candidate.value === item.dataset.format
    );
    const selected = item.dataset.format === outputFormatSelect.value;
    if (option) item.textContent = option.textContent?.trim() ?? "";
    item.disabled = option?.disabled ?? true;
    item.setAttribute("aria-selected", String(selected));
  });
}

function closeOutputFormatMenu(): void {
  if (outputFormatDialog.open) outputFormatDialog.close();
  outputFormatTrigger.setAttribute("aria-expanded", "false");
}

function renderOutputFormatGroup(group: HTMLOptGroupElement): void {
  outputFormatCategoryTitle.textContent = group.label;
  outputFormatCategories.querySelectorAll<HTMLButtonElement>("[data-category]").forEach((tab) => {
    const active = tab.dataset.category === group.label;
    tab.setAttribute("aria-selected", String(active));
    tab.tabIndex = active ? 0 : -1;
  });
  outputFormatOptions.replaceChildren();

  Array.from(group.children).forEach((optionElement) => {
    if (!(optionElement instanceof HTMLOptionElement)) return;
    const option = document.createElement("button");
    option.type = "button";
    option.className = "output-format-option";
    option.setAttribute("role", "option");
    option.dataset.format = optionElement.value;
    option.textContent = optionElement.textContent?.trim() ?? "";
    option.disabled = optionElement.disabled;
    option.setAttribute("aria-selected", String(optionElement.selected));
    option.addEventListener("click", () => {
      outputFormatSelect.value = optionElement.value;
      outputFormatSelect.dispatchEvent(new Event("change", { bubbles: true }));
      closeOutputFormatMenu();
      outputFormatTrigger.focus();
    });
    outputFormatOptions.append(option);
  });
}

function openOutputFormatMenu(): void {
  const selectedOption = outputFormatSelect.selectedOptions[0];
  const selectedGroup =
    selectedOption?.parentElement instanceof HTMLOptGroupElement
      ? selectedOption.parentElement
      : getOutputFormatGroups()[0];
  if (!selectedGroup) return;

  renderOutputFormatGroup(selectedGroup);
  outputFormatDialog.showModal();
  outputFormatTrigger.setAttribute("aria-expanded", "true");
  syncOutputFormatMenu();
  outputFormatOptions.querySelector<HTMLButtonElement>(
    '[aria-selected="true"]:not(:disabled)'
  )?.focus();
}

function buildOutputFormatMenu(): void {
  const groups = getOutputFormatGroups();
  const categoryNames: Record<string, string> = {
    "Image conversion": "Images",
    "PDF tools": "PDF",
    "Document & web conversion": "Documents & web",
    "Audio conversion": "Audio",
    "Archive tools": "Archives"
  };

  outputFormatCategories.replaceChildren();
  groups.forEach((group) => {
    const tab = document.createElement("button");
    tab.type = "button";
    tab.className = "output-format-category";
    tab.setAttribute("role", "tab");
    tab.setAttribute("aria-controls", "output-format-options");
    tab.dataset.category = group.label;
    tab.textContent = categoryNames[group.label] ?? group.label;
    tab.addEventListener("click", () => {
      renderOutputFormatGroup(group);
    });
    outputFormatCategories.append(tab);
  });

  const selectedOption = outputFormatSelect.selectedOptions[0];
  const selectedGroup =
    selectedOption?.parentElement instanceof HTMLOptGroupElement
      ? selectedOption.parentElement
      : groups[0];
  if (selectedGroup) renderOutputFormatGroup(selectedGroup);
}

buildOutputFormatMenu();
outputFormatTrigger.addEventListener("click", openOutputFormatMenu);
outputFormatTrigger.addEventListener("keydown", (event) => {
  if (event.key === "ArrowDown" || event.key === "ArrowUp" || event.key === "Enter" || event.key === " ") {
    event.preventDefault();
    openOutputFormatMenu();
  }
});
outputFormatCategories.addEventListener("keydown", (event) => {
  const tabs = Array.from(
    outputFormatCategories.querySelectorAll<HTMLButtonElement>("[role=tab]")
  );
  const currentIndex = tabs.findIndex((tab) => tab.getAttribute("aria-selected") === "true");
  let nextIndex: number | null = null;
  if (event.key === "ArrowRight") nextIndex = (currentIndex + 1) % tabs.length;
  if (event.key === "ArrowLeft") nextIndex = (currentIndex - 1 + tabs.length) % tabs.length;
  if (event.key === "Home") nextIndex = 0;
  if (event.key === "End") nextIndex = tabs.length - 1;
  if (nextIndex !== null && tabs.length > 0) {
    event.preventDefault();
    tabs[nextIndex].click();
    tabs[nextIndex].focus();
  }
});
outputFormatDialog.addEventListener("close", () => {
  outputFormatTrigger.setAttribute("aria-expanded", "false");
  outputFormatTrigger.focus();
});
document.querySelector<HTMLButtonElement>("#output-format-dialog-close")!
  .addEventListener("click", closeOutputFormatMenu);
outputFormatDialog.addEventListener("click", (event) => {
  if (event.target === outputFormatDialog) closeOutputFormatMenu();
});

function updatePdfSettingsVisibility(): void {
  const selectedFormat = outputFormatSelect.value;
  const isAudioFormat = ["mp3", "wav", "flac", "aac", "ogg"].includes(selectedFormat);
  const isLosslessAudio = selectedFormat === "wav" || selectedFormat === "flac";
  const isArchiveAction = selectedFormat.startsWith("archive-");
  const isImageToPdf = selectedFormat === "pdf" || selectedFormat === "pdf-combined";
  const isOptimize = selectedFormat === "pdf-optimize";
  const isTextWeb = ["pdf-doc", "html", "docx", "txt"].includes(selectedFormat);
  const isPdfToDocx = selectedFormat === "docx" && hasPdfFilesInQueue();
  const isPdfToImg =
    !isImageToPdf &&
    !isOptimize &&
    !isTextWeb &&
    ["png", "jpg", "webp", "avif", "heic", "bmp", "tiff"].includes(selectedFormat) &&
    hasPdfFilesInQueue();

  pdfSettings.hidden = !isImageToPdf;
  pdfFilenameControl.hidden = selectedFormat !== "pdf-combined";
  pdfOptimizeSettings.hidden = !isOptimize;
  pdfToImgSettings.hidden = !isPdfToImg;
  docxBestEffortNotice.hidden = !isPdfToDocx;
  audioSettings.hidden = !isAudioFormat;
  audioBitrate.disabled = isLosslessAudio;
  audioBitrateHint.textContent = isLosslessAudio
    ? `Bitrate selection does not apply to lossless ${selectedFormat.toUpperCase()} audio.`
    : "Used for MP3, AAC, and OGG output.";

  if (isAudioFormat) {
    convertButton.textContent = "Convert Audio →";
  } else if (isImageToPdf) {
    convertButton.textContent = "Preview PDF →";
  } else if (isOptimize) {
    convertButton.textContent = "Optimize PDF →";
  } else if (selectedFormat === "archive-zip") {
    convertButton.textContent = "Create ZIP →";
  } else if (selectedFormat === "archive-tar") {
    convertButton.textContent = "Create TAR →";
  } else if (selectedFormat === "archive-extract") {
    convertButton.textContent = "Extract Archives →";
  } else if (selectedFormat === "archive-preview") {
    convertButton.textContent = "Preview Contents →";
  } else {
    convertButton.textContent = "Convert Files →";
  }

  outputFormatLabel.textContent = isArchiveAction ? "Archive action" : "Convert to";
  const formatHint = getOutputFormatHint(selectedFormat);
  const hasAudioFiles = getSelectedFiles().some((file) => isAudioFileName(file.name));
  outputFormatHint.textContent = hasAudioFiles
    ? `Audio files can only be converted to audio formats or included in an archive. ${formatHint}`
    : formatHint;
  syncOutputFormatMenu();
}

function getOutputFormatHint(format: string): string {
  const imageFormats = ["png", "jpg", "webp", "avif", "heic", "bmp", "gif", "tiff"];
  if (imageFormats.includes(format)) {
    return `Convert supported images to ${format.toUpperCase()}. Queued PDFs are rendered as image pages.`;
  }

  const hints: Record<string, string> = {
    mp3: "Convert supported audio files to MP3.",
    wav: "Convert supported audio files to lossless WAV.",
    flac: "Convert supported audio files to lossless FLAC.",
    aac: "Convert supported audio files to AAC.",
    ogg: "Convert supported audio files to OGG Vorbis.",
    ico: "Convert supported images to ICO format.",
    pdf: "Preview the result, then save one PDF for each queued image.",
    "pdf-combined": "Preview and save all queued images together in one PDF.",
    "pdf-optimize": "Compress queued PDFs. Choose a quality preset in the settings below.",
    "pdf-doc": "Convert supported DOCX, Markdown, HTML, or TXT files to PDF.",
    docx: "Convert TXT files or extract selectable text from PDFs into DOCX.",
    html: "Convert Markdown files to HTML.",
    txt: "Extract text from DOCX files into plain text.",
    "archive-zip": "Package queued files into a ZIP. Files need unique names; the archive is saved beside the first file.",
    "archive-tar": "Package queued files into a TAR. Files need unique names; the archive is saved beside the first file.",
    "archive-extract": "Extract queued ZIP or TAR archives into a new folder beside each archive.",
    "archive-preview": "Preview the contents of exactly one queued ZIP or TAR archive."
  };
  return hints[format] ?? "Choose an action for the files in the queue.";
}

function updateQueue(): void {
  const hasAudioFiles = getSelectedFiles().some((file) => isAudioFileName(file.name));
  outputFormatSelect.querySelectorAll<HTMLOptionElement>("option").forEach((option) => {
    const disallowedForAudio =
      hasAudioFiles &&
      !audioFormats.includes(option.value) &&
      !option.value.startsWith("archive-");
    option.disabled = disallowedForAudio || option.dataset.unsupported === "true";
  });
  if (outputFormatSelect.selectedOptions[0]?.disabled) {
    outputFormatSelect.value = audioFormats[0];
  }

  renderFiles(queueElements, getSelectedFiles());
  updatePdfSettingsVisibility();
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

interface PdfToImagesResult {
  outputDir: string;
  savedPaths: string[];
  pageCount: number;
}

interface PdfOptimizeResult {
  outputPath: string;
  originalBytes: number;
  optimizedBytes: number;
  imagesRecompressed: number;
}

interface TextWebConvertResult {
  outputPath: string;
  warning?: string | null;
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

function formatByteSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

interface ArchiveEntry {
  name: string;
  size: number;
  isDirectory: boolean;
}

const archivePreviewDialog =
  document.querySelector<HTMLDialogElement>("#archive-preview-dialog")!;
const archivePreviewTitle =
  document.querySelector<HTMLHeadingElement>("#archive-preview-title")!;
const archivePreviewSummary =
  document.querySelector<HTMLParagraphElement>("#archive-preview-summary")!;
const archivePreviewList =
  document.querySelector<HTMLDivElement>("#archive-preview-list")!;
document
  .querySelector<HTMLButtonElement>("#archive-preview-close")!
  .addEventListener("click", () => archivePreviewDialog.close());

async function previewArchive(file: SelectedFile & { path: string }): Promise<void> {
  archivePreviewTitle.textContent = `Contents of ${file.name}`;
  archivePreviewSummary.textContent = "Loading archive contents…";
  archivePreviewList.innerHTML = "";
  archivePreviewDialog.showModal();

  try {
    const entries = await invoke<ArchiveEntry[]>("preview_archive", {
      inputPath: file.path
    });
    archivePreviewSummary.textContent = `${entries.length} entr${entries.length === 1 ? "y" : "ies"}`;
    archivePreviewList.innerHTML = entries.length
      ? entries.map((entry) => `
          <div class="archive-entry">
            <span class="archive-entry-name">${escapeHTML(entry.name)}${entry.isDirectory ? "/" : ""}</span>
            <span>${entry.isDirectory ? "Folder" : formatByteSize(entry.size)}</span>
          </div>
        `).join("")
      : '<div class="empty-state"><p>This archive is empty.</p></div>';
  } catch (error) {
    archivePreviewSummary.textContent = `Could not preview archive: ${String(error)}`;
    console.error("Could not preview archive:", error);
  }
}

// Handle conversion & document tools
convertButton.addEventListener("click", async () => {
  const selectedFiles = getSelectedFiles();
  const selectedOutputFormat = outputFormatSelect.value;
  const hasAudioFiles = selectedFiles.some((file) => isAudioFileName(file.name));
  if (
    hasAudioFiles &&
    !audioFormats.includes(selectedOutputFormat) &&
    !selectedOutputFormat.startsWith("archive-")
  ) {
    alert("Audio files can only be converted to audio formats or included in an archive.");
    return;
  }

  const isArchiveCreate =
    selectedOutputFormat === "archive-zip" || selectedOutputFormat === "archive-tar";
  const isArchiveExtract = selectedOutputFormat === "archive-extract";
  const isArchivePreview = selectedOutputFormat === "archive-preview";

  if (isArchiveCreate || isArchiveExtract || isArchivePreview) {
    const filesWithPaths = selectedFiles.filter(
      (file): file is SelectedFile & { path: string } =>
        typeof file.path === "string" && file.path.length > 0
    );
    if (filesWithPaths.length === 0) {
      alert("Please add files using Browse Files or drag and drop.");
      return;
    }

    if (isArchiveCreate) {
      const inputs = filesWithPaths.map((file) => file.path);
      filesWithPaths.forEach((file) => updateFileStatus(file.id, "converting"));
      updateQueue();
      try {
        const format = selectedOutputFormat === "archive-zip" ? "zip" : "tar";
        const outputPath = await invoke<string>("create_archive", {
          inputPaths: inputs,
          archiveFormat: format
        });
        filesWithPaths.forEach((file) => updateFileStatus(file.id, "completed", outputPath));
        addToHistory({
          fileName: `${filesWithPaths.length} file(s)`,
          outputFormat: format,
          outputPath
        });
        alert(`${format.toUpperCase()} archive created:\n${outputPath}`);
      } catch (error) {
        filesWithPaths.forEach((file) => updateFileStatus(file.id, "failed", null, String(error)));
        alert(`Could not create archive: ${String(error)}`);
      }
      updateQueue();
      return;
    }

    const supportedArchives = filesWithPaths.filter((file) =>
      /\.(zip|tar)$/i.test(file.name)
    );
    if (supportedArchives.length === 0) {
      alert("Select at least one ZIP or TAR archive.");
      return;
    }

    if (isArchivePreview) {
      if (supportedArchives.length !== 1) {
        alert("Select exactly one ZIP or TAR archive to preview.");
        return;
      }
      await previewArchive(supportedArchives[0]);
      return;
    }

    for (const file of supportedArchives) {
      updateFileStatus(file.id, "converting");
    }
    updateQueue();
    const summaries: string[] = [];
    for (const file of supportedArchives) {
      try {
        const outputPath = await invoke<string>("extract_archive", {
          inputPath: file.path
        });
        updateFileStatus(file.id, "completed", outputPath);
        const format = file.name.toLowerCase().endsWith(".zip") ? "zip" : "tar";
        addToHistory({
          fileName: file.name,
          outputFormat: format,
          outputPath
        });
        summaries.push(`${file.name}: extracted to ${outputPath}`);
      } catch (error) {
        updateFileStatus(file.id, "failed", null, String(error));
        summaries.push(`${file.name}: Failed — ${String(error)}`);
      }
      updateQueue();
    }
    alert(`Archive extraction finished:\n\n${summaries.join("\n\n")}`);
    return;
  }

  const isCombinedPdf = selectedOutputFormat === "pdf-combined";
  const isOptimizePdf = selectedOutputFormat === "pdf-optimize";
  const outputFormat = isCombinedPdf ? "pdf" : selectedOutputFormat;

  const validFormats = [
    "png",
    "jpg",
    "webp",
    "avif",
    "heic",
    "bmp",
    "gif",
    "tiff",
    "ico",
    "pdf",
    "pdf-optimize",
    "pdf-doc",
    "html",
    "docx",
    "txt",
    "mp3",
    "wav",
    "flac",
    "aac",
    "ogg"
  ];
  if (!validFormats.includes(outputFormat)) {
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

  if (audioFormats.includes(outputFormat)) {
    const audioFiles = filesWithPaths.filter((file) => isAudioFileName(file.name));
    if (audioFiles.length === 0) {
      alert("Please add at least one MP3, WAV, FLAC, AAC, or OGG audio file.");
      return;
    }

    audioFiles.forEach((file) => updateFileStatus(file.id, "converting"));
    updateQueue();

    let successful = 0;
    let failed = 0;
    const summaries: string[] = [];
    for (const file of audioFiles) {
      try {
        const outputPath = await invoke<string>("convert_audio", {
          inputPath: file.path,
          outputFormat,
          bitrateKbps: Number(audioBitrate.value)
        });
        updateFileStatus(file.id, "completed", outputPath);
        addToHistory({
          fileName: file.name,
          outputFormat,
          outputPath
        });
        summaries.push(`${file.name} → ${outputPath}`);
        successful++;
      } catch (error) {
        updateFileStatus(file.id, "failed", null, String(error));
        summaries.push(`${file.name}: Failed — ${String(error)}`);
        failed++;
      }
      updateQueue();
    }

    alert(
      `Audio conversion finished!\n\nSuccessful: ${successful}\nFailed: ${failed}\n\n${summaries.join("\n\n")}`
    );
    return;
  }

  // 1. Milestones 4.4 & 4.5 — Text, Web & Office Documents
  const textWebFormats = ["pdf-doc", "html", "docx", "txt"];
  if (textWebFormats.includes(selectedOutputFormat)) {
    const targetExt =
      selectedOutputFormat === "pdf-doc" ? "pdf" : selectedOutputFormat;

    for (const file of filesWithPaths) {
      updateFileStatus(file.id, "converting");
    }
    updateQueue();

    let successful = 0;
    let failed = 0;
    const summaries: string[] = [];

    for (const file of filesWithPaths) {
      try {
        const result = await invoke<TextWebConvertResult>("convert_text_or_web", {
          inputPath: file.path,
          outputFormat: targetExt
        });

        updateFileStatus(file.id, "completed", result.outputPath);
        addToHistory({
          fileName: file.name,
          outputFormat: targetExt,
          outputPath: result.outputPath
        });

        const note = result.warning ? `\nNote: ${result.warning}` : "";
        summaries.push(`${file.name} → ${result.outputPath}${note}`);
        successful++;
      } catch (error) {
        updateFileStatus(file.id, "failed", null, String(error));
        summaries.push(`${file.name}: Failed — ${String(error)}`);
        failed++;
      }
      updateQueue();
    }

    alert(
      `Document conversion finished!\n\nSuccessful: ${successful}\nFailed: ${failed}\n\n${summaries.join(
        "\n\n"
      )}`
    );
    return;
  }

  // 2. PDF Optimization Flow
  if (isOptimizePdf) {
    const pdfFiles = filesWithPaths.filter((file) =>
      file.name.toLowerCase().endsWith(".pdf")
    );
    if (pdfFiles.length === 0) {
      alert("Please add at least one PDF file to optimize.");
      return;
    }

    for (const file of pdfFiles) {
      updateFileStatus(file.id, "converting");
    }
    updateQueue();

    let successful = 0;
    let failed = 0;
    const summaries: string[] = [];

    for (const file of pdfFiles) {
      try {
        const result = await invoke<PdfOptimizeResult>("optimize_pdf", {
          inputPath: file.path,
          options: {
            preset: pdfOptPreset.value,
            stripMetadata: pdfOptStripMeta.value === "true"
          }
        });

        updateFileStatus(file.id, "completed", result.outputPath);
        addToHistory({
          fileName: file.name,
          outputFormat: "pdf",
          outputPath: result.outputPath
        });

        const reduction =
          result.originalBytes > 0
            ? Math.round(
                (1 - result.optimizedBytes / result.originalBytes) * 100
              )
            : 0;
        const deltaLabel =
          reduction >= 0 ? `-${reduction}%` : `+${Math.abs(reduction)}%`;

        summaries.push(
          `${file.name}: ${formatByteSize(result.originalBytes)} → ${formatByteSize(
            result.optimizedBytes
          )} (${deltaLabel}, ${result.imagesRecompressed} image(s) recompressed)\nSaved to: ${result.outputPath}`
        );
        successful++;
      } catch (error) {
        updateFileStatus(file.id, "failed", null, String(error));
        summaries.push(`${file.name}: Failed — ${String(error)}`);
        failed++;
      }
      updateQueue();
    }

    alert(
      `PDF Optimization finished!\n\nSuccessful: ${successful}\nFailed: ${failed}\n\n${summaries.join(
        "\n\n"
      )}`
    );
    return;
  }

  // 3. Images-to-PDF Flow
  if (outputFormat === "pdf") {
    const imageFiles = filesWithPaths.filter(
      (file) => !file.name.toLowerCase().endsWith(".pdf")
    );
    if (imageFiles.length === 0) {
      alert("Select at least one image file to convert to PDF.");
      return;
    }
    const options = getPdfOptions();
    if (!options) return;
    if (isCombinedPdf) {
      await convertToCombinedPdf(imageFiles, options);
    } else {
      await convertToSeparatePdfs(imageFiles, options);
    }
    return;
  }

  // 4. Same-format warning (for non-PDF image files)
  const normalizedOutputFormat =
    outputFormat.toLowerCase() === "jpeg" ? "jpg" : outputFormat.toLowerCase();

  const sameFormatFiles = filesWithPaths.filter((file) => {
    const fileExtension = file.name.split(".").pop()?.toLowerCase();
    if (fileExtension === "pdf") return false;
    const normalizedFileExtension =
      fileExtension === "jpeg"
        ? "jpg"
        : fileExtension === "heif"
          ? "heic"
          : fileExtension;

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

  // 5. Standard Image Conversion & PDF-to-Images Flow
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
      if (file.name.toLowerCase().endsWith(".pdf")) {
        const result = await invoke<PdfToImagesResult>("convert_pdf_to_images", {
          inputPath: file.path,
          options: {
            outputFormat,
            dpi: Number(pdfRenderDpi.value)
          }
        });

        const firstImagePath = result.savedPaths[0] || result.outputDir;
        updateFileStatus(file.id, "completed", firstImagePath);
        addToHistory({
          fileName: `${file.name} (${result.pageCount} pages)`,
          outputFormat,
          outputPath: firstImagePath
        });
        savedPaths.push(`${result.outputDir} (${result.pageCount} page(s))`);
        successful++;
      } else {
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
      }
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