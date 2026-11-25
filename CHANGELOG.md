# Unifyle Development Changelog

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

**Up next**

- **PDF Conversion:** Begin implementing image-to-PDF conversion.
- **Testing:** Verify PDF generation, output locations, and error handling.