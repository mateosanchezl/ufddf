use crate::models::config_types::AgeThresholds;
use crate::models::project::Project;
use glob::Pattern;
use std::path::Path;
use std::time::SystemTime;

/// Filter projects based on age thresholds
pub fn filter_by_age(projects: Vec<Project>, thresholds: &AgeThresholds) -> Vec<Project> {
    projects
        .into_iter()
        .filter(|p| is_project_old_enough(p, thresholds))
        .collect()
}

/// Check if a project meets the age threshold
fn is_project_old_enough(project: &Project, thresholds: &AgeThresholds) -> bool {
    let now = SystemTime::now();

    // Check last access time
    let access_age_days = now
        .duration_since(project.last_access)
        .map(|d| d.as_secs() / 86400)
        .unwrap_or(0);

    if access_age_days < thresholds.min_access_age_days {
        return false;
    }

    // Check last commit time if available
    if let Some(last_commit) = project.last_commit {
        let commit_age_days = now
            .duration_since(last_commit)
            .map(|d| d.as_secs() / 86400)
            .unwrap_or(0);

        if commit_age_days < thresholds.min_commit_age_days {
            return false;
        }
    }

    true
}

/// Check if a path matches any ignore pattern
pub fn is_ignored(path: &Path, ignore_patterns: &[String]) -> bool {
    let path_str = match path.to_str() {
        Some(s) => s,
        None => return false,
    };

    for pattern_str in ignore_patterns {
        if let Ok(pattern) = Pattern::new(pattern_str) {
            // Check if the full path matches
            if pattern.matches(path_str) {
                return true;
            }

            // Check if any component in the path matches
            for component in path.components() {
                if let Some(comp_str) = component.as_os_str().to_str() {
                    if pattern.matches(comp_str) {
                        return true;
                    }
                }
            }

            // Check if the pattern matches any ancestor path
            let mut current = path;
            while let Some(parent) = current.parent() {
                if let Some(parent_str) = parent.to_str() {
                    if pattern.matches(parent_str) {
                        return true;
                    }
                }
                current = parent;
            }
        }
    }

    false
}

/// Calculate unused score for a project (0.0 to 1.0)
pub fn calculate_unused_score(project: &Project, thresholds: &AgeThresholds) -> f32 {
    let now = SystemTime::now();

    // Calculate access age score (0.0 to 1.0)
    let access_age_days = now
        .duration_since(project.last_access)
        .map(|d| d.as_secs() / 86400)
        .unwrap_or(0);

    let access_score = if access_age_days >= thresholds.min_access_age_days {
        let excess_days = access_age_days - thresholds.min_access_age_days;
        // Score increases with age, capped at 1.0 after 2x threshold
        (excess_days as f32 / thresholds.min_access_age_days as f32).min(1.0)
    } else {
        0.0
    };

    // Calculate commit age score (0.0 to 1.0)
    let commit_score = if let Some(last_commit) = project.last_commit {
        let commit_age_days = now
            .duration_since(last_commit)
            .map(|d| d.as_secs() / 86400)
            .unwrap_or(0);

        if commit_age_days >= thresholds.min_commit_age_days {
            let excess_days = commit_age_days - thresholds.min_commit_age_days;
            (excess_days as f32 / thresholds.min_commit_age_days as f32).min(1.0)
        } else {
            0.0
        }
    } else {
        0.0
    };

    // Weight: 40% access age, 60% commit age
    let score = (access_score * 0.4) + (commit_score * 0.6);

    // Safety factor: reduce score if there are unpushed commits
    let safety_factor = if project.git_info.has_unpushed_commits {
        0.5
    } else {
        1.0
    };

    score * safety_factor
}

/// Apply unused score to projects
pub fn apply_unused_scores(
    mut projects: Vec<Project>,
    thresholds: &AgeThresholds,
) -> Vec<Project> {
    for project in &mut projects {
        project.unused_score = calculate_unused_score(project, thresholds);
    }
    projects
}

/// Filter projects to only include those with non-zero unused score
pub fn filter_unused_only(projects: Vec<Project>) -> Vec<Project> {
    projects
        .into_iter()
        .filter(|p| p.unused_score > 0.0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::project::{GitInfo, Project};
    use std::time::Duration;

    fn create_test_project(days_old: u64) -> Project {
        let mut project = Project::new("/tmp/test".into());
        let now = SystemTime::now();
        project.last_access = now - Duration::from_secs(days_old * 86400);
        project.last_commit = Some(now - Duration::from_secs(days_old * 86400));
        project.git_info = GitInfo::new_with_remote(
            "https://github.com/test/repo".to_string(),
            "main".to_string(),
        );
        project
    }

    #[test]
    fn test_filter_by_age() {
        let thresholds = AgeThresholds {
            min_access_age_days: 180,
            min_commit_age_days: 180,
        };

        let projects = vec![
            create_test_project(100), // Too recent
            create_test_project(200), // Old enough
            create_test_project(365), // Very old
        ];

        let filtered = filter_by_age(projects, &thresholds);
        assert_eq!(filtered.len(), 2);
    }

    #[test]
    fn test_is_ignored() {
        let patterns = vec![
            "**/node_modules".to_string(),
            "**/.venv".to_string(),
            "**/target".to_string(),
        ];

        assert!(is_ignored(Path::new("/tmp/test/node_modules"), &patterns));
        assert!(is_ignored(Path::new("/tmp/.venv"), &patterns));
        assert!(is_ignored(Path::new("/tmp/rust-project/target"), &patterns));
        assert!(!is_ignored(Path::new("/tmp/test/src"), &patterns));
    }

    #[test]
    fn test_calculate_unused_score() {
        let thresholds = AgeThresholds {
            min_access_age_days: 180,
            min_commit_age_days: 180,
        };

        // Project just at threshold
        let project = create_test_project(180);
        let score = calculate_unused_score(&project, &thresholds);
        assert!(score >= 0.0 && score <= 1.0);

        // Very old project
        let project = create_test_project(365);
        let score = calculate_unused_score(&project, &thresholds);
        assert!(score > 0.5);
    }

    #[test]
    fn test_calculate_unused_score_with_unpushed() {
        let thresholds = AgeThresholds {
            min_access_age_days: 180,
            min_commit_age_days: 180,
        };

        let mut project = create_test_project(365);
        project.git_info.has_unpushed_commits = true;
        project.git_info.unpushed_count = 5;

        let score = calculate_unused_score(&project, &thresholds);
        // Score should be reduced due to unpushed commits
        assert!(score < 1.0);
    }

    #[test]
    fn test_apply_unused_scores() {
        let thresholds = AgeThresholds {
            min_access_age_days: 180,
            min_commit_age_days: 180,
        };

        let projects = vec![create_test_project(200), create_test_project(365)];

        let scored = apply_unused_scores(projects, &thresholds);

        assert!(scored[0].unused_score > 0.0);
        assert!(scored[1].unused_score > scored[0].unused_score);
    }
}
