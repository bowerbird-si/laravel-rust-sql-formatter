# Security

Review the trust boundaries, HTML escaping guarantees, linear-time tokenization, logged-query caps, and fuzz targets of `laravel-rust-sql-formatter`.

For reporting vulnerabilities, see the [Security policy](../SECURITY.md). For the full threat analysis, see the [Threat model](../design/threat-model.md).

## Trust boundaries

- **Untrusted input:** SQL strings and raw SQL byte slices passed to `Tokenizer`, `SqlFormatter`, `SqlFormatterService`, and `sql:format`.
- **Trusted configuration:** `SqlFormatterConfig` values, `HtmlHighlighter` attribute maps (`with_attribute` / `with_attributes`), and `CliHighlighter` ANSI escape sequence maps (`with_escape_sequence` / `with_escape_sequences`).

`laravel-rust-sql-formatter` is a formatting and display library, not a SQL parser or SQL-injection filter. Always bind user inputs with parameterized queries.

## HTML escaping guarantees and caller obligations

`HtmlHighlighter` escapes every token value and error message using the full 252-entry W3C HTML 4.01 named entity table matching PHP's `htmlentities($value, ENT_COMPAT | ENT_IGNORE, 'UTF-8')`:

- `<`, `>`, `&`, and `"` are converted to `&lt;`, `&gt;`, `&amp;`, and `&quot;`.
- All 248 non-ASCII HTML 4.01 named entities (such as `é` -> `&eacute;` and `©` -> `&copy;`) are encoded identically to PHP.
- Invalid UTF-8 byte sequences passed to `highlight_bytes` are silently dropped (`ENT_IGNORE`).

Unlike PHP, `HtmlHighlighter::highlight_error` and `highlight_error_message` escape their value, so an error message that quotes SQL cannot inject HTML (see "Differences from PHP" in the README).

What your application must still do:

1. **Never pass untrusted input into `HtmlHighlighter::with_attribute` or `with_attributes`.** Those strings are emitted verbatim inside `<span ...>` and `<pre ...>` opening tags (for example `class="sql-kw"`).
2. **Embed output as HTML element content, not inside HTML attributes.** Because `ENT_COMPAT` intentionally leaves single quotes (`'`) unescaped for upstream parity, placing highlighted output inside a single-quoted attribute (`title='...'`) is unsafe.
3. **Avoid inline styles under strict CSP:** Override the default `style="..."` attributes with CSS classes (see [Cookbook](cookbook.md#recipe-2-render-sql-in-a-csp-friendly-html-debug-panel)) when enforcing a strict `style-src` Content-Security-Policy.

## Terminal and log safety

- `CliHighlighter` wraps tokens in ANSI SGR color sequences without stripping raw control characters from SQL literals (matching upstream PHP). Use `NullHighlighter` (`SQL_FORMATTER_HIGHLIGHTER=plain`) for log files and untrusted terminals.
- `SqlFormatterService::format_logged_query` defaults to a 64 KiB cap (`SQL_FORMATTER_MAX_LOGGED_SQL_BYTES=65536`), truncating oversized statements on a UTF-8 character boundary before formatting so bulk statements do not flood log sinks.

## Linear-time tokenization and memory safety

- Both library crates enforce `#![forbid(unsafe_code)]`, `#![deny(missing_docs)]`, `clippy::unwrap_used = "deny"`, and `clippy::expect_used = "deny"`.
- `Tokenizer` is a hand-written byte scanner with zero regex dependencies and binary search over sorted keyword tables, running in guaranteed O(n) time even on pathological inputs (such as 100,000 spaces after a function name, deeply nested parentheses, or unclosed quotes and comments).
- `SqlFormatter::format` indents each line by its nesting depth, capped at 128 levels (`MAX_INDENT_DEPTH`), so its output stays proportional to the input. PHP has no cap: deeply nested parentheses, `CASE` or `BEGIN` blocks make its output grow with the square of the depth (see "Differences from PHP" in the README).
- A stray token right after a statement, such as `)` in `a;)`, makes PHP 8 throw `ValueError` from `format()`. Here `format()` returns the text formatted so far and marks the stray token as an error. No input makes it panic.
- A libFuzzer target (`fuzz/fuzz_targets/format_sql.rs`) with a committed seed corpus (`fuzz/corpus/format_sql/`) exercises tokenization, formatting, compression, and binary HTML highlighting over arbitrary byte inputs.
