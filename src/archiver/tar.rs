use crate::error::{Result, UfddfError};
use flate2::write::GzEncoder;
use flate2::read::GzDecoder;
use flate2::Compression;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use tar::{Archive, Builder};

/// Create a tar.gz archive from a directory
pub fn create_archive(source_dir: &Path, archive_path: &Path) -> Result<()> {
    // Validate source exists
    if !source_dir.exists() {
        return Err(UfddfError::IoError {
            path: source_dir.display().to_string(),
            source: std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Source directory does not exist",
            ),
        });
    }

    // Create parent directory for archive if needed
    if let Some(parent) = archive_path.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent).map_err(|e| UfddfError::IoError {
                path: parent.display().to_string(),
                source: e,
            })?;
        }
    }

    // Create archive file
    let tar_file = File::create(archive_path).map_err(|e| UfddfError::ArchiveError {
        message: format!("Failed to create archive file: {}", e),
    })?;

    // Create gzip encoder
    let encoder = GzEncoder::new(tar_file, Compression::default());

    // Create tar builder
    let mut tar_builder = Builder::new(encoder);

    // Add directory to archive
    // Use the directory name as the base path in the archive
    let dir_name = source_dir
        .file_name()
        .ok_or_else(|| UfddfError::ArchiveError {
            message: "Invalid source directory name".to_string(),
        })?;

    tar_builder
        .append_dir_all(dir_name, source_dir)
        .map_err(|e| UfddfError::ArchiveError {
            message: format!("Failed to add directory to archive: {}", e),
        })?;

    // Finish writing
    tar_builder.finish().map_err(|e| UfddfError::ArchiveError {
        message: format!("Failed to finalize archive: {}", e),
    })?;

    Ok(())
}

/// Extract a tar.gz archive to a directory
pub fn extract_archive(archive_path: &Path, destination_dir: &Path) -> Result<()> {
    // Validate archive exists
    if !archive_path.exists() {
        return Err(UfddfError::IoError {
            path: archive_path.display().to_string(),
            source: std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "Archive file does not exist",
            ),
        });
    }

    // Verify archive is readable and valid
    verify_archive(archive_path)?;

    // Create destination directory if needed
    if !destination_dir.exists() {
        fs::create_dir_all(destination_dir).map_err(|e| UfddfError::IoError {
            path: destination_dir.display().to_string(),
            source: e,
        })?;
    }

    // Open archive file
    let tar_file = File::open(archive_path).map_err(|e| UfddfError::ArchiveError {
        message: format!("Failed to open archive file: {}", e),
    })?;

    // Create gzip decoder
    let decoder = GzDecoder::new(tar_file);

    // Create tar archive reader
    let mut archive = Archive::new(decoder);

    // Extract all files
    archive
        .unpack(destination_dir)
        .map_err(|e| UfddfError::ArchiveError {
            message: format!("Failed to extract archive: {}", e),
        })?;

    Ok(())
}

/// Verify that an archive is valid and readable
pub fn verify_archive(archive_path: &Path) -> Result<()> {
    // Open archive file
    let tar_file = File::open(archive_path).map_err(|e| UfddfError::ArchiveError {
        message: format!("Failed to open archive for verification: {}", e),
    })?;

    // Create gzip decoder
    let decoder = GzDecoder::new(tar_file);

    // Create tar archive reader
    let mut archive = Archive::new(decoder);

    // Try to read entries to verify integrity
    let entries = archive.entries().map_err(|e| UfddfError::ArchiveError {
        message: format!("Archive is corrupted or invalid: {}", e),
    })?;

    // Count entries to ensure we can read through the archive
    let mut count = 0;
    for entry_result in entries {
        entry_result.map_err(|e| UfddfError::ArchiveError {
            message: format!("Failed to read archive entry: {}", e),
        })?;
        count += 1;
    }

    if count == 0 {
        return Err(UfddfError::ArchiveError {
            message: "Archive is empty".to_string(),
        });
    }

    Ok(())
}

/// Get the total uncompressed size of an archive
pub fn get_archive_size(archive_path: &Path) -> Result<u64> {
    let tar_file = File::open(archive_path).map_err(|e| UfddfError::ArchiveError {
        message: format!("Failed to open archive: {}", e),
    })?;

    let decoder = GzDecoder::new(tar_file);
    let mut archive = Archive::new(decoder);

    let mut total_size = 0u64;
    let entries = archive.entries().map_err(|e| UfddfError::ArchiveError {
        message: format!("Failed to read archive entries: {}", e),
    })?;

    for entry_result in entries {
        let entry = entry_result.map_err(|e| UfddfError::ArchiveError {
            message: format!("Failed to read entry: {}", e),
        })?;
        total_size += entry.header().size().unwrap_or(0);
    }

    Ok(total_size)
}

