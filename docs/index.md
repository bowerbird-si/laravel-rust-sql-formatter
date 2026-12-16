# laravel-rust-sql-formatter

Rust port of `doctrine/sql-formatter` 1.5.4: SQL tokenizer, pretty-printer, query compressor, and HTML/ANSI syntax highlighters.

`laravel-rust-sql-formatter` provides a framework-free core crate (`laravel-rust-sql-formatter-core`) with zero runtime dependencies and a Laravel for Rust adapter (`laravel-rust-sql-formatter`) with typed configuration, a container-bound query-formatting service, and the `sql:format` console command.

| If you want to... | Read |
| --- | --- |
| Install the crate, format your first query, and register the provider | [Getting started](getting-started.md) |
| Tokenize SQL, pretty-print, compress, and customize HTML or ANSI highlighters | [Formatting and highlighting](formatting-and-highlighting.md) |
| Copy complete patterns for query logs, HTML panels, CLI piping, and custom highlighters | [Cookbook](cookbook.md) |
| Look up `SQL_FORMATTER_*` environment variables, error types, and `sql:format` flags | [Configuration and reference](configuration.md) |
| Port code from PHP `doctrine/sql-formatter` and review every difference | [Migrating from PHP](migrating-from-php.md) |
| Diagnose formatting, highlighting, truncation, or config failures | [Troubleshooting](troubleshooting.md) |
| Review HTML escaping, trust boundaries, linear-time guarantees, and fuzzing | [Security](security.md) |

Community package, not affiliated with Laravel.
