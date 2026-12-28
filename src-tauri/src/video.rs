use crate::audio::audio_format;
use std::fs::OpenOptions;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

struct VideoFormat {
    extension: &'static str,
    video_codec: &'static str,
    audio_codec: &'static str,
}

fn video_format(format: &str) -> Result<VideoFormat, String> {
    let format = format.trim().trim_start_matches('.').to_ascii_lowercase();
    match format.as_str() {
        "mp4" | "mov" | "mkv" => Ok(VideoFormat {
            extension: match format.as_str() {
                "mov" => "mov",
                "mkv" => "mkv",
                _ => "mp4",
            },
            video_codec: "libx264",
            audio_codec: "aac",
        }),
        "avi" => Ok(VideoFormat {
            extension: "avi",
            video_codec: "mpeg4",
            audio_codec: "libmp3lame",
        }),
        "webm" => Ok(VideoFormat {
            extension: "webm",
            video_codec: "libvpx-vp9",
            audio_codec: "libopus",
        }),
        _ => Err(format!("Unsupported video output format: {}", format)),
    }
}

fn video_input(path: &str) -> Result<PathBuf, String> {
    let input = PathBuf::from(path);
    if !input.is_file() {
        return Err(format!(
            "Input file '{}' does not exist or is not a file.",
            input.display()
        ));
    }

    let extension = input
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !matches!(extension.as_str(), "mp4" | "mkv" | "mov" | "avi" | "webm") {
        return Err(format!("Unsupported video input format: .{}", extension));
    }

    Ok(input)
}

#[tauri::command]
pub async fn convert_video(
    input_path: String,
    output_format: String,
    resolution: String,
    quality: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        convert_video_sync(
            &input_path,
            &output_format,
            &resolution,
            &quality,
            Path::new("ffmpeg"),
        )
    })
    .await
    .map_err(|error| format!("Background task failed: {}", error))?
}

fn convert_video_sync(
    input_path: &str,
    output_format: &str,
    resolution: &str,
    quality: &str,
    ffmpeg_path: &Path,
) -> Result<String, String> {
    let input = video_input(input_path)?;
    let format = video_format(output_format)?;
    let max_height = match resolution {
        "original" => None,
        "480" => Some(480),
        "720" => Some(720),
        "1080" => Some(1080),
        "1440" => Some(1440),
        "2160" => Some(2160),
        _ => return Err(format!("Unsupported video resolution: {}", resolution)),
    };
    if !matches!(quality, "low" | "medium" | "high") {
        return Err(format!("Unsupported video quality: {}", quality));
    }

    let output = reserve_output_path(&input, format.extension)?;
    let mut command = Command::new(ffmpeg_path);
    command
        .args(["-nostdin", "-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(&input)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "0:a?",
            "-sn",
            "-dn",
            "-c:v",
            format.video_codec,
        ]);

    match format.video_codec {
        "libx264" => {
            let crf = match quality {
                "low" => "30",
                "medium" => "23",
                _ => "18",
            };
            command.args(["-preset", "medium", "-crf", crf]);
        }
        "mpeg4" => {
            let qscale = match quality {
                "low" => "6",
                "medium" => "4",
                _ => "2",
            };
            command.args(["-q:v", qscale]);
        }
        "libvpx-vp9" => {
            let crf = match quality {
                "low" => "40",
                "medium" => "32",
                _ => "24",
            };
            command.args([
                "-crf",
                crf,
                "-b:v",
                "0",
                "-deadline",
                "good",
                "-cpu-used",
                "4",
            ]);
        }
        _ => unreachable!("video_format only returns supported codecs"),
    }

    command.args(["-c:a", format.audio_codec]);
    if let Some(height) = max_height {
        command.args(["-vf", &format!("scale=-2:min({}\\,ih)", height)]);
    }
    if matches!(format.extension, "mp4" | "mov") {
        command.args(["-movflags", "+faststart"]);
    }

    run_ffmpeg(command.arg(&output), &output, "video conversion")?;
    Ok(output.to_string_lossy().into_owned())
}

#[tauri::command]
pub async fn extract_audio_from_video(
    input_path: String,
    output_format: String,
    bitrate_kbps: u32,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        extract_audio_sync(
            &input_path,
            &output_format,
            bitrate_kbps,
            Path::new("ffmpeg"),
        )
    })
    .await
    .map_err(|error| format!("Background task failed: {}", error))?
}

fn extract_audio_sync(
    input_path: &str,
    output_format: &str,
    bitrate_kbps: u32,
    ffmpeg_path: &Path,
) -> Result<String, String> {
    let input = video_input(input_path)?;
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

    run_ffmpeg(
        command.args(["-f", format.muxer]).arg(&output),
        &output,
        "audio extraction",
    )?;
    Ok(output.to_string_lossy().into_owned())
}

fn humanize_ffmpeg_error(details: &str) -> String {
    let lowercase = details.to_ascii_lowercase();
    if lowercase.contains("unknown encoder") || lowercase.contains("encoder not found") {
        "A required video or audio encoder is missing from this FFmpeg build.".to_string()
    } else if lowercase.contains("invalid argument") || lowercase.contains("invalid data") {
        "The input file is unreadable or may use an unsupported media format.".to_string()
    } else if lowercase.contains("does not contain") || lowercase.contains("stream specifier") {
        "The input does not contain the audio or video stream required by this operation.".to_string()
    } else if details.len() > 600 {
        format!("{}...", &details[..600])
    } else {
        details.to_string()
    }
}

