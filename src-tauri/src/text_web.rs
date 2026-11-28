use docx_rs::{Docx, Paragraph, Pic, Run, RunFonts};
use image::{DynamicImage, ImageFormat, RgbaImage};
use lopdf::Document as LopdfDocument;
use printpdf::{
    BuiltinFont, Mm, Op, PdfDocument, PdfFontHandle, PdfPage, PdfSaveOptions, Pt, TextItem,
};
use pulldown_cmark::{Event, HeadingLevel, Options as MdOptions, Parser, Tag, TagEnd, html};
use quick_xml::Reader;
use quick_xml::events::Event as XmlEvent;
use serde::Serialize;
use std::fs::{File, OpenOptions};
use std::io::{BufReader, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use zip::ZipArchive;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextWebConvertResult {
    pub output_path: String,
    pub warning: Option<String>,
}

#[derive(Clone, Debug)]
struct TextBlock {
    text: String,
    is_heading: bool,
    heading_level: u8,
    is_code: bool,
    image_png: Option<(Vec<u8>, u32, u32)>,
}

impl TextBlock {
    fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_heading: false,
            heading_level: 0,
            is_code: false,
            image_png: None,
        }
    }

    fn heading(text: impl Into<String>, level: u8) -> Self {
        Self {
            text: text.into(),
            is_heading: true,
            heading_level: level,
            is_code: false,
            image_png: None,
        }
    }

    fn code(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            is_heading: false,
            heading_level: 0,
            is_code: true,
            image_png: None,
        }
    }

    fn image(png_bytes: Vec<u8>, width_px: u32, height_px: u32) -> Self {
        Self {
            text: String::new(),
            is_heading: false,
            heading_level: 0,
            is_code: false,
            image_png: Some((png_bytes, width_px, height_px)),
        }
    }
}

#[tauri::command]
pub async fn convert_text_or_web(
    input_path: String,
    output_format: String,
) -> Result<TextWebConvertResult, String> {
    tauri::async_runtime::spawn_blocking(move || {
        convert_text_or_web_sync(&input_path, &output_format)
    })
    .await
    .map_err(|e| format!("Background task failed: {}", e))?
}

