use ccddup::{Archiver, GitInfo, Project};
use std::fs;
use std::path::Path;
use std::time::SystemTime;
use tempfile::TempDir;

/// Helper to create a test project with Git repository
fn create_test_project(base: &Path, name: &str) -> Project {
    use git2::Repository;

    let project_path = base.join(name);
    fs::create_dir_all(&project_path).unwrap();

    // Initialize git repo
    let repo = Repository::init(&project_path).unwrap();

    // Configure git
    let mut config = repo.config().unwrap();
    config.set_str("user.name", "Test User").unwrap();
    config.set_str("user.email", "test@example.com").unwrap();

    // Add remote
    repo.remote("origin", "https://github.com/test/repo.git")
        .unwrap();

    // Create some files
    fs::write(project_path.join("README.md"), "# Test Project\n\nThis is a test project.").unwrap();
    fs::create_dir_all(project_path.join("src")).unwrap();
    fs::write(project_path.join("src/main.rs"), "fn main() {\n    println!(\"Hello, world!\");\n}").unwrap();
    fs::write(project_path.join("Cargo.toml"), "[package]\nname = \"test\"\nversion = \"0.1.0\"").unwrap();

    // Create initial commit
    let mut index = repo.index().unwrap();
    index.add_path(Path::new("README.md")).unwrap();
    index.add_path(Path::new("src/main.rs")).unwrap();
    index.add_path(Path::new("Cargo.toml")).unwrap();
    index.write().unwrap();

    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    let sig = repo.signature().unwrap();

    repo.commit(
        Some("HEAD"),
        &sig,
        &sig,
        "Initial commit",
        &tree,
        &[],
    )
    .unwrap();

    // Calculate size
    let mut total_size = 0u64;
    for entry in walkdir::WalkDir::new(&project_path) {
        if let Ok(entry) = entry {
            if entry.file_type().is_file() {
                if let Ok(metadata) = entry.metadata() {
                    total_size += metadata.len();
                }
            }
        }
    }

    Project {
        path: project_path,
        name: name.to_string(),
        size_bytes: total_size,
        last_access: SystemTime::now(),
        last_commit: Some(SystemTime::now()),
        git_info: GitInfo {
            has_remote: true,
            remote_url: Some("https://github.com/test/repo.git".to_string()),
            current_branch: "main".to_string(),
            has_unpushed_commits: false,
            unpushed_count: 0,
            is_dirty: false,
        },
        unused_score: 0.8,
    }
}

#[test]
fn test_archive_delete_restore_cycle() {
    let temp = TempDir::new().unwrap();
    let archive_dir = temp.path().join("archives");
    let history_path = temp.path().join("history.json");

    // Create archiver
    let mut archiver = Archiver::new(archive_dir.clone(), history_path.clone()).unwrap();

    // Create test project
    let project = create_test_project(temp.path(), "test-project");
    let project_path = project.path.clone();

    // Verify project exists with correct content
    assert!(project_path.exists());
    assert!(project_path.join("README.md").exists());
    assert!(project_path.join("src/main.rs").exists());
    let original_readme = fs::read_to_string(project_path.join("README.md")).unwrap();

    // Archive the project (with delete)
    let record = archiver.archive_project(&project, true).unwrap();

    // Verify project was deleted
    assert!(!project_path.exists());

    // Verify archive was created
    assert!(record.archive_path.exists());

    // Verify history was updated
    let archives = archiver.list_archives();
    assert_eq!(archives.len(), 1);
    assert_eq!(archives[0].id, record.id);

    // Restore the project
    let restored_path = archiver.restore_archive(record.id).unwrap();

    // Verify project was restored
    assert!(restored_path.exists());
    assert_eq!(restored_path, project_path);
    assert!(project_path.join("README.md").exists());
    assert!(project_path.join("src/main.rs").exists());
    assert!(project_path.join("Cargo.toml").exists());
    assert!(project_path.join(".git").exists());

    // Verify content is intact
    let restored_readme = fs::read_to_string(project_path.join("README.md")).unwrap();
    assert_eq!(restored_readme, original_readme);
}

#[test]
fn test_archive_without_delete() {
    let temp = TempDir::new().unwrap();
    let archive_dir = temp.path().join("archives");
    let history_path = temp.path().join("history.json");

    let mut archiver = Archiver::new(archive_dir, history_path).unwrap();

    let project = create_test_project(temp.path(), "keep-project");
    let project_path = project.path.clone();

    // Archive without deleting
    let record = archiver.archive_project(&project, false).unwrap();

    // Verify both exist
    assert!(project_path.exists());
    assert!(record.archive_path.exists());

    // Verify history
    let archives = archiver.list_archives();
    assert_eq!(archives.len(), 1);
}

#[test]
fn test_multiple_archives() {
    let temp = TempDir::new().unwrap();
    let archive_dir = temp.path().join("archives");
    let history_path = temp.path().join("history.json");

    let mut archiver = Archiver::new(archive_dir, history_path).unwrap();

    // Create and archive multiple projects
    let project1 = create_test_project(temp.path(), "project1");
    let project2 = create_test_project(temp.path(), "project2");
    let project3 = create_test_project(temp.path(), "project3");

    let record1 = archiver.archive_project(&project1, true).unwrap();
    let record2 = archiver.archive_project(&project2, true).unwrap();
    let record3 = archiver.archive_project(&project3, true).unwrap();

    // Verify all archives exist
    let archives = archiver.list_archives();
    assert_eq!(archives.len(), 3);

    // Verify we can find each archive
    assert!(archiver.get_archive(&record1.id).is_some());
    assert!(archiver.get_archive(&record2.id).is_some());
    assert!(archiver.get_archive(&record3.id).is_some());

    // Restore one project
    let restored_path = archiver.restore_archive(record2.id).unwrap();
    assert!(restored_path.exists());
    assert_eq!(restored_path.file_name().unwrap(), "project2");
}

