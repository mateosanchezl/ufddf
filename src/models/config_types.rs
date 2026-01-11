use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Main configuration structure
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Scan configuration
    pub scan: ScanConfig,

    /// Age thresholds
    pub thresholds: AgeThresholds,

    /// Archive configuration
    pub archive: ArchiveConfig,

    /// UI configuration
    pub ui: UiConfig,
}

impl Config {
    /// Create default configuration
    pub fn default() -> Self {
        Self {
            scan: ScanConfig::default(),
            thresholds: AgeThresholds::default(),
            archive: ArchiveConfig::default(),
            ui: UiConfig::default(),
        }
    }
}

/// Scan configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanConfig {
    /// Paths to scan for projects
    pub paths: Vec<PathBuf>,

    /// Ignore patterns (gitignore-style)
    pub ignore_patterns: Vec<String>,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            paths: vec![],
            ignore_patterns: vec![
                "**/node_modules".to_string(),
                "**/.venv".to_string(),
                "**/target".to_string(),
                "**/__pycache__".to_string(),
                "**/dist".to_string(),
                "**/build".to_string(),
            ],
        }
    }
}

/// Age thresholds for determining unused projects
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgeThresholds {
    /// Minimum days since last access
    pub min_access_age_days: u64,

    /// Minimum days since last commit
    pub min_commit_age_days: u64,
}

impl Default for AgeThresholds {
    fn default() -> Self {
        Self {
            min_access_age_days: 180, // 6 months
            min_commit_age_days: 180, // 6 months
        }
    }
}

/// Archive configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArchiveConfig {
    /// Location to store archives
    pub location: PathBuf,

    /// Path to history file
    pub history_path: PathBuf,
}

impl Default for ArchiveConfig {
    fn default() -> Self {
        Self {
            location: PathBuf::from("~/.local/share/ufddf/archives"),
            history_path: PathBuf::from("~/.local/share/ufddf/history.json"),
        }
    }
}

/// UI configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiConfig {
    /// Theme name
    pub theme: String,

    /// Color configuration
    pub colors: ColorConfig,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            colors: ColorConfig::default(),
        }
    }
}

/// Color configuration for TUI
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ColorConfig {
    /// Primary accent color
    pub primary: String,

    /// Warning color
    pub warning: String,

    /// Danger/error color
    pub danger: String,

    /// Success color
    pub success: String,
}

impl Default for ColorConfig {
    fn default() -> Self {
        Self {
            primary: "#61afef".to_string(),
            warning: "#e5c07b".to_string(),
            danger: "#e06c75".to_string(),
            success: "#98c379".to_string(),
        }
    }
}
