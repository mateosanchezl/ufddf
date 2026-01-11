use ccddup::{Config, Result, Scanner};

fn main() -> Result<()> {
    println!("ufddf - Ultra-fast Developer Project Cleanup Tool");
    println!();

    // Load configuration
    let config = match ccddup::config::load_config() {
        Ok(c) => c,
        Err(_) => {
            println!("No configuration found. Creating default config...");
            let config = Config::default();
            ccddup::config::save_config(&config)?;
            config
        }
    };

    println!("Configuration loaded.");
    println!("Scan paths: {:?}", config.scan.paths);
    println!();

    // Create scanner
    let scanner = Scanner::new(config);

    println!("Scanning for Git repositories...");
    let result = scanner.scan()?;

    println!();
    println!("Scan complete!");
    println!("  Total scanned: {}", result.total_scanned);
    println!("  Total unused: {}", result.total_unused);
    println!(
        "  Scan duration: {:.2}s",
        result.scan_duration.as_secs_f64()
    );
    println!("  Errors: {}", result.error_count);

    if result.total_unused > 0 {
        println!();
        println!("Unused projects found:");
        for project in result.projects.iter().filter(|p| p.unused_score > 0.0) {
            println!(
                "  - {} (score: {:.2}, size: {} MB)",
                project.name,
                project.unused_score,
                project.size_bytes / 1_000_000
            );
        }
    }

    Ok(())
}