#[test]
fn test_archive_validation_no_git() {
    let temp = TempDir::new().unwrap();
    let archive_dir = temp.path().join("archives");
    let history_path = temp.path().join("history.json");

    let mut archiver = Archiver::new(archive_dir, history_path).unwrap();

    // Create a project without Git
    let project_path = temp.path().join("no-git-project");
    fs::create_dir_all(&project_path).unwrap();
    fs::write(project_path.join("file.txt"), "content").unwrap();

    let project = Project {
        path: project_path.clone(),
        name: "no-git-project".to_string(),
        size_bytes: 100,
        last_access: SystemTime::now(),
        last_commit: None,
        git_info: GitInfo {
            has_remote: false,
            remote_url: None,
            current_branch: String::new(),
            has_unpushed_commits: false,
            unpushed_count: 0,
            is_dirty: false,
        },
        unused_score: 0.5,
    };

    // Should fail to archive
    let result = archiver.archive_project(&project, false);
    assert!(result.is_err());
}

#[test]
fn test_archive_validation_no_remote() {
    let temp = TempDir::new().unwrap();
    let archive_dir = temp.path().join("archives");
    let history_path = temp.path().join("history.json");

    let mut archiver = Archiver::new(archive_dir, history_path).unwrap();

    // Create a Git repo without remote
    let project_path = temp.path().join("no-remote-project");
    fs::create_dir_all(&project_path).unwrap();

    let repo = git2::Repository::init(&project_path).unwrap();
    let mut config = repo.config().unwrap();
    config.set_str("user.name", "Test").unwrap();
    config.set_str("user.email", "test@test.com").unwrap();

    let project = Project {
        path: project_path.clone(),
        name: "no-remote-project".to_string(),
        size_bytes: 100,
        last_access: SystemTime::now(),
        last_commit: None,
        git_info: GitInfo {
            has_remote: false,
            remote_url: None,
            current_branch: "main".to_string(),
            has_unpushed_commits: false,
            unpushed_count: 0,
            is_dirty: false,
        },
        unused_score: 0.5,
    };

    // Should fail to archive
    let result = archiver.archive_project(&project, false);
    assert!(result.is_err());
}

#[test]
fn test_archive_unpushed_commits_with_force() {
    let temp = TempDir::new().unwrap();
    let archive_dir = temp.path().join("archives");
    let history_path = temp.path().join("history.json");

    let mut archiver = Archiver::new(archive_dir, history_path).unwrap();

    let mut project = create_test_project(temp.path(), "unpushed-project");
    project.git_info.has_unpushed_commits = true;
    project.git_info.unpushed_count = 5;

    // Check without force (should fail)
    let check_result = archiver.check_unpushed_commits(&project, false);
    assert!(check_result.is_err());

    // Check with force (should succeed)
    let check_result = archiver.check_unpushed_commits(&project, true);
    assert!(check_result.is_ok());

    // Archive should succeed (we're not checking unpushed in archive_project by default)
    let record = archiver.archive_project(&project, true).unwrap();
    assert!(record.archive_path.exists());
}

#[test]
fn test_delete_archive() {
    let temp = TempDir::new().unwrap();
    let archive_dir = temp.path().join("archives");
    let history_path = temp.path().join("history.json");

    let mut archiver = Archiver::new(archive_dir, history_path).unwrap();

    let project = create_test_project(temp.path(), "delete-test");
    let record = archiver.archive_project(&project, true).unwrap();
    let archive_path = record.archive_path.clone();

    // Verify archive exists
    assert!(archive_path.exists());
    assert_eq!(archiver.list_archives().len(), 1);

    // Delete the archive
    archiver.delete_archive(record.id).unwrap();

    // Verify archive was deleted
    assert!(!archive_path.exists());
    assert_eq!(archiver.list_archives().len(), 0);

    // Verify we can't find it anymore
    assert!(archiver.get_archive(&record.id).is_none());
}

#[test]
fn test_total_savings_calculation() {
    let temp = TempDir::new().unwrap();
    let archive_dir = temp.path().join("archives");
    let history_path = temp.path().join("history.json");

    let mut archiver = Archiver::new(archive_dir, history_path).unwrap();

    // Initial savings should be 0
    assert_eq!(archiver.total_savings(), 0);

    // Archive some projects
    let project1 = create_test_project(temp.path(), "savings1");
    let project2 = create_test_project(temp.path(), "savings2");

    archiver.archive_project(&project1, true).unwrap();
    archiver.archive_project(&project2, true).unwrap();

    // Total savings should be the sum of archive sizes
    let savings = archiver.total_savings();
    assert!(savings > 0);
}

#[test]
fn test_history_persistence_across_instances() {
    let temp = TempDir::new().unwrap();
    let archive_dir = temp.path().join("archives");
    let history_path = temp.path().join("history.json");

    // Create first archiver and add project
    let record_id = {
        let mut archiver = Archiver::new(archive_dir.clone(), history_path.clone()).unwrap();
        let project = create_test_project(temp.path(), "persistent-project");
        let record = archiver.archive_project(&project, true).unwrap();
        record.id
    };

    // Create new archiver instance and verify history was persisted
    {
        let archiver = Archiver::new(archive_dir.clone(), history_path.clone()).unwrap();
        let archives = archiver.list_archives();
        assert_eq!(archives.len(), 1);
        assert_eq!(archives[0].id, record_id);

        let found = archiver.get_archive(&record_id);
        assert!(found.is_some());
        assert_eq!(found.unwrap().metadata.name, "persistent-project");
    }
}
