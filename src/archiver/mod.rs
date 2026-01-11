mod history;
mod tar;
mod undo;

pub use history::HistoryManager;
pub use tar::{create_archive, extract_archive};
pub use undo::restore_project;

use crate::error::{Result, UfddfError};
use crate::models::{ArchiveRecord, Project, ProjectMetadata};
use std::fs;
use std::path::{Path, PathBuf};

/// Main archiver orchestrator
pub struct Archiver {
    archive_dir: PathBuf,
    history_manager: HistoryManager,
}

impl Archiver {
    /// Create a new archiver
    pub fn new(archive_dir: PathBuf, history_path: PathBuf) -> Result<Self> {
        // Create archive directory if it doesn't exist
        if !archive_dir.exists() {
            fs::create_dir_all(&archive_dir).map_err(|e| UfddfError::IoError {
                path: archive_dir.display().to_string(),
                source: e,
            })?;
        }

        let history_manager = HistoryManager::new(history_path)?;

        Ok(Self {
            archive_dir,
            history_manager,
        })
    }

    /// Archive a project to tar.gz
    pub fn archive_project(&mut self, project: &Project, delete_original: bool) -> Result<ArchiveRecord> {
        // Validate safety checks
        self.validate_safe_to_archive(project)?;

        // Generate archive filename
        let archive_filename = self.generate_archive_filename(&project.name);
        let archive_path = self.archive_dir.join(&archive_filename);

        // Create the archive
        create_archive(&project.path, &archive_path)?;

        // Get archive size
        let archive_size = fs::metadata(&archive_path)
            .map_err(|e| UfddfError::IoError {
                path: archive_path.display().to_string(),
                source: e,
            })?
            .len();

        // Create archive record
        let metadata = ProjectMetadata::from_project(project);
        let record = ArchiveRecord::new(
            project.path.clone(),
            archive_path,
            archive_size,
            metadata,
        );

        // Add to history
        self.history_manager.add_archive(record.clone())?;

        // Delete original if requested
        if delete_original {
            self.delete_project(&project.path)?;
        }

        Ok(record)
    }

    /// Restore a project from archive
    pub fn restore_archive(&mut self, archive_id: uuid::Uuid) -> Result<PathBuf> {
        let record = self.history_manager.find_by_id(&archive_id)
            .ok_or(UfddfError::ArchiveNotFound { id: archive_id })?;

        // Check archive exists
        if !record.archive_exists() {
            return Err(UfddfError::ArchiveNotFound { id: archive_id });
        }

        // Extract archive
        restore_project(&record)?;

        Ok(record.project_path.clone())
    }

    /// List all archives
    pub fn list_archives(&self) -> Vec<ArchiveRecord> {
        self.history_manager.list_all()
    }

    /// Get archive by ID
    pub fn get_archive(&self, id: &uuid::Uuid) -> Option<ArchiveRecord> {
        self.history_manager.find_by_id(id).cloned()
    }

    /// Delete an archive file and remove from history
    pub fn delete_archive(&mut self, archive_id: uuid::Uuid) -> Result<()> {
        let record = self.history_manager.remove_by_id(&archive_id)
            .ok_or(UfddfError::ArchiveNotFound { id: archive_id })?;

        // Delete archive file if it exists
        if record.archive_path.exists() {
            fs::remove_file(&record.archive_path).map_err(|e| UfddfError::IoError {
                path: record.archive_path.display().to_string(),
                source: e,
            })?;
        }

        Ok(())
    }

    /// Calculate total space savings
    pub fn total_savings(&self) -> u64 {
        self.history_manager.total_saved_bytes()
    }

    /// Validate that a project is safe to archive
    fn validate_safe_to_archive(&self, project: &Project) -> Result<()> {
        // Must be a Git repository
        if !project.path.join(".git").exists() {
            return Err(UfddfError::NotGitRepo {
                path: project.path.display().to_string(),
            });
        }

        // Must have remote upstream
        if !project.git_info.has_remote {
            return Err(UfddfError::NoUpstream {
                path: project.path.display().to_string(),
            });
        }

        Ok(())
    }

    /// Warn about unpushed commits (doesn't prevent archiving with force flag)
    pub fn check_unpushed_commits(&self, project: &Project, force: bool) -> Result<()> {
        if project.git_info.has_unpushed_commits && !force {
            return Err(UfddfError::UnpushedCommits {
                path: project.path.display().to_string(),
                count: project.git_info.unpushed_count,
            });
        }
        Ok(())
    }

