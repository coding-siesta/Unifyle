mod archive;
mod audio;
mod text_web;
mod video;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{DynamicImage, GrayImage, ImageFormat, RgbImage, RgbaImage};
use jpeg_encoder::{ColorType as JpegColorType, Encoder as JpegEncoder, SamplingFactor};
use lopdf::{Document as LopdfDocument, Object, Stream};
use printpdf::{Mm, Op, PdfDocument, PdfPage, PdfSaveOptions, Pt, RawImage, XObjectTransform};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
fn is_heic_supported() -> bool {
    cfg!(feature = "heic")
}

// ============================================================================
// UNIFIED IMAGE DECODING & ENCODING (PNG, JPG, WEBP, AVIF, HEIC/HEIF, BMP, GIF, TIFF, ICO)
// ============================================================================

fn decode_any_image(path: &Path) -> Result<DynamicImage, String> {
    if !path.is_file() {
        return Err(format!(
            "Input image '{}' does not exist or is not a file.",
            path.display()
        ));
    }

    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext == "heic" || ext == "heif" {
        return decode_heic_image(path);
    }

    image::open(path).map_err(|err| format!("Could not decode image '{}': {}", path.display(), err))
}

fn jpeg_dimensions(image: &RgbImage) -> Result<(u16, u16), String> {
    let width = u16::try_from(image.width()).map_err(|_| {
        format!(
            "JPEG width {} exceeds the maximum of {} pixels.",
            image.width(),
            u16::MAX
        )
    })?;
    let height = u16::try_from(image.height()).map_err(|_| {
        format!(
            "JPEG height {} exceeds the maximum of {} pixels.",
            image.height(),
            u16::MAX
        )
    })?;
    Ok((width, height))
}

fn encode_rgb_as_jpeg<W: Write>(image: &RgbImage, writer: W, quality: u8) -> Result<(), String> {
    let (width, height) = jpeg_dimensions(image)?;
    let mut encoder = JpegEncoder::new(writer, quality);
    encoder.set_sampling_factor(SamplingFactor::F_1_1);
    encoder
        .encode(image.as_raw(), width, height, JpegColorType::Rgb)
        .map_err(|err| err.to_string())
}

fn save_rgb_as_jpeg(image: &RgbImage, output: &Path, quality: u8) -> Result<(), String> {
    jpeg_dimensions(image)
        .map_err(|err| format!("Could not encode JPEG '{}': {}", output.display(), err))?;
    let file = File::create(output)
        .map_err(|err| format!("Could not create JPEG '{}': {}", output.display(), err))?;
    let mut writer = BufWriter::with_capacity(64 * 1024, file);
    encode_rgb_as_jpeg(image, &mut writer, quality)
        .map_err(|err| format!("Could not encode JPEG '{}': {}", output.display(), err))?;
    writer
        .flush()
        .map_err(|err| format!("Could not flush JPEG '{}': {}", output.display(), err))?;
    Ok(())
}

#[cfg(feature = "heic")]
fn decode_heic_image(path: &Path) -> Result<DynamicImage, String> {
    use libheif_rs::{ColorSpace, HeifContext, LibHeif, RgbChroma};

    let lib_heif = LibHeif::new();
    let path_str = path
        .to_str()
        .ok_or_else(|| "Invalid UTF-8 path for HEIC/HEIF file.".to_string())?;

    let ctx = HeifContext::read_from_file(path_str)
        .map_err(|e| format!("Could not read HEIC/HEIF file '{}': {}", path.display(), e))?;

    let handle = ctx
        .primary_image_handle()
        .map_err(|e| format!("Could not read primary HEIC image: {}", e))?;

    let has_alpha = handle.has_alpha_channel();
    let chroma = if has_alpha {
        RgbChroma::Rgba
    } else {
        RgbChroma::Rgb
    };

    let image = lib_heif
        .decode(&handle, ColorSpace::Rgb(chroma), None)
        .map_err(|e| format!("Could not decode HEIC/HEIF image: {}", e))?;

    let width = image.width();
    let height = image.height();
    let planes = image.planes();
    let interleaved = planes
        .interleaved
        .ok_or_else(|| "Missing interleaved pixel plane in HEIC/HEIF image.".to_string())?;

    let stride = interleaved.stride;
    let data = interleaved.data;

    if has_alpha {
        let row_bytes = (width * 4) as usize;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height as usize {
            let row_start = y * stride;
            rgba.extend_from_slice(&data[row_start..row_start + row_bytes]);
        }
        RgbaImage::from_raw(width, height, rgba)
            .map(DynamicImage::ImageRgba8)
            .ok_or_else(|| "Failed to construct RGBA buffer from HEIC image.".to_string())
    } else {
        let row_bytes = (width * 3) as usize;
        let mut rgb = Vec::with_capacity((width * height * 3) as usize);
        for y in 0..height as usize {
            let row_start = y * stride;
            rgb.extend_from_slice(&data[row_start..row_start + row_bytes]);
        }
        RgbImage::from_raw(width, height, rgb)
            .map(DynamicImage::ImageRgb8)
            .ok_or_else(|| "Failed to construct RGB buffer from HEIC image.".to_string())
    }
}

