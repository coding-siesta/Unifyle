use serde::Serialize;
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Component, Path, PathBuf};
use tar::{Archive as TarArchive, Builder as TarBuilder, Header};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveEntry {
    name: String,
    size: u64,
    is_directory: bool,
}

#[tauri::command]
pub async fn create_archive(
    input_paths: Vec<String>,
    archive_format: String,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || create_archive_sync(&input_paths, &archive_format))
        .await
        .map_err(|error| format!("Background task failed: {}", error))?
}

#[tauri::command]
pub async fn extract_archive(input_path: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || extract_archive_sync(&input_path))
        .await
        .map_err(|error| format!("Background task failed: {}", error))?
}

#[tauri::command]
pub async fn preview_archive(input_path: String) -> Result<Vec<ArchiveEntry>, String> {
    tauri::async_runtime::spawn_blocking(move || preview_archive_sync(&input_path))
        .await
        .map_err(|error| format!("Background task failed: {}", error))?
}

fn create_archive_sync(input_paths: &[String], archive_format: &str) -> Result<String, String> {
    if input_paths.is_empty() {
        return Err("Select at least one file to add to the archive.".to_string());
    }

    let extension = match archive_format
        .trim()
        .trim_start_matches('.')
        .to_lowercase()
        .as_str()
    {
        "zip" => "zip",
        "tar" => "tar",
        _ => return Err(format!("Unsupported archive format: {}", archive_format)),
    };

    let inputs = input_paths
        .iter()
        .map(|path| {
            let input = PathBuf::from(path);
            if !input.is_file() {
                return Err(format!(
                    "'{}' does not exist or is not a file.",
                    input.display()
                ));
            }
            Ok(input)
        })
        .collect::<Result<Vec<_>, _>>()?;

    let parent = inputs[0].parent().unwrap_or_else(|| Path::new(""));
    let stem = inputs[0]
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("archive");
    let (output, file) = create_unique_file(parent, stem, extension)?;

    let result = if extension == "zip" {
        write_zip(file, &inputs)
    } else {
        write_tar(file, &inputs)
    };
    if let Err(error) = result {
        return match fs::remove_file(&output) {
            Ok(()) => Err(error),
            Err(cleanup_error) => Err(format!(
                "{} Could not remove incomplete archive '{}': {}",
                error,
                output.display(),
                cleanup_error
            )),
        };
    }

    Ok(output.to_string_lossy().into_owned())
}

fn write_zip(file: File, inputs: &[PathBuf]) -> Result<(), String> {
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut names = HashSet::new();

    for input in inputs {
        let name = archive_file_name(input)?;
        if !names.insert(name.clone()) {
            return Err(format!(
                "More than one selected file is named '{}'. Select files with unique names.",
                name
            ));
        }
        writer
            .start_file(&name, options)
            .map_err(|error| format!("Could not add '{}' to ZIP archive: {}", name, error))?;
        let mut source = File::open(input)
            .map_err(|error| format!("Could not read '{}': {}", input.display(), error))?;
        io::copy(&mut source, &mut writer)
            .map_err(|error| format!("Could not write '{}' to ZIP archive: {}", name, error))?;
    }

    writer
        .finish()
        .map(|_| ())
        .map_err(|error| format!("Could not finish ZIP archive: {}", error))
}

fn write_tar(file: File, inputs: &[PathBuf]) -> Result<(), String> {
    let mut builder = TarBuilder::new(file);
    let mut names = HashSet::new();

    for input in inputs {
        let name = archive_file_name(input)?;
        if !names.insert(name.clone()) {
            return Err(format!(
                "More than one selected file is named '{}'. Select files with unique names.",
                name
            ));
        }
        let mut source = File::open(input)
            .map_err(|error| format!("Could not read '{}': {}", input.display(), error))?;
        let size = source
            .metadata()
            .map_err(|error| format!("Could not inspect '{}': {}", input.display(), error))?
            .len();
        let mut header = Header::new_gnu();
        header.set_size(size);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, name, &mut source)
            .map_err(|error| {
                format!(
                    "Could not add '{}' to TAR archive: {}",
                    input.display(),
                    error
                )
            })?;
    }

    builder
        .finish()
        .map_err(|error| format!("Could not finish TAR archive: {}", error))
}

fn extract_archive_sync(input_path: &str) -> Result<String, String> {
    let input = archive_input(input_path)?;
    let extension = archive_extension(&input)?;
    let output_dir = create_unique_directory(&input)?;

    let result = if extension == "zip" {
        extract_zip(&input, &output_dir)
    } else {
        extract_tar(&input, &output_dir)
    };
    if let Err(error) = result {
        return match fs::remove_dir_all(&output_dir) {
            Ok(()) => Err(error),
            Err(cleanup_error) => Err(format!(
                "{} Could not remove incomplete extraction '{}': {}",
                error,
                output_dir.display(),
                cleanup_error
            )),
        };
    }

    Ok(output_dir.to_string_lossy().into_owned())
}