    /// Generate archive filename with timestamp
    fn generate_archive_filename(&self, project_name: &str) -> String {
        use std::time::SystemTime;

        let timestamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs();

        // Sanitize project name for filename
        let sanitized = project_name
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect::<String>();

        format!("{}-{}.tar.gz", sanitized, timestamp)
    }

    /// Delete the original project directory
    fn delete_project(&self, path: &Path) -> Result<()> {
        fs::remove_dir_all(path).map_err(|e| UfddfError::IoError {
            path: path.display().to_string(),
            source: e,
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::GitInfo;
    use std::time::SystemTime;
    use tempfile::TempDir;

    fn create_test_project(dir: &Path, with_remote: bool) -> Project {
        let project_dir = dir.join("test-project");
        fs::create_dir_all(&project_dir).unwrap();
        fs::create_dir_all(project_dir.join(".git")).unwrap();
        fs::write(project_dir.join("README.md"), "test content").unwrap();

        Project {
            path: project_dir,
            name: "test-project".to_string(),
            size_bytes: 1024,
            last_access: SystemTime::now(),
            last_commit: Some(SystemTime::now()),
            git_info: GitInfo {
                has_remote: with_remote,
                remote_url: if with_remote {
                    Some("https://github.com/test/repo.git".to_string())
                } else {
                    None
                },
                current_branch: "main".to_string(),
                has_unpushed_commits: false,
                unpushed_count: 0,
                is_dirty: false,
            },
            unused_score: 0.8,
        }
    }

    #[test]
    fn test_archiver_creation() {
        let temp = TempDir::new().unwrap();
        let archive_dir = temp.path().join("archives");
        let history_path = temp.path().join("history.json");

        let _archiver = Archiver::new(archive_dir.clone(), history_path).unwrap();
        assert!(archive_dir.exists());
    }

    #[test]
    fn test_validate_safe_to_archive_no_git() {
        let temp = TempDir::new().unwrap();
        let archive_dir = temp.path().join("archives");
        let history_path = temp.path().join("history.json");
        let archiver = Archiver::new(archive_dir, history_path).unwrap();

        let project = create_test_project(temp.path(), true);
        // Remove .git directory
        fs::remove_dir_all(project.path.join(".git")).unwrap();

        let result = archiver.validate_safe_to_archive(&project);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), UfddfError::NotGitRepo { .. }));
    }

    #[test]
    fn test_validate_safe_to_archive_no_remote() {
        let temp = TempDir::new().unwrap();
        let archive_dir = temp.path().join("archives");
        let history_path = temp.path().join("history.json");
        let archiver = Archiver::new(archive_dir, history_path).unwrap();

        let project = create_test_project(temp.path(), false);

        let result = archiver.validate_safe_to_archive(&project);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), UfddfError::NoUpstream { .. }));
    }

    #[test]
    fn test_check_unpushed_commits() {
        let temp = TempDir::new().unwrap();
        let archive_dir = temp.path().join("archives");
        let history_path = temp.path().join("history.json");
        let archiver = Archiver::new(archive_dir, history_path).unwrap();

        let mut project = create_test_project(temp.path(), true);
        project.git_info.has_unpushed_commits = true;
        project.git_info.unpushed_count = 3;

        // Without force, should error
        let result = archiver.check_unpushed_commits(&project, false);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), UfddfError::UnpushedCommits { .. }));

        // With force, should succeed
        let result = archiver.check_unpushed_commits(&project, true);
        assert!(result.is_ok());
    }

    #[test]
    fn test_generate_archive_filename() {
        let temp = TempDir::new().unwrap();
        let archive_dir = temp.path().join("archives");
        let history_path = temp.path().join("history.json");
        let archiver = Archiver::new(archive_dir, history_path).unwrap();

        let filename = archiver.generate_archive_filename("my-project");
        assert!(filename.starts_with("my-project-"));
        assert!(filename.ends_with(".tar.gz"));

        // Test with special characters
        let filename = archiver.generate_archive_filename("my/project@123");
        assert!(filename.starts_with("my_project_123-"));
        assert!(filename.ends_with(".tar.gz"));
    }
}
