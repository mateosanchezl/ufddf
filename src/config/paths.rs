use crate::error::{Result, UfddfError};
use std::path::PathBuf;

/// Get the configuration file path
/// Follows XDG Base Directory specification
pub fn get_config_path() -> Result<PathBuf> {
    let config_dir = dirs::config_dir().ok_or_else(|| {
        UfddfError::Config("Could not determine config directory".to_string())
    })?;

    Ok(config_dir.join("ufddf").join("config.toml"))
}

/// Get the data directory path
pub fn get_data_dir() -> Result<PathBuf> {
    let data_dir = dirs::data_local_dir().ok_or_else(|| {
        UfddfError::Config("Could not determine data directory".to_string())
    })?;

    Ok(data_dir.join("ufddf"))
}

/// Get the archive directory path
pub fn get_archive_dir() -> Result<PathBuf> {
    Ok(get_data_dir()?.join("archives"))
}

/// Get the history file path
pub fn get_history_path() -> Result<PathBuf> {
    Ok(get_data_dir()?.join("history.json"))
}

/// Expand tilde (~) in paths to home directory
pub fn expand_tilde(path: &PathBuf) -> Result<PathBuf> {
    if let Some(path_str) = path.to_str() {
        if path_str.starts_with("~/") {
            let home = dirs::home_dir().ok_or_else(|| {
                UfddfError::Config("Could not determine home directory".to_string())
            })?;
            let expanded = home.join(&path_str[2..]);
            return Ok(expanded);
        }
    }
    Ok(path.clone())
}

/// Expand tilde in a list of paths
pub fn expand_tilde_vec(paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
    paths.iter().map(expand_tilde).collect()
}

/// Ensure a directory exists, creating it if necessary
pub fn ensure_dir_exists(path: &PathBuf) -> Result<()> {
    if !path.exists() {
        std::fs::create_dir_all(path)?;
    } else if !path.is_dir() {
        return Err(UfddfError::NotADirectory(path.clone()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_config_path() {
        let path = get_config_path().unwrap();
        assert!(path.to_str().unwrap().contains("ufddf"));
        assert!(path.to_str().unwrap().ends_with("config.toml"));
    }

    #[test]
    fn test_expand_tilde() {
        let path = PathBuf::from("~/test");
        let expanded = expand_tilde(&path).unwrap();
        assert!(!expanded.to_str().unwrap().starts_with("~"));
    }

    #[test]
    fn test_expand_tilde_no_tilde() {
        let path = PathBuf::from("/absolute/path");
        let expanded = expand_tilde(&path).unwrap();
        assert_eq!(expanded, path);
    }
}
