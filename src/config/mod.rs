pub mod paths;
pub mod validation;

use crate::error::{Result, UfddfError};
use crate::models::config_types::Config;
use std::fs;
use std::path::{Path, PathBuf};

/// Load configuration from file, or create default if it doesn't exist
pub fn load_config() -> Result<Config> {
    let config_path = paths::get_config_path()?;

    if config_path.exists() {
        load_from_file(&config_path)
    } else {
        let config = Config::default();
        save_config(&config)?;
        Ok(config)
    }
}

/// Load configuration from a specific file
pub fn load_from_file(path: &Path) -> Result<Config> {
    let contents = fs::read_to_string(path).map_err(|e| UfddfError::ConfigLoad {
        path: path.to_path_buf(),
        source: e,
    })?;

    let config: Config = toml::from_str(&contents)?;
    validation::validate_config(&config)?;

    Ok(config)
}

/// Save configuration to the default location
pub fn save_config(config: &Config) -> Result<()> {
    let config_path = paths::get_config_path()?;
    save_to_file(config, &config_path)
}

/// Save configuration to a specific file
pub fn save_to_file(config: &Config, path: &Path) -> Result<()> {
    validation::validate_config(config)?;

    // Create parent directory if it doesn't exist
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| UfddfError::ConfigSave {
            path: path.to_path_buf(),
            source: e,
        })?;
    }

    let toml_string =
        toml::to_string_pretty(config).map_err(|e| UfddfError::Config(e.to_string()))?;

    fs::write(path, toml_string).map_err(|e| UfddfError::ConfigSave {
        path: path.to_path_buf(),
        source: e,
    })?;

    Ok(())
}

/// Generate a default configuration file at the default location
pub fn generate_default_config() -> Result<PathBuf> {
    let config = Config::default();
    let config_path = paths::get_config_path()?;

    // Don't overwrite existing config
    if config_path.exists() {
        return Err(UfddfError::Config(format!(
            "Config file already exists at: {}",
            config_path.display()
        )));
    }

    save_to_file(&config, &config_path)?;
    Ok(config_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_save_and_load_config() {
        let dir = tempdir().unwrap();
        let config_path = dir.path().join("config.toml");

        let mut config = Config::default();
        config.scan.paths.push("/tmp".into());
        save_to_file(&config, &config_path).unwrap();

        let loaded = load_from_file(&config_path).unwrap();
        assert_eq!(loaded.ui.theme, "dark");
    }

    #[test]
    fn test_default_config_values() {
        let config = Config::default();
        assert_eq!(config.thresholds.min_access_age_days, 180);
        assert_eq!(config.thresholds.min_commit_age_days, 180);
        assert_eq!(config.ui.theme, "dark");
    }
}
