use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::SystemTime;

/// Core project representation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    /// Absolute path to the project directory
    pub path: PathBuf,

    /// Project name (derived from directory name)
    pub name: String,

    /// Total size in bytes
    pub size_bytes: u64,

    /// Last access time of any file in the project
    pub last_access: SystemTime,

    /// Last commit time (if git repo)
    pub last_commit: Option<SystemTime>,

    /// Git repository information
    pub git_info: GitInfo,

    /// Unused score (0.0 to 1.0, higher means more unused)
    pub unused_score: f32,
}

impl Project {
    /// Create a new Project instance
    pub fn new(path: PathBuf) -> Self {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string();

        Self {
            path,
            name,
            size_bytes: 0,
            last_access: SystemTime::now(),
            last_commit: None,
            git_info: GitInfo::default(),
            unused_score: 0.0,
        }
    }

    /// Check if the project is safe to archive
    pub fn is_safe_to_archive(&self) -> bool {
        self.git_info.has_remote && !self.git_info.has_unpushed_commits
    }

    /// Get age in days since last activity
    pub fn days_since_last_activity(&self) -> Option<u64> {
        let last_activity = self.last_commit.unwrap_or(self.last_access);

        SystemTime::now()
            .duration_since(last_activity)
            .ok()
            .map(|d| d.as_secs() / 86400)
    }
}

/// Git repository information
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GitInfo {
    /// Whether the repository has a remote upstream
    pub has_remote: bool,

    /// Remote URL (typically origin)
    pub remote_url: Option<String>,

    /// Current branch name
    pub current_branch: String,

    /// Whether there are unpushed commits
    pub has_unpushed_commits: bool,

    /// Number of unpushed commits
    pub unpushed_count: usize,

    /// Whether the working directory has uncommitted changes
    pub is_dirty: bool,
}

impl GitInfo {
    /// Create a new GitInfo with no remote
    pub fn new_no_remote() -> Self {
        Self {
            has_remote: false,
            ..Default::default()
        }
    }

    /// Create a new GitInfo with a remote
    pub fn new_with_remote(remote_url: String, current_branch: String) -> Self {
        Self {
            has_remote: true,
            remote_url: Some(remote_url),
            current_branch,
            has_unpushed_commits: false,
            unpushed_count: 0,
            is_dirty: false,
        }
    }
}
