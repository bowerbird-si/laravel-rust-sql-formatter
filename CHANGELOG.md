# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.4.0] - 2026-12-30

### Changed

- **Breaking:** `SqlFormatCommand::run_with_stdin` returns `CommandError`. Match `ConflictingFlags`, `Stdin` or `Config` to handle each failure separately.

### Migration from 0.3

Update the error type of wrappers around the command.

Before:

    let result: Result<String, ConfigError> = command.run_with_stdin(&service, None);

After:

    let result: Result<String, CommandError> = command.run_with_stdin(&service, None);

## [0.3.0] - 2026-12-27

Requires `laravel-rust` 0.7 (was 0.5).

### Changed

- **Breaking:** requires `laravel-rust` 0.7 (was 0.5).

### Migration from 0.2
Update your dependencies in `Cargo.toml`.
Before:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-sql-formatter = "0.2"
```

After:

```toml
[dependencies]
laravel-rust = "0.7"
laravel-rust-sql-formatter = "0.3"
```

If you use only `laravel-rust-sql-formatter-core`, update it to `"0.3"`. The core crate remains independent of Laravel.

## [0.2.0] - 2026-12-24

Requires `laravel-rust` 0.5 (was 0.4).

### Changed

- **Breaking:** requires `laravel-rust` 0.5 (was 0.4).

### Added

- A Discord community badge, a "Questions and help" contact in the issue chooser and `SUPPORT.md`.

### Fixed

- The README and the guides name the current versions, and the getting-started guide installs the released crate from crates.io instead of from Git.

### Migration from 0.1

Update your dependencies in `Cargo.toml`.

Before:

```toml
[dependencies]
laravel-rust = "0.4"
laravel-rust-sql-formatter = "0.1"
```

After:

```toml
[dependencies]
laravel-rust = "0.5"
laravel-rust-sql-formatter = "0.2"
```

If you use only `laravel-rust-sql-formatter-core`, update it to `"0.2"`. The core crate remains independent of Laravel.

## [0.1.0] - 2026-12-19

Requires `laravel-rust` 0.4.

### Added

- `laravel-rust-sql-formatter-core`, a framework-free port of `doctrine/sql-formatter` 1.5.4: `Tokenizer`, `Cursor` and `Token`; `SqlFormatter` with `format`, `highlight` and `compress`; and the `NullHighlighter`, `HtmlHighlighter` and `CliHighlighter` implementations of the `Highlighter` trait.
- `laravel-rust-sql-formatter`, the Laravel for Rust adapter: `SqlFormatterConfig` with its `SQL_FORMATTER_*` environment variables, `SqlFormatterService` with `format_logged_query`, and the `sql:format` console command.
- 144 PHP fixtures, shared with the Go port of the package, and five documented differences from PHP (the README's "Differences from PHP").
