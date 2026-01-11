pub mod filesystem;
pub mod filters;
pub mod git;
pub mod parallel;

use crate::config::paths as config_paths;
use crate::error::Result;
use crate::models::config_types::{AgeThresholds, Config};
use crate::models::scan_result::ScanResult;
use std::path::PathBuf;
use std::time::Instant;

/// Main scanner orchestration
pub struct Scanner {
    config: Config,
}

impl Scanner {
    /// Create a new scanner with configuration
    pub fn new(config: Config) -> Self {
        Self { config }
    }

    /// Scan all configured paths
    pub fn scan(&self) -> Result<ScanResult> {
        self.scan_with_progress::<fn(usize, usize)>(None)
    }

    /// Scan with progress callback
    pub fn scan_with_progress<F>(
        &self,
        on_progress: Option<F>,
    ) -> Result<ScanResult>
    where
        F: Fn(usize, usize) + Send + Sync + 'static,
    {
        let start = Instant::now();
        let mut result = ScanResult::new();

        // Expand paths
        let scan_paths = config_paths::expand_tilde_vec(&self.config.scan.paths)?;

        // Discover all git repos
        let mut all_repos = Vec::new();
        for path in &scan_paths {
            if !path.exists() {
                continue;
            }

            let repos = filesystem::discover_git_repos(path)?;
            all_repos.extend(repos);
        }

        // Filter out ignored paths
        all_repos.retain(|path| !filters::is_ignored(path, &self.config.scan.ignore_patterns));

        // Scan repos in parallel
        let (mut projects, error_count) = if let Some(callback) = on_progress {
            parallel::scan_with_progress(all_repos, callback)
        } else {
            parallel::scan_repos_parallel(all_repos, None)
        };

        result.error_count = error_count;

        // Apply unused scores
        projects = filters::apply_unused_scores(projects, &self.config.thresholds);

        // Add all projects to result
        for project in projects {
            result.add_project(project);
        }

        result.scan_duration = start.elapsed();

        Ok(result)
    }

    /// Scan and filter to only unused projects
    pub fn scan_unused_only(&self) -> Result<ScanResult> {
        let mut result = self.scan()?;
        result.projects = filters::filter_unused_only(result.projects);
        Ok(result)
    }
}

/// Convenience function to scan with default config
pub fn scan_default() -> Result<ScanResult> {
    let config = crate::config::load_config()?;
    let scanner = Scanner::new(config);
    scanner.scan()
}

/// Scan specific paths with custom thresholds
pub fn scan_paths(paths: Vec<PathBuf>, thresholds: AgeThresholds) -> Result<ScanResult> {
    let mut config = Config::default();
    config.scan.paths = paths;
    config.thresholds = thresholds;

    let scanner = Scanner::new(config);
    scanner.scan()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::config_types::{AgeThresholds, Config};
    use git2::Repository;
    use std::fs;
    use tempfile::tempdir;

    fn create_test_repo(path: &PathBuf) {
        fs::create_dir_all(path).unwrap();
        let repo = Repository::init(path).unwrap();

        let mut config = repo.config().unwrap();
        config.set_str("user.name", "Test User").unwrap();
        config.set_str("user.email", "test@example.com").unwrap();

        fs::write(path.join("README.md"), "test").unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("README.md")).unwrap();
        index.write().unwrap();

        let tree_id = index.write_tree().unwrap();
        let tree = repo.find_tree(tree_id).unwrap();
        let sig = repo.signature().unwrap();

        repo.commit(Some("HEAD"), &sig, &sig, "Initial commit", &tree, &[])
            .unwrap();
    }

    #[test]
    fn test_scanner_new() {
        let config = Config::default();
        let scanner = Scanner::new(config);
        assert_eq!(scanner.config.thresholds.min_access_age_days, 180);
    }

    #[test]
    fn test_scan_paths() {
        let dir = tempdir().unwrap();
        let repo_path = dir.path().join("test-repo");
        create_test_repo(&repo_path);

        let thresholds = AgeThresholds {
            min_access_age_days: 1,
            min_commit_age_days: 1,
        };

        let result = scan_paths(vec![dir.path().to_path_buf()], thresholds).unwrap();
        assert!(result.total_scanned >= 1);
    }

    #[test]
    fn test_scan_with_ignore_patterns() {
        let dir = tempdir().unwrap();

        // Create a repo that should be ignored
        let ignored_path = dir.path().join("node_modules").join("test-repo");
        create_test_repo(&ignored_path);

        // Create a repo that should not be ignored
        let valid_path = dir.path().join("valid-repo");
        create_test_repo(&valid_path);

        let mut config = Config::default();
        config.scan.paths = vec![dir.path().to_path_buf()];
        config.scan.ignore_patterns = vec!["**/node_modules".to_string()];
        config.thresholds = AgeThresholds {
            min_access_age_days: 1,
            min_commit_age_days: 1,
        };

        let scanner = Scanner::new(config);
        let result = scanner.scan().unwrap();

        // Should only find the valid repo, not the one in node_modules
        assert!(result.projects.iter().all(|p| !p.path.to_str().unwrap().contains("node_modules")));
    }
}
