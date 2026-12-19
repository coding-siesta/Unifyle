# Unifyle

**A desktop file conversion workspace built with Tauri 2, TypeScript, and Rust.**

Unifyle combines image, document, archive, audio, and video tools in a single native desktop interface. It uses one conversion queue for both single-file and batch work, supports mixed file types, keeps conversion history, and includes configurable PDF/media options, drag-and-drop selection, an in-app Help guide, and light, dark, and system themes.

**Current package version:** 0.1.7+2

## Features

- **Unified conversion queue** – Add one file or many files without switching between single and batch modes.
- **Mixed-file batches** – Add files of different types in the same queue; each file can use a compatible output format.
- **Native file selection** – Browse multiple files or drag and drop them into the conversion queue.
- **Flexible output choices** – Apply a format to all compatible files from the top selector, or choose a different format for each queue row.
- **Image conversion** – Convert PNG, JPEG/JPG, WEBP, AVIF, BMP, GIF, TIFF, and ICO images.
- **PDF tools** – Create one PDF per image or a combined PDF, preview and save output, render PDF pages to images, optimize PDFs, and convert PDFs to DOCX with best-effort text extraction.
- **Document and web conversion** – Convert Markdown/HTML/TXT to PDF, Markdown to HTML, TXT to DOCX, DOCX to TXT/PDF, and PDF to DOCX.
- **Archive tools** – Create ZIP/TAR archives, preview ZIP/TAR entries, and extract supported archives to a unique output directory.
- **Audio conversion** – Convert to MP3, WAV, FLAC, AAC, or OGG with bitrate controls for lossy formats.
- **Video conversion** – Convert MP4, MKV, MOV, AVI, or WEBM with resolution and quality controls, or extract audio from a video.
- **Conversion queue** – Track ready, queued, active, completed, and failed files; remove files or clear the queue.
- **Conversion history** – Search and filter saved conversion records, remove individual records, or clear history.
- **In-app Help** – Open the sidebar Help menu for a quick guide to adding files, choosing formats, converting, and finding History.
- **Output safety** – Existing files are not overwritten; Unifyle generates a numbered or `_converted` filename when needed.
- **Theme support** – Choose system, light, or dark appearance.

## How to Use Unifyle

1. **Add files** – Drag files into the upload area or use **Browse Files**. One file is a single conversion; multiple files are a batch.
2. **Choose output formats** – Use the top **Convert to** selector to apply a format to every compatible file, or change the format on an individual queue row.
3. **Convert** – Select **Convert Files**. The queue displays ready, queued, active, completed, and failed states.
4. **Review results** – Open **History** to search or filter completed conversions, locate the saved file, or remove the history record.

There is no separate batch-conversion screen. The same queue supports a single file, a homogeneous batch, and a mixed-type batch. This keeps the main workflow simpler while allowing each file to keep its own output format.

## Supported Formats

| Category | Formats | Status |
|---|---|---|
| Images | PNG, JPG/JPEG, WEBP, AVIF, HEIC/HEIF, BMP, GIF, TIFF, ICO | HEIC/HEIF requires the optional `heic` build feature |
| PDFs | PDF to images, PDF optimization, image to PDF, PDF to DOCX | Page rendering and optimization are supported; encrypted PDFs are rejected for relevant operations |
| Documents and web | DOCX, Markdown (`.md`/`.markdown`), HTML (`.html`/`.htm`), TXT | Supported conversion paths are listed below |
| Archives | ZIP, TAR | Creation, preview, and extraction |
| Audio | MP3, WAV, FLAC, AAC, OGG | Requires FFmpeg on `PATH` |
| Video | MP4, MKV, MOV, AVI, WEBM | Requires FFmpeg and codecs supported by the selected container |

### Document conversion paths

- Markdown → HTML or PDF
- HTML → PDF
- TXT → PDF or DOCX
- DOCX → TXT or PDF
- PDF → DOCX (best-effort; layout, tables, fonts, and image-only pages may require cleanup)

PDF and DOCX conversion may use a system headless browser or office application when available, but Unifyle includes built-in fallbacks for several text conversions.

### Media output details

- **Audio:** MP3, AAC, and OGG expose selectable bitrates; WAV and FLAC are lossless and do not expose bitrate selection.
- **Video:** supported resolutions are original, 480p, 720p, 1080p, 1440p, and 2160p. Resolution is a maximum height and does not enlarge smaller videos.
- **Video encoders:** MP4/MKV/MOV use libx264 and AAC, AVI uses MPEG-4 and MP3, and WEBM uses libvpx-vp9 and libopus.
- **Extraction:** audio can be extracted from MP4, MKV, MOV, AVI, and WEBM as MP3, WAV, FLAC, AAC, or OGG.

## Built With

- Tauri 2
- TypeScript and Vite
- Rust 2024
- `image`, `printpdf`, `lopdf`, `hayro`, `pulldown-cmark`, `docx-rs`, `zip`, `tar`, and `jpeg-encoder`
- FFmpeg for audio and video operations

## Getting Started

### Prerequisites

- [Node.js](https://nodejs.org/) with npm
- [Rust 1.87 or later](https://www.rust-lang.org/tools/install)
- Tauri 2 platform dependencies for your operating system
- [FFmpeg](https://ffmpeg.org/) for audio/video conversion; install it and ensure `ffmpeg` is available on `PATH`
- Microsoft C++ Build Tools on Windows, or the equivalent native build toolchain required by Tauri

Unifyle does not bundle FFmpeg. Restart the application after installing FFmpeg or changing `PATH`.

### Installation

```bash
git clone https://github.com/coding-siesta/Unifyle.git
cd Unifyle
npm install
```

### Development

```bash
npm run tauri dev
```

This runs the Vite frontend and starts the Tauri desktop application.

### Frontend build

```bash
npm run build
```

The frontend build runs TypeScript checking and creates the production files in `dist/`.

### Desktop bundle

```bash
npm run tauri build
```

### Rust tests

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

## Behavior and Limitations

- Animated GIF and multi-page TIFF input uses the first frame/page.
- A mixed queue can contain files with different supported formats. Each row only lists output formats supported by that input file.
- Archive creation accepts files; directory dragging is not an archive-directory source.
- PDF to DOCX is best-effort and does not perform OCR.
- HEIC/HEIF is disabled unless Unifyle is compiled with its optional `heic` feature and compatible libheif support.
- 7Z is not currently supported.
- Conversion history is stored locally in the app's browser storage. Deleting a history record does not delete the converted file.

## Contributing

Suggestions, feedback, and contributions are welcome. Please open an issue or submit a pull request with a clear description of the change.

## Author

**coding-siesta**
**matt-ayaka**
---

*Built as a desktop application project using Tauri 2, TypeScript, and Rust.*
