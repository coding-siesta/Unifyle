use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs::OpenOptions, io::ErrorKind};

struct AudioFormat {
    extension: &'static str,
    codec: &'static str,
    muxer: &'static str,
    supports_bitrate: bool,
}

fn audio_format(format: &str) -> Result<AudioFormat, String> {
    match format
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase()
        .as_str()
    {
        "mp3" => Ok(AudioFormat {
            extension: "mp3",
            codec: "libmp3lame",
            muxer: "mp3",
            supports_bitrate: true,
        }),
        "wav" => Ok(AudioFormat {
            extension: "wav",
            codec: "pcm_s16le",
            muxer: "wav",
            supports_bitrate: false,
        }),
        "flac" => Ok(AudioFormat {
            extension: "flac",
            codec: "flac",
            muxer: "flac",
            supports_bitrate: false,
        }),
        "aac" => Ok(AudioFormat {
            extension: "aac",
            codec: "aac",
            muxer: "adts",
            supports_bitrate: true,
        }),
        "ogg" => Ok(AudioFormat {
            extension: "ogg",
            codec: "libvorbis",
            muxer: "ogg",
            supports_bitrate: true,
        }),
        _ => Err(format!("Unsupported audio output format: {}", format)),
    }
}

#[tauri::command]
pub async fn convert_audio(
    input_path: String,
    output_format: String,
    bitrate_kbps: u32,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        convert_audio_sync(&input_path, &output_format, bitrate_kbps)
    })
    .await
    .map_err(|error| format!("Background task failed: {}", error))?
}

fn convert_audio_sync(
    input_path: &str,
    output_format: &str,
    bitrate_kbps: u32,
) -> Result<String, String> {
    let input = PathBuf::from(input_path);
    if !input.is_file() {
        return Err(format!(
            "Input file '{}' does not exist or is not a file.",
            input.display()
        ));
    }

    let input_extension = input
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(
        input_extension.as_str(),
        "mp3" | "wav" | "flac" | "aac" | "ogg"
    ) {
        return Err(format!(
            "Unsupported audio input format: .{}",
            input_extension
        ));
    }

    let format = audio_format(output_format)?;
    if format.supports_bitrate && !matches!(bitrate_kbps, 64 | 96 | 128 | 160 | 192 | 256 | 320) {
        return Err("Choose a supported audio bitrate between 64 and 320 kbps.".to_string());
    }

    let output = reserve_output_path(&input, format.extension)?;
    let mut command = Command::new("ffmpeg");
    command
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(&input)
        .args(["-map", "0:a:0", "-vn", "-c:a", format.codec]);
    if format.supports_bitrate {
        command.args(["-b:a", &format!("{}k", bitrate_kbps)]);
    }
    let result = command.args(["-f", format.muxer]).arg(&output).output();
    let result = match result {
        Ok(result) => result,
        Err(error) => {
            let message = if error.kind() == ErrorKind::NotFound {
                "FFmpeg was not found. Install FFmpeg and make sure it is available on PATH."
                    .to_string()
            } else {
                format!("Could not start FFmpeg: {}", error)
            };
            return match remove_incomplete_output(&output) {
                Ok(()) => Err(message),
                Err(cleanup) => Err(format!("{} {}", message, cleanup)),
            };
        }
    };

    if !result.status.success() {
        let details = String::from_utf8_lossy(&result.stderr).trim().to_string();
        let message = if details.is_empty() {
            format!("FFmpeg failed with status {}.", result.status)
        } else {
            format!("FFmpeg could not convert the audio: {}", details)
        };
        return match remove_incomplete_output(&output) {
            Ok(()) => Err(message),
            Err(cleanup) => Err(format!("{} {}", message, cleanup)),
        };
    }

    Ok(output.to_string_lossy().into_owned())
}

fn reserve_output_path(input: &Path, extension: &str) -> Result<PathBuf, String> {
    let parent = input.parent().unwrap_or_else(|| Path::new(""));
    let raw_stem = input
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("converted");
    let input_extension = input
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let base_stem = if input_extension == extension && !raw_stem.ends_with("_converted") {
        format!("{}_converted", raw_stem)
    } else {
        raw_stem.to_string()
    };

    let mut output = parent.join(format!("{}.{}", base_stem, extension));
    let mut counter = 1u32;
    loop {
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&output)
        {
            Ok(_) => return Ok(output),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                output = parent.join(format!("{}_{}.{}", base_stem, counter, extension));
                counter = counter.checked_add(1).ok_or_else(|| {
                    format!(
                        "Could not find an unused output filename for '{}'.",
                        input.display()
                    )
                })?;
            }
            Err(error) => {
                return Err(format!(
                    "Could not create audio output '{}': {}",
                    output.display(),
                    error
                ));
            }
        }
    }
}

fn remove_incomplete_output(output: &Path) -> Result<(), String> {
    match std::fs::remove_file(output) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Could not remove incomplete audio output '{}': {}",
            output.display(),
            error
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::audio_format;

    #[test]
    fn maps_supported_audio_formats_to_encoders() {
        for format in ["mp3", "wav", "flac", "aac", "ogg"] {
            assert!(audio_format(format).is_ok(), "{format}");
        }
        assert!(audio_format("m4a").is_err());
    }

    #[test]
    fn bitrate_only_applies_to_lossy_formats() {
        assert!(audio_format("mp3").unwrap().supports_bitrate);
        assert!(audio_format("aac").unwrap().supports_bitrate);
        assert!(audio_format("ogg").unwrap().supports_bitrate);
        assert!(!audio_format("wav").unwrap().supports_bitrate);
        assert!(!audio_format("flac").unwrap().supports_bitrate);
    }
}
