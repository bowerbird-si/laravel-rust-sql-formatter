# Formatting and highlighting

Learn how `Tokenizer`, `SqlFormatter`, and the built-in highlighters format, syntax-highlight, and compress SQL queries as `doctrine/sql-formatter` 1.5.4 does, apart from the differences listed in [Migrating from PHP](migrating-from-php.md#deliberate-differences-from-php).

## Choosing a highlighter

Unlike PHP `doctrine/sql-formatter`, Rust does not inspect `PHP_SAPI` to pick a highlighter at runtime. Pick the highlighter you want when constructing `SqlFormatter`:

- `SqlFormatter::plain()` (or `SqlFormatter::new(NullHighlighter::new())`): plain text with indentation and line breaks, no markup or ANSI codes. Use this for structured logs and SQL files.
- `SqlFormatter::html()` (or `SqlFormatter::new(HtmlHighlighter::new())`): HTML `<span>` tags wrapped in `<pre>...</pre>`, escaping HTML 4.01 named entities.
- `SqlFormatter::cli()` (or `SqlFormatter::new(CliHighlighter::new())`): ANSI terminal escape codes ending with a trailing newline.
- `SqlFormatter::new(custom)`: any type implementing the `Highlighter` trait (including `Box<dyn Highlighter + Send + Sync>`).

## Pretty-printing with `format`

`SqlFormatter::format` indents clauses with two spaces by default. Use `format_with_indent` for four spaces, tabs, or any other indentation string:

```rust
use laravel_rust_sql_formatter::SqlFormatter;

fn format_four_spaces() -> String {
    SqlFormatter::plain().format_with_indent(
        "SELECT id, total FROM orders WHERE status = 'paid' AND total >= 100",
        "    ",
    )
}
```

Formatting handles:

- Top-level clauses (`SELECT`, `FROM`, `WHERE`, `GROUP BY`, `ORDER BY`, `UNION ALL`, `WITH`, `WINDOW`, `LIMIT`, `OFFSET`, `FETCH`, `ALTER TABLE`, `DELETE FROM`, and more).
- Inline parentheses for short expressions such as `COUNT(*)`, `DECIMAL(20, 6)`, and `IN (1, 2, 3)`, automatically switching to indented blocks when parentheses contain nested parentheses, clauses, comments, more than 30 characters, or more than 250 non-whitespace tokens.
- `CASE` / `WHEN` / `THEN` / `ELSE` / `END`, `BEGIN` / `END`, and `LOOP` / `END LOOP` blocks.
- Multi-statement batches separated by `;`, resetting special clause indentation between statements.
- Unmatched closing `)` tokens (highlighted via `highlight_error`) and unclosed `(` or block sections (annotated with `WARNING: unclosed parentheses or section`).

Indentation is capped at 128 levels (`MAX_INDENT_DEPTH`), so the output stays proportional to the input even for deeply nested SQL. PHP indents by the full depth; see [Migrating from PHP](migrating-from-php.md#deliberate-differences-from-php).

## Highlighting without reformatting

Call `SqlFormatter::highlight` when the SQL is already indented and you want to preserve every original whitespace character:

```rust
use laravel_rust_sql_formatter::{HtmlHighlighter, SqlFormatter};

fn highlight_inline_html(sql: &str) -> String {
    let highlighter = HtmlHighlighter::new().with_use_pre(false);
    SqlFormatter::new(highlighter).highlight(sql)
}
```

## Customizing `HtmlHighlighter` and `CliHighlighter`

Override individual token styles with `HighlightKey`:

```rust
use laravel_rust_sql_formatter::{CliHighlighter, HighlightKey, HtmlHighlighter, SqlFormatter};

fn custom_styles() -> (String, String) {
    let html = HtmlHighlighter::new()
        .with_use_pre(false)
        .with_attribute(HighlightKey::Reserved, r#"class="sql-kw""#)
        .with_attribute(HighlightKey::Number, r#"class="sql-num""#);

    let cli = CliHighlighter::new()
        .with_escape_sequence(HighlightKey::Reserved, "\x1b[1;33m")
        .with_escape_sequence(HighlightKey::Number, "\x1b[36m");

    let sql = "SELECT id FROM orders WHERE total > 10";
    (
        SqlFormatter::new(html).format(sql),
        SqlFormatter::new(cli).format(sql),
    )
}
```

Never pass untrusted user input into `with_attribute` or `with_escape_sequence`; those strings are rendered directly into opening HTML tags or ANSI prefixes. See [Security](security.md).

## Highlighting raw binary SQL bytes

When SQL literals contain non-UTF-8 binary data (for example raw blobs captured from MySQL), call `SqlFormatter::highlight_bytes`:

```rust
use laravel_rust_sql_formatter::SqlFormatter;

fn highlight_binary() -> Vec<u8> {
    let raw_sql = b"SELECT \"\xed\x18\x0e\x98\xa4\x7a\x45\" AS BINARY";
    SqlFormatter::html().highlight_bytes(raw_sql)
}
```

`HtmlHighlighter::highlight_token_bytes` drops invalid UTF-8 byte sequences identically to PHP's `htmlentities(..., ENT_COMPAT | ENT_IGNORE, 'UTF-8')`.

## Stripping comments and compressing queries

`SqlFormatter::compress` removes `--`, `#` (excluding PostgreSQL `#>` / `#>>` / `<#>` operators), and `/* ... */` comments, collapses whitespace runs to single spaces, and normalizes multi-word reserved keywords (`LEFT\nOUTER   JOIN` becomes `LEFT OUTER JOIN`):

```rust
use laravel_rust_sql_formatter::SqlFormatter;

fn compress_query() -> String {
    SqlFormatter::plain().compress(
        "-- audit query\nSELECT /* fields */ id, payload #> '{a}'\nFROM events\nLEFT\n  OUTER JOIN accounts ON events.account_id = accounts.id;",
    )
}
```

## Tokenizing directly with `Tokenizer` and `Cursor`

`Tokenizer::tokenize`, `format` and `compress` take valid UTF-8 (`&str`). PHP and Go also accept arbitrary bytes. For raw SQL bytes in Rust, use `SqlFormatter::highlight_bytes` to highlight without reformatting.

Use `Tokenizer` and `Cursor` when you need token-level inspection without rendering output:

```rust
use laravel_rust_sql_formatter::{TokenType, Tokenizer};

fn collect_non_whitespace(sql: &str) -> Vec<(TokenType, String)> {
    let mut cursor = Tokenizer::new().tokenize(sql);
    let mut tokens = Vec::new();
    while let Some(token) = cursor.next(Some(TokenType::Whitespace)) {
        tokens.push((token.token_type(), token.value().to_owned()));
    }
    tokens
}
```

`Cursor::sub_cursor()` clones the current cursor position in O(1) time without copying the token list, letting you peek ahead or behind safely.
