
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
