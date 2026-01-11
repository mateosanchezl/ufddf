use crate::error::{Result, UfddfError};
use crate::models::ArchiveRecord;
use std::fs;
use std::path::Path;

use super::tar::{extract_archive, verify_archive};

/// Restore a project from an archive
pub fn restore_project(record: &ArchiveRecord) -> Result<()> {
    // Verify archive exists and is valid
    if !record.archive_exists() {
        return Err(UfddfError::ArchiveNotFound { id: record.id });
    }

    // Verify archive integrity before extraction
    verify_archive(&record.archive_path)?;

    // Check if the project path already exists
    if record.project_path.exists() {
        return Err(UfddfError::IoError {
            path: record.project_path.display().to_string(),
            source: std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "Project path already exists. Cannot restore without overwriting.",
            ),
        });
    }

    // Get the parent directory where we'll extract
    let parent_dir = record
        .project_path
        .parent()
        .ok_or_else(|| UfddfError::ArchiveError {
            message: "Invalid project path: no parent directory".to_string(),
        })?;

    // Create parent directory if it doesn't exist
    if !parent_dir.exists() {
        fs::create_dir_all(parent_dir).map_err(|e| UfddfError::IoError {
            path: parent_dir.display().to_string(),
            source: e,
        })?;
    }

    // Extract the archive
    extract_archive(&record.archive_path, parent_dir)?;

    // Verify that the project was restored
    if !record.project_path.exists() {
        return Err(UfddfError::ArchiveError {
            message: format!(
                "Extraction succeeded but project not found at expected path: {}",
                record.project_path.display()
            ),
        });
    }

    Ok(())
}

/// Restore a project to a custom location
pub fn restore_project_to(record: &ArchiveRecord, destination: &Path) -> Result<()> {
    // Verify archive exists and is valid
    if !record.archive_exists() {
        return Err(UfddfError::ArchiveNotFound { id: record.id });
    }

    // Verify archive integrity
    verify_archive(&record.archive_path)?;

    // Check if destination already exists
    if destination.exists() {
        return Err(UfddfError::IoError {
            path: destination.display().to_string(),
            source: std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "Destination path already exists",
            ),
        });
    }

    // Create parent directory for destination if needed
    if let Some(parent) = destination.parent() {
        if !parent.exists() {
            fs::create_dir_all(parent).map_err(|e| UfddfError::IoError {
                path: parent.display().to_string(),
                source: e,
            })?;
        }
    }

    // Extract to parent directory
    let parent_dir = destination
        .parent()
        .ok_or_else(|| UfddfError::ArchiveError {
            message: "Invalid destination path: no parent directory".to_string(),
        })?;

    extract_archive(&record.archive_path, parent_dir)?;

    Ok(())
}

