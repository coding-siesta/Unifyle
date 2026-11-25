use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{DynamicImage, ImageFormat};
use printpdf::{Mm, Op, PdfDocument, PdfPage, PdfSaveOptions, Pt, RawImage, XObjectTransform};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::OpenOptions;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
async fn convert_image(input_path: String, output_format: String) -> Result<String, String> {
    // Offload heavy image decoding/encoding to a background thread so the UI doesn't freeze
    tauri::async_runtime::spawn_blocking(move || convert_image_sync(&input_path, &output_format))
        .await
        .map_err(|e| format!("Background task failed: {}", e))?
}

fn convert_image_sync(input_path: &str, output_format: &str) -> Result<String, String> {
    let input = PathBuf::from(input_path);

    if !input.is_file() {
        return Err("Input file does not exist or is a directory.".to_string());
    }

    // Parse and normalize the target format
    let clean_ext = output_format.trim().trim_start_matches('.').to_lowercase();
    let (format, target_ext) = match clean_ext.as_str() {
        "png" => (ImageFormat::Png, "png"),
        "jpg" | "jpeg" => (ImageFormat::Jpeg, "jpg"),
        "webp" => (ImageFormat::WebP, "webp"),
        "bmp" => (ImageFormat::Bmp, "bmp"),
        "gif" => (ImageFormat::Gif, "gif"),
        "tif" | "tiff" => (ImageFormat::Tiff, "tiff"),
        "ico" => (ImageFormat::Ico, "ico"),
        _ => return Err(format!("Unsupported output format: {}", output_format)),
    };

    // Normalize the source extension for comparison
    let input_ext = input
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_lowercase();
    let normalized_input_ext = match input_ext.as_str() {
        "jpeg" => "jpg",
        "tif" => "tiff",
        _ => input_ext.as_str(),
    };

    let parent = input.parent().unwrap_or_else(|| Path::new(""));
    let raw_stem = input
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("converted");

    // Avoid overwriting the source if converting to the same format
    let base_stem = if normalized_input_ext == target_ext && !raw_stem.ends_with("_converted") {
        format!("{}_converted", raw_stem)
    } else {
        raw_stem.to_string()
    };

    // Build path using format! so filenames containing dots (e.g., "v1.2.png") aren't truncated
    let mut output = parent.join(format!("{}.{}", base_stem, target_ext));
    let mut counter = 1;

    while output.exists() {
        output = parent.join(format!("{}_{}.{}", base_stem, counter, target_ext));
        counter += 1;
    }

    // Decode the image
    let img = image::open(&input).map_err(|err| format!("Could not open image: {}", err))?;

    // JPEG does not support transparency (alpha channel); strip it before saving
    if format == ImageFormat::Jpeg {
        img.to_rgb8()
            .save_with_format(&output, format)
            .map_err(|err| format!("Could not save JPEG: {}", err))?;
    } else if format == ImageFormat::Ico {
        img.to_rgba8()
            .save_with_format(&output, format)
            .map_err(|err| format!("Could not save ICO: {}", err))?;
    } else {
        img.save_with_format(&output, format)
            .map_err(|err| format!("Could not save image: {}", err))?;
    }

    Ok(output.to_string_lossy().into_owned())
}

