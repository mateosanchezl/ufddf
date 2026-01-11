# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

**ufddf** (Ultra-fast Developer Project Cleanup Tool) is a Rust CLI tool for safely archiving and cleaning up unused Git projects. The project binary is named `ufddf` despite the crate being called `ccddup`.

**Current Status**: Phases 1-3 Complete (Foundation, Configuration, Scanner operational with 42/42 tests passing)

## Build & Test Commands

```bash
# Build the project
cargo build
cargo build --release

# Run the tool (uses binary name 'ufddf')
cargo run
./target/release/ufddf

# Run all tests
cargo test

# Run tests with output
cargo test -- --nocapture

# Run specific test
cargo test test_name

# Lint and format
cargo clippy -- -D warnings
cargo fmt -- --check
cargo fmt
```

## Architecture Overview

This is a modular Rust CLI/TUI application with safety-critical Git operations. The architecture enforces strict safety rules: only Git repositories with upstream remotes can be archived/deleted, and operations require confirmation.

### Core Module Responsibilities

**scanner/** - Git repository discovery and analysis
- `git.rs`: Safety-critical Git operations using git2 (remote detection, unpushed commits, dirty state)
- `filesystem.rs`: Directory traversal with walkdir
- `filters.rs`: Age-based filtering and unused score calculation
- `parallel.rs`: Rayon-based parallel scanning

**config/** - Configuration management
- TOML-based config at `~/.config/ufddf/config.toml`
- XDG base directory support via `paths.rs`
- `validation.rs`: Config validation logic

**models/** - Core data structures
- `project.rs`: Project and GitInfo structs representing discovered repositories
- `scan_result.rs`: Aggregated scan results
- `archive_record.rs`: Archive metadata with UUID tracking
- `config_types.rs`: Configuration schema (Config, AgeThresholds, etc.)

**archiver/** - Archive operations (planned, not yet implemented)
- Tar.gz creation/extraction
- History tracking in `~/.local/share/ufddf/history.json`
- Restore/undo functionality

**tui/** - Ratatui-based terminal UI (planned, not yet implemented)
- Vim keybindings (j/k, gg/G, / for search)
- Project list, detail, and confirmation views

**cli/** - Clap-based command-line interface (planned, not yet implemented)
- Batch mode support with `--batch`, `--yes`, `--force` flags

### Safety-Critical Design

The scanner enforces non-negotiable safety rules:

1. **Remote validation**: Only repos with upstream remotes can be archived
2. **Unpushed commit detection**: Warns if there are unpushed commits (requires `--force`)
3. **Dirty state detection**: Checks for uncommitted changes
4. **Archive-first**: Default action is archive (tar.gz), not delete

See `src/scanner/git.rs` for the safety-critical Git analysis implementation.

### Error Handling

All errors use `thiserror` via the `UfddfError` enum in `src/error.rs`. The crate exports a `Result<T>` type alias. Never use `.unwrap()` or `.expect()` outside of tests.

## Key Implementation Details

### Git Repository Analysis

The `scanner/git.rs` module uses git2-rs to:
- Detect remote upstreams (validates `origin` remote exists)
- Calculate last commit age by walking the commit graph
- Count unpushed commits by comparing local HEAD to remote tracking branch
- Check working directory dirty state (staged/unstaged changes)

All Git operations happen during the scan phase. Projects without remotes are marked with `git_info.has_remote = false` and cannot be archived.

### Parallel Scanning

The `scanner/parallel.rs` module uses Rayon to scan multiple repositories concurrently. Progress callbacks are supported via `scan_with_progress()`. Error handling is per-repository - scan failures are counted but don't stop the overall scan.

### Filtering and Scoring

The `scanner/filters.rs` module:
- Filters paths by ignore patterns (glob syntax, e.g., `**/node_modules`)
- Calculates an "unused score" (0.0-1.0) based on last access time and last commit age
- Both must exceed configured age thresholds (default 180 days) to be considered unused

### Test Fixtures

Tests that need Git repositories must create them with initial commits:

```rust
fn create_test_repo(path: &PathBuf) {
    fs::create_dir_all(path).unwrap();
    let repo = Repository::init(path).unwrap();

    // Configure git identity
    let mut config = repo.config().unwrap();
    config.set_str("user.name", "Test User").unwrap();
    config.set_str("user.email", "test@example.com").unwrap();

    // Create initial commit (required for git operations)
    fs::write(path.join("README.md"), "test").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(Path::new("README.md")).unwrap();
    index.write().unwrap();

    let tree_id = index.write_tree().unwrap();
    let tree = repo.find_tree(tree_id).unwrap();
    let sig = repo.signature().unwrap();

    repo.commit(Some("HEAD"), &sig, &sig, "Initial commit", &tree, &[])
        .unwrap();
}
```

Git operations like `get_last_commit_age()` require at least one commit to exist.

## Dependencies

Key dependencies and their usage:
- **git2**: Git repository operations (remote detection, commit history)
- **ratatui + crossterm**: Terminal UI (planned for Phase 6)
- **clap**: Command-line argument parsing (planned for Phase 5)
- **rayon**: Parallel scanning of repositories
- **walkdir**: Filesystem traversal
- **tar + flate2**: Archive creation (planned for Phase 4)
- **serde + serde_json + toml**: Config and history serialization
- **thiserror + anyhow**: Error handling

## Implementation Status

**Completed**: Foundation (error handling, data models), Configuration (TOML loading/validation), Scanner (Git analysis, parallel scanning, filtering)

**Next Phase**: Archiver (tar.gz creation, history tracking, restore functionality)

**Future Phases**: CLI (Clap interface, batch mode), TUI (Ratatui interface with vim keybindings)

See `implementation-plan.md` for detailed phase breakdown and remaining work.
