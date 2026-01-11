use crate::error::{Result, UfddfError};
use crate::models::config_types::Config;

/// Validate configuration
pub fn validate_config(config: &Config) -> Result<()> {
    // Validate scan paths
    if config.scan.paths.is_empty() {
        return Err(UfddfError::InvalidConfig(
            "No scan paths configured".to_string(),
        ));
    }

    // Validate thresholds
    if config.thresholds.min_access_age_days == 0 {
        return Err(UfddfError::InvalidConfig(
            "min_access_age_days must be greater than 0".to_string(),
        ));
    }

    if config.thresholds.min_commit_age_days == 0 {
        return Err(UfddfError::InvalidConfig(
            "min_commit_age_days must be greater than 0".to_string(),
        ));
    }

    // Validate archive location is set
    if config.archive.location.as_os_str().is_empty() {
        return Err(UfddfError::InvalidConfig(
            "Archive location cannot be empty".to_string(),
        ));
    }

    // Validate history path is set
    if config.archive.history_path.as_os_str().is_empty() {
        return Err(UfddfError::InvalidConfig(
            "History path cannot be empty".to_string(),
        ));
    }

    // Validate theme
    let valid_themes = ["dark", "light"];
    if !valid_themes.contains(&config.ui.theme.as_str()) {
        return Err(UfddfError::InvalidConfig(format!(
            "Invalid theme '{}'. Must be one of: {}",
            config.ui.theme,
            valid_themes.join(", ")
        )));
    }

    Ok(())
}

/// Validate color hex string
pub fn validate_color(color: &str) -> Result<()> {
    if !color.starts_with('#') || color.len() != 7 {
        return Err(UfddfError::InvalidConfig(format!(
            "Invalid color '{}'. Must be a hex color like #RRGGBB",
            color
        )));
    }

    // Check if all characters after # are valid hex
    if !color[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(UfddfError::InvalidConfig(format!(
            "Invalid color '{}'. Must contain only hex digits after #",
            color
        )));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::config_types::Config;

    #[test]
    fn test_validate_default_config() {
        let mut config = Config::default();
        config.scan.paths.push("/tmp".into());
        assert!(validate_config(&config).is_ok());
    }

    #[test]
    fn test_validate_empty_scan_paths() {
        let config = Config::default();
        assert!(validate_config(&config).is_err());
    }

    #[test]
    fn test_validate_color() {
        assert!(validate_color("#61afef").is_ok());
        assert!(validate_color("#000000").is_ok());
        assert!(validate_color("#FFFFFF").is_ok());
        assert!(validate_color("61afef").is_err());
        assert!(validate_color("#61afe").is_err());
        assert!(validate_color("#gggggg").is_err());
    }

    #[test]
    fn test_validate_invalid_theme() {
        let mut config = Config::default();
        config.scan.paths.push("/tmp".into());
        config.ui.theme = "invalid".to_string();
        assert!(validate_config(&config).is_err());
    }
}
