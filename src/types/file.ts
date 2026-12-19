
export type ConversionStatus =
  | "ready"
  | "queued"
  | "converting"
  | "completed"
  | "failed";

export interface SelectedFile {
  id: number;
  file: File | null;
  path: string | null;
  name: string;
  size: number;
  status: ConversionStatus;
  progressHint: string | null;
  outputPath: string | null;
  error: string | null;
  outputFormat: string | null;
}
