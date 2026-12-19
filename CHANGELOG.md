# Changelog

All notable changes to this package. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow the package standards'
versioning rules: while the version is `0.x`, a minor release may break, a patch never does.

## [Unreleased]

## [0.1.0] - 2026-12-19

Requires `laravel-rust` 0.4.

### Added

- `laravel-rust-sql-formatter-core`, a framework-free port of `doctrine/sql-formatter` 1.5.4: `Tokenizer`, `Cursor` and `Token`; `SqlFormatter` with `format`, `highlight` and `compress`; and the `NullHighlighter`, `HtmlHighlighter` and `CliHighlighter` implementations of the `Highlighter` trait.
- `laravel-rust-sql-formatter`, the Laravel for Rust adapter: `SqlFormatterConfig` with its `SQL_FORMATTER_*` environment variables, `SqlFormatterService` with `format_logged_query`, and the `sql:format` console command.
- 144 PHP fixtures, shared with the Go port of the package, and five documented differences from PHP (the README's "Differences from PHP").