#[cfg(not(feature = "heic"))]
fn decode_heic_image(path: &Path) -> Result<DynamicImage, String> {
    Err(format!(
        "Cannot decode '{}': HEIC/HEIF support is not enabled in this build (compile with `--features heic` after installing libheif).",
        path.display()
    ))
}

#[cfg(feature = "heic")]
fn save_heic_image(img: &DynamicImage, output: &Path) -> Result<(), String> {
    use libheif_rs::{
        Channel, ColorSpace, CompressionFormat, EncoderQuality, HeifContext, Image as HeifImage,
        LibHeif, RgbChroma,
    };

    let lib_heif = LibHeif::new();
    let mut ctx =
        HeifContext::new().map_err(|e| format!("Could not initialize HEIF context: {}", e))?;
    let mut encoder = lib_heif
        .encoder_for_format(CompressionFormat::Hevc)
        .map_err(|e| format!("HEVC encoder unavailable on this system: {}", e))?;
    encoder
        .set_quality(EncoderQuality::Lossy(85))
        .map_err(|e| format!("Could not set HEIC quality: {}", e))?;

    let rgb = img.to_rgb8();
    let width = rgb.width();
    let height = rgb.height();

    let mut heif_img = HeifImage::new(width, height, ColorSpace::Rgb(RgbChroma::Rgb))
        .map_err(|e| format!("Could not allocate HEIF image: {}", e))?;
    heif_img
        .create_plane(Channel::Interleaved, width, height, 24)
        .map_err(|e| format!("Could not create HEIF pixel plane: {}", e))?;

    let plane = heif_img
        .planes_mut()
        .interleaved
        .ok_or_else(|| "Failed to access mutable HEIF plane.".to_string())?;
    let stride = plane.stride;
    let src = rgb.as_raw();
    let row_bytes = (width * 3) as usize;

    for y in 0..height as usize {
        let dst_start = y * stride;
        let src_start = y * row_bytes;
        plane.data[dst_start..dst_start + row_bytes]
            .copy_from_slice(&src[src_start..src_start + row_bytes]);
    }

    ctx.encode_image(&heif_img, &mut encoder, None)
        .map_err(|e| format!("Could not encode HEIC image: {}", e))?;

    let output_str = output
        .to_str()
        .ok_or_else(|| "Invalid UTF-8 output path for HEIC.".to_string())?;
    ctx.write_to_file(output_str)
        .map_err(|e| format!("Could not write HEIC file: {}", e))
}

#[cfg(not(feature = "heic"))]
fn save_heic_image(_img: &DynamicImage, _output: &Path) -> Result<(), String> {
    Err(
        "HEIC/HEIF encoding is not enabled in this build (compile with `--features heic` after installing libheif)."
            .to_string(),
    )
}

#[tauri::command]
async fn convert_image(input_path: String, output_format: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || convert_image_sync(&input_path, &output_format))
        .await
        .map_err(|e| format!("Background task failed: {}", e))?
}

