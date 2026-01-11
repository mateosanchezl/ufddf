use crate::error::Result;
use crate::models::project::Project;
use crate::scanner::{filesystem, git};
use rayon::prelude::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// Progress callback type
pub type ProgressCallback = Arc<dyn Fn(usize, usize) + Send + Sync>;

/// Scan multiple repositories in parallel
pub fn scan_repos_parallel(
    repo_paths: Vec<PathBuf>,
    progress_callback: Option<ProgressCallback>,
) -> (Vec<Project>, usize) {
    let total = repo_paths.len();
    let processed = Arc::new(AtomicUsize::new(0));
    let errors = Arc::new(AtomicUsize::new(0));

    let projects: Vec<Project> = repo_paths
        .par_iter()
        .filter_map(|path| {
            let result = scan_single_repo(path);

            // Update progress
            let count = processed.fetch_add(1, Ordering::SeqCst) + 1;
            if let Some(ref callback) = progress_callback {
                callback(count, total);
            }

            match result {
                Ok(project) => Some(project),
                Err(_) => {
                    errors.fetch_add(1, Ordering::SeqCst);
                    None
                }
            }
        })
        .collect();

    let error_count = errors.load(Ordering::SeqCst);
    (projects, error_count)
}

/// Scan a single repository
fn scan_single_repo(path: &PathBuf) -> Result<Project> {
    // Create basic project from path
    let mut project = filesystem::create_project_from_path(path)?;

    // Enrich with Git information
    if filesystem::is_git_repo(path) {
        git::enrich_project_with_git_info(&mut project)?;
    }

    Ok(project)
}

/// Scan repositories and report progress
pub fn scan_with_progress(
    repo_paths: Vec<PathBuf>,
    on_progress: impl Fn(usize, usize) + Send + Sync + 'static,
) -> (Vec<Project>, usize) {
    let callback = Arc::new(on_progress);
    scan_repos_parallel(repo_paths, Some(callback))
}

#[cfg(test)]
mod tests {
    use super::*;
    use git2::Repository;
    use std::fs;
    use tempfile::tempdir;

    fn create_test_repo(path: &PathBuf) {
        fs::create_dir_all(path).unwrap();
        let repo = Repository::init(path).unwrap();

        // Configure user
        let mut config = repo.config().unwrap();
        config.set_str("user.name", "Test User").unwrap();
        config.set_str("user.email", "test@example.com").unwrap();

        // Create initial commit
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
    fn test_scan_repos_parallel_empty() {
        let (projects, errors) = scan_repos_parallel(vec![], None);
        assert_eq!(projects.len(), 0);
        assert_eq!(errors, 0);
    }

    #[test]
    fn test_scan_repos_parallel_single() {
        let dir = tempdir().unwrap();
        let repo_path = dir.path().join("test-repo");
        create_test_repo(&repo_path);

        let (projects, errors) = scan_repos_parallel(vec![repo_path.clone()], None);
        assert_eq!(projects.len(), 1);
        assert_eq!(errors, 0);
        assert_eq!(projects[0].path, repo_path);
    }

    #[test]
    fn test_scan_repos_parallel_multiple() {
        let dir = tempdir().unwrap();
        let mut repo_paths = vec![];

        for i in 0..3 {
            let repo_path = dir.path().join(format!("repo-{}", i));
            create_test_repo(&repo_path);
            repo_paths.push(repo_path);
        }

        let (projects, errors) = scan_repos_parallel(repo_paths, None);
        assert_eq!(projects.len(), 3);
        assert_eq!(errors, 0);
    }

    #[test]
    fn test_scan_with_progress() {
        let dir = tempdir().unwrap();
        let repo_path = dir.path().join("test-repo");
        create_test_repo(&repo_path);

        let progress_called = Arc::new(AtomicUsize::new(0));
        let progress_called_clone = progress_called.clone();

        let (projects, _) = scan_with_progress(vec![repo_path], move |current, total| {
            progress_called_clone.fetch_add(1, Ordering::SeqCst);
            assert!(current <= total);
        });

        assert_eq!(projects.len(), 1);
        assert!(progress_called.load(Ordering::SeqCst) > 0);
    }
}
