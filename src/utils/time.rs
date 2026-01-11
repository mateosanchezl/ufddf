use crate::error::{Result, UfddfError};
use std::time::{Duration, SystemTime};

/// Parse duration string (e.g., "3m", "6mo", "1y", "90d")
pub fn parse_duration(s: &str) -> Result<Duration> {
    let s = s.trim();

    if s.is_empty() {
        return Err(UfddfError::Validation(
            "Duration string cannot be empty".to_string(),
        ));
    }

    // Try parsing with humantime first
    if let Ok(duration) = humantime::parse_duration(s) {
        return Ok(duration);
    }

    // Handle custom formats like "mo" for months
    if let Some(num_str) = s.strip_suffix("mo") {
        let num: u64 = num_str
            .trim()
            .parse()
            .map_err(|_| UfddfError::Validation(format!("Invalid duration: {}", s)))?;
        return Ok(Duration::from_secs(num * 30 * 24 * 60 * 60)); // Approximate month
    }

    Err(UfddfError::Validation(format!("Invalid duration: {}", s)))
}

/// Convert duration to days
pub fn duration_to_days(duration: Duration) -> u64 {
    duration.as_secs() / (24 * 60 * 60)
}

/// Format SystemTime as a human-readable string
pub fn format_system_time(time: SystemTime) -> String {
    match time.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(duration) => {
            let secs = duration.as_secs();
            format_timestamp(secs)
        }
        Err(_) => "Unknown".to_string(),
    }
}

/// Format a Unix timestamp as a human-readable date
fn format_timestamp(secs: u64) -> String {
    // Simple formatting - could use chrono for better formatting
    let days = secs / 86400;
    let years = days / 365;
    let remaining_days = days % 365;

    if years > 0 {
        format!("{} years, {} days ago", years, remaining_days)
    } else if days > 0 {
        format!("{} days ago", days)
    } else {
        "Today".to_string()
    }
}

/// Get duration since a SystemTime
pub fn duration_since(time: SystemTime) -> Option<Duration> {
    SystemTime::now().duration_since(time).ok()
}

/// Format duration in human-readable form
pub fn format_duration(duration: Duration) -> String {
    let secs = duration.as_secs();

    if secs == 0 {
        return "now".to_string();
    }

    let years = secs / (365 * 24 * 60 * 60);
    let days = (secs % (365 * 24 * 60 * 60)) / (24 * 60 * 60);
    let hours = (secs % (24 * 60 * 60)) / (60 * 60);
    let minutes = (secs % (60 * 60)) / 60;

    let mut parts = Vec::new();

    if years > 0 {
        parts.push(format!("{}y", years));
    }
    if days > 0 {
        parts.push(format!("{}d", days));
    }
    if hours > 0 && years == 0 {
        parts.push(format!("{}h", hours));
    }
    if minutes > 0 && years == 0 && days == 0 {
        parts.push(format!("{}m", minutes));
    }

    if parts.is_empty() {
        format!("{}s", secs)
    } else {
        parts.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_duration() {
        assert!(parse_duration("3m").is_ok());
        assert!(parse_duration("6mo").is_ok());
        assert!(parse_duration("1y").is_ok());
        assert!(parse_duration("90d").is_ok());
    }

    #[test]
    fn test_parse_duration_months() {
        let duration = parse_duration("6mo").unwrap();
        assert_eq!(duration_to_days(duration), 180);
    }

    #[test]
    fn test_parse_duration_invalid() {
        assert!(parse_duration("").is_err());
        assert!(parse_duration("invalid").is_err());
    }

    #[test]
    fn test_duration_to_days() {
        let duration = Duration::from_secs(86400 * 7); // 7 days
        assert_eq!(duration_to_days(duration), 7);
    }

    #[test]
    fn test_format_duration() {
        let duration = Duration::from_secs(86400); // 1 day
        assert!(format_duration(duration).contains("1d"));

        let duration = Duration::from_secs(3600); // 1 hour
        assert!(format_duration(duration).contains("1h"));
    }
}
