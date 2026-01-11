// Public API exports
pub mod config;
pub mod error;
pub mod models;
pub mod scanner;
pub mod utils;

// Re-export commonly used types
pub use error::{Result, UfddfError};
pub use models::{
    AgeThresholds, ArchiveHistory, ArchiveRecord, Config, GitInfo, Project, ProjectMetadata,
    ScanResult,
};
pub use scanner::Scanner;
