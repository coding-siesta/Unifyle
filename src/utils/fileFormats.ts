const imageFormats = [
  "png",
  "jpg",
  "webp",
  "avif",
  "heic",
  "bmp",
  "gif",
  "tiff",
  "ico"
] as const;

const audioFormats = ["mp3", "wav", "flac", "aac", "ogg"] as const;
const videoFormats = ["mp4", "mkv", "mov", "avi", "webm"] as const;

export const formatLabels: Record<string, string> = {
  png: "PNG",
  jpg: "JPG",
  webp: "WEBP",
  avif: "AVIF",
  heic: "HEIC",
  bmp: "BMP",
  gif: "GIF",
  tiff: "TIFF",
  ico: "ICO",
  pdf: "PDF (one per image)",
  "pdf-combined": "PDF (combine images)",
  "pdf-optimize": "Optimize PDF (Compress)",
  "pdf-doc": "PDF (from DOCX / MD / HTML / TXT)",
  docx: "DOCX",
  html: "HTML",
  txt: "TXT",
  mp3: "MP3",
  wav: "WAV",
  flac: "FLAC",
  aac: "AAC",
  ogg: "OGG (Vorbis)",
  mp4: "MP4",
  mkv: "MKV",
  mov: "MOV",
  avi: "AVI",
  webm: "WEBM",
  "video-extract-audio": "Extract audio",
  "archive-zip": "Create ZIP archive",
  "archive-tar": "Create TAR archive",
  "archive-extract": "Extract ZIP / TAR",
  "archive-preview": "Preview ZIP / TAR contents"
};

function extensionOf(name: string): string {
  return name.split(".").pop()?.toLowerCase() ?? "";
}

export function getSupportedFormatsForFile(name: string): string[] {
  const extension = extensionOf(name);

  if (
    ["png", "jpg", "jpeg", "webp", "avif", "heic", "heif", "bmp", "gif", "tiff", "tif", "ico"].includes(
      extension
    )
  ) {
    return [...imageFormats, "pdf", "pdf-combined"];
  }

  if (extension === "pdf") {
    return [...imageFormats, "pdf-optimize", "docx"];
  }

  if (extension === "docx") {
    return ["pdf-doc", "txt"];
  }

  if (["md", "markdown", "html", "htm", "txt"].includes(extension)) {
    return extension === "txt"
      ? ["pdf-doc", "docx"]
      : extension === "md" || extension === "markdown"
        ? ["pdf-doc", "html"]
        : ["pdf-doc"];
  }

  if (audioFormats.includes(extension as (typeof audioFormats)[number])) {
    return [...audioFormats];
  }

  if (videoFormats.includes(extension as (typeof videoFormats)[number])) {
    return [...videoFormats, "video-extract-audio"];
  }

  if (["zip", "tar"].includes(extension)) {
    return ["archive-zip", "archive-tar", "archive-extract", "archive-preview"];
  }

  return [];
}

export function getCommonSupportedFormats(names: string[]): string[] {
  if (names.length === 0) return [];

  const sets = names.map((name) => new Set(getSupportedFormatsForFile(name)));
  return [...sets[0]].filter((format) =>
    sets.every((supportedFormats) => supportedFormats.has(format))
  );
}
