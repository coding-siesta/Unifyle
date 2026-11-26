use docx_rs::{Docx, Paragraph, Run, RunFonts};
use lopdf::Document as LopdfDocument;
use printpdf::{
    BuiltinFont, Mm, Op, PdfDocument, PdfFontHandle, PdfPage, PdfSaveOptions, Pt, TextItem,
};
use pulldown_cmark::{Event, HeadingLevel, Options as MdOptions, Parser, Tag, TagEnd, html};
use quick_xml::Reader;
use quick_xml::events::Event as XmlEvent;
use serde::Serialize;
use std::fs::{File, OpenOptions};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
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
    let out_ext = output_format
        .trim()
        .trim_start_matches('.')
        .to_lowercase();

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
            let blocks: Vec<TextBlock> = txt
                .lines()
                .map(|line| TextBlock {
                    text: line.to_string(),
                    is_heading: false,
                    heading_level: 0,
                    is_code: false,
                })
                .collect();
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
            let blocks: Vec<TextBlock> = txt
                .lines()
                .map(|line| TextBlock {
                    text: line.to_string(),
                    is_heading: false,
                    heading_level: 0,
                    is_code: false,
                })
                .collect();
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

        // 4.5 — PDF -> DOCX (Best-Effort)
        ("pdf", "docx") => {
            let blocks = extract_pdf_text_blocks(&input)?;
            let docx_bytes = build_docx_from_blocks(&blocks)?;
            let out_path = write_bytes_unique(parent, &stem, "docx", &docx_bytes)?;
            Ok(TextWebConvertResult {
                output_path: out_path.to_string_lossy().into_owned(),
                warning: Some(
                    "Best-effort PDF to DOCX conversion: selectable text paragraphs were extracted, but multi-column layouts, custom fonts, complex tables, and vector graphics may require manual formatting."
                        .to_string(),
                ),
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
                blocks.push(TextBlock {
                    text: current_text.trim().to_string(),
                    is_heading: true,
                    heading_level,
                    is_code: false,
                });
                current_text.clear();
                heading_level = 0;
            }
            Event::Start(Tag::CodeBlock(_)) => {
                in_code_block = true;
            }
            Event::End(TagEnd::CodeBlock) => {
                for line in current_text.lines() {
                    blocks.push(TextBlock {
                        text: line.to_string(),
                        is_heading: false,
                        heading_level: 0,
                        is_code: true,
                    });
                }
                current_text.clear();
                in_code_block = false;
            }
            Event::Start(Tag::Item) => {
                in_list_item = true;
                current_text.push_str("- ");
            }
            Event::End(TagEnd::Item) => {
                blocks.push(TextBlock {
                    text: current_text.trim_end().to_string(),
                    is_heading: false,
                    heading_level: 0,
                    is_code: false,
                });
                current_text.clear();
                in_list_item = false;
            }
            Event::End(TagEnd::Paragraph) => {
                if !in_list_item && !current_text.trim().is_empty() {
                    blocks.push(TextBlock {
                        text: current_text.trim().to_string(),
                        is_heading: false,
                        heading_level: 0,
                        is_code: false,
                    });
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
        blocks.push(TextBlock {
            text: current_text.trim().to_string(),
            is_heading: heading_level > 0,
            heading_level,
            is_code: in_code_block,
        });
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
                    blocks.push(TextBlock {
                        text: decode_basic_html_entities(current.trim()),
                        is_heading: heading_level > 0,
                        heading_level,
                        is_code: false,
                    });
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
        blocks.push(TextBlock {
            text: decode_basic_html_entities(current.trim()),
            is_heading: heading_level > 0,
            heading_level,
            is_code: false,
        });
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

    loop {
        match reader.read_event() {
            Ok(XmlEvent::Start(ref e)) => {
                let local_name = e.local_name();
                match local_name.as_ref() {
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
                        blocks.push(TextBlock {
                            text: current_para.clone(),
                            is_heading: heading_level > 0,
                            heading_level,
                            is_code: false,
                        });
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
        let mut run = Run::new().add_text(&block.text);
        if block.is_heading {
            let size_half_pts = match block.heading_level {
                1 => 36,
                2 => 28,
                _ => 24,
            };
            run = run.bold().size(size_half_pts);
        } else if block.is_code {
            run = run
                .fonts(RunFonts::new().ascii("Courier New"))
                .size(20);
        } else {
            run = run.size(22);
        }

        docx = docx.add_paragraph(Paragraph::new().add_run(run));
    }

    let mut cursor = std::io::Cursor::new(Vec::new());
    docx.build()
        .pack(&mut cursor)
        .map_err(|e| format!("Could not generate DOCX archive: {}", e))?;
    Ok(cursor.into_inner())
}

// ============================================================================
// 4.5 — BEST-EFFORT PDF -> DOCX TEXT EXTRACTION
// ============================================================================

fn extract_pdf_text_blocks(pdf_path: &Path) -> Result<Vec<TextBlock>, String> {
    let doc = LopdfDocument::load(pdf_path)
        .map_err(|e| format!("Could not load PDF '{}': {}", pdf_path.display(), e))?;

    if doc.is_encrypted() {
        return Err("Encrypted or password-protected PDFs cannot be converted to DOCX.".to_string());
    }

    let pages = doc.get_pages();
    if pages.is_empty() {
        return Err("The PDF document contains no pages.".to_string());
    }

    let mut blocks = Vec::new();
    let total_pages = pages.len();

    for (idx, (page_num, _)) in pages.iter().enumerate() {
        if total_pages > 1 {
            blocks.push(TextBlock {
                text: format!("Page {}", page_num),
                is_heading: true,
                heading_level: 2,
                is_code: false,
            });
        }

        let extracted = doc.extract_text(&[*page_num]).unwrap_or_default();
        let lines: Vec<&str> = extracted.lines().collect();

        if lines.is_empty() {
            blocks.push(TextBlock {
                text: "[No selectable text found on this page — page may contain scanned images.]"
                    .to_string(),
                is_heading: false,
                heading_level: 0,
                is_code: false,
            });
        } else {
            for line in lines {
                let trimmed = line.trim();
                if !trimmed.is_empty() {
                    blocks.push(TextBlock {
                        text: trimmed.to_string(),
                        is_heading: false,
                        heading_level: 0,
                        is_code: false,
                    });
                }
            }
        }

        if idx + 1 < total_pages {
            blocks.push(TextBlock {
                text: String::new(),
                is_heading: false,
                heading_level: 0,
                is_code: false,
            });
        }
    }

    Ok(blocks)
}

// ============================================================================
// PURE-RUST TEXT/BLOCK TO PDF TYPESETTER (printpdf)
// ============================================================================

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
        vec![TextBlock {
            text: " ".to_string(),
            is_heading: false,
            heading_level: 0,
            is_code: false,
        }]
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