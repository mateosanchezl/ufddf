use crate::error::{Result, UfddfError};
use crate::models::project::{GitInfo, Project};
use git2::{BranchType, Repository, StatusOptions};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Analyze Git repository and populate GitInfo
pub fn analyze_git_repo(repo_path: &Path) -> Result<GitInfo> {
    let repo = Repository::open(repo_path)?;

    let mut git_info = GitInfo::default();

    // Get current branch
    git_info.current_branch = get_current_branch(&repo)?;

    // Check for remote
    if let Some((has_remote, remote_url)) = check_remote(&repo) {
        git_info.has_remote = has_remote;
        git_info.remote_url = remote_url;
    }

    // Check for unpushed commits (only if we have a remote)
    if git_info.has_remote {
        let (has_unpushed, count) = check_unpushed_commits(&repo)?;
        git_info.has_unpushed_commits = has_unpushed;
        git_info.unpushed_count = count;
    }

    // Check if working directory is dirty
    git_info.is_dirty = is_working_tree_dirty(&repo)?;

    Ok(git_info)
}

/// Get the current branch name
fn get_current_branch(repo: &Repository) -> Result<String> {
    let head = repo.head()?;

    if let Some(branch_name) = head.shorthand() {
        Ok(branch_name.to_string())
    } else {
        Ok("HEAD".to_string())
    }
}

/// Check if repository has a remote upstream
fn check_remote(repo: &Repository) -> Option<(bool, Option<String>)> {
    let remotes = repo.remotes().ok()?;

    // Look for "origin" first, then any remote
    for remote_name in &["origin"] {
        if remotes.iter().any(|r| r == Some(*remote_name)) {
            if let Ok(remote) = repo.find_remote(remote_name) {
                let url = remote.url().map(|u| u.to_string());
                return Some((true, url));
            }
        }
    }

    // Check if there are any remotes at all
    if let Some(first_remote_name) = remotes.get(0) {
        if let Ok(remote) = repo.find_remote(first_remote_name) {
            let url = remote.url().map(|u| u.to_string());
            return Some((true, url));
        }
    }

    Some((false, None))
}

/// Check for unpushed commits
fn check_unpushed_commits(repo: &Repository) -> Result<(bool, usize)> {
    let head = match repo.head() {
        Ok(h) => h,
        Err(_) => return Ok((false, 0)), // No commits yet
    };

    let local_oid = match head.target() {
        Some(oid) => oid,
        None => return Ok((false, 0)),
    };

    // Try to find the upstream branch
    let branch_name = match head.shorthand() {
        Some(name) => name,
        None => return Ok((false, 0)),
    };

    let local_branch = match repo.find_branch(branch_name, BranchType::Local) {
        Ok(b) => b,
        Err(_) => return Ok((false, 0)),
    };

    let upstream_branch = match local_branch.upstream() {
        Ok(b) => b,
        Err(_) => return Ok((false, 0)), // No upstream configured
    };

    let upstream_oid = match upstream_branch.get().target() {
        Some(oid) => oid,
        None => return Ok((false, 0)),
    };

    // If local and upstream are the same, no unpushed commits
    if local_oid == upstream_oid {
        return Ok((false, 0));
    }

    // Count commits ahead
    let mut revwalk = repo.revwalk()?;
    revwalk.push(local_oid)?;
    revwalk.hide(upstream_oid)?;

    let count = revwalk.count();

    Ok((count > 0, count))
}

/// Check if the working tree has uncommitted changes
fn is_working_tree_dirty(repo: &Repository) -> Result<bool> {
    let mut opts = StatusOptions::new();
    opts.include_untracked(true);
    opts.include_ignored(false);

    let statuses = repo.statuses(Some(&mut opts))?;

    Ok(!statuses.is_empty())
}

/// Get the last commit time
pub fn get_last_commit_time(repo_path: &Path) -> Result<Option<SystemTime>> {
    let repo = Repository::open(repo_path)?;

    let head = match repo.head() {
        Ok(h) => h,
        Err(_) => return Ok(None), // No commits
    };

    let commit = match head.peel_to_commit() {
        Ok(c) => c,
        Err(_) => return Ok(None),
    };

    let time = commit.time();
    let timestamp = time.seconds();

    let system_time = UNIX_EPOCH + std::time::Duration::from_secs(timestamp as u64);

    Ok(Some(system_time))
}

/// Validate that a project is safe to archive
pub fn validate_safe_to_archive(project: &Project) -> Result<()> {
    // Must have .git directory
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

/// Enrich a Project with Git information
pub fn enrich_project_with_git_info(project: &mut Project) -> Result<()> {
    // Analyze git repo
    project.git_info = analyze_git_repo(&project.path)?;

    // Get last commit time
    project.last_commit = get_last_commit_time(&project.path)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use git2::Repository;
    use std::fs;
    use tempfile::tempdir;

    fn create_test_repo() -> (tempfile::TempDir, Repository) {
        let dir = tempdir().unwrap();
        let repo = Repository::init(dir.path()).unwrap();

        // Configure user for commits
        let mut config = repo.config().unwrap();
        config.set_str("user.name", "Test User").unwrap();
        config.set_str("user.email", "test@example.com").unwrap();

        (dir, repo)
    }

    fn create_commit(repo: &Repository) {
        let sig = repo.signature().unwrap();
        let tree_id = {
            let mut index = repo.index().unwrap();
            index.write_tree().unwrap()
        };
        let tree = repo.find_tree(tree_id).unwrap();

        let parent_commit = repo.head().ok().and_then(|h| h.peel_to_commit().ok());

        if let Some(parent) = parent_commit {
            repo.commit(
                Some("HEAD"),
                &sig,
                &sig,
                "Test commit",
                &tree,
                &[&parent],
            )
            .unwrap();
        } else {
            repo.commit(Some("HEAD"), &sig, &sig, "Initial commit", &tree, &[])
                .unwrap();
        }
    }

    #[test]
    fn test_analyze_git_repo_no_remote() {
        let (_dir, repo) = create_test_repo();
        create_commit(&repo);
        let git_info = analyze_git_repo(repo.path().parent().unwrap()).unwrap();

        assert!(!git_info.has_remote);
        assert_eq!(git_info.remote_url, None);
    }

    #[test]
    fn test_get_current_branch() {
        let (_dir, repo) = create_test_repo();
        create_commit(&repo);

        let branch = get_current_branch(&repo).unwrap();
        // Default branch could be "main" or "master" depending on git config
        assert!(branch == "main" || branch == "master");
    }

    #[test]
    fn test_is_working_tree_dirty() {
        let (dir, repo) = create_test_repo();
        create_commit(&repo);

        // Clean working tree
        assert!(!is_working_tree_dirty(&repo).unwrap());

        // Add an untracked file
        fs::write(dir.path().join("test.txt"), "test").unwrap();
        assert!(is_working_tree_dirty(&repo).unwrap());
    }

    #[test]
    fn test_validate_safe_to_archive_no_git() {
        let dir = tempdir().unwrap();
        let project = Project::new(dir.path().to_path_buf());

        assert!(validate_safe_to_archive(&project).is_err());
    }

    #[test]
    fn test_validate_safe_to_archive_no_remote() {
        let (_dir, repo) = create_test_repo();
        create_commit(&repo);
        let mut project = Project::new(repo.path().parent().unwrap().to_path_buf());
        project.git_info = analyze_git_repo(&project.path).unwrap();

        assert!(validate_safe_to_archive(&project).is_err());
    }
}
