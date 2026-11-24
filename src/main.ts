import { invoke } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import "./styles.css";

import {
  addDroppedPaths,
  getSelectedFiles,
  updateFileStatus,
  getConversionHistory,
  addToHistory,
  clearHistory
} from "./services/fileService";

import { renderFiles } from "./components/fileQueue";
import { setupUploadArea } from "./components/uploadArea";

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
                <option value="pdf" disabled>PDF (Coming Soon)</option>
                <option value="docx" disabled>DOCX (Coming Soon)</option>
                <option value="txt" disabled>TXT (Coming Soon)</option>
              </select>
            </div>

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

const queueElements = {
  fileList,
  fileCount,
  convertButton
};

function updateQueue(): void {
  renderFiles(queueElements, getSelectedFiles());
}

function renderHistory(): void {
  const history = getConversionHistory();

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

  historyList.innerHTML = history
    .map(
      (item) => `
      <div class="file-item" style="display: flex; justify-content: space-between; align-items: center; padding: 12px; border-bottom: 1px solid #2a2a2a;">
        <div>
          <strong>${item.fileName}</strong> → <span style="text-transform: uppercase;">${item.outputFormat}</span>
          <div style="font-size: 0.85rem; opacity: 0.7; margin-top: 4px;">
            Saved to: ${item.outputPath}
          </div>
          <div style="font-size: 0.75rem; opacity: 0.5;">
            ${item.timestamp}
          </div>
        </div>
        <button class="primary-button open-folder-btn" data-path="${item.outputPath}">
          Show in Folder
        </button>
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
}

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
clearHistoryButton.addEventListener("click", () => {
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

// Handle image conversion
convertButton.addEventListener("click", async () => {
  const selectedFiles = getSelectedFiles();
  const outputFormat = document.querySelector<HTMLSelectElement>("#output-format")!.value;

  if (!["png", "jpg", "webp"].includes(outputFormat)) {
    alert("Please select PNG, JPG, or WEBP.");
    return;
  }

  const filesWithPaths = selectedFiles.filter((file) => file.path);

  if (filesWithPaths.length === 0) {
    alert("Please add files using Browse Files or drag and drop.");
    return;
  }

  for (const file of filesWithPaths) {
    updateFileStatus(file.id, "converting");
  }
  updateQueue();

  let successful = 0;
  let failed = 0;
  const savedPaths: string[] = [];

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
      console.error(`Failed to convert ${file.name}:`, error);
    }

    updateQueue();
  }

  const pathsSummary =
    savedPaths.length > 0 ? `\n\nSaved to:\n${savedPaths.join("\n")}` : "";

  alert(
    `Conversion finished!\n\nSuccessful: ${successful}\nFailed: ${failed}${pathsSummary}`
  );
});
