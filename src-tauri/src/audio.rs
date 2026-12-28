use std::path::{Path, PathBuf};
use std::process::Command;
use serde::Serialize;

#[derive(Serialize)]
pub struct FfmpegStatus {
    pub available: bool,
    pub encoders: Vec<String>,
    pub error: Option<String>,
}

#[tauri::command]
pub async fn get_ffmpeg_status() -> FfmpegStatus {
    tauri::async_runtime::spawn_blocking(|| get_ffmpeg_status_sync(Path::new("ffmpeg")))
        .await
        .unwrap_or(FfmpegStatus {
            available: false,
            encoders: Vec::new(),
            error: Some("Could not run the FFmpeg status check.".to_string()),
        })
}

fn get_ffmpeg_status_sync(ffmpeg_path: &Path) -> FfmpegStatus {
    let output = match Command::new(ffmpeg_path)
        .args(["-hide_banner", "-encoders"])
        .output()
    {
        Ok(output) => output,
        Err(error) if error.kind() == ErrorKind::NotFound => return FfmpegStatus {
            available: false,
            encoders: Vec::new(),
            error: Some("FFmpeg was not found. Install FFmpeg and add it to PATH.".to_string()),
        },
        Err(error) => return FfmpegStatus {
            available: false,
            encoders: Vec::new(),
            error: Some(format!("Could not start FFmpeg: {}", error)),
        },
    };
    let output_text = String::from_utf8_lossy(&output.stdout);
    let encoders = output_text
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let flags = fields.next()?;
            if flags.len() != 6 {
                return None;
            }
            fields.next().map(str::to_string)
        })
        .collect();
    FfmpegStatus {
        available: output.status.success(),
        encoders,
        error: if output.status.success() {
            None
        } else {
            Some(format!(
                "FFmpeg returned an error while checking encoder support: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ))
        },
    }
}
use std::{fs::OpenOptions, io::ErrorKind};

pub(super) struct AudioFormat {
    pub(super) extension: &'static str,
    pub(super) codec: &'static str,
    pub(super) muxer: &'static str,
    pub(super) supports_bitrate: bool,
}

pub(super) fn audio_format(format: &str) -> Result<AudioFormat, String> {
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
pub async fn is_ffmpeg_available() -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(|| check_ffmpeg_available(Path::new("ffmpeg")))
        .await
        .map_err(|error| format!("Background task failed: {}", error))?
}

fn check_ffmpeg_available(ffmpeg_path: &Path) -> Result<bool, String> {
    match Command::new(ffmpeg_path).arg("-version").output() {
        Ok(output) => Ok(output.status.success()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("Could not check FFmpeg availability: {}", error)),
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

fn humanize_ffmpeg_error(details: &str) -> String {
    let lowercase = details.to_ascii_lowercase();
    if lowercase.contains("unknown encoder") || lowercase.contains("encoder not found") {
        "A required audio encoder is missing from this FFmpeg build.".to_string()
    } else if lowercase.contains("invalid argument") || lowercase.contains("invalid data") {
        "The input file is not readable or is not in a supported audio format.".to_string()
    } else if details.len() > 600 {
        format!("{}...", &details[..600])
    } else {
        details.to_string()
    }
}

fn convert_audio_sync(
    input_path: &str,
    output_format: &str,
    bitrate_kbps: u32,
) -> Result<String, String> {
    convert_audio_with_ffmpeg(input_path, output_format, bitrate_kbps, Path::new("ffmpeg"))
}

fn convert_audio_with_ffmpeg(
    input_path: &str,
    output_format: &str,
    bitrate_kbps: u32,
    ffmpeg_path: &Path,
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
    let mut command = Command::new(ffmpeg_path);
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
            format!(
                "FFmpeg could not convert the audio: {}",
                humanize_ffmpeg_error(&details)
            )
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
    use super::{audio_format, convert_audio_with_ffmpeg};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_DIR: AtomicU64 = AtomicU64::new(0);

    fn test_directory() -> PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "unifyle_audio_test_{}_{}",
            std::process::id(),
            NEXT_TEST_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    fn ffmpeg_available() -> bool {
        matches!(
            Command::new("ffmpeg").arg("-version").output(),
            Ok(output) if output.status.success()
        )
    }

    fn write_silent_wav(path: &Path) {
        let sample_rate = 8_000u32;
        let sample_count = 800u32;
        let data_size = sample_count * 2;
        let mut wav = Vec::with_capacity((44 + data_size) as usize);

        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_size).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&sample_rate.to_le_bytes());
        wav.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_size.to_le_bytes());
        wav.resize((44 + data_size) as usize, 0);

        fs::write(path, wav).unwrap();
    }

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

    #[test]
    fn reports_missing_ffmpeg_as_unavailable() {
        let directory = test_directory();
        let missing_ffmpeg = directory.join("ffmpeg-not-installed");

        assert_eq!(super::check_ffmpeg_available(&missing_ffmpeg), Ok(false));

        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn reports_missing_ffmpeg_and_removes_reserved_output() {
        let directory = test_directory();
        let input = directory.join("sample.wav");
        fs::write(&input, b"input").unwrap();
        let missing_ffmpeg = directory.join("ffmpeg-not-installed");

        let error =
            convert_audio_with_ffmpeg(input.to_str().unwrap(), "flac", 128, &missing_ffmpeg)
                .unwrap_err();

        assert!(error.contains("FFmpeg was not found"), "{error}");
        assert!(!directory.join("sample.flac").exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn converts_valid_audio_when_ffmpeg_is_available() {
        if !ffmpeg_available() {
            eprintln!("Skipping FFmpeg integration test: FFmpeg is not installed.");
            return;
        }

        let directory = test_directory();
        let input = directory.join("sample.wav");
        write_silent_wav(&input);

        let output =
            convert_audio_with_ffmpeg(input.to_str().unwrap(), "flac", 128, Path::new("ffmpeg"))
                .unwrap();

        let output = PathBuf::from(output);
        assert!(output.is_file());
        assert!(fs::metadata(&output).unwrap().len() > 0);
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn reports_rejected_audio_and_removes_incomplete_output_when_ffmpeg_is_available() {
        if !ffmpeg_available() {
            eprintln!("Skipping FFmpeg integration test: FFmpeg is not installed.");
            return;
        }

        let directory = test_directory();
        let input = directory.join("invalid.wav");
        fs::write(&input, b"not a valid audio file").unwrap();

        let error =
            convert_audio_with_ffmpeg(input.to_str().unwrap(), "flac", 128, Path::new("ffmpeg"))
                .unwrap_err();

        assert!(
            error.contains("FFmpeg could not convert the audio"),
            "{error}"
        );
        assert!(!directory.join("invalid.flac").exists());
        fs::remove_dir_all(directory).unwrap();
    }
}
