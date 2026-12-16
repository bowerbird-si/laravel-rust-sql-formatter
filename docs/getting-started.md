# Getting started

Install `laravel-rust-sql-formatter`, format and highlight your first SQL query, and register the Laravel for Rust service provider in five minutes.

## Prerequisites

- Rust 1.99 or newer (edition 2024).
- For the Laravel adapter: `laravel-rust` 0.3. If you do not use Laravel, depend on `laravel-rust-sql-formatter-core` instead (zero runtime dependencies).

## Install

Add the adapter crate from Git while the package is pre-release:

```shellscript
cargo add --git https://github.com/bowerbird-si/laravel-rust-sql-formatter laravel-rust-sql-formatter
```

Or add it directly in `Cargo.toml`:

```toml
[dependencies]
laravel-rust-sql-formatter = { git = "https://github.com/bowerbird-si/laravel-rust-sql-formatter" }
```

To use the framework-free core crate without `laravel-rust`:

```toml
[dependencies]
laravel-rust-sql-formatter-core = { git = "https://github.com/bowerbird-si/laravel-rust-sql-formatter" }
```

## Format, highlight, and compress SQL

Choose a highlighter explicitly (`SqlFormatter::plain()`, `HtmlHighlighter`, or `CliHighlighter`) and call `format`, `highlight`, or `compress`:

```rust
use laravel_rust_sql_formatter::{
    CliHighlighter, HtmlHighlighter, SqlFormatter, SqlFormatterConfig, SqlFormatterService,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let query = "SELECT count(*), `id`, `status` FROM `orders` \
                 WHERE status = 'paid' AND (total >= 100 OR priority = 1) \
                 GROUP BY status ORDER BY id DESC LIMIT 5, 10";

    // Plain-text formatting (NullHighlighter)
    let plain = SqlFormatter::plain().format(query);
    println!("{plain}");

    // HTML syntax highlighting (escapes HTML 4.01 entities matching upstream)
    let html = SqlFormatter::new(HtmlHighlighter::new()).highlight(query);
    assert!(html.starts_with("<pre "));

    // ANSI terminal formatting
    let cli = SqlFormatter::new(CliHighlighter::new()).format(query);
    assert!(cli.ends_with('\n'));

    // Comment stripping and whitespace compression
    let compact = SqlFormatter::plain().compress("SELECT /* note */ id -- inline\nFROM orders;");
    assert_eq!(compact, "SELECT id FROM orders;");

    // Laravel adapter service for formatting logged queries
    let service = SqlFormatterService::new(SqlFormatterConfig::default())?;
    let logged = service.format_logged_query(query, Some(4.25));
    assert!(logged.starts_with("-- 4.25 ms\nSELECT\n"));

    Ok(())
}
```

`plain` prints:

```sql
SELECT
  count(*),
  `id`,
  `status`
FROM
  `orders`
WHERE
  status = 'paid'
  AND (
    total >= 100
    OR priority = 1
  )
GROUP BY
  status
ORDER BY
  id DESC
LIMIT
  5, 10
```

## Wire up Laravel for Rust

Register `SqlFormatterServiceProvider` on your `laravel::Application` to discover `SQL_FORMATTER_*` environment variables, bind `SqlFormatterService` as a singleton, and register the `sql:format` console command:

```rust
use laravel::Application;
use laravel_rust_sql_formatter::SqlFormatterServiceProvider;

fn build_app() -> Application {
    Application::configure()
        .with_providers(|providers| {
            providers.add(SqlFormatterServiceProvider::new());
        })
        .create()
}
```

Resolve `SqlFormatterService` from the container in handlers, listeners, or commands:

```rust
use laravel::Application;
use laravel_rust_sql_formatter::{SqlFormatterService, SqlFormatterServiceProvider};

async fn format_in_app() -> String {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(SqlFormatterServiceProvider::new());
        })
        .create();

    let service = app.resolve::<SqlFormatterService>().await;
    service.format_logged_query("SELECT id FROM orders WHERE active = 1", Some(2.4))
}
```

## Next

- Read [Formatting and highlighting](formatting-and-highlighting.md) for custom indentation, HTML attributes, ANSI themes, binary-safe highlighting, and direct tokenization.
- Browse end-to-end patterns in the [Cookbook](cookbook.md).
- Review every environment variable and flag in [Configuration and reference](configuration.md).
