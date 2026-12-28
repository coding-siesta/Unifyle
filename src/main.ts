import { ask } from "@tauri-apps/plugin-dialog";
import { invoke } from "@tauri-apps/api/core";
import "./styles.css";

import {
  addDroppedPaths,
  getSelectedFiles,
  updateFileStatus,
  addToHistory,
  clearQueue,
  setAllFileOutputFormats
} from "./services/fileService";

import { initTheme, setTheme, type ThemeMode } from "./services/themeservice";
import { renderFiles } from "./components/fileQueue";
import { setupHistoryView } from "./components/historyView";
import { setupOutputFormatMenu } from "./components/outputFormatMenu";
import { setupUploadArea } from "./components/uploadArea";
import { escapeHTML } from "./utils/formatters";
import {
  getCommonSupportedFormats,
  getSupportedFormatsForFile
} from "./utils/fileFormats";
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
        <button
          class="nav-item"
          id="help-nav"
          type="button"
          aria-haspopup="dialog"
          aria-controls="help-dialog"
        >
          <span>?</span> Help
        </button>
      </nav>

      <details class="supported-formats">
        <summary>Supported formats</summary>
        <div>
          <div class="supported-format-category">
            <span class="supported-format-icon document" aria-hidden="true">▤</span>
            <div><strong>Documents</strong><span>PDF, DOCX, MD, HTML, TXT</span></div>
          </div>
          <div class="supported-format-category">
            <span class="supported-format-icon image" aria-hidden="true">▧</span>
            <div><strong>Images</strong><span>PNG, JPG, WEBP, AVIF, HEIC, BMP, GIF, TIFF, ICO</span></div>
          </div>
          <div class="supported-format-category">
            <span class="supported-format-icon audio" aria-hidden="true">♫</span>
            <div><strong>Audio</strong><span>MP3, WAV, FLAC, AAC, OGG</span></div>
          </div>
          <div class="supported-format-category">
            <span class="supported-format-icon video" aria-hidden="true">▶</span>
            <div><strong>Video</strong><span>MP4, MKV, MOV, AVI, WEBM</span></div>
          </div>
          <div class="supported-format-category">
            <span class="supported-format-icon archive" aria-hidden="true">▣</span>
            <div><strong>Archives</strong><span>ZIP, TAR</span></div>
          </div>
        </div>
      </details>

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

        <section class="output-control top-output-control">
          <div class="top-output-row">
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
                <option value="" hidden>Choose per file</option>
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
                <optgroup label="Video conversion">
                  <option value="mp4">MP4</option>
                  <option value="mkv">MKV</option>
                  <option value="mov">MOV</option>
                  <option value="avi">AVI</option>
                  <option value="webm">WEBM</option>
                  <option value="video-extract-audio">Extract audio</option>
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

            <div class="queue-actions">
              <button class="primary-button" id="clear-queue-button" disabled>
                Clear Queue
              </button>

              <button class="convert-button" id="convert-button" disabled>
                Convert Files →
              </button>
            </div>
          </div>
          <p id="output-format-hint" class="output-format-hint" aria-live="polite"></p>
          <p
            id="audio-dependency-notice"
            class="output-format-hint"
            role="status"
            aria-live="polite"
            hidden
          ></p>
        </section>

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

          <div id="queue-activity" class="queue-activity" role="status" aria-live="polite" hidden>
            <span class="queue-activity-spinner" aria-hidden="true"></span>
            <div class="queue-activity-copy">
              <strong id="queue-activity-title"></strong>
              <span id="queue-activity-hint"></span>
            </div>
            <span id="queue-activity-count" class="queue-activity-count"></span>
          </div>

          <div id="file-list" class="file-list">
            <div class="empty-state">
              <div class="empty-icon">▤</div>
              <p>No files added yet</p>
              <span>Your selected files will appear here.</span>
            </div>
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

          <section id="video-settings" class="pdf-settings" hidden>
            <h3>Video settings</h3>
            <div class="pdf-settings-grid">
              <div class="pdf-setting">
                <label for="video-resolution">Maximum resolution</label>
                <select id="video-resolution">
                  <option value="original" selected>Original (no scaling)</option>
                  <option value="480">480p</option>
                  <option value="720">720p</option>
                  <option value="1080">1080p</option>
                  <option value="1440">1440p</option>
                  <option value="2160">2160p (4K)</option>
                </select>
              </div>
              <div class="pdf-setting">
                <label for="video-quality">Quality</label>
                <select id="video-quality">
                  <option value="high">High quality (larger file)</option>
                  <option value="medium" selected>Balanced</option>
                  <option value="low">Smaller file</option>
                </select>
              </div>
            </div>
            <p class="audio-setting-hint">Resolution is a maximum height; smaller videos are not enlarged.</p>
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
            <h3 id="audio-settings-title">Audio settings</h3>
            <div class="pdf-settings-grid">
              <div id="audio-extract-format-control" class="pdf-setting" hidden>
                <label for="audio-extract-format">Output audio format</label>
                <select id="audio-extract-format">
                  <option value="mp3" selected>MP3</option>
                  <option value="wav">WAV</option>
                  <option value="flac">FLAC</option>
                  <option value="aac">AAC</option>
                  <option value="ogg">OGG (Vorbis)</option>
                </select>
              </div>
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
        <button id="output-format-dialog-close" class="output-format-dialog-close" type="button" aria-label="Done">Done</button>
      </header>
      <div id="output-format-categories" class="output-format-categories" role="tablist" aria-label="File categories"></div>
      <section class="output-format-panel" role="tabpanel">
        <h3 id="output-format-category-title"></h3>
        <div id="output-format-options" class="output-format-options" role="listbox" aria-label="Available actions"></div>
      </section>
    </div>
  </dialog>

  <dialog id="help-dialog" class="help-dialog" aria-labelledby="help-dialog-title">
    <div class="help-dialog-content">
      <header class="help-dialog-header">
        <div>
          <p class="eyebrow">QUICK GUIDE</p>
          <h2 id="help-dialog-title">How to use Unifyle</h2>
        </div>
        <button id="help-dialog-close" class="help-dialog-close" type="button" aria-label="Close help">Close</button>
      </header>

      <div class="help-guide">
        <section class="help-guide-step">
          <span class="help-guide-number" aria-hidden="true">1</span>
          <div>
            <h3>Add files</h3>
            <p>Drag files into the upload area or browse your computer. You can add one file or several files of different types.</p>
          </div>
        </section>

        <section class="help-guide-step">
          <span class="help-guide-number" aria-hidden="true">2</span>
          <div>
            <h3>Choose output formats</h3>
            <p>Use the top format selector to set the same output for all compatible files. You can also change the format on each file in the queue.</p>
          </div>
        </section>

        <section class="help-guide-step">
          <span class="help-guide-number" aria-hidden="true">3</span>
          <div>
            <h3>Convert and review</h3>
            <p>Choose Convert Files to start. Conversion results appear in History, where you can find and open saved files.</p>
          </div>
        </section>
      </div>

      <section class="help-batch-note">
        <h3>One queue for single and batch conversion</h3>
        <p>There is no need to switch modes. Add one file for a single conversion, or add multiple files for a batch. Mixed file types are supported, and each queue row can use a different output format.</p>
      </section>

      <footer class="help-dialog-footer">
        <button id="help-converter-button" class="help-link-button" type="button">Go to Converter</button>
        <button id="help-history-button" class="help-link-button" type="button">View History</button>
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
const helpNav = document.querySelector<HTMLButtonElement>("#help-nav")!;
const converterView = document.querySelector<HTMLElement>("#converter-view")!;
const historyView = document.querySelector<HTMLElement>("#history-view")!;
const breadcrumb = document.querySelector<HTMLSpanElement>("#breadcrumb")!;
const helpDialog = document.querySelector<HTMLDialogElement>("#help-dialog")!;
const helpDialogClose =
  document.querySelector<HTMLButtonElement>("#help-dialog-close")!;