fn convert_text_or_web_sync(
    input_path: &str,
    output_format: &str,
) -> Result<TextWebConvertResult, String> {
    let input = PathBuf::from(input_path);
    if !input.is_file() {
        return Err("Input file does not exist or is a directory.".to_string());
    }

    let in_ext = input
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let out_ext = output_format.trim().trim_start_matches('.').to_lowercase();

    let parent = input.parent().unwrap_or_else(|| Path::new(""));
    let raw_stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("converted");
    let stem = if in_ext == out_ext && !raw_stem.ends_with("_converted") {
        format!("{}_converted", raw_stem)
    } else {
        raw_stem.to_string()
    };

    match (in_ext.as_str(), out_ext.as_str()) {
        // 4.4 — Markdown -> HTML
        ("md" | "markdown", "html") => {
            let md_text = std::fs::read_to_string(&input)
                .map_err(|e| format!("Could not read Markdown file: {}", e))?;
            let html_doc = render_markdown_to_html_document(&md_text, raw_stem);
            let out_path = write_bytes_unique(parent, &stem, "html", html_doc.as_bytes())?;
            Ok(TextWebConvertResult {
                output_path: out_path.to_string_lossy().into_owned(),
                warning: None,
            })
        }

        // 4.4 — Markdown -> PDF
        ("md" | "markdown", "pdf") => {
            let md_text = std::fs::read_to_string(&input)
                .map_err(|e| format!("Could not read Markdown file: {}", e))?;
            let html_doc = render_markdown_to_html_document(&md_text, raw_stem);

            if let Some(pdf_bytes) = try_render_html_with_headless_browser(&html_doc) {
                let out_path = write_bytes_unique(parent, &stem, "pdf", &pdf_bytes)?;
                return Ok(TextWebConvertResult {
                    output_path: out_path.to_string_lossy().into_owned(),
                    warning: None,
                });
            }

            let blocks = parse_markdown_blocks(&md_text);
            let pdf_bytes = render_blocks_to_pdf(&blocks, raw_stem);
            let out_path = write_bytes_unique(parent, &stem, "pdf", &pdf_bytes)?;
            Ok(TextWebConvertResult {
                output_path: out_path.to_string_lossy().into_owned(),
                warning: None,
            })
        }

        // 4.4 — HTML -> PDF
        ("html" | "htm", "pdf") => {
            let html_text = std::fs::read_to_string(&input)
                .map_err(|e| format!("Could not read HTML file: {}", e))?;

            if let Some(pdf_bytes) = try_render_html_with_headless_browser(&html_text) {
                let out_path = write_bytes_unique(parent, &stem, "pdf", &pdf_bytes)?;
                return Ok(TextWebConvertResult {
                    output_path: out_path.to_string_lossy().into_owned(),
                    warning: None,
                });
            }

            let blocks = extract_html_text_blocks(&html_text);
            let pdf_bytes = render_blocks_to_pdf(&blocks, raw_stem);
            let out_path = write_bytes_unique(parent, &stem, "pdf", &pdf_bytes)?;
            Ok(TextWebConvertResult {
                output_path: out_path.to_string_lossy().into_owned(),
                warning: Some(
                    "Rendered using built-in layout engine (no Chromium/Edge headless browser found for full CSS styling)."
                        .to_string(),
                ),
            })
        }

        // 4.4 — TXT -> PDF
        ("txt", "pdf") => {
            let txt = std::fs::read_to_string(&input)
                .map_err(|e| format!("Could not read TXT file: {}", e))?;
            let blocks: Vec<TextBlock> = txt.lines().map(TextBlock::plain).collect();
            let pdf_bytes = render_blocks_to_pdf(&blocks, raw_stem);
            let out_path = write_bytes_unique(parent, &stem, "pdf", &pdf_bytes)?;
            Ok(TextWebConvertResult {
                output_path: out_path.to_string_lossy().into_owned(),
                warning: None,
            })
        }

        // 4.4 — TXT -> DOCX
        ("txt", "docx") => {
            let txt = std::fs::read_to_string(&input)
                .map_err(|e| format!("Could not read TXT file: {}", e))?;
            let blocks: Vec<TextBlock> = txt.lines().map(TextBlock::plain).collect();
            let docx_bytes = build_docx_from_blocks(&blocks)?;
            let out_path = write_bytes_unique(parent, &stem, "docx", &docx_bytes)?;
            Ok(TextWebConvertResult {
                output_path: out_path.to_string_lossy().into_owned(),
                warning: None,
            })
        }

        // 4.4 — DOCX -> TXT
        ("docx", "txt") => {
            let blocks = extract_docx_blocks(&input)?;
            let plain_text = blocks
                .into_iter()
                .map(|b| b.text)
                .collect::<Vec<_>>()
                .join("\n");
            let out_path = write_bytes_unique(parent, &stem, "txt", plain_text.as_bytes())?;
            Ok(TextWebConvertResult {
                output_path: out_path.to_string_lossy().into_owned(),
                warning: None,
            })
        }

        // 4.5 — DOCX -> PDF
        ("docx", "pdf") => {
            if let Some(pdf_bytes) = try_convert_with_office(&input, "pdf") {
                let out_path = write_bytes_unique(parent, &stem, "pdf", &pdf_bytes)?;
                return Ok(TextWebConvertResult {
                    output_path: out_path.to_string_lossy().into_owned(),
                    warning: Some(
                        "Converted DOCX with LibreOffice for improved layout fidelity.".to_string(),
                    ),
                });
            }

            let blocks = extract_docx_blocks(&input)?;
            let pdf_bytes = render_blocks_to_pdf(&blocks, raw_stem);
            let out_path = write_bytes_unique(parent, &stem, "pdf", &pdf_bytes)?;
            Ok(TextWebConvertResult {
                output_path: out_path.to_string_lossy().into_owned(),
                warning: Some(
                    "Converted DOCX headings and paragraphs using Unifyle's built-in layout engine (embedded charts, custom fonts, and complex tables are simplified)."
                        .to_string(),
                ),
            })
        }

        // 4.5 — PDF -> DOCX (Best-Effort with Heading Heuristics & Page Image Embedding)
        ("pdf", "docx") => {
            let (blocks, embedded_image_pages) = extract_pdf_blocks_for_docx(&input)?;
            let docx_bytes = build_docx_from_blocks(&blocks)?;
            let out_path = write_bytes_unique(parent, &stem, "docx", &docx_bytes)?;

            let warning = if embedded_image_pages > 0 {
                format!(
                    "Best-effort PDF to DOCX conversion: embedded {} image-only/scanned page(s) as full-page images and reconstructed selectable text headings/paragraphs. Complex multi-column layouts and tables may still require manual adjustment.",
                    embedded_image_pages
                )
            } else {
                "Best-effort PDF to DOCX conversion: reconstructed headings and paragraphs from selectable text. Complex multi-column layouts, custom fonts, and tables may require manual adjustment."
                    .to_string()
            };

            Ok(TextWebConvertResult {
                output_path: out_path.to_string_lossy().into_owned(),
                warning: Some(warning),
            })
        }

        _ => Err(format!(
            "Unsupported document conversion: .{} → .{}",
            in_ext, out_ext
        )),
    }
}

// ============================================================================
// MARKDOWN & HTML HELPERS
// ============================================================================

