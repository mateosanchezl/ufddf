use crate::error::{Result, UfddfError};
use crate::models::{ArchiveHistory, ArchiveRecord};
use std::fs::{self, File};
use std::io::{BufReader, BufWriter};
use std::path::{Path, PathBuf};
use uuid::Uuid;

/// History manager for tracking archive operations
pub struct HistoryManager {
    history_path: PathBuf,
    history: ArchiveHistory,
}

impl HistoryManager {
    /// Create a new history manager
    pub fn new(history_path: PathBuf) -> Result<Self> {
        // Create parent directory if needed
        if let Some(parent) = history_path.parent() {
            if !parent.exists() {
                fs::create_dir_all(parent).map_err(|e| UfddfError::IoError {
                    path: parent.display().to_string(),
                    source: e,
                })?;
            }
        }

        // Load existing history or create new
        let history = if history_path.exists() {
            Self::load_history(&history_path)?
        } else {
            ArchiveHistory::new()
        };

        Ok(Self {
            history_path,
            history,
        })
    }

    /// Load history from file
    fn load_history(path: &Path) -> Result<ArchiveHistory> {
        let file = File::open(path).map_err(|e| UfddfError::IoError {
            path: path.display().to_string(),
            source: e,
        })?;

        let reader = BufReader::new(file);
        let history: ArchiveHistory = serde_json::from_reader(reader).map_err(|e| {
            UfddfError::ConfigError {
                message: format!("Failed to parse history file: {}", e),
            }
        })?;

        Ok(history)
    }

    /// Save history to file
    fn save_history(&self) -> Result<()> {
        let file = File::create(&self.history_path).map_err(|e| UfddfError::IoError {
            path: self.history_path.display().to_string(),
            source: e,
        })?;

        let writer = BufWriter::new(file);
        serde_json::to_writer_pretty(writer, &self.history).map_err(|e| {
            UfddfError::ConfigError {
                message: format!("Failed to write history file: {}", e),
            }
        })?;

        Ok(())
    }

    /// Add an archive record to the history
    pub fn add_archive(&mut self, record: ArchiveRecord) -> Result<()> {
        self.history.add_archive(record);
        self.save_history()
    }

    /// Find an archive by ID
    pub fn find_by_id(&self, id: &Uuid) -> Option<&ArchiveRecord> {
        self.history.find_by_id(id)
    }

    /// Remove an archive by ID
    pub fn remove_by_id(&mut self, id: &Uuid) -> Option<ArchiveRecord> {
        let record = self.history.remove_by_id(id);
        if record.is_some() {
            // Save after removal
            let _ = self.save_history();
        }
        record
    }

    /// List all archives
    pub fn list_all(&self) -> Vec<ArchiveRecord> {
        self.history.archives.clone()
    }

    /// Get total saved bytes
    pub fn total_saved_bytes(&self) -> u64 {
        self.history.total_saved_bytes
    }

    /// Get total archive count
    pub fn total_archives(&self) -> usize {
        self.history.total_archives
    }

    /// Get history version
    pub fn version(&self) -> &str {
        &self.history.version
    }

    /// Clean up orphaned archives (archives where file no longer exists)
    pub fn cleanup_orphaned(&mut self) -> Result<Vec<Uuid>> {
        let mut orphaned_ids = Vec::new();

        for record in &self.history.archives {
            if !record.archive_exists() {
                orphaned_ids.push(record.id);
            }
        }

        for id in &orphaned_ids {
            self.history.remove_by_id(id);
        }

        if !orphaned_ids.is_empty() {
            self.save_history()?;
        }

        Ok(orphaned_ids)
    }

    /// Get archives sorted by date (newest first)
    pub fn list_by_date(&self) -> Vec<ArchiveRecord> {
        let mut archives = self.history.archives.clone();
        archives.sort_by(|a, b| b.archived_at.cmp(&a.archived_at));
        archives
    }

    /// Get archives sorted by size (largest first)
    pub fn list_by_size(&self) -> Vec<ArchiveRecord> {
        let mut archives = self.history.archives.clone();
        archives.sort_by(|a, b| b.size_bytes.cmp(&a.size_bytes));
        archives
    }

    /// Filter archives by project name
    pub fn filter_by_name(&self, name: &str) -> Vec<ArchiveRecord> {
        self.history
            .archives
            .iter()
            .filter(|r| r.metadata.name.contains(name))
            .cloned()
            .collect()
    }

    /// Get statistics
    pub fn get_statistics(&self) -> HistoryStatistics {
        let total_original_size: u64 = self
            .history
            .archives
            .iter()
            .map(|a| a.metadata.original_size_bytes)
            .sum();

        let total_archive_size: u64 = self.history.total_saved_bytes;

        let compression_ratio = if total_original_size > 0 {
            (total_archive_size as f64 / total_original_size as f64) * 100.0
        } else {
            0.0
        };

        let space_saved = total_original_size.saturating_sub(total_archive_size);

        HistoryStatistics {
            total_archives: self.history.total_archives,
            total_original_size,
            total_archive_size,
            compression_ratio,
            space_saved,
        }
    }
}

/// Statistics about archive history
#[derive(Debug, Clone)]
pub struct HistoryStatistics {
    pub total_archives: usize,
    pub total_original_size: u64,
    pub total_archive_size: u64,
    pub compression_ratio: f64,
    pub space_saved: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ProjectMetadata;
    use std::time::SystemTime;
    use tempfile::TempDir;

