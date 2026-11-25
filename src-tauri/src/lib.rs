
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

    let extension = output_format.to_lowercase();

let output_extension = if extension == "jpeg" {
    "jpg"
} else {
    extension.as_str()
};

// Check whether the input already has the requested format
let input_extension = input
    .extension()
    .and_then(|ext| ext.to_str())
    .unwrap_or("")
    .to_lowercase();

let normalized_input_extension = if input_extension == "jpeg" {
    "jpg"
} else {
    input_extension.as_str()
};


// Generate a safe output filename without overwriting existing files
let base_output = if normalized_input_extension == output_extension {
    let stem = input
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("converted");

    let parent = input
        .parent()
        .unwrap_or(std::path::Path::new(""));

    parent.join(format!("{}_converted", stem))
        .with_extension(output_extension)
} else {
    input.with_extension(output_extension)
};

// Find an available filename
let mut output = base_output.clone();       
let base_output = if normalized_input_extension == output_extension {
    let stem = input
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("converted");

    let parent = input
        .parent()
        .unwrap_or(std::path::Path::new(""));

    let safe_stem = if stem.ends_with("_converted") {
        stem.to_string()
    } else {
        format!("{}_converted", stem)
    };

    parent
        .join(safe_stem)
        .with_extension(output_extension)
} else {
    input.with_extension(output_extension)
};

// Find an available filename without overwriting existing files
let mut output = base_output.clone();
let mut counter = 1;

while output.exists() {
    let stem = base_output
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("converted");

    let parent = base_output
        .parent()
        .unwrap_or(std::path::Path::new(""));

    output = parent
        .join(format!("{}_{}", stem, counter))
        .with_extension(output_extension);

    counter += 1;
}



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
