# Configuration and reference

Reference for `SqlFormatterConfig` environment variables, `HighlighterMode`, `ConfigError`, and `sql:format` command flags.

## Environment variables

Register `SqlFormatterServiceProvider` to load `SqlFormatterConfig` from the application environment:

| Variable | Field | Default | Allowed values |
| --- | --- | --- | --- |
| `SQL_FORMATTER_HIGHLIGHTER` | `highlighter` | `"plain"` | `"plain"`, `"null"`, `"html"`, `"cli"` (case-insensitive) |
| `SQL_FORMATTER_INDENT` | `indent` | `"  "` (two spaces) | Any string (for example `"    "` or `"\t"`) |
| `SQL_FORMATTER_HTML_USE_PRE` | `html_use_pre` | `true` | `true` or `false` |
| `SQL_FORMATTER_MAX_LOGGED_SQL_BYTES` | `max_logged_sql_bytes` | `65536` | Non-negative integer (`0` disables truncation) |

## `HighlighterMode` and `ConfigError`

`SqlFormatterConfig::validate` checks `highlighter` via `HighlighterMode::parse` and returns `Err(ConfigError)` if the value is unknown:

```rust
use laravel_rust_sql_formatter::{ConfigError, HighlighterMode, SqlFormatterConfig};

fn validate_mode(raw: &str) -> Result<HighlighterMode, ConfigError> {
    let mut config = SqlFormatterConfig::default();
    config.highlighter = raw.to_owned();
    config.validate()?;
    config.highlighter_mode()
}
```

- `HighlighterMode::Plain` matches `"plain"` and `"null"`.
- `HighlighterMode::Html` matches `"html"`.
- `HighlighterMode::Cli` matches `"cli"`.
- Invalid numeric values in `SQL_FORMATTER_MAX_LOGGED_SQL_BYTES` fail environment loading at application startup before the container boots.
- Unknown `SQL_FORMATTER_HIGHLIGHTER` values fail `SqlFormatterConfig::validate` and abort service boot with HTTP 500 if unresolved.

## `HighlightKey` mapping

`HtmlHighlighter` and `CliHighlighter` style tokens through `HighlightKey`:

| `HighlightKey` | PHP constant | `TokenType` variants |
| --- | --- | --- |
| `HighlightKey::Boundary` | `Highlighter::HIGHLIGHT_BOUNDARY` (`"boundary"`) | `TokenType::Boundary` (except `(` and `)`) |
| `HighlightKey::Word` | `Highlighter::HIGHLIGHT_WORD` (`"word"`) | `TokenType::Word` |
| `HighlightKey::BacktickQuote` | `Highlighter::HIGHLIGHT_BACKTICK_QUOTE` (`"backtickQuote"`) | `TokenType::BacktickQuote` |
| `HighlightKey::Quote` | `Highlighter::HIGHLIGHT_QUOTE` (`"quote"`) | `TokenType::Quote` |
| `HighlightKey::Reserved` | `Highlighter::HIGHLIGHT_RESERVED` (`"reserved"`) | `Reserved`, `ReservedToplevel`, `ReservedNewline` |
| `HighlightKey::Number` | `Highlighter::HIGHLIGHT_NUMBER` (`"number"`) | `TokenType::Number` |
| `HighlightKey::Variable` | `Highlighter::HIGHLIGHT_VARIABLE` (`"variable"`) | `TokenType::Variable` |
| `HighlightKey::Comment` | `Highlighter::HIGHLIGHT_COMMENT` (`"comment"`) | `Comment`, `BlockComment` |
| `HighlightKey::Error` | `Highlighter::HIGHLIGHT_ERROR` (`"error"`) | Unmatched `)` and unclosed-block warning |
| `HighlightKey::Pre` | `HtmlHighlighter::HIGHLIGHT_PRE` (`"pre"`) | Wrapping `<pre>` tag in `HtmlHighlighter` |
| `HighlightKey::Functions` | `CliHighlighter::HIGHLIGHT_FUNCTIONS` (`"functions"`) | Stored for upstream key parity on `CliHighlighter` |

## `sql:format` console command

`SqlFormatterServiceProvider` registers the `sql:format` Artisan command (`SqlFormatCommand`):

| Argument or flag | Description |
| --- | --- |
| `[SQL]` | SQL statement to process; omit or pass `-` to read from stdin |
| `--highlighter <MODE>` | Override highlighter (`plain`, `null`, `html`, or `cli`) |
| `--indent <STRING>` | Override indentation string (default: `SQL_FORMATTER_INDENT`) |
| `--compress` | Strip comments and collapse whitespace instead of formatting |
| `--highlight-only` | Preserve original whitespace and apply syntax highlighting only |
| `--no-pre` | Disable `<pre>` wrapping when `--highlighter html` is active |

`--compress` and `--highlight-only` are mutually exclusive and return a non-zero exit code (`1`) with an error message when combined.
