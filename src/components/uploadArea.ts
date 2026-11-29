
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";

interface UploadCallbacks {
  onDroppedPaths: (paths: string[]) => void;
}

export function setupUploadArea(
  uploadSection: HTMLElement,
  browseButton: HTMLButtonElement,
  callbacks: UploadCallbacks
): void {
  // Open the native Windows file picker
  browseButton.addEventListener("click", async () => {
    try {
      const selected = await open({
        multiple: true,
        filters: [
          {
            name: "All Supported Files",
            extensions: [
              "png", "jpg", "jpeg", "webp", "avif", "heic", "heif",
              "bmp", "gif", "tiff", "tif", "ico",
              "pdf", "docx", "md", "markdown", "html", "htm", "txt",
              "zip", "tar", "mp3", "wav", "flac", "aac", "ogg",
              "mp4", "mkv", "mov", "avi", "webm"
            ]
          },
          {
            name: "Documents",
            extensions: ["pdf", "docx", "md", "markdown", "html", "htm", "txt", "zip", "tar"]
          },
          {
            name: "Images",
            extensions: ["png", "jpg", "jpeg", "webp", "avif", "heic", "heif", "bmp", "gif", "tiff", "tif", "ico"]
          },
          {
            name: "Audio",
            extensions: ["mp3", "wav", "flac", "aac", "ogg"]
          },
          {
            name: "Video",
            extensions: ["mp4", "mkv", "mov", "avi", "webm"]
          }
        ]
      });

      if (!selected) return;

      const paths = Array.isArray(selected) ? selected : [selected];

      callbacks.onDroppedPaths(paths);
    } catch (error) {
      console.error("Failed to open file picker:", error);
      alert("Unable to open the file picker.");
    }
  });

  // Native Tauri drag and drop
  getCurrentWebview().onDragDropEvent((event) => {
    const type = event.payload.type;

    if (type === "enter" || type === "over") {
      uploadSection.classList.add("drag-active");
    }

    if (type === "leave") {
      uploadSection.classList.remove("drag-active");
    }

    if (type === "drop") {
      uploadSection.classList.remove("drag-active");
      callbacks.onDroppedPaths(event.payload.paths);
    }
  }).catch((error) => {
    console.error("Failed to initialize native drag and drop:", error);
  });
}
