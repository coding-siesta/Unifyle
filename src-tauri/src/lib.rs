use printpdf::{
    Mm, Op, PdfDocument, PdfPage, PdfSaveOptions, Pt, RawImage, XObjectTransform,
};
use std::io::Cursor;
use image::ImageFormat;
use std::path::{Path, PathBuf};

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
async fn convert_image(input_path: String, output_format: String) -> Result<String, String> {
    // Offload heavy image decoding/encoding to a background thread so the UI doesn't freeze
    tauri::async_runtime::spawn_blocking(move || {
        convert_image_sync(&input_path, &output_format)
    })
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
    let normalized_input_ext = if input_ext == "jpeg" { "jpg" } else { &input_ext };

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
    let img = image::open(&input)
        .map_err(|err| format!("Could not open image: {}", err))?;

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
    tauri::async_runtime::spawn_blocking(move || {
        create_single_image_pdf(&input_path)
    })
    .await
    .map_err(|e| format!("Background task failed: {}", e))?
}

fn create_single_image_pdf(input_path: &str) -> Result<String, String> {
    let input = PathBuf::from(input_path);

    if !input.is_file() {
        return Err("Input image does not exist.".to_string());
    }

    // Open the image using the existing image library.
    let img = image::open(&input)
        .map_err(|e| format!("Could not open image: {}", e))?;

    let image_width = img.width() as f32;
    let image_height = img.height() as f32;

    // Convert the image to PNG bytes for PDF embedding.
    let mut png_data = Cursor::new(Vec::new());

    img.write_to(&mut png_data, image::ImageFormat::Png)
        .map_err(|e| format!("Could not prepare image: {}", e))?;

    let mut warnings = Vec::new();

    let raw_image = RawImage::decode_from_bytes(
        png_data.get_ref(),
        &mut warnings,
    )
    .map_err(|e| format!("Could not embed image: {}", e))?;

    // Create an A4 PDF document.
    let mut doc = PdfDocument::new("Unifyle Image PDF");

    let image_id = doc.add_image(&raw_image);

    // A4 dimensions in points.
    let page_width = 210.0 * 72.0 / 25.4;
    let page_height = 297.0 * 72.0 / 25.4;

    // Leave 10 mm margins.
    let margin = 10.0 * 72.0 / 25.4;

    let available_width = page_width - (margin * 2.0);
    let available_height = page_height - (margin * 2.0);

    // Calculate a proportional scale to fit the image.
    let original_width = image_width * 72.0 / 300.0;
    let original_height = image_height * 72.0 / 300.0;

    let scale = (available_width / original_width)
        .min(available_height / original_height);

    // Center the image on the page.
    let displayed_width = original_width * scale;
    let displayed_height = original_height * scale;

    let position_x = (page_width - displayed_width) / 2.0;
    let position_y = (page_height - displayed_height) / 2.0;

    let page_contents = vec![
        Op::UseXobject {
            id: image_id,
            transform: XObjectTransform {
                translate_x: Some(Pt(position_x)),
                translate_y: Some(Pt(position_y)),
                scale_x: Some(scale),
                scale_y: Some(scale),
                dpi: Some(300.0),
                ..Default::default()
            },
        }
    ];

    let page = PdfPage::new(
        Mm(210.0),
        Mm(297.0),
        page_contents,
    );

    let pdf_bytes = doc
        .with_pages(vec![page])
        .save(&PdfSaveOptions::default(), &mut warnings);

    // Generate an output filename without overwriting existing files.
    let parent = input.parent().unwrap_or(Path::new(""));
    let stem = input
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("converted");

    let mut output = parent.join(format!("{}.pdf", stem));
    let mut counter = 1;

    while output.exists() {
        output = parent.join(format!("{}_{}.pdf", stem, counter));
        counter += 1;
    }

    std::fs::write(&output, pdf_bytes)
        .map_err(|e| format!("Could not save PDF: {}", e))?;

    Ok(output.to_string_lossy().into_owned())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
    greet,
    convert_image,
    convert_image_to_pdf
])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}