fn convert_image_sync(input_path: &str, output_format: &str) -> Result<String, String> {
    let input = PathBuf::from(input_path);

    if !input.is_file() {
        return Err("Input file does not exist or is a directory.".to_string());
    }

    let clean_ext = output_format.trim().trim_start_matches('.').to_lowercase();
    let (format, target_ext) = match clean_ext.as_str() {
        "png" => (Some(ImageFormat::Png), "png"),
        "jpg" | "jpeg" => (Some(ImageFormat::Jpeg), "jpg"),
        "webp" => (Some(ImageFormat::WebP), "webp"),
        "avif" => (Some(ImageFormat::Avif), "avif"),
        "heic" | "heif" => (None, "heic"),
        "bmp" => (Some(ImageFormat::Bmp), "bmp"),
        "gif" => (Some(ImageFormat::Gif), "gif"),
        "tif" | "tiff" => (Some(ImageFormat::Tiff), "tiff"),
        "ico" => (Some(ImageFormat::Ico), "ico"),
        _ => return Err(format!("Unsupported output format: {}", output_format)),
    };

    let input_ext = input
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("")
        .to_lowercase();
    let normalized_input_ext = match input_ext.as_str() {
        "jpeg" => "jpg",
        "tif" => "tiff",
        "heif" => "heic",
        _ => input_ext.as_str(),
    };

    let parent = input.parent().unwrap_or_else(|| Path::new(""));
    let raw_stem = input
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("converted");

    let base_stem = if normalized_input_ext == target_ext && !raw_stem.ends_with("_converted") {
        format!("{}_converted", raw_stem)
    } else {
        raw_stem.to_string()
    };

    let mut output = parent.join(format!("{}.{}", base_stem, target_ext));
    let mut counter = 1u32;

    while output.exists() {
        output = parent.join(format!("{}_{}.{}", base_stem, counter, target_ext));
        counter += 1;
    }

    let img = decode_any_image(&input)?;

    match format {
        None => {
            save_heic_image(&img, &output)?;
        }
        Some(ImageFormat::Jpeg) => {
            save_rgb_as_jpeg(&img.to_rgb8(), &output, 75)?;
        }
        Some(ImageFormat::Ico) => {
            img.to_rgba8()
                .save_with_format(&output, ImageFormat::Ico)
                .map_err(|err| format!("Could not save ICO: {}", err))?;
        }
        Some(ImageFormat::Avif) => {
            let file = File::create(&output)
                .map_err(|err| format!("Could not create AVIF file: {}", err))?;
            let mut writer = BufWriter::with_capacity(64 * 1024, file);
            img.to_rgba8()
                .write_to(&mut writer, ImageFormat::Avif)
                .map_err(|err| format!("Could not encode AVIF: {}", err))?;
            writer
                .flush()
                .map_err(|err| format!("Could not flush AVIF file: {}", err))?;
        }
        Some(other_format) => {
            img.save_with_format(&output, other_format)
                .map_err(|err| format!("Could not save image: {}", err))?;
        }
    }

    Ok(output.to_string_lossy().into_owned())
}

