# Migrating from PHP

Map PHP `doctrine/sql-formatter` 1.5.4 classes and methods to `laravel-rust-sql-formatter`, review every deliberate difference, and avoid common migration traps.

## Before and after

In PHP:

```php
<?php
use Doctrine\SqlFormatter\HtmlHighlighter;
use Doctrine\SqlFormatter\NullHighlighter;
use Doctrine\SqlFormatter\SqlFormatter;

$plain = (new SqlFormatter(new NullHighlighter()))->format($sql, '    ');
$html = (new SqlFormatter(new HtmlHighlighter([
    HtmlHighlighter::HIGHLIGHT_RESERVED => 'class="sql-kw"',
], false)))->highlight($sql);
$compact = (new SqlFormatter())->compress($sql);
```

In Rust:

```rust
use laravel_rust_sql_formatter::{HighlightKey, HtmlHighlighter, SqlFormatter};

fn migrate_examples(sql: &str) -> (String, String, String) {
    let plain = SqlFormatter::plain().format_with_indent(sql, "    ");
    let html_highlighter = HtmlHighlighter::new()
        .with_use_pre(false)
        .with_attribute(HighlightKey::Reserved, r#"class="sql-kw""#);
    let html = SqlFormatter::new(html_highlighter).highlight(sql);
    let compact = SqlFormatter::plain().compress(sql);
    (plain, html, compact)
}
```

## API mapping

| PHP (`Doctrine\SqlFormatter`) | Rust (`laravel_rust_sql_formatter`) |
| --- | --- |
| `new SqlFormatter(new NullHighlighter())` | `SqlFormatter::plain()` or `SqlFormatter::new(NullHighlighter::new())` |
| `new SqlFormatter(new HtmlHighlighter($attrs, $usePre))` | `SqlFormatter::new(HtmlHighlighter::new().with_attributes(...).with_use_pre(use_pre))` |
| `new SqlFormatter(new CliHighlighter($seqs))` | `SqlFormatter::new(CliHighlighter::new().with_escape_sequences(...))` |
| `$formatter->format($sql)` | `formatter.format(sql)` |
| `$formatter->format($sql, $indent)` | `formatter.format_with_indent(sql, indent)` |
| `$formatter->highlight($sql)` | `formatter.highlight(sql)` (or `highlight_bytes(raw_bytes)` for raw binary SQL) |
| `$formatter->compress($sql)` | `formatter.compress(sql)` |
| `(new Tokenizer())->tokenize($sql)` | `Tokenizer::new().tokenize(sql)` |
| `$cursor->next(Token::TOKEN_TYPE_WHITESPACE)` | `cursor.next(Some(TokenType::Whitespace))` |
| `$cursor->previous($except)` | `cursor.previous(except)` |
| `$cursor->subCursor()` | `cursor.sub_cursor()` |
| `$token->type()`, `$token->value()` | `token.token_type()`, `token.value()` |
| `$token->isOfType(...)`, `$token->hasExtraWhitespace()`, `$token->withValue($v)` | `token.is_of_type(&[...])`, `token.has_extra_whitespace()`, `token.with_value(v)` |
| `Highlighter` interface | `Highlighter` trait |
| `vendor/bin/sql-formatter` | `sql:format` console command (`SqlFormatCommand`) or library API |

## Deliberate differences from PHP

Both diverged rows in [`parity.toml`](../parity.toml) are listed here:

1. **No `PHP_SAPI` auto-detection (`formatter.default_highlighter`):** In PHP, `new SqlFormatter()` chooses `CliHighlighter` when `PHP_SAPI === 'cli'` and `HtmlHighlighter` otherwise. Rust has no `PHP_SAPI` runtime switch. Choose a highlighter explicitly with `SqlFormatter::plain()`, `SqlFormatter::html()`, `SqlFormatter::cli()`, or `SqlFormatter::new(...)`, or configure `SQL_FORMATTER_HIGHLIGHTER` in the Laravel adapter.
2. **No standalone PHP script (`cli.binary`):** The PHP package installs a Composer `bin/sql-formatter` script that checks `php_sapi_name()` and reads `argv[1]` or stdin. This Rust package is a library crate plus a Laravel adapter; use the `sql:format` Artisan command (`SqlFormatCommand`) or call `SqlFormatter` directly.

## Migration traps

- **Tabs inside string literals during `format`:** Just like PHP `doctrine/sql-formatter`, `format` uses `\t` internally for indentation and replaces every `\t` in the assembled output with `indent_string` at the end. A literal tab inside `'a\tb'` becomes `'a  b'` under the default two-space indent. Use `highlight` or `compress` when literal tabs must remain untouched.
- **Hex (`0x...`) and binary (`0b...`) literals:** In upstream `doctrine/sql-formatter` 1.5.4, the tokenizer uppercases the input before matching lowercase `0x`/`0b` patterns, so `0x1A` and `0b101` tokenize as `TokenType::Word`, not `TokenType::Number`. This port reproduces that exact token classification for byte-identical parity.
- **Single quotes in HTML output:** `HtmlHighlighter` matches PHP `htmlentities(..., ENT_COMPAT | ENT_IGNORE, 'UTF-8')`. Double quotes become `&quot;`, while single quotes (`'`) remain literal `'`. Embed highlighted output inside element content (`<pre>` or `<span>`), not inside single-quoted HTML attributes.
- **Direct calls to `HtmlHighlighter::highlight_error`:** This port escapes HTML entities in `highlight_error` and `highlight_error_message` using the same HTML 4.01 entity table. For all errors emitted by `SqlFormatter::format` (`)` and `WARNING: unclosed parentheses or section`), output is byte-identical to PHP.
