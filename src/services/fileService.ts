
import type { SelectedFile, ConversionStatus } from "../types/file";

let selectedFiles: SelectedFile[] = [];
let nextId = 0;

export function getSelectedFiles(): SelectedFile[] {
  return [...selectedFiles];
}


export function addBrowserFiles(files: File[]): void {
  files.forEach((file) => {
    const alreadyExists = selectedFiles.some(
      (existing) =>
        existing.name === file.name &&
        existing.size === file.size &&
        existing.file?.lastModified === file.lastModified
    );

    if (alreadyExists) return;

    selectedFiles.push({
      id: nextId++,
      file,
      path: null,
      name: file.name,
      size: file.size,
      status: "ready",
      progressHint: null,
      outputPath: null,
      error: null,
      outputFormat: null
    });
  });
}



export function addDroppedPaths(paths: string[]): void {
  paths.forEach((path) => {
    const alreadyExists = selectedFiles.some(
      (file) => file.path?.toLowerCase() === path.toLowerCase()
    );

    if (alreadyExists) return;

    const name = path.split(/[\\/]/).pop() || path;

    selectedFiles.push({
      id: nextId++,
      file: null,
      path,
      name,
      size: 0,
      status: "ready",
      progressHint: null,
      outputPath: null,
      error: null,
      outputFormat: null
    });
  });
}


export function updateFileStatus(
  id: number,
  status: ConversionStatus,
  outputPath: string | null = null,
  error: string | null = null,
  progressHint: string | null = null
): void {
  selectedFiles = selectedFiles.map((file) =>
    file.id === id
      ? { ...file, status, outputPath, error, progressHint }
      : file
  );
}

export function removeFile(id: number): void {
  selectedFiles = selectedFiles.filter((file) => file.id !== id);
}

export function setFileOutputFormat(id: number, outputFormat: string): void {
  selectedFiles = selectedFiles.map((file) =>
    file.id === id
      ? {
          ...file,
          outputFormat,
          status:
            file.status === "completed" || file.status === "failed"
              ? "ready"
              : file.status,
          outputPath:
            file.status === "completed" || file.status === "failed"
              ? null
              : file.outputPath,
          error:
            file.status === "completed" || file.status === "failed"
              ? null
              : file.error
        }
      : file
  );
}

export function setAllFileOutputFormats(outputFormat: string): void {
  selectedFiles = selectedFiles.map((file) => ({
    ...file,
    outputFormat,
    status:
      file.status === "completed" || file.status === "failed"
        ? "ready"
        : file.status,
    outputPath:
      file.status === "completed" || file.status === "failed"
        ? null
        : file.outputPath,
    error:
      file.status === "completed" || file.status === "failed"
        ? null
        : file.error
  }));
}
export function clearQueue(): void {
  selectedFiles = [];
}

export function clearFiles(): void {
  selectedFiles = [];
}
// Add to the bottom of src/services/fileService.ts
export interface HistoryItem {
  id: string;
  fileName: string;
  outputFormat: string;
  outputPath: string;
  timestamp: string;
}

const HISTORY_KEY = "unifyle_conversion_history";

export function getConversionHistory(): HistoryItem[] {
  try {
    const raw = localStorage.getItem(HISTORY_KEY);

    if (!raw) {
      return [];
    }

    const history: unknown = JSON.parse(raw);

    if (!Array.isArray(history)) {
      return [];
    }

    return history.filter(
      (item): item is HistoryItem =>
        typeof item === "object" &&
        item !== null &&
        typeof item.id === "string" &&
        typeof item.fileName === "string" &&
        typeof item.outputFormat === "string" &&
        typeof item.outputPath === "string" &&
        typeof item.timestamp === "string"
    );
  } catch {
    return [];
  }
}

export function addToHistory(item: Omit<HistoryItem, "id" | "timestamp">): void {
  const history = getConversionHistory();
  history.unshift({
    ...item,
    id: crypto.randomUUID(),
    timestamp: new Date().toLocaleString()
  });
  localStorage.setItem(HISTORY_KEY, JSON.stringify(history));
}

export function clearHistory(): void {
  localStorage.removeItem(HISTORY_KEY);
}

export function removeHistoryItem(id: string): void {
  const history = getConversionHistory();

  const updatedHistory = history.filter((item) => item.id !== id);

  localStorage.setItem(HISTORY_KEY, JSON.stringify(updatedHistory));
}