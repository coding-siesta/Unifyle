use image::{DynamicImage, ImageFormat};
use printpdf::{Mm, Op, PdfDocument, PdfPage, PdfSaveOptions, Pt, RawImage, XObjectTransform};
use serde::Serialize;
use std::fs::OpenOptions;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};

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
        _ => return Err(format!("Unsupported output format: {}", output_format)),
    };

    // Normalize the source extension for comparison
    let input_ext = input
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_lowercase();
    let normalized_input_ext = if input_ext == "jpeg" {
        "jpg"
    } else {
        &input_ext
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

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CombinedPdfResult {
    output_path: String,
    included_input_paths: Vec<String>,
    failed_inputs: Vec<CombinedPdfInputFailure>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CombinedPdfInputFailure {
    input_path: String,
    error: String,
}

#[tauri::command]
async fn convert_images_to_pdf(input_paths: Vec<String>) -> Result<CombinedPdfResult, String> {
    tauri::async_runtime::spawn_blocking(move || create_combined_pdf(input_paths))
        .await
        .map_err(|e| format!("Background task failed: {}", e))?
}

fn create_single_image_pdf(input_path: &str) -> Result<String, String> {
    let input = PathBuf::from(input_path);
    let img = open_image_for_pdf(&input)?;
    let mut doc = PdfDocument::new("Unifyle Image PDF");
    let page = create_pdf_page(&mut doc, img, &input)?;
    let mut warnings = Vec::new();
    let pdf_bytes = doc
        .with_pages(vec![page])
        .save(&PdfSaveOptions::default(), &mut warnings);

    let parent = input.parent().unwrap_or(Path::new(""));
    let stem = input
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("converted");
    let output = write_pdf_without_overwriting(parent, stem, &pdf_bytes)?;

    Ok(output.to_string_lossy().into_owned())
}

fn create_combined_pdf(input_paths: Vec<String>) -> Result<CombinedPdfResult, String> {
    if input_paths.is_empty() {
        return Err("Select at least one image to combine into a PDF.".to_string());
    }

    let mut doc = PdfDocument::new("Unifyle Combined Images");
    let mut pages = Vec::with_capacity(input_paths.len());
    let mut included_input_paths = Vec::with_capacity(input_paths.len());
    let mut failed_inputs = Vec::new();
    let mut output_directory = None;

    for input_path in input_paths {
        let input = PathBuf::from(&input_path);
        let img = match open_image_for_pdf(&input) {
            Ok(img) => img,
            Err(error) => {
                failed_inputs.push(CombinedPdfInputFailure { input_path, error });
                continue;
            }
        };

        let page = match create_pdf_page(&mut doc, img, &input) {
            Ok(page) => page,
            Err(error) => {
                failed_inputs.push(CombinedPdfInputFailure { input_path, error });
                continue;
            }
        };

        if output_directory.is_none() {
            output_directory = Some(input.parent().unwrap_or(Path::new("")).to_path_buf());
        }
        included_input_paths.push(input_path);
        pages.push(page);
    }

    if pages.is_empty() {
        let failures = failed_inputs
            .iter()
            .map(|failure| format!("{}: {}", failure.input_path, failure.error))
            .collect::<Vec<_>>()
            .join("\n");
        return Err(format!(
            "Could not create a combined PDF because none of the selected images could be added.\n{}",
            failures
        ));
    }

    let mut warnings = Vec::new();
    let pdf_bytes = doc
        .with_pages(pages)
        .save(&PdfSaveOptions::default(), &mut warnings);
    let output_directory = output_directory
        .ok_or_else(|| "Could not determine where to save the combined PDF.".to_string())?;
    let output = write_pdf_without_overwriting(&output_directory, "combined", &pdf_bytes)?;

    Ok(CombinedPdfResult {
        output_path: output.to_string_lossy().into_owned(),
        included_input_paths,
        failed_inputs,
    })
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
    img: DynamicImage,
    input: &Path,
) -> Result<PdfPage, String> {
    let mut png_data = Cursor::new(Vec::new());

    img.write_to(&mut png_data, image::ImageFormat::Png)
        .map_err(|e| {
            format!(
                "Could not prepare image '{}' for PDF embedding: {}",
                input.display(),
                e
            )
        })?;

    let image_width = img.width() as f32;
    let image_height = img.height() as f32;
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

    let page_width = 210.0 * 72.0 / 25.4;
    let page_height = 297.0 * 72.0 / 25.4;
    let margin = 10.0 * 72.0 / 25.4;

    let available_width = page_width - (margin * 2.0);
    let available_height = page_height - (margin * 2.0);

    let original_width = image_width * 72.0 / 300.0;
    let original_height = image_height * 72.0 / 300.0;

    let scale = (available_width / original_width).min(available_height / original_height);

    let displayed_width = original_width * scale;
    let displayed_height = original_height * scale;

    let position_x = (page_width - displayed_width) / 2.0;
    let position_y = (page_height - displayed_height) / 2.0;

    let page_contents = vec![Op::UseXobject {
        id: image_id,
        transform: XObjectTransform {
            translate_x: Some(Pt(position_x)),
            translate_y: Some(Pt(position_y)),
            scale_x: Some(scale),
            scale_y: Some(scale),
            dpi: Some(300.0),
            ..Default::default()
        },
    }];

    Ok(PdfPage::new(Mm(210.0), Mm(297.0), page_contents))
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
        image.save_with_format(path, format).unwrap();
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
        let page_width = 210.0 * 72.0 / 25.4;
        let page_height = 297.0 * 72.0 / 25.4;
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
            convert_images_to_pdf
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