fn extract_zip(input: &Path, output_dir: &Path) -> Result<(), String> {
    let file = File::open(input)
        .map_err(|error| format!("Could not open archive '{}': {}", input.display(), error))?;
    let mut archive = ZipArchive::new(file).map_err(|error| {
        format!(
            "Could not read ZIP archive '{}': {}",
            input.display(),
            error
        )
    })?;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("Could not read ZIP entry {}: {}", index, error))?;
        let name = entry.name().to_string();
        let relative = entry
            .enclosed_name()
            .ok_or_else(|| format!("ZIP entry '{}' has an unsafe path.", name))?
            .to_path_buf();
        let output = output_dir.join(relative);

        if let Some(mode) = entry.unix_mode() {
            let file_type = mode & 0o170000;
            if file_type != 0 && file_type != 0o100000 && file_type != 0o040000 {
                return Err(format!(
                    "ZIP entry '{}' is not a regular file or directory.",
                    name
                ));
            }
        }

        if entry.is_dir() {
            fs::create_dir_all(&output).map_err(|error| {
                format!(
                    "Could not create directory '{}': {}",
                    output.display(),
                    error
                )
            })?;
        } else {
            create_entry_parent(&output)?;
            let mut destination = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&output)
                .map_err(|error| {
                    format!(
                        "Could not create extracted file '{}': {}",
                        output.display(),
                        error
                    )
                })?;
            io::copy(&mut entry, &mut destination)
                .map_err(|error| format!("Could not extract '{}': {}", name, error))?;
        }
    }

    Ok(())
}

fn extract_tar(input: &Path, output_dir: &Path) -> Result<(), String> {
    let file = File::open(input)
        .map_err(|error| format!("Could not open archive '{}': {}", input.display(), error))?;
    let mut archive = TarArchive::new(file);
    let entries = archive.entries().map_err(|error| {
        format!(
            "Could not read TAR archive '{}': {}",
            input.display(),
            error
        )
    })?;

    for entry in entries {
        let mut entry = entry.map_err(|error| format!("Could not read TAR entry: {}", error))?;
        let raw_path = entry
            .path()
            .map_err(|error| format!("Could not read TAR entry path: {}", error))?
            .into_owned();
        let relative = safe_relative_path(&raw_path)?;
        let output = output_dir.join(&relative);
        let entry_type = entry.header().entry_type();

        if entry_type.is_dir() {
            fs::create_dir_all(&output).map_err(|error| {
                format!(
                    "Could not create directory '{}': {}",
                    output.display(),
                    error
                )
            })?;
        } else if entry_type.is_file() {
            create_entry_parent(&output)?;
            let mut destination = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&output)
                .map_err(|error| {
                    format!(
                        "Could not create extracted file '{}': {}",
                        output.display(),
                        error
                    )
                })?;
            io::copy(&mut entry, &mut destination).map_err(|error| {
                format!("Could not extract '{}': {}", relative.display(), error)
            })?;
        } else {
            return Err(format!(
                "TAR entry '{}' is not a regular file or directory.",
                relative.display()
            ));
        }
    }

    Ok(())
}

fn preview_archive_sync(input_path: &str) -> Result<Vec<ArchiveEntry>, String> {
    let input = archive_input(input_path)?;
    match archive_extension(&input)? {
        "zip" => preview_zip(&input),
        "tar" => preview_tar(&input),
        _ => unreachable!("archive_extension only returns supported extensions"),
    }
}

fn preview_zip(input: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let file = File::open(input)
        .map_err(|error| format!("Could not open archive '{}': {}", input.display(), error))?;
    let mut archive = ZipArchive::new(file).map_err(|error| {
        format!(
            "Could not read ZIP archive '{}': {}",
            input.display(),
            error
        )
    })?;
    let mut entries = Vec::with_capacity(archive.len());

    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| format!("Could not read ZIP entry {}: {}", index, error))?;
        entries.push(ArchiveEntry {
            name: entry.name().to_string(),
            size: entry.size(),
            is_directory: entry.is_dir(),
        });
    }
    Ok(entries)
}

fn preview_tar(input: &Path) -> Result<Vec<ArchiveEntry>, String> {
    let file = File::open(input)
        .map_err(|error| format!("Could not open archive '{}': {}", input.display(), error))?;
    let mut archive = TarArchive::new(file);
    let entries = archive.entries().map_err(|error| {
        format!(
            "Could not read TAR archive '{}': {}",
            input.display(),
            error
        )
    })?;
    entries
        .map(|entry| {
            let entry = entry.map_err(|error| format!("Could not read TAR entry: {}", error))?;
            let path = entry
                .path()
                .map_err(|error| format!("Could not read TAR entry path: {}", error))?;
            Ok(ArchiveEntry {
                name: path.to_string_lossy().into_owned(),
                size: entry.header().size().unwrap_or(0),
                is_directory: entry.header().entry_type().is_dir(),
            })
        })
        .collect()
}

