use crate::error::{Result, UfddfError};
use crate::models::project::Project;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use walkdir::WalkDir;

/// Discover Git repositories in a directory
pub fn discover_git_repos(path: &Path) -> Result<Vec<PathBuf>> {
    if !path.exists() {
        return Err(UfddfError::PathNotFound(path.to_path_buf()));
    }

    if !path.is_dir() {
        return Err(UfddfError::NotADirectory(path.to_path_buf()));
    }

    let mut repos = Vec::new();

    for entry in WalkDir::new(path)
        .min_depth(1)
        .into_iter()
        .filter_entry(|e| !is_hidden(e))
    {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue, // Skip entries we can't read
        };

        let path = entry.path();

        // Check if this is a .git directory
        if path.is_dir() && path.file_name().and_then(|n| n.to_str()) == Some(".git") {
            // Add the parent directory (the repo root)
            if let Some(repo_root) = path.parent() {
                repos.push(repo_root.to_path_buf());
            }
        }
    }

    Ok(repos)
}

/// Check if a path is a Git repository
pub fn is_git_repo(path: &Path) -> bool {
    path.join(".git").exists()
}

/// Get the last access time of any file in a directory
pub fn get_last_access_time(path: &Path) -> Result<SystemTime> {
    let mut last_access = SystemTime::UNIX_EPOCH;

    for entry in WalkDir::new(path)
        .max_depth(3) // Limit depth to avoid scanning huge repos
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if let Ok(metadata) = entry.metadata() {
            if let Ok(accessed) = metadata.accessed() {
                if accessed > last_access {
                    last_access = accessed;
                }
            }
        }
    }

    if last_access == SystemTime::UNIX_EPOCH {
        // Fallback to modified time
        let metadata = fs::metadata(path)?;
        Ok(metadata.modified()?)
    } else {
        Ok(last_access)
    }
}

/// Calculate total size of a directory in bytes
pub fn calculate_directory_size(path: &Path) -> Result<u64> {
    let mut total_size = 0u64;

    for entry in WalkDir::new(path).into_iter().filter_map(|e| e.ok()) {
        if let Ok(metadata) = entry.metadata() {
            if metadata.is_file() {
                total_size += metadata.len();
            }
        }
    }

    Ok(total_size)
}

/// Check if a path should be ignored based on common patterns
fn is_hidden(entry: &walkdir::DirEntry) -> bool {
    entry
        .file_name()
        .to_str()
        .map(|s| s.starts_with('.') && s != ".git")
        .unwrap_or(false)
}

/// Create a basic Project from a path (without Git info)
pub fn create_project_from_path(path: &Path) -> Result<Project> {
    let mut project = Project::new(path.to_path_buf());

    // Get size
    project.size_bytes = calculate_directory_size(path).unwrap_or(0);

    // Get last access time
    project.last_access = get_last_access_time(path).unwrap_or_else(|_| SystemTime::now());

    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn test_is_git_repo() {
        let dir = tempdir().unwrap();
        assert!(!is_git_repo(dir.path()));

        fs::create_dir(dir.path().join(".git")).unwrap();
        assert!(is_git_repo(dir.path()));
    }

    #[test]
    fn test_discover_git_repos_empty() {
        let dir = tempdir().unwrap();
        let repos = discover_git_repos(dir.path()).unwrap();
        assert_eq!(repos.len(), 0);
    }

    #[test]
    fn test_discover_git_repos_single() {
        let dir = tempdir().unwrap();
        let repo_path = dir.path().join("test-repo");
        fs::create_dir(&repo_path).unwrap();
        fs::create_dir(repo_path.join(".git")).unwrap();

        let repos = discover_git_repos(dir.path()).unwrap();
        assert_eq!(repos.len(), 1);
        assert_eq!(repos[0], repo_path);
    }

    #[test]
    fn test_calculate_directory_size() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("file1.txt"), "hello").unwrap();
        fs::write(dir.path().join("file2.txt"), "world").unwrap();

        let size = calculate_directory_size(dir.path()).unwrap();
        assert_eq!(size, 10); // "hello" (5) + "world" (5)
    }

    #[test]
    fn test_create_project_from_path() {
        let dir = tempdir().unwrap();
        fs::write(dir.path().join("test.txt"), "test content").unwrap();

        let project = create_project_from_path(dir.path()).unwrap();
        assert!(project.size_bytes > 0);
    }
}