fn run_ffmpeg(command: &mut Command, output: &Path, operation: &str) -> Result<(), String> {
    let result = match command.output() {
        Ok(result) => result,
        Err(error) => {
            let message = if error.kind() == ErrorKind::NotFound {
                "FFmpeg was not found. Install FFmpeg and make sure it is available on PATH."
                    .to_string()
            } else {
                format!("Could not start FFmpeg: {}", error)
            };
            return match remove_incomplete_output(output) {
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
                "FFmpeg could not complete {}: {}",
                operation,
                humanize_ffmpeg_error(&details)
            )
        };
        return match remove_incomplete_output(output) {
            Ok(()) => Err(message),
            Err(cleanup) => Err(format!("{} {}", message, cleanup)),
        };
    }

    Ok(())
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
                    "Could not create video output '{}': {}",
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
            "Could not remove incomplete output '{}': {}",
            output.display(),
            error
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::{convert_video_sync, extract_audio_sync, video_format};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEST_DIR: AtomicU64 = AtomicU64::new(0);

    fn test_directory() -> PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "unifyle_video_test_{}_{}",
            std::process::id(),
            NEXT_TEST_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    fn ffmpeg_encoders() -> Option<String> {
        let output = Command::new("ffmpeg")
            .args(["-hide_banner", "-encoders"])
            .output()
            .ok()?;
        output.status.success().then(|| {
            format!(
                "{}{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            )
        })
    }

    #[test]
    fn maps_supported_video_containers_to_encoders() {
        for format in ["mp4", "mkv", "mov", "avi", "webm"] {
            assert!(video_format(format).is_ok(), "{format}");
        }
        assert!(video_format("wmv").is_err());
    }

    #[test]
    fn rejects_invalid_video_options_before_starting_ffmpeg() {
        let directory = test_directory();
        let input = directory.join("sample.mp4");
        fs::write(&input, b"input").unwrap();
        let missing_ffmpeg = directory.join("ffmpeg-not-installed");

        assert!(
            convert_video_sync(
                input.to_str().unwrap(),
                "mp4",
                "360",
                "high",
                &missing_ffmpeg
            )
            .unwrap_err()
            .contains("Unsupported video resolution")
        );
        assert!(
            convert_video_sync(
                input.to_str().unwrap(),
                "mp4",
                "original",
                "ultra",
                &missing_ffmpeg
            )
            .unwrap_err()
            .contains("Unsupported video quality")
        );
        assert!(
            extract_audio_sync(input.to_str().unwrap(), "mp3", 48, &missing_ffmpeg)
                .unwrap_err()
                .contains("supported audio bitrate")
        );

        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn removes_reserved_outputs_when_ffmpeg_is_missing() {
        let directory = test_directory();
        let input = directory.join("sample.mp4");
        fs::write(&input, b"input").unwrap();
        let missing_ffmpeg = directory.join("ffmpeg-not-installed");

        let error = convert_video_sync(
            input.to_str().unwrap(),
            "webm",
            "original",
            "medium",
            &missing_ffmpeg,
        )
        .unwrap_err();

        assert!(error.contains("FFmpeg was not found"), "{error}");
        assert!(!directory.join("sample.webm").exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn rejects_non_video_inputs() {
        let directory = test_directory();
        let input = directory.join("sample.wav");
        fs::write(&input, b"input").unwrap();

        let error = convert_video_sync(
            input.to_str().unwrap(),
            "mp4",
            "original",
            "medium",
            Path::new("ffmpeg"),
        )
        .unwrap_err();
        assert!(error.contains("Unsupported video input format"), "{error}");

        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn converts_video_and_extracts_audio_when_required_encoders_are_available() {
        let Some(encoders) = ffmpeg_encoders() else {
            eprintln!("Skipping FFmpeg integration test: FFmpeg is not installed.");
            return;
        };
        if !["mpeg4", "libx264", "aac", "flac"]
            .iter()
            .all(|encoder| encoders.contains(encoder))
        {
            eprintln!("Skipping FFmpeg integration test: required encoders are unavailable.");
            return;
        }

        let directory = test_directory();
        let input = directory.join("sample.avi");
        let generated = Command::new("ffmpeg")
            .args([
                "-nostdin",
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=black:s=64x64:d=0.25",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=1000:duration=0.25",
                "-c:v",
                "mpeg4",
                "-c:a",
                "pcm_s16le",
                "-shortest",
                "-y",
            ])
            .arg(&input)
            .output()
            .unwrap();
        assert!(
            generated.status.success(),
            "{}",
            String::from_utf8_lossy(&generated.stderr)
        );

        let video_output = convert_video_sync(
            input.to_str().unwrap(),
            "mp4",
            "480",
            "medium",
            Path::new("ffmpeg"),
        )
        .unwrap();
        assert!(Path::new(&video_output).is_file());
        assert!(fs::metadata(&video_output).unwrap().len() > 0);

        let audio_output =
            extract_audio_sync(input.to_str().unwrap(), "flac", 192, Path::new("ffmpeg")).unwrap();
        assert!(Path::new(&audio_output).is_file());
        assert!(fs::metadata(&audio_output).unwrap().len() > 0);
        fs::remove_dir_all(directory).unwrap();
    }
}
