# Cookbook

Complete end-to-end recipes for formatting slow-query logs, rendering CSS-styled HTML debug panels, piping SQL through `sql:format`, and building custom highlighters.

## Recipe 1: Format slow database queries with a byte cap

**Goal:** Pretty-print slow queries in application logs with timing headers while preventing giant bulk inserts from flooding log sinks.

**Setup:** Register `SqlFormatterServiceProvider` on your `laravel::Application` and configure `SQL_FORMATTER_MAX_LOGGED_SQL_BYTES` (defaults to `65536`).

```rust
use laravel::Application;
use laravel::config::Env;
use laravel_rust_sql_formatter::{SqlFormatterService, SqlFormatterServiceProvider};

async fn format_slow_query(sql: &str, elapsed_ms: f64) -> String {
    let app = Application::configure()
        .replace_env(Env::default())
        .with_envs([
            ("SQL_FORMATTER_HIGHLIGHTER", "plain"),
            ("SQL_FORMATTER_INDENT", "  "),
            ("SQL_FORMATTER_MAX_LOGGED_SQL_BYTES", "4096"),
        ])
        .with_providers(|providers| {
            providers.add(SqlFormatterServiceProvider::new());
        })
        .create();

    let service = app.resolve::<SqlFormatterService>().await;
    service.format_logged_query(sql, Some(elapsed_ms))
}
```

**How it works and pitfalls:**

- `format_logged_query` checks `sql.len() > max_logged_sql_bytes` before tokenizing. When the query exceeds the cap, it slices on a UTF-8 character boundary and appends `/* truncated */` so multibyte strings never split mid-character.
- Keep `SQL_FORMATTER_HIGHLIGHTER=plain` for persisted log files; ANSI escape codes clutter JSON and plain-text log aggregators.
- Never log raw user credentials or sensitive column values in production query logs.

## Recipe 2: Render SQL in a CSP-friendly HTML debug panel

**Goal:** Display formatted, syntax-highlighted SQL inside an HTML developer toolbar using CSS classes instead of inline `style="..."` attributes so a strict `style-src` Content-Security-Policy stays clean.

**Setup:** Depends only on `laravel-rust-sql-formatter` (or `laravel-rust-sql-formatter-core`).

```rust
use laravel_rust_sql_formatter::{HighlightKey, HtmlHighlighter, SqlFormatter};

fn render_debug_sql(sql: &str) -> String {
    let highlighter = HtmlHighlighter::new()
        .with_attributes([
            (HighlightKey::Pre, r#"class="sql-pre""#),
            (HighlightKey::Reserved, r#"class="sql-kw""#),
            (HighlightKey::Quote, r#"class="sql-str""#),
            (HighlightKey::BacktickQuote, r#"class="sql-ident""#),
            (HighlightKey::Number, r#"class="sql-num""#),
            (HighlightKey::Word, r#"class="sql-word""#),
            (HighlightKey::Variable, r#"class="sql-var""#),
            (HighlightKey::Comment, r#"class="sql-comment""#),
            (HighlightKey::Boundary, r#"class="sql-punct""#),
            (HighlightKey::Error, r#"class="sql-err""#),
        ]);

    SqlFormatter::new(highlighter).format(sql)
}
```

**How it works and pitfalls:**

- Every token value and error message is escaped with the exact 252-entry HTML 4.01 entity table (`<`, `>`, `&`, `"`, and named entities), preventing tag injection from SQL string literals or comments.
- Attribute strings passed to `with_attributes` are inserted verbatim into `<span ...>` and `<pre ...>`. Keep them static or from a trusted allowlist; never interpolate user input into attributes.
- Render the returned `<pre>...</pre>` as HTML element content, never inside an HTML attribute value (single quotes `'` are not escaped under `ENT_COMPAT`).

## Recipe 3: Run `sql:format` from tests or CLI pipelines

**Goal:** Format or compress SQL piped from stdin or passed as an argument using the `sql:format` console command.

**Setup:** Register `SqlFormatterServiceProvider` to expose `sql:format`, or invoke `SqlFormatCommand::run_with_stdin` directly in tooling and tests.

```rust
use laravel_rust_sql_formatter::{
    CommandError, SqlFormatCommand, SqlFormatterConfig, SqlFormatterService,
};

fn format_piped_sql(piped: &str) -> Result<String, CommandError> {
    let service = SqlFormatterService::new(SqlFormatterConfig::default())?;
    let command = SqlFormatCommand {
        sql: Some("-".to_owned()),
        highlighter: Some("plain".to_owned()),
        indent: Some("    ".to_owned()),
        compress: false,
        highlight_only: false,
        no_pre: false,
    };
    command.run_with_stdin(&service, Some(piped))
}
```

**How it works and pitfalls:**

- Combining `--compress` and `--highlight-only` returns `Err(CommandError::ConflictingFlags)` because compression rewrites whitespace while `--highlight-only` preserves it.
- Passing an unrecognized `--highlighter` value returns `Err(CommandError::Config(_))` when formatting or highlighting. An unreadable input stream returns `CommandError::Stdin`.

## Recipe 4: Build a custom `Highlighter` for audit redaction

**Goal:** Implement the `Highlighter` trait to redact quoted string literals while formatting SQL structure for audit logs.

**Setup:** Depends only on `laravel-rust-sql-formatter-core` (or `laravel-rust-sql-formatter`).

```rust
use laravel_rust_sql_formatter::{Highlighter, SqlFormatter, TokenType};

struct RedactingHighlighter;

impl Highlighter for RedactingHighlighter {
    fn highlight_token(&self, token_type: TokenType, value: &str) -> String {
        if token_type == TokenType::Quote {
            "'[REDACTED]'".to_owned()
        } else {
            value.to_owned()
        }
    }

    fn highlight_error(&self, value: &str) -> String {
        value.to_owned()
    }

    fn highlight_error_message(&self, value: &str) -> String {
        format!(" {value}")
    }

    fn output(&self, string: &str) -> String {
        string.to_owned()
    }
}

fn format_redacted(sql: &str) -> String {
    SqlFormatter::new(RedactingHighlighter).format(sql)
}
```

**How it works and pitfalls:**

- Custom highlighters receive every non-whitespace token during `format` and every token (including `TokenType::Whitespace`) during `highlight`.
- This pattern redacts quoted SQL strings only; numeric literals, identifiers, and comments remain visible unless you handle `TokenType::Number` or `TokenType::Comment` as well.
