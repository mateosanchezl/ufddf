use std::path::PathBuf;
use thiserror::Error;

/// Main error type for ufddf operations
#[derive(Error, Debug)]
pub enum UfddfError {
    // IO errors
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Failed to read directory: {path}")]
    DirectoryRead { path: String, source: std::io::Error },

    #[error("IO error at {path}: {source}")]
    IoError { path: String, source: std::io::Error },

    // Git errors
    #[error("Git error: {0}")]
    Git(#[from] git2::Error),

    #[error("Not a git repository: {path}")]
    NotGitRepo { path: String },

    #[error("No upstream remote found for repository: {path}")]
    NoUpstream { path: String },

    #[error("Repository has {count} unpushed commit(s) at {path}. Use --force to archive anyway")]
    UnpushedCommits { path: String, count: usize },

    #[error("Repository has uncommitted changes at {path}")]
    DirtyWorkingTree { path: String },

    // Configuration errors
    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Configuration error: {message}")]
    ConfigError { message: String },

    #[error("Failed to parse config file: {0}")]
    ConfigParse(#[from] toml::de::Error),

    #[error("Invalid configuration: {0}")]
    InvalidConfig(String),

    #[error("Failed to load config from {path}: {source}")]
    ConfigLoad { path: PathBuf, source: std::io::Error },

    #[error("Failed to save config to {path}: {source}")]
    ConfigSave { path: PathBuf, source: std::io::Error },

    // Archive errors
    #[error("Archive error: {0}")]
    Archive(String),

    #[error("Archive error: {message}")]
    ArchiveError { message: String },

    #[error("Archive not found: {id}")]
    ArchiveNotFound { id: uuid::Uuid },

    #[error("Failed to create archive: {0}")]
    ArchiveCreate(String),

    #[error("Failed to extract archive: {0}")]
    ArchiveExtract(String),

    #[error("Archive already exists at: {0}")]
    ArchiveExists(PathBuf),

    // History errors
    #[error("Failed to load history: {0}")]
    HistoryLoad(String),

    #[error("Failed to save history: {0}")]
    HistorySave(String),

    #[error("Failed to parse history JSON: {0}")]
    HistoryParse(#[from] serde_json::Error),

    // Project errors
    #[error("Project not found: {0}")]
    ProjectNotFound(String),

    #[error("Project path is not a directory: {0}")]
    NotADirectory(PathBuf),

    // Validation errors
    #[error("Validation failed: {0}")]
    Validation(String),

    #[error("Path does not exist: {0}")]
    PathNotFound(PathBuf),

    // TUI errors
    #[error("TUI error: {0}")]
    Tui(String),

    #[error("Terminal error: {0}")]
    Terminal(String),

    // Operation errors
    #[error("Operation cancelled by user")]
    Cancelled,

    #[error("Operation not permitted: {0}")]
    NotPermitted(String),

    // Generic errors
    #[error("An unexpected error occurred: {0}")]
    Other(String),
}

/// Result type alias for ufddf operations
pub type Result<T> = std::result::Result<T, UfddfError>;

impl From<anyhow::Error> for UfddfError {
    fn from(err: anyhow::Error) -> Self {
        UfddfError::Other(err.to_string())
    }
}
