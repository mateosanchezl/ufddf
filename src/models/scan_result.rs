use super::project::Project;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// Aggregated scan results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    /// All discovered projects
    pub projects: Vec<Project>,

    /// Number of projects scanned
    pub total_scanned: usize,

    /// Number of projects that passed filters
    pub total_unused: usize,

    /// Total size of all scanned projects in bytes
    pub total_size_bytes: u64,

    /// Total size of unused projects in bytes
    pub unused_size_bytes: u64,

    /// Time taken to scan
    pub scan_duration: Duration,

    /// Number of errors encountered during scan
    pub error_count: usize,
}

impl ScanResult {
    /// Create a new empty ScanResult
    pub fn new() -> Self {
        Self {
            projects: Vec::new(),
            total_scanned: 0,
            total_unused: 0,
            total_size_bytes: 0,
            unused_size_bytes: 0,
            scan_duration: Duration::from_secs(0),
            error_count: 0,
        }
    }

    /// Add a project to the scan result
    pub fn add_project(&mut self, project: Project) {
        self.total_scanned += 1;
        self.total_size_bytes += project.size_bytes;

        if project.unused_score > 0.0 {
            self.total_unused += 1;
            self.unused_size_bytes += project.size_bytes;
        }

        self.projects.push(project);
    }

    /// Sort projects by unused score (descending)
    pub fn sort_by_unused_score(&mut self) {
        self.projects
            .sort_by(|a, b| b.unused_score.partial_cmp(&a.unused_score).unwrap());
    }

    /// Sort projects by size (descending)
    pub fn sort_by_size(&mut self) {
        self.projects
            .sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
    }

    /// Sort projects by last activity (oldest first)
    pub fn sort_by_age(&mut self) {
        self.projects.sort_by(|a, b| {
            let a_time = a.last_commit.unwrap_or(a.last_access);
            let b_time = b.last_commit.unwrap_or(b.last_access);
            a_time.cmp(&b_time)
        });
    }

    /// Get potential space savings in bytes
    pub fn potential_savings(&self) -> u64 {
        self.unused_size_bytes
    }
}

impl Default for ScanResult {
    fn default() -> Self {
        Self::new()
    }
}
