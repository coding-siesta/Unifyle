# Unifyle Development Changelog

## Unifyle Dev Update (Part 4.8) — Nov 29, 2026

- **Video Conversion:** Added MP4, MKV, MOV, AVI, and WEBM conversion with maximum-height resolution and quality controls, plus audio extraction to supported audio formats.
- **FFmpeg Integration:** Reused the existing FFmpeg availability check; video output requires a system FFmpeg build with the encoders needed by the selected container. FFmpeg is not bundled.
- **FFmpeg Diagnostics:** Added encoder-aware format availability checks and clearer missing-encoder and unreadable-media errors.
- **Progress and Layout:** Added accessible indeterminate progress states and compact settings behavior for short desktop windows.
- **Version Alignment:** Aligned the displayed application version with package metadata.
- **File Selection:** Added supported video formats to the native picker and conversion menu.
- **Validation:** Added Rust coverage for video container mappings, invalid settings and inputs, cleanup when FFmpeg is missing, and FFmpeg-backed MP4 conversion/audio extraction when required encoders are available.

## Unifyle Dev Update (Part 7) — Nov 29, 2026
**Version:** v0.1.7+2 (display version: v0.1.7.2)
**Branch:** `matt-v2`

- **Audio Conversion:** Added MP3, WAV, FLAC, AAC, and OGG conversion with bitrate selection for lossy formats. Audio conversion requires FFmpeg installed and available on `PATH`.
- **Audio Dependency Guidance:** Unifyle now checks for FFmpeg at startup and explains how to enable audio conversion when it is missing.
- **JPEG Performance:** Switched image, PDF page, and PDF optimization JPEG encoding to a SIMD-enabled encoder while retaining existing quality and chroma-sampling settings. Rust 1.87 or later is now required.
- **Archive Tools:** Added ZIP and TAR creation, archive preview, and extraction.
- **File Selection:** Expanded the native file picker to include supported image, document, archive, and audio formats.
- **Frontend Refactoring:** Extracted History rendering and interactions into `src/components/historyView.ts` and the output-format picker into `src/components/outputFormatMenu.ts`; `src/main.ts` now delegates to these components.
- **Performance Profiling:** Measured synthetic image and PDF workloads to identify JPEG encoding as the main image-conversion bottleneck. In a 4096×3072 synthetic image benchmark, the new encoder was about 2.16× faster, with output size changing by about 0.15%; a ten-page PDF encoder-only benchmark was about 1.69× faster. These are encoder-focused synthetic benchmarks, not end-to-end application speedups.
- **JPEG Coverage:** Added checks for decodable JPEG output, JPEG dimension limits, and PDF optimization of an embedded image through the new encoder.
- **Updated Files:** Updated `README.md`, `package.json` / `package-lock.json`, `src-tauri/Cargo.toml` / `src-tauri/Cargo.lock`, `src-tauri/tauri.conf.json`, `src-tauri/src/audio.rs`, `src-tauri/src/lib.rs`, and `src/main.ts` for version alignment, Rust 1.87, FFmpeg detection, JPEG encoding, tests, and frontend integration.
- **Validation:** All 18 Rust tests passed; Rust formatting and `git diff --check` passed. The frontend production build passed after the component extractions.
- **Follow-up:** Clean-install verification and FFmpeg-backed audio integration testing remain outstanding; the exact LTO-enabled release configuration has not been revalidated.

## Unifyle Dev Update (Part 4.1) — Nov 25, 2026
**Version:** v0.1.4.1
**Branch:** `feature/pdf-conversion`

Expand image conversion support with BMP, GIF, TIFF, and ICO input and output formats.

- Added BMP, GIF, TIFF, and ICO codecs to the image conversion backend.
- Added the formats to the output selector, file picker, and conversion history filter.
- GIF animation and multi-page TIFF conversion use the first frame or page.
- Added conversion coverage for new formats and their use as PDF inputs.

## Unifyle Dev Update (Part 6) - Nov 25, 2026

**Version:** v0.1.3
**Branch:** `feature/pdf-conversion`

- **PDF Generation Controls:** Added page size (A4, A3, Letter, Legal, or original image dimensions), automatic/portrait/landscape orientation, fit/fill/original-size scaling, and a uniform custom page margin.
- **Image Quality and Metadata:** Added 96, 150, and 300 DPI presets and PDF title, author, and subject metadata.
- **PDF Preview:** Added an in-app preview with explicit Save PDF and Cancel actions. Separate mode previews all valid images together while saving one PDF per image; combined mode supports a custom filename.
- **Validation:** Frontend production build and all 11 Rust PDF unit tests passed; Rust formatting and diff whitespace checks passed.

## Unifyle Dev Update (Part 5) - Nov 25, 2026

**Version:** v0.1.3
**Branch:** `feature/pdf-conversion`

- **Combined PDF Conversion:** Added an explicit combined mode while retaining one-PDF-per-image as the default. Combined PDFs contain one A4 page per valid image in queue order, use `combined.pdf` in the first successful image's folder, and receive a numbered name if that file already exists.
- **Partial Failure Handling:** Invalid images are reported and skipped without preventing valid images from being written to the combined PDF. Empty selections and all-invalid selections return clear errors.
- **Testing:** Added coverage for mixed PNG/JPG/WEBP inputs, page ordering and geometry, output naming, partial failures, and empty or all-invalid input lists.

## Unifyle Dev Update (Part 4) - Nov 25, 2026

**Version:** v0.1.3
**Branch:** `feature/pdf-conversion`

- **PDF Conversion:** Added one-PDF-per-image conversion with aspect-ratio-preserving A4 placement, unique output filenames created without overwriting existing files, and background processing (`src-tauri/src/lib.rs`).
- **Conversion UI:** Enabled PDF as an output format and included per-file conversion errors in the completion summary (`src/main.ts`).
- **PDF Tests:** Verified PNG, JPG, and WEBP conversion, portrait and landscape placement, a 24-megapixel image, separate outputs for multiple images, existing-file and concurrent-write protection, and clear errors for corrupt, unsupported, or missing inputs.
- **Validation:** Rust unit tests, Rust formatting, frontend production build, and diff whitespace check passed.

## Unifyle Dev Update (Part 3) — Nov 25, 2026

**Version:** v0.1.3  
**Branch:** `feature/queue-history-improvements`

- **Queue Improvements:** Added individual file removal, Clear Queue with confirmation, duplicate-file detection for Browse Files and drag-and-drop, and skipping previously completed files (`fileQueue.ts`, `fileService.ts`, `main.ts`).

- **Conversion Safety:** Added same-format conversion confirmation using Tauri native dialogs, prevented accidental output overwrites, and implemented unique output filenames (`main.ts`, `src-tauri/src/lib.rs`).

- **History Improvements:** Added filename search, output format filtering, combined search and filtering, individual History record deletion, and Clear History confirmation (`main.ts`, `fileService.ts`).

- **Security & Code Cleanup:** Removed duplicate Show in Folder event listeners, escaped History values before rendering, and added validation for saved History data.

- **Testing:** Verified queue management, duplicate detection, conversion confirmation, unique output filenames, History search, format filtering, individual deletion, and Clear History. Production builds passed.

**Follow-up**

- **PDF Conversion:** Added image-to-PDF conversion, combined PDFs, configurable page settings, and preview-before-save.
- **Testing:** Continue validating supported conversions, output locations, and error handling.