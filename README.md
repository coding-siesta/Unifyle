# Unifyle

**A simple desktop file converter built with Tauri, TypeScript, and Rust.**

Unifyle is a desktop application designed to make file conversion simple and convenient through a clean, user-friendly interface.

## Features

- **File Selection** – Browse and select files from your computer.
- **Drag and Drop** – Easily add files by dragging them into the application.
- **Image Conversion** – Convert images between PNG, JPG, and WEBP formats.
- **Conversion Queue** – View selected files and their conversion status.
- **Conversion History** – Navigate through the application's history section.
- **Error Handling** – View conversion failures and their corresponding error messages.
- **Archives** – Create ZIP and TAR files, preview archive contents, and extract ZIP/TAR files.
- **Audio Conversion** – Convert MP3, WAV, FLAC, AAC, and OGG audio with selectable bitrate for lossy formats.

## Supported Formats

| Category | Formats | Status |
|---|---|---|
| Images | PNG, JPG, WEBP | Supported |
| Documents | PDF, DOCX, TXT | Supported |
| Archives | ZIP, TAR | Supported |
| Audio | MP3, WAV, FLAC, AAC, OGG | Supported (requires FFmpeg) |

*7Z support is deferred until there is a clear need and a suitable dependency.*

## Built With

- **Tauri 2** – Desktop application framework
- **TypeScript** – Frontend development
- **Rust** – Backend functionality
- **FFmpeg** – Audio decoding and encoding (must be installed and available on `PATH`)
- **Vite** – Development server and build tooling
- **Image Crate** – Image processing and conversion

## Getting Started

### Prerequisites

Before running Unifyle, make sure you have installed:

- [Node.js](https://nodejs.org/)
- [Rust](https://www.rust-lang.org/tools/install)
- [FFmpeg](https://ffmpeg.org/) (installed and available on `PATH` for audio conversion)
- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (Windows)

### Installation

1. Clone the repository:

   ```bash
   git clone https://github.com/coding-siesta/Unifyle.git
   ```

2. Navigate to the project directory:

   ```bash
   cd Unifyle
   ```

3. Install dependencies:

   ```bash
   npm install
   ```

4. Run the application in development mode:

   ```bash
   npm run tauri dev
   ```

## Project Status

Unifyle is currently under development. Image, audio, document, and archive tools are implemented, while additional formats and features are planned for future updates.

## Contributing

Suggestions, feedback, and contributions are welcome!

If you encounter a bug or have an idea for improvement, feel free to open an issue or submit a pull request.

## Author

**coding-siesta**

---

*Built as a desktop application project using Tauri, TypeScript, and Rust.*