// ============================================================================
// 4.3A — PDF PAGES TO IMAGES (PARALLEL RENDERING + BUFFERED ENCODING)
// ============================================================================

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PdfToImagesOptions {
    output_format: String,
    dpi: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PdfToImagesResult {
    output_dir: String,
    saved_paths: Vec<String>,
    page_count: usize,
}

#[tauri::command]
async fn convert_pdf_to_images(
    input_path: String,
    options: PdfToImagesOptions,
) -> Result<PdfToImagesResult, String> {
    tauri::async_runtime::spawn_blocking(move || convert_pdf_to_images_sync(&input_path, &options))
        .await
        .map_err(|e| format!("Background task failed: {}", e))?
}

fn convert_pdf_to_images_sync(
    input_path: &str,
    options: &PdfToImagesOptions,
) -> Result<PdfToImagesResult, String> {
    let input = PathBuf::from(input_path);
    if !input.is_file() {
        return Err("Input PDF file does not exist.".to_string());
    }
    if !(72..=600).contains(&options.dpi) {
        return Err("Render DPI must be between 72 and 600.".to_string());
    }

    let clean_ext = options
        .output_format
        .trim()
        .trim_start_matches('.')
        .to_lowercase();
    let (format, target_ext) = match clean_ext.as_str() {
        "png" => (Some(ImageFormat::Png), "png"),
        "jpg" | "jpeg" => (Some(ImageFormat::Jpeg), "jpg"),
        "webp" => (Some(ImageFormat::WebP), "webp"),
        "avif" => (Some(ImageFormat::Avif), "avif"),
        "heic" | "heif" => (None, "heic"),
        "bmp" => (Some(ImageFormat::Bmp), "bmp"),
        "tiff" | "tif" => (Some(ImageFormat::Tiff), "tiff"),
        _ => {
            return Err(format!(
                "Unsupported image output format for PDF pages: {}",
                options.output_format
            ));
        }
    };

    let pdf_bytes = std::fs::read(&input).map_err(|e| format!("Could not read PDF file: {}", e))?;
    let pdf = hayro::Pdf::new(Arc::new(pdf_bytes))
        .map_err(|e| format!("Could not parse PDF (may be encrypted or invalid): {:?}", e))?;

    let pages = pdf.pages();
    if pages.is_empty() {
        return Err("The PDF document contains no pages.".to_string());
    }

    let parent = input.parent().unwrap_or_else(|| Path::new(""));
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("pdf_pages");
    let base_dir_name = format!("{}_pages", stem);
    let mut output_dir = parent.join(&base_dir_name);
    let mut counter = 1u32;

    while output_dir.exists() {
        output_dir = parent.join(format!("{}_{}", base_dir_name, counter));
        counter += 1;
    }

    std::fs::create_dir_all(&output_dir)
        .map_err(|e| format!("Could not create output folder: {}", e))?;

    let scale = options.dpi as f32 / 72.0;
    let render_settings = hayro::RenderSettings {
        x_scale: scale,
        y_scale: scale,
        ..Default::default()
    };
    let interpreter_settings = hayro::InterpreterSettings::default();
    let pad_width = pages.len().to_string().len().max(3);

    let results: Result<Vec<String>, String> = pages
        .par_iter()
        .enumerate()
        .map(|(index, page)| {
            let pixmap = hayro::render(page, &interpreter_settings, &render_settings);
            let width = pixmap.width() as u32;
            let height = pixmap.height() as u32;
            let mut rgba_bytes = pixmap.take_u8();

            let page_filename = format!(
                "page_{:0width$}.{}",
                index + 1,
                target_ext,
                width = pad_width
            );
            let page_path = output_dir.join(page_filename);

            if format == Some(ImageFormat::Jpeg) || format.is_none() {
                let mut rgb_bytes = Vec::with_capacity((width * height * 3) as usize);
                for px in rgba_bytes.chunks_exact(4) {
                    let inv_alpha = 255u16 - px[3] as u16;
                    rgb_bytes.push((px[0] as u16 + inv_alpha).min(255) as u8);
                    rgb_bytes.push((px[1] as u16 + inv_alpha).min(255) as u8);
                    rgb_bytes.push((px[2] as u16 + inv_alpha).min(255) as u8);
                }

                let rgb_img = RgbImage::from_raw(width, height, rgb_bytes)
                    .ok_or_else(|| format!("Failed to build RGB buffer for page {}", index + 1))?;

                if format.is_none() {
                    save_heic_image(&DynamicImage::ImageRgb8(rgb_img), &page_path)?;
                } else {
                    save_rgb_as_jpeg(&rgb_img, &page_path, 90)?;
                }
            } else {
                for px in rgba_bytes.chunks_exact_mut(4) {
                    let a = px[3] as u32;
                    if a > 0 && a < 255 {
                        px[0] = ((px[0] as u32 * 255) / a).min(255) as u8;
                        px[1] = ((px[1] as u32 * 255) / a).min(255) as u8;
                        px[2] = ((px[2] as u32 * 255) / a).min(255) as u8;
                    }
                }

                let rgba_img = RgbaImage::from_raw(width, height, rgba_bytes)
                    .ok_or_else(|| format!("Failed to build RGBA buffer for page {}", index + 1))?;
                let file = File::create(&page_path)
                    .map_err(|e| format!("Could not create file for page {}: {}", index + 1, e))?;
                let mut writer = BufWriter::with_capacity(64 * 1024, file);
                DynamicImage::ImageRgba8(rgba_img)
                    .write_to(&mut writer, format.unwrap())
                    .map_err(|e| format!("Could not save page {}: {}", index + 1, e))?;
                writer
                    .flush()
                    .map_err(|e| format!("Could not flush page {} to disk: {}", index + 1, e))?;
            }

            Ok(page_path.to_string_lossy().into_owned())
        })
        .collect();

    let saved_paths = results.map_err(|err| {
        let _ = std::fs::remove_dir_all(&output_dir);
        err
    })?;

    Ok(PdfToImagesResult {
        output_dir: output_dir.to_string_lossy().into_owned(),
        page_count: saved_paths.len(),
        saved_paths,
    })
}

// ============================================================================
// 4.3B — PDF OPTIMIZATION & COMPRESSION
// ============================================================================

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PdfOptimizationPreset {
    Light,
    Balanced,
    Strong,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PdfOptimizeOptions {
    preset: PdfOptimizationPreset,
    strip_metadata: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PdfOptimizeResult {
    output_path: String,
    original_bytes: u64,
    optimized_bytes: u64,
    images_recompressed: usize,
}

#[tauri::command]
async fn optimize_pdf(
    input_path: String,
    options: PdfOptimizeOptions,
) -> Result<PdfOptimizeResult, String> {
    tauri::async_runtime::spawn_blocking(move || optimize_pdf_sync(&input_path, &options))
        .await
        .map_err(|e| format!("Background task failed: {}", e))?
}

fn optimize_pdf_sync(
    input_path: &str,
    options: &PdfOptimizeOptions,
) -> Result<PdfOptimizeResult, String> {
    let input = PathBuf::from(input_path);
    if !input.is_file() {
        return Err("Input PDF file does not exist.".to_string());
    }

    let original_bytes = std::fs::metadata(&input)
        .map_err(|e| format!("Could not inspect PDF size: {}", e))?
        .len();

    let (max_dimension, jpeg_quality) = match options.preset {
        PdfOptimizationPreset::Light => (2200u32, 85u8),
        PdfOptimizationPreset::Balanced => (1500u32, 70u8),
        PdfOptimizationPreset::Strong => (1000u32, 50u8),
    };

    let mut doc = LopdfDocument::load(&input)
        .map_err(|e| format!("Could not load PDF for optimization: {}", e))?;

    if doc.is_encrypted() {
        return Err("Encrypted or password-protected PDFs cannot be optimized.".to_string());
    }

    if options.strip_metadata {
        doc.trailer.remove(b"Info");
        if let Ok(catalog) = doc.catalog_mut() {
            catalog.remove(b"Metadata");
        }
    }

    let candidates: Vec<(lopdf::ObjectId, Stream)> = doc
        .objects
        .iter()
        .filter_map(|(&id, obj)| {
            let Object::Stream(stream) = obj else {
                return None;
            };
            let is_image = stream
                .dict
                .get(b"Subtype")
                .ok()
                .and_then(|o| o.as_name().ok())
                .map(|n| n == b"Image")
                .unwrap_or(false);
            let is_mask = stream
                .dict
                .get(b"ImageMask")
                .ok()
                .and_then(|o| o.as_bool().ok())
                .unwrap_or(false);
            let has_smask = stream.dict.has(b"SMask");

            if is_image && !is_mask && !has_smask {
                Some((id, stream.clone()))
            } else {
                None
            }
        })
        .collect();

    let recompressed: Vec<(lopdf::ObjectId, Stream)> = candidates
        .into_par_iter()
        .filter_map(|(obj_id, stream)| {
            let width = stream
                .dict
                .get(b"Width")
                .ok()
                .and_then(|o| o.as_i64().ok())
                .unwrap_or(0) as u32;
            let height = stream
                .dict
                .get(b"Height")
                .ok()
                .and_then(|o| o.as_i64().ok())
                .unwrap_or(0) as u32;

            if width == 0 || height == 0 {
                return None;
            }

            let mut img = decode_pdf_image_stream(&stream, width, height)?;

            if img.width() > max_dimension || img.height() > max_dimension {
                img = img.resize(
                    max_dimension,
                    max_dimension,
                    image::imageops::FilterType::CatmullRom,
                );
            }

            let rgb = img.to_rgb8();
            let mut jpeg_buf = Cursor::new(Vec::with_capacity(stream.content.len() / 2));
            encode_rgb_as_jpeg(&rgb, &mut jpeg_buf, jpeg_quality).ok()?;

            let new_bytes = jpeg_buf.into_inner();
            if new_bytes.len() >= stream.content.len() {
                return None;
            }

            let mut new_dict = stream.dict.clone();
            new_dict.set("Width", img.width() as i64);
            new_dict.set("Height", img.height() as i64);
            new_dict.set("ColorSpace", "DeviceRGB");
            new_dict.set("BitsPerComponent", 8);
            new_dict.set("Filter", "DCTDecode");
            new_dict.remove(b"DecodeParms");
            new_dict.set("Length", new_bytes.len() as i64);

            Some((obj_id, Stream::new(new_dict, new_bytes)))
        })
        .collect();

    let images_recompressed = recompressed.len();
    for (obj_id, new_stream) in recompressed {
        doc.objects.insert(obj_id, Object::Stream(new_stream));
    }

    doc.prune_objects();
    doc.renumber_objects();
    doc.compress();

    let mut out_buf = Vec::with_capacity(original_bytes as usize);
    doc.save_to(&mut out_buf)
        .map_err(|e| format!("Could not serialize optimized PDF: {}", e))?;

    let parent = input.parent().unwrap_or_else(|| Path::new(""));
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("document");
    let optimized_stem = format!("{}_optimized", stem);
    let output_path = write_pdf_without_overwriting(parent, &optimized_stem, &out_buf)?;
    let optimized_bytes = out_buf.len() as u64;

    Ok(PdfOptimizeResult {
        output_path: output_path.to_string_lossy().into_owned(),
        original_bytes,
        optimized_bytes,
        images_recompressed,
    })
}

fn decode_pdf_image_stream(stream: &Stream, width: u32, height: u32) -> Option<DynamicImage> {
    let filter_name = stream
        .dict
        .get(b"Filter")
        .ok()
        .and_then(|o| o.as_name().ok())
        .map(|n| n.to_vec());

    if filter_name.as_deref() == Some(b"DCTDecode") {
        return image::load_from_memory_with_format(&stream.content, ImageFormat::Jpeg).ok();
    }

    let raw_bytes = stream
        .decompressed_content()
        .unwrap_or_else(|_| stream.content.clone());
    let color_space: Option<&[u8]> = stream
        .dict
        .get(b"ColorSpace")
        .ok()
        .and_then(|o| o.as_name().ok());

    match color_space {
        Some(b"DeviceRGB") => {
            RgbImage::from_raw(width, height, raw_bytes).map(DynamicImage::ImageRgb8)
        }
        Some(b"DeviceGray") => {
            GrayImage::from_raw(width, height, raw_bytes).map(DynamicImage::ImageLuma8)
        }
        _ => None,
    }
}

// ============================================================================
// IMAGES TO PDF (PREVIEW + CREATION)
// ============================================================================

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
        let img = match decode_any_image(&input) {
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            greet,
            is_heic_supported,
            audio::is_ffmpeg_available,
            audio::get_ffmpeg_status,
            audio::convert_audio,
            video::convert_video,
            video::extract_audio_from_video,
            archive::create_archive,
            archive::extract_archive,
            archive::preview_archive,
            convert_image,
            convert_pdf_to_images,
            optimize_pdf,
            convert_image_to_pdf,
            convert_images_to_pdf,
            prepare_pdf_preview,
            save_pdf_preview,
            cancel_pdf_preview,
            text_web::convert_text_or_web
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod jpeg_conversion_tests {
    use super::*;

    #[test]
    fn image_and_pdf_jpeg_outputs_are_decodable() {
        let temp_dir = std::env::temp_dir().join(format!(
            "unifyle_jpeg_conversion_test_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let image_path = temp_dir.join("sample.png");
        RgbImage::from_fn(24, 16, |x, y| {
            image::Rgb([(x * 7) as u8, (y * 11) as u8, ((x + y) * 5) as u8])
        })
        .save(&image_path)
        .unwrap();
        let image_output = convert_image_sync(image_path.to_str().unwrap(), "jpg").unwrap();
        let converted_image = image::open(&image_output).unwrap();
        assert_eq!(
            (converted_image.width(), converted_image.height()),
            (24, 16)
        );

        let pdf_path = temp_dir.join("sample.pdf");
        let pdf_bytes = PdfDocument::new("JPEG conversion test")
            .with_pages(vec![PdfPage::new(Mm(210.0), Mm(297.0), vec![])])
            .save(&PdfSaveOptions::default(), &mut Vec::new());
        std::fs::write(&pdf_path, pdf_bytes).unwrap();
        let options = PdfToImagesOptions {
            output_format: "jpg".to_string(),
            dpi: 72,
        };
        let result = convert_pdf_to_images_sync(pdf_path.to_str().unwrap(), &options).unwrap();
        assert_eq!(result.page_count, 1);
        let converted_page = image::open(&result.saved_paths[0]).unwrap();
        assert!(converted_page.width() > 0);
        assert!(converted_page.height() > 0);

        std::fs::remove_dir_all(temp_dir).unwrap();
    }

    #[test]
    fn rejects_jpeg_dimensions_larger_than_format_limits() {
        let image = RgbImage::new(u16::MAX as u32 + 1, 1);
        let output = std::env::temp_dir().join(format!(
            "unifyle_jpeg_dimension_limit_{}.jpg",
            std::process::id()
        ));

        let error = save_rgb_as_jpeg(&image, &output, 75).unwrap_err();
        assert!(error.contains("width"));
        assert!(!output.exists());
    }

    #[test]
    fn optimizes_embedded_pdf_images_with_jpeg_encoder() {
        let temp_dir = std::env::temp_dir().join(format!(
            "unifyle_pdf_jpeg_optimization_test_{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&temp_dir).unwrap();

        let image = RgbImage::from_fn(256, 256, |x, y| {
            let mut value = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77);
            value ^= value >> 16;
            value = value.wrapping_mul(0x7FEB_352D);
            image::Rgb([value as u8, (value >> 8) as u8, (value >> 16) as u8])
        });
        let mut png_bytes = Cursor::new(Vec::new());
        DynamicImage::ImageRgb8(image)
            .write_to(&mut png_bytes, ImageFormat::Png)
            .unwrap();

        let mut warnings = Vec::new();
        let raw_image = RawImage::decode_from_bytes(png_bytes.get_ref(), &mut warnings).unwrap();
        let mut document = PdfDocument::new("JPEG optimization test");
        let image_id = document.add_image(&raw_image);
        let page = PdfPage::new(
            Mm(210.0),
            Mm(297.0),
            vec![Op::UseXobject {
                id: image_id,
                transform: XObjectTransform::default(),
            }],
        );
        let pdf_path = temp_dir.join("image.pdf");
        let pdf_bytes = document
            .with_pages(vec![page])
            .save(&PdfSaveOptions::default(), &mut Vec::new());
        std::fs::write(&pdf_path, pdf_bytes).unwrap();

        let options = PdfOptimizeOptions {
            preset: PdfOptimizationPreset::Light,
            strip_metadata: false,
        };
        let result = optimize_pdf_sync(pdf_path.to_str().unwrap(), &options).unwrap();
        assert_eq!(result.images_recompressed, 1);
        assert!(result.optimized_bytes < result.original_bytes);

        std::fs::remove_dir_all(temp_dir).unwrap();
    }
}