/// List all entries in an archive
pub fn list_archive_contents(archive_path: &Path) -> Result<Vec<PathBuf>> {
    let tar_file = File::open(archive_path).map_err(|e| UfddfError::ArchiveError {
        message: format!("Failed to open archive: {}", e),
    })?;

    let decoder = GzDecoder::new(tar_file);
    let mut archive = Archive::new(decoder);

    let entries = archive.entries().map_err(|e| UfddfError::ArchiveError {
        message: format!("Failed to read archive entries: {}", e),
    })?;

    let mut paths = Vec::new();
    for entry_result in entries {
        let entry = entry_result.map_err(|e| UfddfError::ArchiveError {
            message: format!("Failed to read entry: {}", e),
        })?;

        if let Ok(path) = entry.path() {
            paths.push(path.to_path_buf());
        }
    }

    Ok(paths)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn create_test_directory(dir: &Path) {
        fs::create_dir_all(dir.join("subdir")).unwrap();
        fs::write(dir.join("file1.txt"), "content1").unwrap();
        fs::write(dir.join("file2.txt"), "content2").unwrap();
        fs::write(dir.join("subdir/file3.txt"), "content3").unwrap();
    }

    #[test]
    fn test_create_and_extract_archive() {
        let temp = TempDir::new().unwrap();
        let source_dir = temp.path().join("source");
        create_test_directory(&source_dir);

        let archive_path = temp.path().join("test.tar.gz");
        let extract_dir = temp.path().join("extracted");

        // Create archive
        create_archive(&source_dir, &archive_path).unwrap();
        assert!(archive_path.exists());

        // Verify archive
        verify_archive(&archive_path).unwrap();

        // Extract archive
        extract_archive(&archive_path, &extract_dir).unwrap();

        // Verify extracted contents
        let extracted_source = extract_dir.join("source");
        assert!(extracted_source.exists());
        assert!(extracted_source.join("file1.txt").exists());
        assert!(extracted_source.join("file2.txt").exists());
        assert!(extracted_source.join("subdir/file3.txt").exists());

        // Verify content
        let content1 = fs::read_to_string(extracted_source.join("file1.txt")).unwrap();
        assert_eq!(content1, "content1");
    }

    #[test]
    fn test_create_archive_nonexistent_source() {
        let temp = TempDir::new().unwrap();
        let source_dir = temp.path().join("nonexistent");
        let archive_path = temp.path().join("test.tar.gz");

        let result = create_archive(&source_dir, &archive_path);
        assert!(result.is_err());
    }

    #[test]
    fn test_extract_archive_nonexistent() {
        let temp = TempDir::new().unwrap();
        let archive_path = temp.path().join("nonexistent.tar.gz");
        let extract_dir = temp.path().join("extracted");

        let result = extract_archive(&archive_path, &extract_dir);
        assert!(result.is_err());
    }

    #[test]
    fn test_verify_invalid_archive() {
        let temp = TempDir::new().unwrap();
        let fake_archive = temp.path().join("fake.tar.gz");
        fs::write(&fake_archive, "not a real archive").unwrap();

        let result = verify_archive(&fake_archive);
        assert!(result.is_err());
    }

    #[test]
    fn test_get_archive_size() {
        let temp = TempDir::new().unwrap();
        let source_dir = temp.path().join("source");
        create_test_directory(&source_dir);

        let archive_path = temp.path().join("test.tar.gz");
        create_archive(&source_dir, &archive_path).unwrap();

        let size = get_archive_size(&archive_path).unwrap();
        assert!(size > 0);
    }

    #[test]
    fn test_list_archive_contents() {
        let temp = TempDir::new().unwrap();
        let source_dir = temp.path().join("source");
        create_test_directory(&source_dir);

        let archive_path = temp.path().join("test.tar.gz");
        create_archive(&source_dir, &archive_path).unwrap();

        let contents = list_archive_contents(&archive_path).unwrap();
        assert!(!contents.is_empty());

        // Should contain the source directory and its files
        let has_file1 = contents
            .iter()
            .any(|p| p.to_string_lossy().contains("file1.txt"));
        assert!(has_file1);
    }

    #[test]
    fn test_archive_preserves_structure() {
        let temp = TempDir::new().unwrap();
        let source_dir = temp.path().join("my-project");
        fs::create_dir_all(&source_dir).unwrap();
        fs::create_dir_all(source_dir.join("src")).unwrap();
        fs::write(source_dir.join("README.md"), "readme").unwrap();
        fs::write(source_dir.join("src/main.rs"), "fn main() {}").unwrap();

        let archive_path = temp.path().join("project.tar.gz");
        create_archive(&source_dir, &archive_path).unwrap();

        let extract_dir = temp.path().join("extracted");
        extract_archive(&archive_path, &extract_dir).unwrap();

        let restored = extract_dir.join("my-project");
        assert!(restored.exists());
        assert!(restored.join("README.md").exists());
        assert!(restored.join("src/main.rs").exists());

        let main_content = fs::read_to_string(restored.join("src/main.rs")).unwrap();
        assert_eq!(main_content, "fn main() {}");
    }
}
