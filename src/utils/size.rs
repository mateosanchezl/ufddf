use byte_unit::{Byte, UnitType};

/// Format bytes as human-readable size (e.g., "1.5 GB", "234 MB")
pub fn format_bytes(bytes: u64) -> String {
    let byte = Byte::from_u64(bytes);
    let adjusted = byte.get_appropriate_unit(UnitType::Decimal);
    format!("{:.2}", adjusted)
}

/// Format bytes as human-readable size with SI units
pub fn format_bytes_si(bytes: u64) -> String {
    let byte = Byte::from_u64(bytes);
    let adjusted = byte.get_appropriate_unit(UnitType::Binary);
    format!("{:.2}", adjusted)
}

/// Parse human-readable size to bytes (e.g., "1.5GB" -> bytes)
pub fn parse_size(s: &str) -> Option<u64> {
    match s.parse::<Byte>() {
        Ok(byte) => Some(byte.as_u64()),
        Err(_) => None,
    }
}

/// Format a count of items (e.g., "1,234 files")
pub fn format_count(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("{} {}", count, singular)
    } else {
        format!("{} {}", format_number(count), plural)
    }
}

/// Format a number with thousand separators
pub fn format_number(num: usize) -> String {
    let s = num.to_string();
    let mut result = String::new();
    let mut count = 0;

    for c in s.chars().rev() {
        if count > 0 && count % 3 == 0 {
            result.push(',');
        }
        result.push(c);
        count += 1;
    }

    result.chars().rev().collect()
}

/// Calculate percentage
pub fn percentage(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        (part as f64 / total as f64) * 100.0
    }
}

/// Format percentage
pub fn format_percentage(part: u64, total: u64) -> String {
    format!("{:.1}%", percentage(part, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_bytes() {
        assert!(format_bytes(1024).contains("KB"));
        assert!(format_bytes(1048576).contains("MB"));
        assert!(format_bytes(1073741824).contains("GB"));
    }

    #[test]
    fn test_format_count() {
        assert_eq!(format_count(1, "file", "files"), "1 file");
        assert_eq!(format_count(5, "file", "files"), "5 files");
    }

    #[test]
    fn test_format_number() {
        assert_eq!(format_number(1000), "1,000");
        assert_eq!(format_number(1234567), "1,234,567");
        assert_eq!(format_number(42), "42");
    }

    #[test]
    fn test_percentage() {
        assert_eq!(percentage(50, 100), 50.0);
        assert_eq!(percentage(1, 4), 25.0);
        assert_eq!(percentage(0, 0), 0.0);
    }

    #[test]
    fn test_format_percentage() {
        assert_eq!(format_percentage(50, 100), "50.0%");
        assert_eq!(format_percentage(1, 3), "33.3%");
    }

    #[test]
    fn test_parse_size() {
        assert!(parse_size("1KB").is_some());
        assert!(parse_size("1.5GB").is_some());
        assert!(parse_size("invalid").is_none());
    }
}
