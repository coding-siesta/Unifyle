
export type ConversionStatus =
  | "ready"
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
  outputPath: string | null;
  error: string | null;
}
