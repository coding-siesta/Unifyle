
import type { SelectedFile, ConversionStatus } from "../types/file";

let selectedFiles: SelectedFile[] = [];
let nextId = 0;

export function getSelectedFiles(): SelectedFile[] {
  return [...selectedFiles];
}

export function addBrowserFiles(files: File[]): void {
  files.forEach((file) => {
    selectedFiles.push({
      id: nextId++,
      file,
      path: null,
      name: file.name,
      size: file.size,
      status: "ready",
      outputPath: null,
      error: null
    });
  });
}

export function addDroppedPaths(paths: string[]): void {
  paths.forEach((path) => {
    const name = path.split(/[\\/]/).pop() || path;

    selectedFiles.push({
      id: nextId++,
      file: null,
      path,
      name,
      size: 0,
      status: "ready",
      outputPath: null,
      error: null
    });
  });
}

export function updateFileStatus(
  id: number,
  status: ConversionStatus,
  outputPath: string | null = null,
  error: string | null = null
): void {
  selectedFiles = selectedFiles.map((file) =>
    file.id === id
      ? { ...file, status, outputPath, error }
      : file
  );
}

export function removeFile(id: number): void {
  selectedFiles = selectedFiles.filter((file) => file.id !== id);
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
    return raw ? JSON.parse(raw) : [];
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