fn archive_input(input_path: &str) -> Result<PathBuf, String> {
    let input = PathBuf::from(input_path);
    if !input.is_file() {
        return Err(format!(
            "'{}' does not exist or is not a file.",
            input.display()
        ));
    }
    archive_extension(&input)?;
    Ok(input)
}

fn archive_extension(input: &Path) -> Result<&'static str, String> {
    match input
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("")
        .to_lowercase()
        .as_str()
    {
        "zip" => Ok("zip"),
        "tar" => Ok("tar"),
        _ => Err("Only ZIP and TAR archives are supported.".to_string()),
    }
}

fn archive_file_name(input: &Path) -> Result<String, String> {
    input
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .map(str::to_string)
        .ok_or_else(|| {
            format!(
                "Could not determine a UTF-8 filename for '{}'.",
                input.display()
            )
        })
}

fn create_unique_file(
    parent: &Path,
    stem: &str,
    extension: &str,
) -> Result<(PathBuf, File), String> {
    for counter in 0u32.. {
        let filename = if counter == 0 {
            format!("{}.{}", stem, extension)
        } else {
            format!("{}_{}.{}", stem, counter, extension)
        };
        let output = parent.join(filename);
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&output)
        {
            Ok(file) => return Ok((output, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!(
                    "Could not create archive '{}': {}",
                    output.display(),
                    error
                ));
            }
        }
    }
    Err("Could not find an unused archive filename.".to_string())
}

fn create_unique_directory(input: &Path) -> Result<PathBuf, String> {
    let parent = input.parent().unwrap_or_else(|| Path::new(""));
    let stem = input
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("archive");
    for counter in 0u32.. {
        let name = if counter == 0 {
            format!("{}_extracted", stem)
        } else {
            format!("{}_extracted_{}", stem, counter)
        };
        let output = parent.join(name);
        match fs::create_dir(&output) {
            Ok(()) => return Ok(output),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => {
                return Err(format!(
                    "Could not create extraction directory '{}': {}",
                    output.display(),
                    error
                ));
            }
        }
    }
    Err("Could not find an unused extraction directory.".to_string())
}

fn create_entry_parent(output: &Path) -> Result<(), String> {
    let parent = output.parent().ok_or_else(|| {
        format!(
            "Could not determine parent directory for '{}'.",
            output.display()
        )
    })?;
    fs::create_dir_all(parent).map_err(|error| {
        format!(
            "Could not create directory '{}': {}",
            parent.display(),
            error
        )
    })
}

fn safe_relative_path(path: &Path) -> Result<PathBuf, String> {
    let mut relative = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => relative.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!(
                    "Archive entry '{}' has an unsafe path.",
                    path.display()
                ));
            }
        }
    }
    if relative.as_os_str().is_empty() {
        return Err("Archive contains an empty entry path.".to_string());
    }
    Ok(relative)
}

#[cfg(test)]
mod tests {
    use super::{
        create_archive_sync, extract_archive_sync, preview_archive_sync, safe_relative_path,
    };
    use std::fs;
    use std::io::Write;
    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT_TEST_DIR: AtomicUsize = AtomicUsize::new(0);

    struct TestDirectory(std::path::PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let id = NEXT_TEST_DIR.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "unifyle-archive-test-{}-{}",
                std::process::id(),
                id
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn rejects_parent_and_absolute_paths() {
        assert!(safe_relative_path(Path::new("../outside.txt")).is_err());
        assert!(safe_relative_path(Path::new("/outside.txt")).is_err());
    }

    #[test]
    fn accepts_nested_relative_paths() {
        assert_eq!(
            safe_relative_path(Path::new("folder/file.txt")).unwrap(),
            Path::new("folder/file.txt")
        );
    }

    #[test]
    fn creates_previews_and_extracts_zip_and_tar_archives() {
        for format in ["zip", "tar"] {
            let directory = TestDirectory::new();
            let input = directory.0.join("sample.txt");
            fs::write(&input, "archive round trip").unwrap();

            let archive_path =
                create_archive_sync(&[input.to_string_lossy().into_owned()], format).unwrap();
            let entries = preview_archive_sync(&archive_path).unwrap();
            assert_eq!(entries.len(), 1);
            assert_eq!(entries[0].name, "sample.txt");
            assert_eq!(entries[0].size, 18);

            let extracted_dir = extract_archive_sync(&archive_path).unwrap();
            let extracted =
                fs::read_to_string(Path::new(&extracted_dir).join("sample.txt")).unwrap();
            assert_eq!(extracted, "archive round trip");
        }
    }

    #[test]
    fn refuses_zip_path_traversal() {
        let directory = TestDirectory::new();
        let archive_dir = directory.0.join("archives");
        fs::create_dir(&archive_dir).unwrap();
        let archive_path = archive_dir.join("unsafe.zip");
        let file = fs::File::create(&archive_path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        writer
            .start_file("../escape.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(b"unsafe").unwrap();
        writer.finish().unwrap();

        assert!(extract_archive_sync(&archive_path.to_string_lossy()).is_err());
        assert!(!archive_dir.join("escape.txt").exists());
    }
}