    fn create_test_record(name: &str, size: u64) -> ArchiveRecord {
        let temp = TempDir::new().unwrap();
        let project_path = temp.path().join(name);
        let archive_path = temp.path().join(format!("{}.tar.gz", name));

        // Create dummy files so they exist
        fs::create_dir_all(&project_path).unwrap();
        fs::write(&archive_path, "dummy").unwrap();

        let metadata = ProjectMetadata {
            name: name.to_string(),
            original_size_bytes: size,
            last_commit: Some(SystemTime::now()),
            last_access: SystemTime::now(),
            remote_url: Some("https://github.com/test/repo.git".to_string()),
            branch: Some("main".to_string()),
        };

        let record = ArchiveRecord::new(project_path, archive_path, size / 2, metadata);
        // Keep temp alive for the duration of the record
        std::mem::forget(temp);
        record
    }

    #[test]
    fn test_history_manager_creation() {
        let temp = TempDir::new().unwrap();
        let history_path = temp.path().join("history.json");

        let manager = HistoryManager::new(history_path.clone()).unwrap();
        assert_eq!(manager.total_archives(), 0);
        assert_eq!(manager.total_saved_bytes(), 0);

        // History file should be created on first save
        let record = create_test_record("test", 1000);
        let mut manager = HistoryManager::new(history_path.clone()).unwrap();
        manager.add_archive(record).unwrap();

        assert!(history_path.exists());
    }

    #[test]
    fn test_add_and_find_archive() {
        let temp = TempDir::new().unwrap();
        let history_path = temp.path().join("history.json");
        let mut manager = HistoryManager::new(history_path).unwrap();

        let record = create_test_record("project1", 2000);
        let record_id = record.id;

        manager.add_archive(record).unwrap();

        let found = manager.find_by_id(&record_id);
        assert!(found.is_some());
        assert_eq!(found.unwrap().metadata.name, "project1");
    }

    #[test]
    fn test_remove_archive() {
        let temp = TempDir::new().unwrap();
        let history_path = temp.path().join("history.json");
        let mut manager = HistoryManager::new(history_path).unwrap();

        let record = create_test_record("project1", 2000);
        let record_id = record.id;

        manager.add_archive(record).unwrap();
        assert_eq!(manager.total_archives(), 1);

        let removed = manager.remove_by_id(&record_id);
        assert!(removed.is_some());
        assert_eq!(manager.total_archives(), 0);

        let found = manager.find_by_id(&record_id);
        assert!(found.is_none());
    }

    #[test]
    fn test_history_persistence() {
        let temp = TempDir::new().unwrap();
        let history_path = temp.path().join("history.json");

        // Create and add archive
        {
            let mut manager = HistoryManager::new(history_path.clone()).unwrap();
            let record = create_test_record("project1", 2000);
            manager.add_archive(record).unwrap();
        }

        // Load again and verify
        {
            let manager = HistoryManager::new(history_path).unwrap();
            assert_eq!(manager.total_archives(), 1);
            let archives = manager.list_all();
            assert_eq!(archives[0].metadata.name, "project1");
        }
    }

    #[test]
    fn test_list_by_date() {
        let temp = TempDir::new().unwrap();
        let history_path = temp.path().join("history.json");
        let mut manager = HistoryManager::new(history_path).unwrap();

        let record1 = create_test_record("project1", 1000);
        std::thread::sleep(std::time::Duration::from_millis(10));
        let record2 = create_test_record("project2", 2000);

        manager.add_archive(record1).unwrap();
        manager.add_archive(record2).unwrap();

        let sorted = manager.list_by_date();
        assert_eq!(sorted.len(), 2);
        // Newest first
        assert_eq!(sorted[0].metadata.name, "project2");
        assert_eq!(sorted[1].metadata.name, "project1");
    }

    #[test]
    fn test_list_by_size() {
        let temp = TempDir::new().unwrap();
        let history_path = temp.path().join("history.json");
        let mut manager = HistoryManager::new(history_path).unwrap();

        let record1 = create_test_record("small", 1000);
        let record2 = create_test_record("large", 5000);

        manager.add_archive(record1).unwrap();
        manager.add_archive(record2).unwrap();

        let sorted = manager.list_by_size();
        assert_eq!(sorted.len(), 2);
        // Largest first
        assert_eq!(sorted[0].metadata.name, "large");
        assert_eq!(sorted[1].metadata.name, "small");
    }

    #[test]
    fn test_filter_by_name() {
        let temp = TempDir::new().unwrap();
        let history_path = temp.path().join("history.json");
        let mut manager = HistoryManager::new(history_path).unwrap();

        manager.add_archive(create_test_record("rust-project", 1000)).unwrap();
        manager.add_archive(create_test_record("python-app", 2000)).unwrap();
        manager.add_archive(create_test_record("rust-tool", 1500)).unwrap();

        let filtered = manager.filter_by_name("rust");
        assert_eq!(filtered.len(), 2);
    }

    #[test]
    fn test_statistics() {
        let temp = TempDir::new().unwrap();
        let history_path = temp.path().join("history.json");
        let mut manager = HistoryManager::new(history_path).unwrap();

        // Original size: 2000, archive size: 1000 (50% compression)
        manager.add_archive(create_test_record("project1", 2000)).unwrap();
        // Original size: 4000, archive size: 2000 (50% compression)
        manager.add_archive(create_test_record("project2", 4000)).unwrap();

        let stats = manager.get_statistics();
        assert_eq!(stats.total_archives, 2);
        assert_eq!(stats.total_original_size, 6000);
        assert_eq!(stats.total_archive_size, 3000);
        assert_eq!(stats.space_saved, 3000);
    }
}
