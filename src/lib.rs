// Public API exports
pub mod archiver;
pub mod config;
pub mod error;
pub mod models;
pub mod scanner;
pub mod utils;

// Re-export commonly used types
pub use archiver::Archiver;
pub use error::{Result, UfddfError};
pub use models::{
    AgeThresholds, ArchiveHistory, ArchiveRecord, Config, GitInfo, Project, ProjectMetadata,
    ScanResult,
};
pub use scanner::Scanner;
