import { invoke } from "@tauri-apps/api/core";
import "./styles.css";

import {
  addDroppedPaths,
  getSelectedFiles,
  updateFileStatus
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
        <button class="nav-item active">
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
        <span>Workspace / <strong>Converter</strong></span>
        <div class="status">
          <span class="status-dot"></span> Ready to convert
        </div>
      </header>

      <section class="dashboard">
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
                <option value="pdf">PDF</option>
                <option value="docx">DOCX</option>
                <option value="txt">TXT</option>
                <option value="png">PNG</option>
                <option value="jpg">JPG</option>
                <option value="webp">WEBP</option>
              </select>
            </div>

            <button class="convert-button" id="convert-button" disabled>
              Convert Files →
            </button>
          </div>
          <p class="prototype-note">
            Conversion engine is not connected yet. This is the first UI prototype.
          </p>
        </section>
      </section>
    </main>
  </div>
`;


const fileInput = document.querySelector<HTMLInputElement>("#file-input")!;
const browseButton = document.querySelector<HTMLButtonElement>("#browse-button")!;
const uploadSection = document.querySelector<HTMLElement>(".upload-section")!;
const fileList = document.querySelector<HTMLDivElement>("#file-list")!;
const fileCount = document.querySelector<HTMLSpanElement>("#file-count")!;
const convertButton = document.querySelector<HTMLButtonElement>("#convert-button")!;

// Queue elements
const queueElements = {
  fileList,
  fileCount,
  convertButton
};

// Refresh the displayed queue
function updateQueue(): void {
  renderFiles(queueElements, getSelectedFiles());
}

// Initialize file browsing and drag and drop
setupUploadArea(uploadSection, browseButton, {
  onDroppedPaths: (paths) => {
    addDroppedPaths(paths);
    updateQueue();
  }
});

// Refresh queue when files are removed
window.addEventListener("files-updated", updateQueue);

// Initial queue display
updateQueue();



// Handle image conversion
convertButton.addEventListener("click", async () => {
  const selectedFiles = getSelectedFiles();

  const outputFormat = document.querySelector<HTMLSelectElement>(
    "#output-format"
  )!.value;

  if (!["png", "jpg", "webp"].includes(outputFormat)) {
    alert("Please select PNG, JPG, or WEBP.");
    return;
  }

  if (selectedFiles.length === 0) {
    alert("Please add files first.");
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

  for (const file of filesWithPaths) {
    try {
      const outputPath = await invoke<string>("convert_image", {
        inputPath: file.path,
        outputFormat
      });

      updateFileStatus(file.id, "completed", outputPath);
      successful++;
    } catch (error) {
      updateFileStatus(file.id, "failed", null, String(error));
      failed++;

      console.error(`Failed to convert ${file.name}:`, error);
    }

    updateQueue();
  }

  alert(
    `Conversion finished!\n\nSuccessful: ${successful}\nFailed: ${failed}`
  );
});