const helpConverterButton =
  document.querySelector<HTMLButtonElement>("#help-converter-button")!;
const helpHistoryButton =
  document.querySelector<HTMLButtonElement>("#help-history-button")!;
const renderHistory = setupHistoryView({
  historyList: document.querySelector<HTMLDivElement>("#history-list")!,
  historySearch: document.querySelector<HTMLInputElement>("#history-search")!,
  historyFormatFilter:
    document.querySelector<HTMLSelectElement>("#history-format-filter")!,
  clearHistoryButton:
    document.querySelector<HTMLButtonElement>("#clear-history-button")!
});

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
const outputFormatHint =
  document.querySelector<HTMLParagraphElement>("#output-format-hint")!;
const audioDependencyNotice =
  document.querySelector<HTMLParagraphElement>("#audio-dependency-notice")!;
const syncOutputFormatMenu = setupOutputFormatMenu({
  select: outputFormatSelect,
  trigger: document.querySelector<HTMLButtonElement>("#output-format-trigger")!,
  current: document.querySelector<HTMLSpanElement>("#output-format-current")!,
  dialog: document.querySelector<HTMLDialogElement>("#output-format-dialog")!,
  categories: document.querySelector<HTMLDivElement>("#output-format-categories")!,
  categoryTitle:
    document.querySelector<HTMLHeadingElement>("#output-format-category-title")!,
  options: document.querySelector<HTMLDivElement>("#output-format-options")!,
  closeButton:
    document.querySelector<HTMLButtonElement>("#output-format-dialog-close")!
});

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
const audioSettingsTitle = document.querySelector<HTMLHeadingElement>("#audio-settings-title")!;
const audioExtractFormatControl =
  document.querySelector<HTMLElement>("#audio-extract-format-control")!;