#[tauri::command]
async fn convert_image_to_pdf(input_path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || create_single_image_pdf(&input_path))
        .await
        .map_err(|e| format!("Background task failed: {}", e))?
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PdfPageSize {
    A4,
    A3,
    Letter,
    Legal,
    Original,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PdfOrientation {
    Automatic,
    Portrait,
    Landscape,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PdfScaling {
    FitToPage,
    FillPage,
    OriginalSize,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PdfOptions {
    page_size: PdfPageSize,
    orientation: PdfOrientation,
    scaling: PdfScaling,
    margin_mm: f32,
    dpi: u32,
    custom_filename: String,
    title: String,
    author: String,
    subject: String,
}

impl Default for PdfOptions {
    fn default() -> Self {
        Self {
            page_size: PdfPageSize::A4,
            orientation: PdfOrientation::Automatic,
            scaling: PdfScaling::FitToPage,
            margin_mm: 10.0,
            dpi: 300,
            custom_filename: "combined".to_string(),
            title: String::new(),
            author: String::new(),
            subject: String::new(),
        }
    }
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CombinedPdfResult {
    output_path: String,
    included_input_paths: Vec<String>,
    failed_inputs: Vec<CombinedPdfInputFailure>,
}

#[derive(Debug, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct CombinedPdfInputFailure {
    input_path: String,
    error: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PdfPreviewResult {
    preview_id: String,
    preview_base64: String,
    page_count: usize,
    output_count: usize,
    failed_inputs: Vec<CombinedPdfInputFailure>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PdfSavedOutput {
    output_path: String,
    input_paths: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PdfSaveResult {
    saved_outputs: Vec<PdfSavedOutput>,
    failed_inputs: Vec<CombinedPdfInputFailure>,
}

struct PendingPdfOutput {
    directory: PathBuf,
    stem: String,
    pdf_bytes: Vec<u8>,
    input_paths: Vec<String>,
}

struct BuiltPdfPreview {
    preview_bytes: Vec<u8>,
    outputs: Vec<PendingPdfOutput>,
    included_input_paths: Vec<String>,
    failed_inputs: Vec<CombinedPdfInputFailure>,
}

struct PendingPdfPreview {
    outputs: Vec<PendingPdfOutput>,
}

static NEXT_PDF_PREVIEW_ID: AtomicU64 = AtomicU64::new(0);
static PENDING_PDF_PREVIEWS: OnceLock<Mutex<HashMap<String, PendingPdfPreview>>> = OnceLock::new();

fn pending_pdf_previews() -> &'static Mutex<HashMap<String, PendingPdfPreview>> {
    PENDING_PDF_PREVIEWS.get_or_init(|| Mutex::new(HashMap::new()))
}

#[tauri::command]
async fn convert_images_to_pdf(input_paths: Vec<String>) -> Result<CombinedPdfResult, String> {
    tauri::async_runtime::spawn_blocking(move || create_combined_pdf(input_paths))
        .await
        .map_err(|e| format!("Background task failed: {}", e))?
}

#[tauri::command]
async fn prepare_pdf_preview(
    input_paths: Vec<String>,
    combined: bool,
    options: PdfOptions,
) -> Result<PdfPreviewResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        prepare_pdf_preview_sync(input_paths, combined, options)
    })
    .await
    .map_err(|e| format!("Background task failed: {}", e))?
}

#[tauri::command]
async fn save_pdf_preview(preview_id: String) -> Result<PdfSaveResult, String> {
    tauri::async_runtime::spawn_blocking(move || save_pdf_preview_sync(&preview_id))
        .await
        .map_err(|e| format!("Background task failed: {}", e))?
}

#[tauri::command]
fn cancel_pdf_preview(preview_id: String) -> Result<(), String> {
    pending_pdf_previews()
        .lock()
        .map_err(|e| format!("Could not access PDF preview cache: {}", e))?
        .remove(&preview_id)
        .ok_or_else(|| "PDF preview expired or was already closed.".to_string())?;
    Ok(())
}

fn prepare_pdf_preview_sync(
    input_paths: Vec<String>,
    combined: bool,
    options: PdfOptions,
) -> Result<PdfPreviewResult, String> {
    let built = build_pdf_preview(input_paths, combined, options)?;
    let preview_id = format!(
        "{}-{}",
        std::process::id(),
        NEXT_PDF_PREVIEW_ID.fetch_add(1, Ordering::Relaxed)
    );
    let result = PdfPreviewResult {
        preview_id: preview_id.clone(),
        preview_base64: STANDARD.encode(built.preview_bytes),
        page_count: built.included_input_paths.len(),
        output_count: built.outputs.len(),
        failed_inputs: built.failed_inputs.clone(),
    };

    let mut previews = pending_pdf_previews()
        .lock()
        .map_err(|e| format!("Could not access PDF preview cache: {}", e))?;
    previews.clear();
    previews.insert(
        preview_id,
        PendingPdfPreview {
            outputs: built.outputs,
        },
    );

    Ok(result)
}

fn save_pdf_preview_sync(preview_id: &str) -> Result<PdfSaveResult, String> {
    let pending = pending_pdf_previews()
        .lock()
        .map_err(|e| format!("Could not access PDF preview cache: {}", e))?
        .remove(preview_id)
        .ok_or_else(|| "PDF preview expired or was already closed.".to_string())?;

    let mut saved_outputs = Vec::new();
    let mut failed_inputs = Vec::new();

    for output in pending.outputs {
        match write_pdf_without_overwriting(&output.directory, &output.stem, &output.pdf_bytes) {
            Ok(path) => saved_outputs.push(PdfSavedOutput {
                output_path: path.to_string_lossy().into_owned(),
                input_paths: output.input_paths,
            }),
            Err(error) => {
                for input_path in output.input_paths {
                    failed_inputs.push(CombinedPdfInputFailure {
                        input_path,
                        error: error.clone(),
                    });
                }
            }
        }
    }

    Ok(PdfSaveResult {
        saved_outputs,
        failed_inputs,
    })
}

fn create_single_image_pdf(input_path: &str) -> Result<String, String> {
    let built = build_pdf_preview(vec![input_path.to_string()], false, PdfOptions::default())?;
    let output = built
        .outputs
        .into_iter()
        .next()
        .ok_or_else(|| "No PDF output was generated.".to_string())?;
    let path = write_pdf_without_overwriting(&output.directory, &output.stem, &output.pdf_bytes)?;
    Ok(path.to_string_lossy().into_owned())
}

fn create_combined_pdf(input_paths: Vec<String>) -> Result<CombinedPdfResult, String> {
    let built = build_pdf_preview(input_paths, true, PdfOptions::default())?;
    let output = built
        .outputs
        .into_iter()
        .next()
        .ok_or_else(|| "No PDF output was generated.".to_string())?;
    let path = write_pdf_without_overwriting(&output.directory, &output.stem, &output.pdf_bytes)?;

    Ok(CombinedPdfResult {
        output_path: path.to_string_lossy().into_owned(),
        included_input_paths: output.input_paths,
        failed_inputs: built.failed_inputs,
    })
}

fn build_pdf_preview(
    input_paths: Vec<String>,
    combined: bool,
    options: PdfOptions,
) -> Result<BuiltPdfPreview, String> {
    if input_paths.is_empty() {
        return Err("Select at least one image to create a PDF.".to_string());
    }
    validate_pdf_options(&options)?;

    let input_count = input_paths.len();
    let mut preview_doc = PdfDocument::new("PDF Preview");
    let mut preview_pages = Vec::with_capacity(input_paths.len());
    let mut outputs = Vec::with_capacity(input_paths.len());
    let mut included_input_paths = Vec::with_capacity(input_paths.len());
    let mut failed_inputs = Vec::new();
    let mut combined_directory = None;
    let combined_stem = if combined {
        Some(normalize_pdf_stem(&options.custom_filename, "combined")?)
    } else {
        None
    };

    for input_path in input_paths {
        let input = PathBuf::from(&input_path);
        let img = match open_image_for_pdf(&input) {
            Ok(img) => img,
            Err(error) => {
                failed_inputs.push(CombinedPdfInputFailure { input_path, error });
                continue;
            }
        };

        if combined {
            match create_pdf_page(&mut preview_doc, img, &input, &options) {
                Ok(page) => {
                    if combined_directory.is_none() {
                        combined_directory =
                            Some(input.parent().unwrap_or(Path::new("")).to_path_buf());
                    }
                    included_input_paths.push(input_path);
                    preview_pages.push(page);
                }
                Err(error) => failed_inputs.push(CombinedPdfInputFailure { input_path, error }),
            }
            continue;
        }

        let source_stem = input
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("converted")
            .to_string();
        let mut output_doc = PdfDocument::new(&source_stem);
        apply_pdf_metadata(&mut output_doc, &options, &source_stem);
        let output_page = match create_pdf_page(&mut output_doc, img.clone(), &input, &options) {
            Ok(page) => page,
            Err(error) => {
                failed_inputs.push(CombinedPdfInputFailure { input_path, error });
                continue;
            }
        };
        let preview_page = if input_count > 1 {
            match create_pdf_page(&mut preview_doc, img, &input, &options) {
                Ok(page) => Some(page),
                Err(error) => {
                    failed_inputs.push(CombinedPdfInputFailure { input_path, error });
                    continue;
                }
            }
        } else {
            None
        };

        let output_bytes = serialize_pdf(output_doc, vec![output_page]);
        let directory = input.parent().unwrap_or(Path::new("")).to_path_buf();
        outputs.push(PendingPdfOutput {
            directory,
            stem: source_stem,
            pdf_bytes: output_bytes,
            input_paths: vec![input_path.clone()],
        });
        if let Some(page) = preview_page {
            preview_pages.push(page);
        }
        included_input_paths.push(input_path);
    }

    if included_input_paths.is_empty() {
        return Err(no_valid_images_error(&failed_inputs));
    }

    let preview_title = if combined {
        combined_stem.as_deref().unwrap_or("combined")
    } else {
        "PDF Preview"
    };
    apply_pdf_metadata(&mut preview_doc, &options, preview_title);
    let preview_bytes = if combined || input_count > 1 {
        serialize_pdf(preview_doc, preview_pages)
    } else {
        outputs
            .first()
            .ok_or_else(|| "No PDF output was generated.".to_string())?
            .pdf_bytes
            .clone()
    };

    if combined {
        let directory = combined_directory
            .ok_or_else(|| "Could not determine where to save the combined PDF.".to_string())?;
        outputs.push(PendingPdfOutput {
            directory,
            stem: combined_stem.unwrap_or_else(|| "combined".to_string()),
            pdf_bytes: preview_bytes.clone(),
            input_paths: included_input_paths.clone(),
        });
    }

    Ok(BuiltPdfPreview {
        preview_bytes,
        outputs,
        included_input_paths,
        failed_inputs,
    })
}

fn validate_pdf_options(options: &PdfOptions) -> Result<(), String> {
    if !options.margin_mm.is_finite() || options.margin_mm < 0.0 {
        return Err("PDF margins must be a non-negative number of millimeters.".to_string());
    }
    if ![96, 150, 300].contains(&options.dpi) {
        return Err("PDF image resolution must be 96, 150, or 300 DPI.".to_string());
    }
    Ok(())
}

fn normalize_pdf_stem(filename: &str, fallback: &str) -> Result<String, String> {
    let mut stem = filename.trim();
    if stem.to_ascii_lowercase().ends_with(".pdf") {
        stem = &stem[..stem.len() - 4];
    }
    stem = stem.trim();
    if stem.is_empty() {
        stem = fallback;
    }
    if stem == "."
        || stem == ".."
        || stem
            .chars()
            .any(|character| character.is_control() || r#"/\<>:"|?*"#.contains(character))
    {
        return Err(
            "PDF filename cannot contain path separators or reserved characters.".to_string(),
        );
    }
    Ok(stem.to_string())
}

fn no_valid_images_error(failures: &[CombinedPdfInputFailure]) -> String {
    let details = failures
        .iter()
        .map(|failure| format!("{}: {}", failure.input_path, failure.error))
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "Could not create a PDF because none of the selected images could be added.\n{}",
        details
    )
}

fn apply_pdf_metadata(doc: &mut PdfDocument, options: &PdfOptions, default_title: &str) {
    let info = &mut doc.metadata.info;
    info.document_title = if options.title.trim().is_empty() {
        default_title.to_string()
    } else {
        options.title.trim().to_string()
    };
    info.author = options.author.trim().to_string();
    info.subject = options.subject.trim().to_string();
}

fn serialize_pdf(mut doc: PdfDocument, pages: Vec<PdfPage>) -> Vec<u8> {
    let mut warnings = Vec::new();
    doc.with_pages(pages)
        .save(&PdfSaveOptions::default(), &mut warnings)
}

fn open_image_for_pdf(input: &Path) -> Result<DynamicImage, String> {
    if !input.is_file() {
        return Err(format!(
            "Input image '{}' does not exist or is not a file.",
            input.display()
        ));
    }

    image::open(input).map_err(|e| format!("Could not decode image '{}': {}", input.display(), e))
}

fn create_pdf_page(
    doc: &mut PdfDocument,
    mut img: DynamicImage,
    input: &Path,
    options: &PdfOptions,
) -> Result<PdfPage, String> {
    let (page_width_mm, page_height_mm) = page_dimensions_mm(
        img.width(),
        img.height(),
        options.page_size,
        options.orientation,
    );
    let available_width_mm = page_width_mm - 2.0 * options.margin_mm;
    let available_height_mm = page_height_mm - 2.0 * options.margin_mm;
    if available_width_mm <= 0.0 || available_height_mm <= 0.0 {
        return Err(format!(
            "A {} mm margin leaves no printable area on the selected page size.",
            options.margin_mm
        ));
    }

    if matches!(options.scaling, PdfScaling::FillPage) {
        img = crop_to_aspect(img, available_width_mm / available_height_mm);
    }

    let source_width_pt = img.width() as f32 * 72.0 / 300.0;
    let source_height_pt = img.height() as f32 * 72.0 / 300.0;
    let page_width_pt = page_width_mm * 72.0 / 25.4;
    let page_height_pt = page_height_mm * 72.0 / 25.4;
    let available_width_pt = available_width_mm * 72.0 / 25.4;
    let available_height_pt = available_height_mm * 72.0 / 25.4;

    let (desired_width_pt, desired_height_pt) = match options.scaling {
        PdfScaling::FitToPage | PdfScaling::FillPage => {
            let scale =
                (available_width_pt / source_width_pt).min(available_height_pt / source_height_pt);
            (source_width_pt * scale, source_height_pt * scale)
        }
        PdfScaling::OriginalSize => (source_width_pt, source_height_pt),
    };

    let resize_scale = ((desired_width_pt * options.dpi as f32 / 72.0) / img.width() as f32)
        .min((desired_height_pt * options.dpi as f32 / 72.0) / img.height() as f32)
        .min(1.0);
    if resize_scale < 1.0 {
        let resized_width = ((img.width() as f32 * resize_scale).round() as u32).max(1);
        let resized_height = ((img.height() as f32 * resize_scale).round() as u32).max(1);
        img = img.resize_exact(
            resized_width,
            resized_height,
            image::imageops::FilterType::Lanczos3,
        );
    }

    let natural_width_pt = img.width() as f32 * 72.0 / options.dpi as f32;
    let natural_height_pt = img.height() as f32 * 72.0 / options.dpi as f32;
    let scale = (desired_width_pt / natural_width_pt).min(desired_height_pt / natural_height_pt);
    let displayed_width = natural_width_pt * scale;
    let displayed_height = natural_height_pt * scale;
    let position_x = (page_width_pt - displayed_width) / 2.0;
    let position_y = (page_height_pt - displayed_height) / 2.0;

    let mut png_data = Cursor::new(Vec::new());
    img.write_to(&mut png_data, ImageFormat::Png).map_err(|e| {
        format!(
            "Could not prepare image '{}' for PDF embedding: {}",
            input.display(),
            e
        )
    })?;
    let mut warnings = Vec::new();
    let raw_image =
        RawImage::decode_from_bytes(png_data.get_ref(), &mut warnings).map_err(|e| {
            format!(
                "Could not embed image '{}' in the PDF: {}",
                input.display(),
                e
            )
        })?;
    let image_id = doc.add_image(&raw_image);

    let page_contents = vec![Op::UseXobject {
        id: image_id,
        transform: XObjectTransform {
            translate_x: Some(Pt(position_x)),
            translate_y: Some(Pt(position_y)),
            scale_x: Some(scale),
            scale_y: Some(scale),
            dpi: Some(options.dpi as f32),
            ..Default::default()
        },
    }];

    Ok(PdfPage::new(
        Mm(page_width_mm),
        Mm(page_height_mm),
        page_contents,
    ))
}

fn page_dimensions_mm(
    image_width: u32,
    image_height: u32,
    page_size: PdfPageSize,
    orientation: PdfOrientation,
) -> (f32, f32) {
    let (mut width, mut height) = match page_size {
        PdfPageSize::A4 => (210.0, 297.0),
        PdfPageSize::A3 => (297.0, 420.0),
        PdfPageSize::Letter => (215.9, 279.4),
        PdfPageSize::Legal => (215.9, 355.6),
        PdfPageSize::Original => (
            image_width as f32 * 25.4 / 300.0,
            image_height as f32 * 25.4 / 300.0,
        ),
    };
    let landscape = match orientation {
        PdfOrientation::Automatic => image_width > image_height,
        PdfOrientation::Portrait => false,
        PdfOrientation::Landscape => true,
    };
    if landscape != (width > height) {
        std::mem::swap(&mut width, &mut height);
    }
    (width, height)
}

fn crop_to_aspect(img: DynamicImage, target_aspect: f32) -> DynamicImage {
    let width = img.width();
    let height = img.height();
    let source_aspect = width as f32 / height as f32;
    if source_aspect > target_aspect {
        let crop_width = ((height as f32 * target_aspect).round() as u32).clamp(1, width);
        img.crop_imm((width - crop_width) / 2, 0, crop_width, height)
    } else {
        let crop_height = ((width as f32 / target_aspect).round() as u32).clamp(1, height);
        img.crop_imm(0, (height - crop_height) / 2, width, crop_height)
    }
}

fn write_pdf_without_overwriting(
    parent: &Path,
    stem: &str,
    pdf_bytes: &[u8],
) -> Result<PathBuf, String> {
    let mut counter = 0u32;

    loop {
        let filename = if counter == 0 {
            format!("{}.pdf", stem)
        } else {
            format!("{}_{}.pdf", stem, counter)
        };
        let output = parent.join(filename);

        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&output)
        {
            Ok(mut file) => {
                if let Err(error) = file.write_all(pdf_bytes) {
                    drop(file);
                    return match std::fs::remove_file(&output) {
                        Ok(()) => Err(format!(
                            "Could not write PDF '{}': {}",
                            output.display(),
                            error
                        )),
                        Err(cleanup_error) => Err(format!(
                            "Could not write PDF '{}': {}; could not remove the incomplete file: {}",
                            output.display(),
                            error,
                            cleanup_error
                        )),
                    };
                }

                return Ok(output);
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                counter = counter.checked_add(1).ok_or_else(|| {
                    format!("Could not find an unused PDF filename for '{}'.", stem)
                })?;
            }
            Err(error) => {
                return Err(format!(
                    "Could not create PDF '{}': {}",
                    output.display(),
                    error
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, ImageBuffer, Luma, Rgb};
    use lopdf::Document;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TestDirectory(PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            static NEXT_ID: AtomicU64 = AtomicU64::new(0);

            loop {
                let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir().join(format!(
                    "unifyle-pdf-test-{}-{}",
                    std::process::id(),
                    id
                ));

                match std::fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(error) => panic!("Could not create test directory: {}", error),
                }
            }
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn write_rgb_image(path: &Path, format: ImageFormat, width: u32, height: u32) {
        let image =
            DynamicImage::ImageRgb8(ImageBuffer::from_pixel(width, height, Rgb([25, 100, 200])));
        if format == ImageFormat::Ico {
            image.to_rgba8().save_with_format(path, format).unwrap();
        } else {
            image.save_with_format(path, format).unwrap();
        }
    }

    fn pdf_info_text(document: &Document, key: &[u8]) -> String {
        let info_id = document
            .trailer
            .get(b"Info")
            .unwrap()
            .as_reference()
            .unwrap();
        let info = document.get_dictionary(info_id).unwrap();
        let bytes = info.get(key).unwrap().as_str().unwrap();
        if bytes.starts_with(&[0xFE, 0xFF]) {
            let code_units = bytes[2..]
                .chunks_exact(2)
                .map(|pair| u16::from_be_bytes([pair[0], pair[1]]))
                .collect::<Vec<_>>();
            String::from_utf16(&code_units).unwrap()
        } else {
            String::from_utf8_lossy(bytes).into_owned()
        }
    }

    fn assert_a4_page_and_image_placement(path: &Path, image_width: u32, image_height: u32) {
        let document = Document::load(path).unwrap();
        let pages = document.get_pages();
        assert_eq!(pages.len(), 1);

        let page_id = pages.values().next().unwrap();
        assert_page_geometry(&document, *page_id, image_width, image_height);
    }

    fn assert_page_geometry(
        document: &Document,
        page_id: lopdf::ObjectId,
        image_width: u32,
        image_height: u32,
    ) {
        let page = document.get_dictionary(page_id).unwrap();
        let media_box = page.get(b"MediaBox").unwrap().as_array().unwrap();
        let media_box: Vec<f32> = media_box
            .iter()
            .map(|coordinate| coordinate.as_float().unwrap())
            .collect();
        let (page_width_mm, page_height_mm) = if image_width > image_height {
            (297.0, 210.0)
        } else {
            (210.0, 297.0)
        };
        let page_width = page_width_mm * 72.0 / 25.4;
        let page_height = page_height_mm * 72.0 / 25.4;
        assert_eq!(media_box.len(), 4);
        assert!((media_box[2] - page_width).abs() < 0.01);
        assert!((media_box[3] - page_height).abs() < 0.01);

        let content = document.get_and_decode_page_content(page_id).unwrap();
        let matrix = content
            .operations
            .iter()
            .find(|operation| operation.operator == "cm")
            .expect("PDF image placement matrix")
            .operands
            .iter()
            .map(|operand| operand.as_float().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(matrix.len(), 6);

        let (displayed_width, displayed_height, left, bottom) =
            (matrix[0], matrix[3], matrix[4], matrix[5]);
        let right = left + displayed_width;
        let top = bottom + displayed_height;
        let margin = 10.0 * 72.0 / 25.4;

        assert!(displayed_width > 0.0 && displayed_height > 0.0);
        assert!(
            (displayed_width / displayed_height - image_width as f32 / image_height as f32).abs()
                < 0.001
        );
        assert!((left + displayed_width / 2.0 - page_width / 2.0).abs() < 0.05);
        assert!((bottom + displayed_height / 2.0 - page_height / 2.0).abs() < 0.05);
        assert!(left >= margin - 0.05 && bottom >= margin - 0.05);
        assert!(right <= page_width - margin + 0.05);
        assert!(top <= page_height - margin + 0.05);
    }

    #[test]
    fn converts_png_jpeg_and_webp_to_centered_a4_pdfs() {
        let directory = TestDirectory::new();

        for (filename, format) in [
            ("portrait.png", ImageFormat::Png),
            ("landscape.jpg", ImageFormat::Jpeg),
            ("web-image.webp", ImageFormat::WebP),
        ] {
            let input = directory.path().join(filename);
            write_rgb_image(&input, format, 600, 1200);
            let output = create_single_image_pdf(input.to_str().unwrap()).unwrap();

            assert!(Path::new(&output).is_file());
            assert_a4_page_and_image_placement(Path::new(&output), 600, 1200);
        }
    }

    #[test]
    fn converts_bmp_gif_tiff_and_ico_images() {
        let directory = TestDirectory::new();
        let formats = [
            ("bitmap.bmp", ImageFormat::Bmp),
            ("animation.gif", ImageFormat::Gif),
            ("multipage.tiff", ImageFormat::Tiff),
            ("icon.ico", ImageFormat::Ico),
        ];

        for (filename, format) in formats {
            let input = directory.path().join(filename);
            write_rgb_image(&input, format, 64, 64);

            let png_output = convert_image_sync(input.to_str().unwrap(), "png").unwrap();
            assert_eq!(
                image::guess_format(&std::fs::read(&png_output).unwrap()).unwrap(),
                ImageFormat::Png
            );

            let pdf_output = create_single_image_pdf(input.to_str().unwrap()).unwrap();
            assert_a4_page_and_image_placement(Path::new(&pdf_output), 64, 64);
        }

        let bmp_input = directory.path().join("output-source.bmp");
        write_rgb_image(&bmp_input, ImageFormat::Bmp, 64, 64);
        for (extension, format) in [
            ("bmp", ImageFormat::Bmp),
            ("gif", ImageFormat::Gif),
            ("tiff", ImageFormat::Tiff),
            ("ico", ImageFormat::Ico),
        ] {
            let output = convert_image_sync(bmp_input.to_str().unwrap(), extension).unwrap();
            assert_eq!(
                image::guess_format(&std::fs::read(output).unwrap()).unwrap(),
                format
            );
        }
    }

    #[test]
    fn creates_one_pdf_per_image_and_never_overwrites_existing_files() {
        let directory = TestDirectory::new();
        let first = directory.path().join("first.png");
        let second = directory.path().join("second.jpg");
        write_rgb_image(&first, ImageFormat::Png, 1200, 600);
        write_rgb_image(&second, ImageFormat::Jpeg, 600, 1200);

        let existing_pdf = directory.path().join("first.pdf");
        std::fs::write(&existing_pdf, b"preserve this existing file").unwrap();

        let first_output = create_single_image_pdf(first.to_str().unwrap()).unwrap();
        let second_output = create_single_image_pdf(second.to_str().unwrap()).unwrap();

        assert_eq!(Path::new(&first_output).file_name().unwrap(), "first_1.pdf");
        assert_eq!(Path::new(&second_output).file_name().unwrap(), "second.pdf");
        assert_eq!(
            std::fs::read(existing_pdf).unwrap(),
            b"preserve this existing file"
        );
        assert_a4_page_and_image_placement(Path::new(&first_output), 1200, 600);
        assert_a4_page_and_image_placement(Path::new(&second_output), 600, 1200);
    }

    #[test]
    fn combines_mixed_images_in_queue_order_with_one_a4_page_each() {
        let directory = TestDirectory::new();
        let inputs = [
            ("first.png", ImageFormat::Png, 400, 800),
            ("second.jpg", ImageFormat::Jpeg, 1200, 600),
            ("third.webp", ImageFormat::WebP, 900, 900),
        ]
        .map(|(filename, format, width, height)| {
            let path = directory.path().join(filename);
            write_rgb_image(&path, format, width, height);
            path.to_string_lossy().into_owned()
        });

        let existing_pdf = directory.path().join("combined.pdf");
        std::fs::write(&existing_pdf, b"preserve this combined PDF").unwrap();

        let result = create_combined_pdf(inputs.to_vec()).unwrap();

        assert_eq!(
            Path::new(&result.output_path).file_name().unwrap(),
            "combined_1.pdf"
        );
        assert_eq!(result.included_input_paths, inputs);
        assert!(result.failed_inputs.is_empty());
        assert_eq!(
            std::fs::read(existing_pdf).unwrap(),
            b"preserve this combined PDF"
        );

        let document = Document::load(&result.output_path).unwrap();
        let pages = document.get_pages();
        assert_eq!(pages.len(), 3);

        for (page_id, (width, height)) in pages.values().zip([(400, 800), (1200, 600), (900, 900)])
        {
            assert_page_geometry(&document, *page_id, width, height);
        }
    }

    #[test]
    fn skips_failed_images_and_keeps_valid_pages_in_order() {
        let directory = TestDirectory::new();
        let first = directory.path().join("first.png");
        let broken = directory.path().join("broken.png");
        let last = directory.path().join("last.webp");
        write_rgb_image(&first, ImageFormat::Png, 400, 800);
        std::fs::write(&broken, b"not an image").unwrap();
        write_rgb_image(&last, ImageFormat::WebP, 1000, 500);
        let inputs = [
            first.to_string_lossy().into_owned(),
            broken.to_string_lossy().into_owned(),
            last.to_string_lossy().into_owned(),
        ];

        let result = create_combined_pdf(inputs.to_vec()).unwrap();

        assert_eq!(
            result.included_input_paths,
            vec![inputs[0].clone(), inputs[2].clone()]
        );
        assert_eq!(result.failed_inputs.len(), 1);
        assert_eq!(result.failed_inputs[0].input_path, inputs[1]);
        assert!(
            result.failed_inputs[0]
                .error
                .contains("Could not decode image")
        );

        let document = Document::load(&result.output_path).unwrap();
        let pages = document.get_pages();
        assert_eq!(pages.len(), 2);
        for (page_id, (width, height)) in pages.values().zip([(400, 800), (1000, 500)]) {
            assert_page_geometry(&document, *page_id, width, height);
        }
    }

    #[test]
    fn supports_page_sizes_orientation_scaling_margins_and_metadata() {
        let directory = TestDirectory::new();
        let input = directory.path().join("settings.png");
        write_rgb_image(&input, ImageFormat::Png, 1200, 600);
        let input_path = input.to_string_lossy().into_owned();

        for (page_size, orientation, expected_width, expected_height) in [
            (PdfPageSize::A3, PdfOrientation::Portrait, 297.0, 420.0),
            (PdfPageSize::A4, PdfOrientation::Portrait, 210.0, 297.0),
            (PdfPageSize::Letter, PdfOrientation::Portrait, 215.9, 279.4),
            (PdfPageSize::Legal, PdfOrientation::Portrait, 215.9, 355.6),
            (PdfPageSize::A4, PdfOrientation::Landscape, 297.0, 210.0),
            (
                PdfPageSize::Original,
                PdfOrientation::Automatic,
                101.6,
                50.8,
            ),
        ] {
            let options = PdfOptions {
                page_size,
                orientation,
                ..PdfOptions::default()
            };
            let built = build_pdf_preview(vec![input_path.clone()], true, options).unwrap();
            let document = Document::load_mem(&built.preview_bytes).unwrap();
            let page_id = *document.get_pages().values().next().unwrap();
            let page = document.get_dictionary(page_id).unwrap();
            let media_box = page.get(b"MediaBox").unwrap().as_array().unwrap();
            assert!((media_box[2].as_float().unwrap() - expected_width * 72.0 / 25.4).abs() < 0.1);
            assert!((media_box[3].as_float().unwrap() - expected_height * 72.0 / 25.4).abs() < 0.1);
        }

        let mut fill_options = PdfOptions {
            scaling: PdfScaling::FillPage,
            margin_mm: 20.0,
            ..PdfOptions::default()
        };
        let fill = build_pdf_preview(vec![input_path.clone()], true, fill_options.clone()).unwrap();
        let fill_document = Document::load_mem(&fill.preview_bytes).unwrap();
        let fill_page = *fill_document.get_pages().values().next().unwrap();
        let fill_content = fill_document
            .get_and_decode_page_content(fill_page)
            .unwrap();
        let fill_matrix = fill_content
            .operations
            .iter()
            .find(|operation| operation.operator == "cm")
            .unwrap()
            .operands
            .iter()
            .map(|operand| operand.as_float().unwrap())
            .collect::<Vec<_>>();
        let page_width_pt = 297.0 * 72.0 / 25.4;
        let page_height_pt = 210.0 * 72.0 / 25.4;
        let margin_pt = 20.0 * 72.0 / 25.4;
        let content_width = fill_matrix[0];
        let content_height = fill_matrix[3];
        assert!(
            (content_width / content_height
                - (page_width_pt - 2.0 * margin_pt) / (page_height_pt - 2.0 * margin_pt))
                .abs()
                < 0.01
        );
        assert!(fill_matrix[4] >= margin_pt - 0.1);
        assert!(fill_matrix[5] >= margin_pt - 0.1);
        assert!(fill_matrix[4] + content_width <= page_width_pt - margin_pt + 0.1);
        assert!(fill_matrix[5] + content_height <= page_height_pt - margin_pt + 0.1);

        fill_options.scaling = PdfScaling::OriginalSize;
        fill_options.dpi = 150;
        fill_options.title = "PDF Settings Test".to_string();
        fill_options.author = "Unifyle QA".to_string();
        fill_options.subject = "PDF metadata".to_string();
        let original = build_pdf_preview(vec![input_path], true, fill_options).unwrap();
        let document = Document::load_mem(&original.preview_bytes).unwrap();
        let page_id = *document.get_pages().values().next().unwrap();
        let content = document.get_and_decode_page_content(page_id).unwrap();
        let matrix = content
            .operations
            .iter()
            .find(|operation| operation.operator == "cm")
            .unwrap()
            .operands
            .iter()
            .map(|operand| operand.as_float().unwrap())
            .collect::<Vec<_>>();
        assert!((matrix[0] - 288.0).abs() < 1.0);
        assert!((matrix[3] - 144.0).abs() < 1.0);

        assert_eq!(pdf_info_text(&document, b"Title"), "PDF Settings Test");
        assert_eq!(pdf_info_text(&document, b"Author"), "Unifyle QA");
        assert_eq!(pdf_info_text(&document, b"Subject"), "PDF metadata");
    }

    #[test]
    fn lower_dpi_resamples_images_for_smaller_pdfs() {
        let directory = TestDirectory::new();
        let input = directory.path().join("detailed.png");
        let pixels = ImageBuffer::from_fn(1600, 1200, |x, y| {
            let value = x
                .wrapping_mul(1_103_515_245)
                .wrapping_add(y.wrapping_mul(12_345));
            Rgb([(value >> 16) as u8, (value >> 8) as u8, value as u8])
        });
        DynamicImage::ImageRgb8(pixels)
            .save_with_format(&input, ImageFormat::Png)
            .unwrap();
        let input_path = input.to_string_lossy().into_owned();

        let high = build_pdf_preview(
            vec![input_path.clone()],
            true,
            PdfOptions {
                dpi: 300,
                ..PdfOptions::default()
            },
        )
        .unwrap();
        let low = build_pdf_preview(
            vec![input_path],
            true,
            PdfOptions {
                dpi: 96,
                ..PdfOptions::default()
            },
        )
        .unwrap();

        assert!(low.preview_bytes.len() < high.preview_bytes.len());
    }

    #[test]
    fn previews_before_saving_and_respects_custom_combined_filename() {
        let directory = TestDirectory::new();
        let first = directory.path().join("first.png");
        let second = directory.path().join("second.jpg");
        write_rgb_image(&first, ImageFormat::Png, 400, 800);
        write_rgb_image(&second, ImageFormat::Jpeg, 800, 400);
        let first_path = first.to_string_lossy().into_owned();
        let second_path = second.to_string_lossy().into_owned();

        let existing_pdf = directory.path().join("travel.pdf");
        std::fs::write(&existing_pdf, b"existing output").unwrap();
        let preview = prepare_pdf_preview_sync(
            vec![first_path.clone(), second_path.clone()],
            true,
            PdfOptions {
                custom_filename: "travel.pdf".to_string(),
                ..PdfOptions::default()
            },
        )
        .unwrap();

        assert_eq!(preview.page_count, 2);
        assert_eq!(preview.output_count, 1);
        let preview_bytes = STANDARD.decode(&preview.preview_base64).unwrap();
        assert_eq!(
            Document::load_mem(&preview_bytes)
                .unwrap()
                .get_pages()
                .len(),
            2
        );
        assert!(!directory.path().join("travel_1.pdf").exists());
        assert_eq!(std::fs::read(&existing_pdf).unwrap(), b"existing output");

        let saved = save_pdf_preview_sync(&preview.preview_id).unwrap();
        assert_eq!(saved.saved_outputs.len(), 1);
        assert_eq!(
            Path::new(&saved.saved_outputs[0].output_path)
                .file_name()
                .unwrap(),
            "travel_1.pdf"
        );
        assert_eq!(
            saved.saved_outputs[0].input_paths,
            vec![first_path.clone(), second_path.clone()]
        );
        assert_eq!(std::fs::read(existing_pdf).unwrap(), b"existing output");

        let separate_preview = prepare_pdf_preview_sync(
            vec![first_path.clone(), second_path.clone()],
            false,
            PdfOptions::default(),
        )
        .unwrap();
        assert_eq!(separate_preview.page_count, 2);
        assert_eq!(separate_preview.output_count, 2);
        let separate_preview_bytes = STANDARD.decode(&separate_preview.preview_base64).unwrap();
        assert_eq!(
            Document::load_mem(&separate_preview_bytes)
                .unwrap()
                .get_pages()
                .len(),
            2
        );
        let separate_saved = save_pdf_preview_sync(&separate_preview.preview_id).unwrap();
        assert_eq!(separate_saved.saved_outputs.len(), 2);
        assert_eq!(
            Path::new(&separate_saved.saved_outputs[0].output_path)
                .file_name()
                .unwrap(),
            "first.pdf"
        );
        assert_eq!(
            Path::new(&separate_saved.saved_outputs[1].output_path)
                .file_name()
                .unwrap(),
            "second.pdf"
        );

        let cancelled =
            prepare_pdf_preview_sync(vec![first_path], true, PdfOptions::default()).unwrap();
        cancel_pdf_preview(cancelled.preview_id.clone()).unwrap();
        assert!(save_pdf_preview_sync(&cancelled.preview_id).is_err());
    }

    #[test]
    fn rejects_empty_or_all_invalid_combined_pdf_inputs() {
        let empty_error = create_combined_pdf(Vec::new()).unwrap_err();
        assert!(empty_error.contains("at least one image"));

        let directory = TestDirectory::new();
        let invalid = directory.path().join("invalid.png");
        std::fs::write(&invalid, b"not an image").unwrap();

        let error = create_combined_pdf(vec![invalid.to_string_lossy().into_owned()]).unwrap_err();

        assert!(error.contains("none of the selected images"));
        assert!(error.contains("invalid.png"));
        assert!(!directory.path().join("combined.pdf").exists());
    }

    #[test]
    fn fits_very_large_images_inside_the_page() {
        let directory = TestDirectory::new();
        let input = directory.path().join("large.png");
        let image = DynamicImage::ImageLuma8(ImageBuffer::from_pixel(6000, 4000, Luma([128])));
        image.save_with_format(&input, ImageFormat::Png).unwrap();

        let output = create_single_image_pdf(input.to_str().unwrap()).unwrap();

        assert_a4_page_and_image_placement(Path::new(&output), 6000, 4000);
    }

    #[test]
    fn reports_corrupt_and_unsupported_images_with_the_input_path() {
        let directory = TestDirectory::new();
        let corrupt = directory.path().join("broken.png");
        std::fs::write(&corrupt, b"not a PNG image").unwrap();

        let error = create_single_image_pdf(corrupt.to_str().unwrap()).unwrap_err();
        assert!(error.contains("broken.png"));
        assert!(error.contains("Could not decode image"));

        let unsupported = directory.path().join("unsupported.bmp");
        std::fs::write(&unsupported, b"unsupported image data").unwrap();

        let error = create_single_image_pdf(unsupported.to_str().unwrap()).unwrap_err();
        assert!(error.contains("unsupported.bmp"));
        assert!(error.contains("Could not decode image"));

        let missing = directory.path().join("missing.png");
        let error = create_single_image_pdf(missing.to_str().unwrap()).unwrap_err();
        assert!(error.contains("missing.png"));
        assert!(error.contains("does not exist"));
    }

    #[test]
    fn concurrent_conversions_do_not_overwrite_each_other() {
        let directory = TestDirectory::new();
        let input = directory.path().join("concurrent.png");
        write_rgb_image(&input, ImageFormat::Png, 320, 240);
        let input_path = input.to_string_lossy().into_owned();

        let outputs = std::thread::scope(|scope| {
            let first = scope.spawn(|| create_single_image_pdf(&input_path).unwrap());
            let second = scope.spawn(|| create_single_image_pdf(&input_path).unwrap());
            [first.join().unwrap(), second.join().unwrap()]
        });

        assert_ne!(outputs[0], outputs[1]);
        assert!(Path::new(&outputs[0]).is_file());
        assert!(Path::new(&outputs[1]).is_file());
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            greet,
            convert_image,
            convert_image_to_pdf,
            convert_images_to_pdf,
            prepare_pdf_preview,
            save_pdf_preview,
            cancel_pdf_preview
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
