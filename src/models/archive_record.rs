use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::SystemTime;
use uuid::Uuid;

/// Archive record tracking metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveRecord {
    /// Unique identifier for this archive
    pub id: Uuid,

    /// Original project path
    pub project_path: PathBuf,

    /// Archive file path
    pub archive_path: PathBuf,

    /// When the archive was created
    pub archived_at: SystemTime,

    /// Size of the archive in bytes
    pub size_bytes: u64,

    /// Original project metadata
    pub metadata: ProjectMetadata,

    /// Whether the archive can be restored
    pub can_restore: bool,
}

impl ArchiveRecord {
    /// Create a new archive record
    pub fn new(
        project_path: PathBuf,
        archive_path: PathBuf,
        size_bytes: u64,
        metadata: ProjectMetadata,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            project_path,
            archive_path,
            archived_at: SystemTime::now(),
            size_bytes,
            metadata,
            can_restore: true,
        }
    }

    /// Check if the archive file still exists
    pub fn archive_exists(&self) -> bool {
        self.archive_path.exists()
    }

    /// Get the archive filename
    pub fn archive_filename(&self) -> String {
        self.archive_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string()
    }
}

/// Metadata about the original project
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectMetadata {
    /// Project name
    pub name: String,

    /// Original size in bytes before archiving
    pub original_size_bytes: u64,

    /// Last commit time
    pub last_commit: Option<SystemTime>,

    /// Last access time
    pub last_access: SystemTime,

    /// Remote URL if it was a git repo
    pub remote_url: Option<String>,

    /// Branch name at time of archiving
    pub branch: Option<String>,
}

impl ProjectMetadata {
    /// Create metadata from a project
    pub fn from_project(project: &crate::models::project::Project) -> Self {
        Self {
            name: project.name.clone(),
            original_size_bytes: project.size_bytes,
            last_commit: project.last_commit,
            last_access: project.last_access,
            remote_url: project.git_info.remote_url.clone(),
            branch: Some(project.git_info.current_branch.clone()),
        }
    }
}

/// Archive history containing all archive records
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveHistory {
    /// Version of the history format
    pub version: String,

    /// All archive records
    pub archives: Vec<ArchiveRecord>,

    /// Total bytes saved across all archives
    pub total_saved_bytes: u64,

    /// Total number of archives created
    pub total_archives: usize,
}

impl ArchiveHistory {
    /// Create a new empty history
    pub fn new() -> Self {
        Self {
            version: "1.0".to_string(),
            archives: Vec::new(),
            total_saved_bytes: 0,
            total_archives: 0,
        }
    }

    /// Add an archive record to the history
    pub fn add_archive(&mut self, record: ArchiveRecord) {
        self.total_saved_bytes += record.size_bytes;
        self.total_archives += 1;
        self.archives.push(record);
    }

    /// Find an archive by ID
    pub fn find_by_id(&self, id: &Uuid) -> Option<&ArchiveRecord> {
        self.archives.iter().find(|a| a.id == *id)
    }

    /// Remove an archive record by ID
    pub fn remove_by_id(&mut self, id: &Uuid) -> Option<ArchiveRecord> {
        if let Some(pos) = self.archives.iter().position(|a| a.id == *id) {
            let record = self.archives.remove(pos);
            self.total_saved_bytes = self.total_saved_bytes.saturating_sub(record.size_bytes);
            self.total_archives = self.total_archives.saturating_sub(1);
            Some(record)
        } else {
            None
        }
    }
}

impl Default for ArchiveHistory {
    fn default() -> Self {
        Self::new()
    }
}