/// Restore with overwrite option
pub fn restore_project_with_overwrite(record: &ArchiveRecord, overwrite: bool) -> Result<()> {
    // If project exists and overwrite is allowed, delete it first
    if record.project_path.exists() {
        if !overwrite {
            return Err(UfddfError::IoError {
                path: record.project_path.display().to_string(),
                source: std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    "Project path already exists. Use overwrite flag to replace.",
                ),
            });
        }

        // Remove existing directory
        fs::remove_dir_all(&record.project_path).map_err(|e| UfddfError::IoError {
            path: record.project_path.display().to_string(),
            source: e,
        })?;
    }

    // Now restore
    restore_project(record)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archiver::tar::create_archive;
    use crate::models::ProjectMetadata;
    use std::fs;
    use std::time::SystemTime;
    use tempfile::TempDir;

    fn create_test_archive_record(temp: &TempDir) -> ArchiveRecord {
        // Create a test project directory
        let project_path = temp.path().join("test-project");
        fs::create_dir_all(&project_path).unwrap();
        fs::write(project_path.join("README.md"), "test content").unwrap();
        fs::create_dir_all(project_path.join("src")).unwrap();
        fs::write(project_path.join("src/main.rs"), "fn main() {}").unwrap();

        // Create archive
        let archive_path = temp.path().join("test-project.tar.gz");
        create_archive(&project_path, &archive_path).unwrap();

        // Delete original
        fs::remove_dir_all(&project_path).unwrap();

        // Get archive size
        let archive_size = fs::metadata(&archive_path).unwrap().len();

        // Create metadata
        let metadata = ProjectMetadata {
            name: "test-project".to_string(),
            original_size_bytes: 1024,
            last_commit: Some(SystemTime::now()),
            last_access: SystemTime::now(),
            remote_url: Some("https://github.com/test/repo.git".to_string()),
            branch: Some("main".to_string()),
        };

        ArchiveRecord::new(project_path, archive_path, archive_size, metadata)
    }

    #[test]
    fn test_restore_project() {
        let temp = TempDir::new().unwrap();
        let record = create_test_archive_record(&temp);

        // Verify project doesn't exist
        assert!(!record.project_path.exists());

        // Restore
        restore_project(&record).unwrap();

        // Verify project was restored
        assert!(record.project_path.exists());
        assert!(record.project_path.join("README.md").exists());
        assert!(record.project_path.join("src/main.rs").exists());

        // Verify content
        let readme = fs::read_to_string(record.project_path.join("README.md")).unwrap();
        assert_eq!(readme, "test content");
    }

    #[test]
    fn test_restore_project_already_exists() {
        let temp = TempDir::new().unwrap();
        let record = create_test_archive_record(&temp);

        // Create a directory at the project path
        fs::create_dir_all(&record.project_path).unwrap();

        // Restore should fail
        let result = restore_project(&record);
        assert!(result.is_err());
    }

    #[test]
    fn test_restore_project_to_custom_location() {
        let temp = TempDir::new().unwrap();
        let record = create_test_archive_record(&temp);

        let custom_destination = temp.path().join("custom").join("test-project");

        // Restore to custom location
        restore_project_to(&record, &custom_destination).unwrap();

        // Verify project was restored to custom location
        assert!(custom_destination.exists());
        assert!(custom_destination.join("README.md").exists());
        assert!(custom_destination.join("src/main.rs").exists());
    }

    #[test]
    fn test_restore_with_overwrite() {
        let temp = TempDir::new().unwrap();
        let record = create_test_archive_record(&temp);

        // Create existing directory with different content
        fs::create_dir_all(&record.project_path).unwrap();
        fs::write(record.project_path.join("other.txt"), "other content").unwrap();

        // Restore without overwrite should fail
        let result = restore_project_with_overwrite(&record, false);
        assert!(result.is_err());

        // Restore with overwrite should succeed
        restore_project_with_overwrite(&record, true).unwrap();

        // Verify correct content
        assert!(record.project_path.join("README.md").exists());
        assert!(!record.project_path.join("other.txt").exists());
    }

    #[test]
    fn test_restore_nonexistent_archive() {
        let temp = TempDir::new().unwrap();

        let metadata = ProjectMetadata {
            name: "test".to_string(),
            original_size_bytes: 1024,
            last_commit: Some(SystemTime::now()),
            last_access: SystemTime::now(),
            remote_url: None,
            branch: None,
        };

        let record = ArchiveRecord::new(
            temp.path().join("project"),
            temp.path().join("nonexistent.tar.gz"),
            1024,
            metadata,
        );

        let result = restore_project(&record);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), UfddfError::ArchiveNotFound { .. }));
    }

    #[test]
    fn test_restore_preserves_directory_structure() {
        let temp = TempDir::new().unwrap();

        // Create a more complex project structure
        let project_path = temp.path().join("complex-project");
        fs::create_dir_all(project_path.join("src/utils")).unwrap();
        fs::create_dir_all(project_path.join("tests")).unwrap();
        fs::write(project_path.join("Cargo.toml"), "package").unwrap();
        fs::write(project_path.join("src/main.rs"), "main").unwrap();
        fs::write(project_path.join("src/utils/helpers.rs"), "helpers").unwrap();
        fs::write(project_path.join("tests/test.rs"), "test").unwrap();

        // Create archive
        let archive_path = temp.path().join("complex.tar.gz");
        create_archive(&project_path, &archive_path).unwrap();

        // Delete original
        fs::remove_dir_all(&project_path).unwrap();

        // Create record
        let metadata = ProjectMetadata {
            name: "complex-project".to_string(),
            original_size_bytes: 2048,
            last_commit: Some(SystemTime::now()),
            last_access: SystemTime::now(),
            remote_url: None,
            branch: None,
        };

        let record = ArchiveRecord::new(
            project_path.clone(),
            archive_path,
            fs::metadata(temp.path().join("complex.tar.gz")).unwrap().len(),
            metadata,
        );

        // Restore
        restore_project(&record).unwrap();

        // Verify structure
        assert!(project_path.join("Cargo.toml").exists());
        assert!(project_path.join("src/main.rs").exists());
        assert!(project_path.join("src/utils/helpers.rs").exists());
        assert!(project_path.join("tests/test.rs").exists());
    }
}