const audioExtractFormat =
  document.querySelector<HTMLSelectElement>("#audio-extract-format")!;
const audioBitrate = document.querySelector<HTMLSelectElement>("#audio-bitrate")!;
const audioBitrateHint =
  document.querySelector<HTMLParagraphElement>("#audio-bitrate-hint")!;
const videoSettings = document.querySelector<HTMLElement>("#video-settings")!;
const videoResolution = document.querySelector<HTMLSelectElement>("#video-resolution")!;
const videoQuality = document.querySelector<HTMLSelectElement>("#video-quality")!;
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
  clearQueueButton,
  activity: document.querySelector<HTMLDivElement>("#queue-activity")!,
  activityTitle: document.querySelector<HTMLElement>("#queue-activity-title")!,
  activityHint: document.querySelector<HTMLElement>("#queue-activity-hint")!,
  activityCount: document.querySelector<HTMLElement>("#queue-activity-count")!,
  outputFormatSelect
};

const audioFormats = ["mp3", "wav", "flac", "aac", "ogg"];
const videoFormats = ["mp4", "mkv", "mov", "avi", "webm"];
const videoActions = [...videoFormats, "video-extract-audio"];

function isAudioFileName(name: string): boolean {
  return /\.(mp3|wav|flac|aac|ogg)$/i.test(name);
}

function isVideoFileName(name: string): boolean {
  return /\.(mp4|mkv|mov|avi|webm)$/i.test(name);
}

function hasPdfFilesInQueue(): boolean {
  return getSelectedFiles().some((file) => file.name.toLowerCase().endsWith(".pdf"));
}

