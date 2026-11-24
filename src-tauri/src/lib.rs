
use std::path::PathBuf;

#[tauri::command]
fn greet(name: &str) -> String {
    format!("Hello, {}! You've been greeted from Rust!", name)
}

#[tauri::command]
fn convert_image(
    input_path: String,
    output_format: String,
) -> Result<String, String> {
    let input = PathBuf::from(&input_path);

    if !input.exists() {
        return Err("Input file does not exist.".to_string());
    }

    let format = match output_format.to_lowercase().as_str() {
        "png" => image::ImageFormat::Png,
        "jpg" | "jpeg" => image::ImageFormat::Jpeg,
        "webp" => image::ImageFormat::WebP,
        _ => return Err("Unsupported output format.".to_string()),
    };

    let mut output = input.clone();

    let extension = output_format.to_lowercase();

    output.set_extension(if extension == "jpeg" {
        "jpg"
    } else {
        extension.as_str()
    });

    let image = image::open(&input)
        .map_err(|error| format!("Could not open image: {}", error))?;

    image.save_with_format(&output, format)
        .map_err(|error| format!("Could not convert image: {}", error))?;

    Ok(output.to_string_lossy().to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            greet,
            convert_image
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