fn render_markdown_to_html_document(markdown: &str, title: &str) -> String {
    let mut options = MdOptions::empty();
    options.insert(MdOptions::ENABLE_TABLES);
    options.insert(MdOptions::ENABLE_STRIKETHROUGH);
    options.insert(MdOptions::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(markdown, options);
    let mut html_body = String::new();
    html::push_html(&mut html_body, parser);

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>{}</title>
  <style>
    body {{
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
      line-height: 1.65;
      color: #1f2328;
      max-width: 820px;
      margin: 40px auto;
      padding: 0 24px;
    }}
    h1, h2, h3, h4 {{ margin-top: 1.4em; margin-bottom: 0.6em; line-height: 1.25; }}
    h1 {{ border-bottom: 1px solid #d0d7de; padding-bottom: 0.3em; }}
    h2 {{ border-bottom: 1px solid #eaeef2; padding-bottom: 0.25em; }}
    code {{ background: #f6f8fa; padding: 0.2em 0.4em; border-radius: 6px; font-size: 0.9em; }}
    pre {{ background: #f6f8fa; padding: 16px; border-radius: 8px; overflow-x: auto; }}
    pre code {{ background: transparent; padding: 0; }}
    blockquote {{ border-left: 4px solid #d0d7de; margin: 0; padding: 0 16px; color: #656d76; }}
    table {{ border-collapse: collapse; width: 100%; margin: 16px 0; }}
    th, td {{ border: 1px solid #d0d7de; padding: 8px 12px; text-align: left; }}
    th {{ background: #f6f8fa; }}
  </style>
</head>
<body>
{}
</body>
</html>
"#,
        escape_html_text(title),
        html_body
    )
}

fn escape_html_text(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn parse_markdown_blocks(markdown: &str) -> Vec<TextBlock> {
    let mut options = MdOptions::empty();
    options.insert(MdOptions::ENABLE_TABLES);
    options.insert(MdOptions::ENABLE_STRIKETHROUGH);
    options.insert(MdOptions::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(markdown, options);
    let mut blocks = Vec::new();
    let mut current_text = String::new();
    let mut heading_level = 0u8;
    let mut in_code_block = false;
    let mut in_list_item = false;

    for event in parser {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                heading_level = match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    _ => 4,
                };
            }
            Event::End(TagEnd::Heading(_)) => {
                blocks.push(TextBlock::heading(current_text.trim(), heading_level));
                current_text.clear();
                heading_level = 0;
            }
            Event::Start(Tag::CodeBlock(_)) => {
                in_code_block = true;
            }
            Event::End(TagEnd::CodeBlock) => {
                for line in current_text.lines() {
                    blocks.push(TextBlock::code(line));
                }
                current_text.clear();
                in_code_block = false;
            }
            Event::Start(Tag::Item) => {
                in_list_item = true;
                current_text.push_str("- ");
            }
            Event::End(TagEnd::Item) => {
                blocks.push(TextBlock::plain(current_text.trim_end()));
                current_text.clear();
                in_list_item = false;
            }
            Event::End(TagEnd::Paragraph) => {
                if !in_list_item && !current_text.trim().is_empty() {
                    blocks.push(TextBlock::plain(current_text.trim()));
                    current_text.clear();
                }
            }
            Event::Text(text) | Event::Code(text) => {
                current_text.push_str(&text);
            }
            Event::SoftBreak => {
                if in_code_block {
                    current_text.push('\n');
                } else {
                    current_text.push(' ');
                }
            }
            Event::HardBreak => {
                current_text.push('\n');
            }
            _ => {}
        }
    }

    if !current_text.trim().is_empty() {
        if heading_level > 0 {
            blocks.push(TextBlock::heading(current_text.trim(), heading_level));
        } else if in_code_block {
            blocks.push(TextBlock::code(current_text.trim()));
        } else {
            blocks.push(TextBlock::plain(current_text.trim()));
        }
    }

    blocks
}

fn extract_html_text_blocks(html_source: &str) -> Vec<TextBlock> {
    let mut blocks = Vec::new();
    let mut current = String::new();
    let mut in_tag = false;
    let mut tag_buf = String::new();
    let mut in_ignored_tag = false;
    let mut heading_level = 0u8;

    for ch in html_source.chars() {
        if ch == '<' {
            in_tag = true;
            tag_buf.clear();
            continue;
        }
        if ch == '>' && in_tag {
            in_tag = false;
            let tag_lower = tag_buf.trim().to_lowercase();
            let tag_name = tag_lower
                .trim_start_matches('/')
                .split_whitespace()
                .next()
                .unwrap_or("");

            if matches!(tag_name, "script" | "style" | "head") {
                in_ignored_tag = !tag_lower.starts_with('/');
            } else if matches!(
                tag_name,
                "p" | "div" | "br" | "li" | "h1" | "h2" | "h3" | "h4" | "tr" | "pre"
            ) {
                if !current.trim().is_empty() {
                    let text = decode_basic_html_entities(current.trim());
                    if heading_level > 0 {
                        blocks.push(TextBlock::heading(text, heading_level));
                    } else {
                        blocks.push(TextBlock::plain(text));
                    }
                    current.clear();
                }
                heading_level = match tag_name {
                    "h1" if !tag_lower.starts_with('/') => 1,
                    "h2" if !tag_lower.starts_with('/') => 2,
                    "h3" if !tag_lower.starts_with('/') => 3,
                    _ => 0,
                };
            }
            continue;
        }

        if in_tag {
            tag_buf.push(ch);
        } else if !in_ignored_tag {
            if ch.is_whitespace() {
                if !current.ends_with(' ') {
                    current.push(' ');
                }
            } else {
                current.push(ch);
            }
        }
    }

    if !current.trim().is_empty() {
        let text = decode_basic_html_entities(current.trim());
        if heading_level > 0 {
            blocks.push(TextBlock::heading(text, heading_level));
        } else {
            blocks.push(TextBlock::plain(text));
        }
    }

    blocks
}

fn decode_basic_html_entities(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

fn try_render_html_with_headless_browser(html_content: &str) -> Option<Vec<u8>> {
    let browsers = [
        "google-chrome",
        "google-chrome-stable",
        "chromium",
        "chromium-browser",
        "microsoft-edge",
        "msedge",
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    ];

    let temp_dir = std::env::temp_dir();
    let stamp = std::process::id();
    let html_temp = temp_dir.join(format!("unifyle_render_{}.html", stamp));
    let pdf_temp = temp_dir.join(format!("unifyle_render_{}.pdf", stamp));

    std::fs::write(&html_temp, html_content).ok()?;

    let file_url = format!("file://{}", html_temp.to_string_lossy());
    let pdf_arg = format!("--print-to-pdf={}", pdf_temp.to_string_lossy());

    let mut rendered = None;
    for browser in browsers {
        let status = Command::new(browser)
            .args([
                "--headless",
                "--disable-gpu",
                "--no-sandbox",
                "--no-pdf-header-footer",
                &pdf_arg,
                &file_url,
            ])
            .output();

        if let Ok(output) = status {
            if output.status.success() && pdf_temp.is_file() {
                rendered = std::fs::read(&pdf_temp).ok();
                break;
            }
        }
    }

    let _ = std::fs::remove_file(&html_temp);
    let _ = std::fs::remove_file(&pdf_temp);
    rendered
}

fn try_convert_with_office(input: &Path, target_format: &str) -> Option<Vec<u8>> {
    let office = ["libreoffice", "soffice"].into_iter().find_map(|name| {
        Command::new(name)
            .arg("--version")
            .output()
            .ok()
            .and_then(|output| output.status.success().then_some(name))
    })?;

    let temp_dir = std::env::temp_dir().join(format!(
        "unifyle_office_{}_{}_{}",
        std::process::id(),
        target_format,
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_millis()
    ));
    std::fs::create_dir_all(&temp_dir).ok()?;

    let profile_dir = temp_dir.join("profile");
    let profile_arg = format!(
        "-env:UserInstallation=file://{}",
        profile_dir.to_string_lossy()
    );
    let input_str = input.to_string_lossy();
    let status = Command::new(office)
        .args([
            "--headless",
            "--nologo",
            "--nolockcheck",
            "--nodefault",
            "--nofirststartwizard",
            &profile_arg,
            "--convert-to",
            target_format,
            "--outdir",
            temp_dir.to_string_lossy().as_ref(),
            input_str.as_ref(),
        ])
        .output();

    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("converted");
    let output_path = temp_dir.join(format!("{}.{}", stem, target_format));
    let bytes = match status {
        Ok(output) if output.status.success() => std::fs::read(&output_path).ok(),
        _ => None,
    };
    let _ = std::fs::remove_dir_all(&temp_dir);
    bytes
}

// ============================================================================
// DOCX PARSING & GENERATION (4.4 + 4.5)
// ============================================================================

fn extract_docx_blocks(docx_path: &Path) -> Result<Vec<TextBlock>, String> {
    let file = File::open(docx_path)
        .map_err(|e| format!("Could not open DOCX file '{}': {}", docx_path.display(), e))?;
    let mut archive = ZipArchive::new(BufReader::new(file))
        .map_err(|e| format!("Invalid DOCX archive: {}", e))?;

    let mut xml_file = archive
        .by_name("word/document.xml")
        .map_err(|_| "Missing word/document.xml inside DOCX archive.".to_string())?;
    let mut xml_content = String::new();
    xml_file
        .read_to_string(&mut xml_content)
        .map_err(|e| format!("Could not read DOCX XML content: {}", e))?;

    let mut reader = Reader::from_str(&xml_content);
    let mut blocks = Vec::new();
    let mut current_para = String::new();
    let mut in_text = false;
    let mut heading_level = 0u8;
    let mut in_table = false;
    let mut table_row = false;

    loop {
        match reader.read_event() {
            Ok(XmlEvent::Start(ref e)) => {
                let local_name = e.local_name();
                match local_name.as_ref() {
                    b"tbl" => {
                        in_table = true;
                    }
                    b"tr" if in_table => {
                        table_row = true;
                    }
                    b"p" => {
                        current_para.clear();
                        heading_level = 0;
                    }
                    b"t" => {
                        in_text = true;
                    }
                    b"tab" => {
                        current_para.push('\t');
                    }
                    b"br" => {
                        current_para.push('\n');
                    }
                    b"pStyle" => {
                        for attr in e.attributes().flatten() {
                            let attr_key = attr.key.local_name();
                            if attr_key.as_ref() == b"val" {
                                let val = String::from_utf8_lossy(&attr.value).to_lowercase();
                                if val.contains("heading1") || val == "title" {
                                    heading_level = 1;
                                } else if val.contains("heading2") {
                                    heading_level = 2;
                                } else if val.contains("heading") {
                                    heading_level = 3;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(XmlEvent::Empty(ref e)) => {
                let local_name = e.local_name();
                match local_name.as_ref() {
                    b"tab" => current_para.push('\t'),
                    b"br" => current_para.push('\n'),
                    b"pStyle" => {
                        for attr in e.attributes().flatten() {
                            let attr_key = attr.key.local_name();
                            if attr_key.as_ref() == b"val" {
                                let val = String::from_utf8_lossy(&attr.value).to_lowercase();
                                if val.contains("heading1") || val == "title" {
                                    heading_level = 1;
                                } else if val.contains("heading2") {
                                    heading_level = 2;
                                } else if val.contains("heading") {
                                    heading_level = 3;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(XmlEvent::Text(e)) => {
                if in_text {
                    if let Ok(unescaped) = e.unescape() {
                        current_para.push_str(&unescaped);
                    }
                }
            }
            Ok(XmlEvent::End(ref e)) => {
                let local_name = e.local_name();
                match local_name.as_ref() {
                    b"t" => {
                        in_text = false;
                    }
                    b"p" => {
                        if heading_level > 0 {
                            blocks.push(TextBlock::heading(current_para.clone(), heading_level));
                        } else {
                            blocks.push(TextBlock::plain(current_para.clone()));
                        }
                    }
                    b"tc" if in_table => {
                        if let Some(last) = blocks.last_mut() {
                            if !last.text.ends_with('\t') {
                                last.text.push('\t');
                            }
                        }
                    }
                    b"tr" if table_row => {
                        table_row = false;
                        if let Some(last) = blocks.last_mut() {
                            if !last.text.ends_with('\n') {
                                last.text.push('\n');
                            }
                        }
                    }
                    b"tbl" => {
                        in_table = false;
                        table_row = false;
                    }
                    _ => {}
                }
            }
            Ok(XmlEvent::Eof) => break,
            Err(e) => return Err(format!("Error parsing DOCX XML: {}", e)),
            _ => {}
        }
    }

    Ok(blocks)
}

fn build_docx_from_blocks(blocks: &[TextBlock]) -> Result<Vec<u8>, String> {
    let mut docx = Docx::new();

    for block in blocks {
        if let Some((ref png_bytes, width_px, height_px)) = block.image_png {
            // Scale embedded page image cleanly to fit ~6.2 inches (595px @ 96 DPI) wide
            let max_width_px = 595u32;
            let (target_w, target_h) = if width_px > max_width_px && width_px > 0 {
                let scale = max_width_px as f32 / width_px as f32;
                (
                    max_width_px,
                    ((height_px as f32 * scale).round() as u32).max(1),
                )
            } else {
                (width_px.max(1), height_px.max(1))
            };

            let pic = Pic::new(png_bytes).size(target_w, target_h);
            docx = docx.add_paragraph(Paragraph::new().add_run(Run::new().add_image(pic)));
            continue;
        }

        let mut run = Run::new().add_text(&block.text);
        if block.is_heading {
            let size_half_pts = match block.heading_level {
                1 => 36,
                2 => 28,
                _ => 24,
            };
            run = run.bold().size(size_half_pts);
        } else if block.is_code {
            run = run.fonts(RunFonts::new().ascii("Courier New")).size(20);
        } else {
            run = run.size(22);
        }

        docx = docx.add_paragraph(Paragraph::new().add_run(run));
    }

    let mut cursor = Cursor::new(Vec::new());
    docx.build()
        .pack(&mut cursor)
        .map_err(|e| format!("Could not generate DOCX archive: {}", e))?;
    Ok(cursor.into_inner())
}

// ============================================================================
// 4.5 — UPGRADED PDF -> DOCX (HEADING HEURISTICS + HAYRO IMAGE FALLBACK)
// ============================================================================

fn extract_pdf_blocks_for_docx(pdf_path: &Path) -> Result<(Vec<TextBlock>, usize), String> {
    let pdf_bytes = std::fs::read(pdf_path)
        .map_err(|e| format!("Could not read PDF '{}': {}", pdf_path.display(), e))?;

    let doc = LopdfDocument::load_mem(&pdf_bytes)
        .map_err(|e| format!("Could not load PDF '{}': {}", pdf_path.display(), e))?;

    if doc.is_encrypted() {
        return Err(
            "Encrypted or password-protected PDFs cannot be converted to DOCX.".to_string(),
        );
    }

    let pages = doc.get_pages();
    if pages.is_empty() {
        return Err("The PDF document contains no pages.".to_string());
    }

    let hayro_pdf = hayro::Pdf::new(Arc::new(pdf_bytes)).ok();
    let render_settings = hayro::RenderSettings {
        x_scale: 150.0 / 72.0,
        y_scale: 150.0 / 72.0,
        ..Default::default()
    };
    let interpreter_settings = hayro::InterpreterSettings::default();

    let mut blocks = Vec::new();
    let mut embedded_image_pages = 0usize;
    let total_pages = pages.len();

    for (idx, (page_num, _)) in pages.iter().enumerate() {
        let extracted = doc.extract_text(&[*page_num]).unwrap_or_default();

        if extracted.trim().is_empty() {
            // Image-only / scanned page: render via hayro and embed directly into DOCX
            if let Some(ref h_pdf) = hayro_pdf {
                if let Ok((png_bytes, w, h)) =
                    render_hayro_page_to_png(h_pdf, idx, &interpreter_settings, &render_settings)
                {
                    blocks.push(TextBlock::image(png_bytes, w, h));
                    embedded_image_pages += 1;
                    continue;
                }
            }

            blocks.push(TextBlock::plain(
                "[Page contained non-extractable graphics or could not be rasterized.]",
            ));
        } else {
            if total_pages > 1 && idx > 0 {
                blocks.push(TextBlock::plain(String::new()));
                blocks.push(TextBlock::heading(format!("Page {}", page_num), 2));
            }
            blocks.extend(structure_extracted_pdf_text(&extracted));
        }
    }

    Ok((blocks, embedded_image_pages))
}

fn render_hayro_page_to_png(
    pdf: &hayro::Pdf,
    page_idx: usize,
    interpreter_settings: &hayro::InterpreterSettings,
    render_settings: &hayro::RenderSettings,
) -> Result<(Vec<u8>, u32, u32), String> {
    let page = pdf
        .pages()
        .get(page_idx)
        .ok_or_else(|| "PDF page index out of range.".to_string())?;
    let pixmap = hayro::render(page, interpreter_settings, render_settings);
    let width = pixmap.width() as u32;
    let height = pixmap.height() as u32;
    let mut rgba_bytes = pixmap.take_u8();

    for px in rgba_bytes.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a > 0 && a < 255 {
            px[0] = ((px[0] as u32 * 255) / a).min(255) as u8;
            px[1] = ((px[1] as u32 * 255) / a).min(255) as u8;
            px[2] = ((px[2] as u32 * 255) / a).min(255) as u8;
        }
    }

    let rgba_img = RgbaImage::from_raw(width, height, rgba_bytes)
        .ok_or_else(|| "Failed to build RGBA image from PDF page.".to_string())?;
    let mut png_buf = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(rgba_img)
        .write_to(&mut png_buf, ImageFormat::Png)
        .map_err(|e| format!("Failed to encode PDF page as PNG: {}", e))?;

    Ok((png_buf.into_inner(), width, height))
}

fn structure_extracted_pdf_text(raw_text: &str) -> Vec<TextBlock> {
    let mut blocks = Vec::new();
    let mut paragraph_buf = String::new();
    let mut bullet_buf = String::new();
    let mut pending_numbered_heading = false;
    let mut numbered_heading_words = 0usize;

    for raw_line in raw_text.lines() {
        let line = normalize_pdf_line(raw_line);

        if line.is_empty() {
            // Lopdf commonly emits a blank line between every word in generated PDFs.
            // Ignoring extraction-only blanks lets the text be reconstructed by sentence.
            continue;
        }

        if is_bullet_marker(&line) {
            if !paragraph_buf.is_empty() {
                blocks.push(TextBlock::plain(std::mem::take(&mut paragraph_buf)));
            }
            if !bullet_buf.is_empty() {
                blocks.push(TextBlock::plain(std::mem::take(&mut bullet_buf)));
            }
            bullet_buf.push_str("• ");
            continue;
        }

        if is_standalone_number(&line) {
            if !paragraph_buf.is_empty() {
                blocks.push(TextBlock::plain(std::mem::take(&mut paragraph_buf)));
            }
            pending_numbered_heading = true;
            numbered_heading_words = 0;
            paragraph_buf.push_str(&line);
            continue;
        }

        if let Some(level) = detect_heading_level(&line) {
            if !paragraph_buf.is_empty() {
                blocks.push(TextBlock::plain(std::mem::take(&mut paragraph_buf)));
            }
            blocks.push(TextBlock::heading(line, level));
            continue;
        }

        if is_list_or_bullet_line(&line) {
            if !paragraph_buf.is_empty() {
                blocks.push(TextBlock::plain(std::mem::take(&mut paragraph_buf)));
            }
            blocks.push(TextBlock::plain(line));
            continue;
        }

        if !bullet_buf.is_empty() {
            append_pdf_word(&mut bullet_buf, &line);
        } else if pending_numbered_heading {
            append_pdf_word(&mut paragraph_buf, &line);
            numbered_heading_words += 1;
            if numbered_heading_words >= 2 {
                let heading = std::mem::take(&mut paragraph_buf);
                blocks.push(TextBlock::heading(heading, 2));
                pending_numbered_heading = false;
                numbered_heading_words = 0;
            }
        } else if paragraph_buf.is_empty() {
            paragraph_buf.push_str(&line);
        } else if paragraph_buf.ends_with('-') {
            paragraph_buf.pop();
            paragraph_buf.push_str(&line);
        } else {
            paragraph_buf.push(' ');
            paragraph_buf.push_str(&line);
        }
    }

    if !bullet_buf.is_empty() {
        blocks.push(TextBlock::plain(bullet_buf));
    }
    if !paragraph_buf.is_empty() {
        blocks.push(TextBlock::plain(paragraph_buf));
    }

    blocks
}

fn append_pdf_word(buffer: &mut String, line: &str) {
    if !buffer.is_empty() && !buffer.ends_with(' ') {
        buffer.push(' ');
    }
    buffer.push_str(line);
}

fn is_bullet_marker(line: &str) -> bool {
    matches!(line, "•" | "▪" | "➢")
}

fn is_standalone_number(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.ends_with('.') {
        return false;
    }
    trimmed
        .trim_end_matches('.')
        .chars()
        .all(|c| c.is_ascii_digit() || c == '.')
        && trimmed.len() <= 6
}

fn normalize_pdf_line(line: &str) -> String {
    let mut normalized = String::new();
    let mut previous_was_space = false;

    for ch in line.trim_start().chars() {
        if ch.is_whitespace() {
            if !previous_was_space {
                normalized.push(' ');
            }
            previous_was_space = true;
        } else if ch.is_control() {
            continue;
        } else {
            let replacement = match ch {
                '\u{00a0}' => ' ',
                '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}' => '-',
                '\u{2022}' => '-',
                '\u{2018}' | '\u{2019}' => '\'',
                '\u{201c}' | '\u{201d}' => '"',
                '\u{2026}' => '.',
                other => other,
            };
            normalized.push(replacement);
            previous_was_space = false;
        }
    }

    normalized.trim_end().to_string()
}

fn detect_heading_level(line: &str) -> Option<u8> {
    let len = line.chars().count();
    if !(3..=75).contains(&len) {
        return None;
    }
    if matches!(line.chars().last(), Some('.' | ',' | ';' | '?')) {
        return None;
    }

    let letters: Vec<char> = line.chars().filter(|c| c.is_alphabetic()).collect();
    if letters.len() < 3 {
        return None;
    }

    if matches!(
        line,
        "Introduction" | "Conclusion" | "Summary" | "References" | "Appendix" | "Acknowledgements"
    ) {
        return Some(2);
    }

    if line.contains('-') && !line.contains(' ') {
        return Some(2);
    }

    // ALL-CAPS standalone short line -> Heading 1
    if letters.iter().all(|c| c.is_uppercase()) && len <= 60 {
        return Some(1);
    }

    // Numbered section heading like "1. Introduction" or "2.1 System Architecture"
    let first_token = line.split_whitespace().next().unwrap_or("");
    let is_numbered_section = first_token.ends_with('.')
        && first_token.len() <= 6
        && first_token
            .trim_end_matches('.')
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.');
    if is_numbered_section && len <= 65 {
        return Some(2);
    }

    // Title Case short line without trailing period -> Heading 2
    let words: Vec<&str> = line.split_whitespace().collect();
    if (2..=9).contains(&words.len()) {
        let capitalized_words = words
            .iter()
            .filter(|w| w.chars().next().map(|c| c.is_uppercase()).unwrap_or(false))
            .count();
        if capitalized_words * 100 / words.len() >= 75 {
            return Some(2);
        }
    }

    None
}

fn is_list_or_bullet_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    trimmed.starts_with("• ")
        || trimmed.starts_with("- ")
        || trimmed.starts_with("* ")
        || trimmed.starts_with("▪ ")
        || trimmed.starts_with("➢ ")
        || {
            let mut chars = trimmed.chars();
            let mut has_digit = false;
            for ch in chars.by_ref() {
                if ch.is_ascii_digit() {
                    has_digit = true;
                } else if ch == '.' || ch == ')' {
                    break;
                } else {
                    break;
                }
            }
            has_digit && chars.next().map(|ch| ch.is_whitespace()).unwrap_or(false)
        }
}

// PURE-RUST TEXT/BLOCK TO PDF TYPESETTER (printpdf)

fn render_blocks_to_pdf(blocks: &[TextBlock], title: &str) -> Vec<u8> {
    let mut doc = PdfDocument::new(title);
    doc.metadata.info.document_title = title.to_string();

    let page_width_mm = 210.0f32;
    let page_height_mm = 297.0f32;
    let margin_x_mm = 20.0f32;
    let margin_top_mm = 22.0f32;
    let margin_bottom_mm = 20.0f32;

    let mut pages: Vec<PdfPage> = Vec::new();
    let mut ops: Vec<Op> = Vec::new();
    let mut cursor_y_mm = page_height_mm - margin_top_mm;

    let effective_blocks: Vec<TextBlock> = if blocks.is_empty() {
        vec![TextBlock::plain(" ")]
    } else {
        blocks.to_vec()
    };

    for block in &effective_blocks {
        let (font_size_pt, line_height_mm, font, max_chars) = if block.is_heading {
            match block.heading_level {
                1 => (18.0, 8.5, BuiltinFont::HelveticaBold, 58),
                2 => (14.5, 7.0, BuiltinFont::HelveticaBold, 70),
                _ => (12.5, 6.2, BuiltinFont::HelveticaBold, 80),
            }
        } else if block.is_code {
            (9.5, 4.8, BuiltinFont::Courier, 88)
        } else {
            (11.0, 5.4, BuiltinFont::Helvetica, 86)
        };

        if block.is_heading && cursor_y_mm < page_height_mm - margin_top_mm - 5.0 {
            cursor_y_mm -= 3.0;
        }

        let wrapped_lines = wrap_text_lines(&block.text, max_chars);
        for line in wrapped_lines {
            if cursor_y_mm - line_height_mm < margin_bottom_mm {
                pages.push(PdfPage::new(
                    Mm(page_width_mm),
                    Mm(page_height_mm),
                    std::mem::take(&mut ops),
                ));
                cursor_y_mm = page_height_mm - margin_top_mm;
            }

            let safe_line = sanitize_pdf_winansi(&line);
            ops.push(Op::StartTextSection);
            ops.push(Op::SetFont {
                font: PdfFontHandle::Builtin(font),
                size: Pt(font_size_pt),
            });
            ops.push(Op::SetTextCursor {
                pos: printpdf::Point {
                    x: Mm(margin_x_mm).into(),
                    y: Mm(cursor_y_mm).into(),
                },
            });
            ops.push(Op::ShowText {
                items: vec![TextItem::Text(safe_line)],
            });
            ops.push(Op::EndTextSection);

            cursor_y_mm -= line_height_mm;
        }

        cursor_y_mm -= if block.is_code { 0.8 } else { 2.2 };
    }

    if !ops.is_empty() || pages.is_empty() {
        pages.push(PdfPage::new(Mm(page_width_mm), Mm(page_height_mm), ops));
    }

    let mut warnings = Vec::new();
    doc.with_pages(pages)
        .save(&PdfSaveOptions::default(), &mut warnings)
}

fn wrap_text_lines(text: &str, max_chars: usize) -> Vec<String> {
    if text.trim().is_empty() {
        return vec![String::new()];
    }

    let mut lines = Vec::new();
    for raw_line in text.lines() {
        if raw_line.trim().is_empty() {
            lines.push(String::new());
            continue;
        }

        let mut current = String::new();
        for word in raw_line.split_whitespace() {
            if current.is_empty() {
                if word.chars().count() > max_chars {
                    let mut chunk = String::new();
                    for ch in word.chars() {
                        chunk.push(ch);
                        if chunk.chars().count() >= max_chars {
                            lines.push(std::mem::take(&mut chunk));
                        }
                    }
                    current = chunk;
                } else {
                    current.push_str(word);
                }
            } else if current.chars().count() + 1 + word.chars().count() <= max_chars {
                current.push(' ');
                current.push_str(word);
            } else {
                lines.push(std::mem::take(&mut current));
                current.push_str(word);
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }

    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

fn sanitize_pdf_winansi(input: &str) -> String {
    input
        .chars()
        .map(|ch| match ch {
            '\t' => ' ',
            '•' => '-',
            '–' | '—' => '-',
            '‘' | '’' => '\'',
            '“' | '”' => '"',
            '…' => '.',
            c if (c as u32) <= 0xFF && !c.is_control() => c,
            _ => '?',
        })
        .collect()
}

fn write_bytes_unique(
    parent: &Path,
    stem: &str,
    ext: &str,
    bytes: &[u8],
) -> Result<PathBuf, String> {
    let mut counter = 0u32;
    loop {
        let filename = if counter == 0 {
            format!("{}.{}", stem, ext)
        } else {
            format!("{}_{}.{}", stem, counter, ext)
        };
        let output = parent.join(filename);

        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&output)
        {
            Ok(mut file) => {
                file.write_all(bytes)
                    .map_err(|e| format!("Could not write '{}': {}", output.display(), e))?;
                return Ok(output);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                counter = counter
                    .checked_add(1)
                    .ok_or_else(|| "Could not find an unused output filename.".to_string())?;
            }
            Err(e) => {
                return Err(format!("Could not create '{}': {}", output.display(), e));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_text_normalizes_unicode_and_keeps_hyphenated_words() {
        let blocks = structure_extracted_pdf_text(
            "Project\u{2014}Overview\n\nThis is a hyphen-\nated sentence.",
        );

        assert!(blocks.iter().any(|block| block.text == "Project-Overview"));
        assert!(
            blocks
                .iter()
                .any(|block| block.text == "This is a hyphenated sentence.")
        );
    }

    #[test]
    fn pdf_text_preserves_numbered_and_bullet_items() {
        let blocks = structure_extracted_pdf_text("1. First item\n- Second item\n* Third item");

        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[0].text, "1. First item");
        assert_eq!(blocks[1].text, "- Second item");
        assert_eq!(blocks[2].text, "* Third item");
    }

    #[test]
    fn pdf_text_does_not_split_short_sentences_into_separate_paragraphs() {
        let blocks = structure_extracted_pdf_text("This is the first line.\nThis continues it.");

        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].text, "This is the first line. This continues it.");
    }

    #[test]
    fn pdf_word_lines_with_blank_separators_form_readable_paragraphs() {
        let blocks = structure_extracted_pdf_text(
            "West\n\nLondon\n\nCollege\n\nis\n\ncommitted\n\nto\n\nproviding\n\na\n\nsafe\n\nenvironment.",
        );

        assert_eq!(blocks.len(), 1);
        assert_eq!(
            blocks[0].text,
            "West London College is committed to providing a safe environment."
        );
    }

    #[test]
    fn converts_sample_pdf_to_readable_docx() {
        let temp_dir =
            std::env::temp_dir().join(format!("unifyle_pdf_docx_test_{}", std::process::id()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let pdf_path = temp_dir.join("sample.pdf");
        let page = PdfPage::new(
            Mm(210.0),
            Mm(297.0),
            vec![
                Op::StartTextSection,
                Op::SetFont {
                    font: PdfFontHandle::Builtin(BuiltinFont::Helvetica),
                    size: Pt(12.0),
                },
                Op::SetTextCursor {
                    pos: printpdf::Point {
                        x: Mm(20.0).into(),
                        y: Mm(270.0).into(),
                    },
                },
                Op::ShowText {
                    items: vec![TextItem::Text("Sample PDF heading".to_string())],
                },
                Op::EndTextSection,
                Op::StartTextSection,
                Op::SetFont {
                    font: PdfFontHandle::Builtin(BuiltinFont::Helvetica),
                    size: Pt(12.0),
                },
                Op::SetTextCursor {
                    pos: printpdf::Point {
                        x: Mm(20.0).into(),
                        y: Mm(250.0).into(),
                    },
                },
                Op::ShowText {
                    items: vec![TextItem::Text("Sample paragraph content.".to_string())],
                },
                Op::EndTextSection,
            ],
        );
        let pdf_bytes = PdfDocument::new("Sample")
            .with_pages(vec![page])
            .save(&PdfSaveOptions::default(), &mut Vec::new());
        std::fs::write(&pdf_path, pdf_bytes).unwrap();

        let result = convert_text_or_web_sync(pdf_path.to_str().unwrap(), "docx").unwrap();
        let docx_path = PathBuf::from(&result.output_path);
        let file = File::open(&docx_path).unwrap();
        let mut archive = ZipArchive::new(BufReader::new(file)).unwrap();
        let mut document_xml = String::new();
        archive
            .by_name("word/document.xml")
            .unwrap()
            .read_to_string(&mut document_xml)
            .unwrap();

        assert!(document_xml.contains("Sample PDF heading"));
        assert!(document_xml.contains("Sample paragraph content."));
        eprintln!(
            "Conversion result: {}; warning: {:?}",
            docx_path.display(),
            result.warning
        );

        std::fs::remove_dir_all(temp_dir).unwrap();
    }
}