function updatePdfSettingsVisibility(): void {
  const selectedFormat = outputFormatSelect.value;
  const isAudioFormat = ["mp3", "wav", "flac", "aac", "ogg"].includes(selectedFormat);
  const isAudioExtraction = selectedFormat === "video-extract-audio";
  const selectedAudioFormat = isAudioExtraction ? audioExtractFormat.value : selectedFormat;
  const isLosslessAudio = selectedAudioFormat === "wav" || selectedAudioFormat === "flac";
  const isVideoFormat = videoFormats.includes(selectedFormat);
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
  audioSettings.hidden = !isAudioFormat && !isAudioExtraction;
  audioSettingsTitle.textContent = isAudioExtraction
    ? "Audio extraction settings"
    : "Audio settings";
  audioExtractFormatControl.hidden = !isAudioExtraction;
  audioBitrate.disabled = isLosslessAudio;
  audioBitrateHint.textContent = isLosslessAudio
    ? `Bitrate selection does not apply to lossless ${selectedAudioFormat.toUpperCase()} audio.`
    : "Used for MP3, AAC, and OGG output.";
  videoSettings.hidden = !isVideoFormat;

  if (isAudioExtraction) {
    convertButton.textContent = "Extract Audio →";
  } else if (isVideoFormat) {
    convertButton.textContent = "Convert Video →";
  } else if (isAudioFormat) {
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
  const hasVideoFiles = getSelectedFiles().some((file) => isVideoFileName(file.name));
  outputFormatHint.textContent = hasAudioFiles && hasVideoFiles
    ? `Audio and video files cannot be converted together; choose an archive action. ${formatHint}`
    : hasAudioFiles
      ? `Audio files can only be converted to audio formats or included in an archive. ${formatHint}`
      : hasVideoFiles
        ? `Video files can only be converted to video formats, have audio extracted, or be included in an archive. ${formatHint}`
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
    mp4: "Convert supported video files to MP4 (H.264/AAC).",
    mkv: "Convert supported video files to MKV (H.264/AAC).",
    mov: "Convert supported video files to MOV (H.264/AAC).",
    avi: "Convert supported video files to AVI (MPEG-4/MP3).",
    webm: "Convert supported video files to WEBM (VP9/Opus).",
    "video-extract-audio": "Extract the audio track from video files.",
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
  const selectedFiles = getSelectedFiles();
  const commonFormats =
    selectedFiles.length > 0
      ? new Set(getCommonSupportedFormats(selectedFiles.map((file) => file.name)))
      : null;
  outputFormatSelect.querySelectorAll<HTMLOptionElement>("option").forEach((option) => {
    const allowedByInput =
      option.value === "" || commonFormats === null || commonFormats.has(option.value);
    option.disabled =
      !allowedByInput || option.dataset.unsupported === "true";
  });
  if (outputFormatSelect.selectedOptions[0]?.disabled) {
    const firstEnabledOption = Array.from(outputFormatSelect.options).find(
      (option) => !option.disabled
    );
    outputFormatSelect.value = firstEnabledOption?.value ?? "";
  }

  renderFiles(queueElements, getSelectedFiles());
  updatePdfSettingsVisibility();
}

function getConversionHint(file: SelectedFile, targetFormat: string): string {
  const inputExtension = file.name.split(".").pop()?.toLowerCase() ?? "file";

  if (targetFormat === "video-extract-audio") {
    const format = audioExtractFormat.value.toUpperCase();
    const bitrate = ["wav", "flac"].includes(audioExtractFormat.value)
      ? "lossless"
      : `${audioBitrate.value} kbps`;
    return `Extracting ${format} audio from video · ${bitrate}`;
  }
  if (videoFormats.includes(targetFormat)) {
    const resolution =
      videoResolution.value === "original"
        ? "original resolution"
        : `up to ${videoResolution.value}p`;
    return `Converting video to ${targetFormat.toUpperCase()} · ${resolution} · ${videoQuality.value} quality`;
  }
  if (audioFormats.includes(targetFormat)) {
    const quality = ["wav", "flac"].includes(targetFormat)
      ? "lossless"
      : `${audioBitrate.value} kbps`;
    return `Converting audio to ${targetFormat.toUpperCase()} · ${quality}`;
  }
  if (targetFormat === "pdf-optimize") {
    const preset = pdfOptPreset.selectedOptions[0]?.textContent?.trim() ?? "selected quality";
    return `Optimizing PDF · ${preset}`;
  }
  if (targetFormat === "pdf-combined" || targetFormat === "pdf") {
    return inputExtension === "pdf"
      ? `Rendering PDF pages as ${outputFormatSelect.value.toUpperCase()} at ${pdfRenderDpi.value} DPI`
      : targetFormat === "pdf-combined"
        ? "Preparing combined PDF preview from images"
        : "Preparing PDF preview from image";
  }
  if (
    inputExtension === "pdf" &&
    ["png", "jpg", "webp", "avif", "heic", "bmp", "tiff"].includes(targetFormat)
  ) {
    return `Rendering PDF pages as ${targetFormat.toUpperCase()} at ${pdfRenderDpi.value} DPI`;
  }
  if (targetFormat === "pdf-doc" || ["html", "docx", "txt"].includes(targetFormat)) {
    const output = targetFormat === "pdf-doc" ? "PDF" : targetFormat.toUpperCase();
    return `Converting ${inputExtension.toUpperCase()} document to ${output}`;
  }
  if (targetFormat.startsWith("archive-")) {
    if (targetFormat === "archive-extract") {
      return `Extracting ${inputExtension.toUpperCase()} archive contents`;
    }
    return targetFormat === "archive-zip" ? "Creating ZIP archive" : "Creating TAR archive";
  }
  return `Converting image to ${targetFormat.toUpperCase()}`;
}

function queueFilesForConversion(files: SelectedFile[], targetFormat: string): void {
  files.forEach((file) =>
    updateFileStatus(
      file.id,
      "queued",
      null,
      null,
      getConversionHint(file, targetFormat)
    )
  );
  updateQueue();
}

function startFileConversion(file: SelectedFile, targetFormat: string): void {
  const progressHint =
    getSelectedFiles().find((queuedFile) => queuedFile.id === file.id)?.progressHint ??
    getConversionHint(file, targetFormat);
  updateFileStatus(
    file.id,
    "converting",
    null,
    null,
    progressHint
  );
  updateQueue();
}

async function checkFfmpegAvailability(): Promise<void> {
  try {
    const status = await invoke<{
      available: boolean;
      encoders: string[];
      error: string | null;
    }>("get_ffmpeg_status");
    const encoders = new Set(status.encoders.map((encoder) => encoder.toLowerCase()));
    const requiredEncoders: Record<string, string[]> = {
      mp3: ["libmp3lame"],
      wav: ["pcm_s16le"],
      flac: ["flac"],
      aac: ["aac"],
      ogg: ["libvorbis"],
      mp4: ["libx264", "aac"],
      mkv: ["libx264", "aac"],
      mov: ["libx264", "aac"],
      avi: ["mpeg4", "libmp3lame"],
      webm: ["libvpx-vp9", "libopus"],
      "video-extract-audio": []
    };

    for (const format of [...audioFormats, ...videoActions]) {
      const option = outputFormatSelect.querySelector<HTMLOptionElement>(
        `option[value="${format}"]`
      );
      if (!option) continue;

      const missing = status.available
        ? (requiredEncoders[format] ?? []).filter(
            (encoder) => !encoders.has(encoder)
          )
        : ["FFmpeg"];

      if (missing.length > 0) {
        option.dataset.unsupported = "true";
        option.title = `Unavailable: missing ${missing.join(", ")}`;
      } else {
        option.removeAttribute("data-unsupported");
        option.removeAttribute("title");
      }
    }

    const unsupportedOptions = [...audioFormats, ...videoActions].filter(
      (format) =>
        outputFormatSelect.querySelector<HTMLOptionElement>(
          `option[value="${format}"]`
        )?.dataset.unsupported === "true"
    );

    audioDependencyNotice.hidden = status.available && unsupportedOptions.length === 0;
    if (!status.available) {
      audioDependencyNotice.textContent =
        status.error ??
        "FFmpeg is unavailable. Install FFmpeg and make sure it is on PATH, then restart Unifyle.";
    } else if (unsupportedOptions.length > 0) {
      audioDependencyNotice.textContent =
        "FFmpeg is available, but some formats require encoders that are missing from this build. Unsupported options are disabled.";
    }
  } catch (error) {
    audioDependencyNotice.hidden = false;
    audioDependencyNotice.textContent =
      `Could not check FFmpeg availability: ${String(error)}. Audio and video conversion may not work.`;
    console.error("Could not check FFmpeg availability:", error);
  }

  updateQueue();
}

outputFormatSelect.addEventListener("change", () => {
  if (outputFormatSelect.value) {
    setAllFileOutputFormats(outputFormatSelect.value);
  }
  updatePdfSettingsVisibility();
  renderFiles(queueElements, getSelectedFiles());
});
audioExtractFormat.addEventListener("change", updatePdfSettingsVisibility);
updatePdfSettingsVisibility();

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

helpNav.addEventListener("click", () => {
  helpDialog.showModal();
});

helpDialogClose.addEventListener("click", () => {
  helpDialog.close();
});

helpDialog.addEventListener("click", (event) => {
  if (event.target === helpDialog) {
    helpDialog.close();
  }
});

helpConverterButton.addEventListener("click", () => {
  helpDialog.close();
  converterNav.click();
});

helpHistoryButton.addEventListener("click", () => {
  helpDialog.close();
  historyNav.click();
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
void checkFfmpegAvailability();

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
  const previewFormat = combined ? "pdf-combined" : "pdf";
  queueFilesForConversion(files, previewFormat);
  files.forEach((file) => startFileConversion(file, previewFormat));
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
    files.forEach((file) => updateFileStatus(file.id, "ready"));
  } catch (error) {
    pdfPreviewSummary.textContent = `Could not prepare PDF preview: ${String(error)}`;
    console.error("Could not prepare PDF preview:", error);
    files.forEach((file) =>
      updateFileStatus(file.id, "failed", null, `Could not prepare PDF preview: ${String(error)}`)
    );
  }

  updateQueue();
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
  const saveHint = preview.combined
    ? "Saving the combined PDF output"
    : "Saving separate PDF outputs";
  preview.files.forEach((file) =>
    updateFileStatus(file.id, "converting", null, null, saveHint)
  );
  updateQueue();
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
    preview.files.forEach((file) => updateFileStatus(file.id, "ready"));
    updateQueue();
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

function getEffectiveOutputFormat(file: SelectedFile, fallback: string): string {
  if (file.outputFormat) return file.outputFormat;
  const supportedFormats = getSupportedFormatsForFile(file.name);
  return supportedFormats.includes(fallback)
    ? fallback
    : supportedFormats[0] ?? "";
}

async function convertFilesIndividually(
  files: Array<SelectedFile & { path: string }>,
  fallbackFormat: string
): Promise<void> {
  const pdfFiles: Array<SelectedFile & { path: string }> = [];
  const pdfCombinedFiles: Array<SelectedFile & { path: string }> = [];
  let successful = 0;
  let failed = 0;
  const summaries: string[] = [];

  for (const file of files) {
    const targetFormat = getEffectiveOutputFormat(file, fallbackFormat);
    if (targetFormat === "pdf" || targetFormat === "pdf-combined") {
      (targetFormat === "pdf" ? pdfFiles : pdfCombinedFiles).push(file);
      continue;
    }

    queueFilesForConversion([file], targetFormat);
    startFileConversion(file, targetFormat);

    try {
      let outputPath: string;
      let historyFormat = targetFormat;

      if (audioFormats.includes(targetFormat)) {
        outputPath = await invoke<string>("convert_audio", {
          inputPath: file.path,
          outputFormat: targetFormat,
          bitrateKbps: Number(audioBitrate.value)
        });
      } else if (videoFormats.includes(targetFormat)) {
        outputPath = await invoke<string>("convert_video", {
          inputPath: file.path,
          outputFormat: targetFormat,
          resolution: videoResolution.value,
          quality: videoQuality.value
        });
      } else if (targetFormat === "video-extract-audio") {
        historyFormat = audioExtractFormat.value;
        outputPath = await invoke<string>("extract_audio_from_video", {
          inputPath: file.path,
          outputFormat: historyFormat,
          bitrateKbps: Number(audioBitrate.value)
        });
      } else if (["pdf-doc", "html", "docx", "txt"].includes(targetFormat)) {
        historyFormat = targetFormat === "pdf-doc" ? "pdf" : targetFormat;
        const result = await invoke<TextWebConvertResult>("convert_text_or_web", {
          inputPath: file.path,
          outputFormat: historyFormat
        });
        outputPath = result.outputPath;
      } else if (targetFormat === "pdf-optimize") {
        const result = await invoke<PdfOptimizeResult>("optimize_pdf", {
          inputPath: file.path,
          options: {
            preset: pdfOptPreset.value,
            stripMetadata: pdfOptStripMeta.value === "true"
          }
        });
        outputPath = result.outputPath;
        historyFormat = "pdf";
      } else if (targetFormat === "archive-zip" || targetFormat === "archive-tar") {
        historyFormat = targetFormat === "archive-zip" ? "zip" : "tar";
        outputPath = await invoke<string>("create_archive", {
          inputPaths: [file.path],
          archiveFormat: historyFormat
        });
      } else if (targetFormat === "archive-extract") {
        outputPath = await invoke<string>("extract_archive", {
          inputPath: file.path
        });
        historyFormat = file.name.toLowerCase().endsWith(".zip") ? "zip" : "tar";
      } else if (targetFormat === "archive-preview") {
        await previewArchive(file);
        successful++;
        summaries.push(`${file.name}: archive preview opened`);
        updateQueue();
        continue;
      } else if (getSupportedFormatsForFile(file.name).includes(targetFormat)) {
        if (file.name.toLowerCase().endsWith(".pdf")) {
          const result = await invoke<PdfToImagesResult>("convert_pdf_to_images", {
            inputPath: file.path,
            options: {
              outputFormat: targetFormat,
              dpi: Number(pdfRenderDpi.value)
            }
          });
          outputPath = result.savedPaths[0] || result.outputDir;
        } else {
          outputPath = await invoke<string>("convert_image", {
            inputPath: file.path,
            outputFormat: targetFormat
          });
        }
      } else {
        throw new Error(`Unsupported conversion for ${file.name}: ${targetFormat}`);
      }

      updateFileStatus(file.id, "completed", outputPath);
      addToHistory({
        fileName: file.name,
        outputFormat: historyFormat,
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

  const pdfOptions = pdfFiles.length > 0 || pdfCombinedFiles.length > 0
    ? getPdfOptions()
    : null;
  if (pdfOptions) {
    if (pdfFiles.length > 0) {
      await convertToSeparatePdfs(pdfFiles, pdfOptions);
    }
    if (pdfCombinedFiles.length > 0) {
      await convertToCombinedPdf(pdfCombinedFiles, pdfOptions);
    }
  }

  const title =
    successful === 0 && failed > 0
      ? "Conversion failed"
      : failed > 0
        ? "Conversion completed with errors"
        : "Conversion complete";
  alert(
    `${title}\n\nSuccessful: ${successful}\nFailed: ${failed}\n\n${summaries.join("\n\n")}`
  );
}

// Handle conversion & document tools
convertButton.addEventListener("click", async () => {
  const selectedFiles = getSelectedFiles();
  const targetFormats = selectedFiles.map((file) =>
    getEffectiveOutputFormat(file, outputFormatSelect.value)
  );
  const selectedOutputFormat =
    targetFormats.length > 0 ? targetFormats[0] : outputFormatSelect.value;
  const selectedFilesWithPaths = selectedFiles.filter(
    (file): file is SelectedFile & { path: string } =>
      typeof file.path === "string" && file.path.length > 0
  );

  if (
    targetFormats.length > 1 &&
    targetFormats.some((format) => format !== targetFormats[0])
  ) {
    await convertFilesIndividually(selectedFilesWithPaths, outputFormatSelect.value);
    return;
  }
  const hasAudioFiles = selectedFiles.some((file) => isAudioFileName(file.name));
  const hasVideoFiles = selectedFiles.some((file) => isVideoFileName(file.name));
  if (hasAudioFiles && hasVideoFiles && !selectedOutputFormat.startsWith("archive-")) {
    alert("Audio and video files cannot be converted together. Choose an archive action or remove one file type.");
    return;
  }
  if (
    hasAudioFiles &&
    !audioFormats.includes(selectedOutputFormat) &&
    !selectedOutputFormat.startsWith("archive-")
  ) {
    alert("Audio files can only be converted to audio formats or included in an archive.");
    return;
  }
  if (
    hasVideoFiles &&
    !hasAudioFiles &&
    !videoActions.includes(selectedOutputFormat) &&
    !selectedOutputFormat.startsWith("archive-")
  ) {
    alert("Video files can only be converted to video formats, have audio extracted, or be included in an archive.");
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
      const format = selectedOutputFormat === "archive-zip" ? "zip" : "tar";
      filesWithPaths.forEach((file) =>
        updateFileStatus(
          file.id,
          "converting",
          null,
          null,
          `Creating ${format.toUpperCase()} archive from selected files`
        )
      );
      updateQueue();
      try {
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

    queueFilesForConversion(supportedArchives, selectedOutputFormat);
    const summaries: string[] = [];
    for (const file of supportedArchives) {
      startFileConversion(file, selectedOutputFormat);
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
    "ogg",
    ...videoFormats,
    "video-extract-audio"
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

  if (videoActions.includes(outputFormat)) {
    const videoFiles = filesWithPaths.filter((file) => isVideoFileName(file.name));
    if (videoFiles.length === 0) {
      alert("Please add at least one MP4, MKV, MOV, AVI, or WEBM video file.");
      return;
    }

    queueFilesForConversion(videoFiles, outputFormat);

    const extractingAudio = outputFormat === "video-extract-audio";
    const extractedFormat = audioExtractFormat.value;
    let successful = 0;
    let failed = 0;
    const summaries: string[] = [];
    for (const file of videoFiles) {
      startFileConversion(file, outputFormat);
      try {
        const outputPath = extractingAudio
          ? await invoke<string>("extract_audio_from_video", {
              inputPath: file.path,
              outputFormat: extractedFormat,
              bitrateKbps: Number(audioBitrate.value)
            })
          : await invoke<string>("convert_video", {
              inputPath: file.path,
              outputFormat,
              resolution: videoResolution.value,
              quality: videoQuality.value
            });
        const resultFormat = extractingAudio ? extractedFormat : outputFormat;
        updateFileStatus(file.id, "completed", outputPath);
        addToHistory({
          fileName: file.name,
          outputFormat: resultFormat,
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

    const operation = extractingAudio ? "Audio extraction" : "Video conversion";
    alert(
      `${operation} finished!\n\nSuccessful: ${successful}\nFailed: ${failed}\n\n${summaries.join("\n\n")}`
    );
    return;
  }

  if (audioFormats.includes(outputFormat)) {
    const audioFiles = filesWithPaths.filter((file) => isAudioFileName(file.name));
    if (audioFiles.length === 0) {
      alert("Please add at least one MP3, WAV, FLAC, AAC, or OGG audio file.");
      return;
    }

    queueFilesForConversion(audioFiles, outputFormat);

    let successful = 0;
    let failed = 0;
    const summaries: string[] = [];
    for (const file of audioFiles) {
      startFileConversion(file, outputFormat);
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

    queueFilesForConversion(filesWithPaths, selectedOutputFormat);

    let successful = 0;
    let failed = 0;
    const summaries: string[] = [];

    for (const file of filesWithPaths) {
      startFileConversion(file, selectedOutputFormat);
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

    queueFilesForConversion(pdfFiles, selectedOutputFormat);

    let successful = 0;
    let failed = 0;
    const summaries: string[] = [];

    for (const file of pdfFiles) {
      startFileConversion(file, selectedOutputFormat);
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
  queueFilesForConversion(filesWithPaths, outputFormat);

  let successful = 0;
  let failed = 0;
  const savedPaths: string[] = [];
  const errorMessages: string[] = [];

  for (const file of filesWithPaths) {
    startFileConversion(file, outputFormat);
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

  const title =
    successful === 0 && failed > 0
      ? "Conversion failed"
      : failed > 0
        ? "Conversion completed with errors"
        : "Conversion complete";
  alert(
    `${title}\n\nSuccessful: ${successful}\nFailed: ${failed}${pathsSummary}${errorsSummary}`
  );
});