# Troubleshooting

Diagnose configuration errors, unexpected formatting output, query-log truncation, and HTML/ANSI escaping issues.

## `ConfigError`: invalid highlighter mode

- **Symptom:** `SqlFormatterConfig::validate()`, `SqlFormatterService::new()`, or `sql:format --highlighter ...` returns `Err(ConfigError("Invalid highlighter mode '...': expected one of plain, null, html, cli."))`.
- **Cause:** `SQL_FORMATTER_HIGHLIGHTER` or `--highlighter` was set to an unsupported value (such as `"ansi"`, `"text"`, or `"none"`).
- **Fix:** Set `SQL_FORMATTER_HIGHLIGHTER` to `plain` (or `null`), `html`, or `cli`.

## Application startup panic on `SQL_FORMATTER_MAX_LOGGED_SQL_BYTES`

- **Symptom:** `Application::configure()...create()` panics with `SQL_FORMATTER_MAX_LOGGED_SQL_BYTES is set to ..., which is invalid: invalid digit found in string`.
- **Cause:** The environment variable contains non-numeric text or a negative number.
- **Fix:** Set `SQL_FORMATTER_MAX_LOGGED_SQL_BYTES` to a non-negative integer (for example `65536`), or `0` to disable truncation.

## `WARNING: unclosed parentheses or section` appears in formatted output

- **Symptom:** Formatted SQL ends with `WARNING: unclosed parentheses or section` (or a red-highlighted `)` appears in HTML output).
- **Cause:** The input SQL contains unbalanced `(`, `)`, `CASE`, `BEGIN`, or `LOOP` tokens without matching closing tokens. `SqlFormatter::format` never returns an error on invalid SQL; instead it reproduces `doctrine/sql-formatter`'s diagnostic marker. Where PHP 8 throws `ValueError` for a stray token right after a newline (as for `a;)` or `SELECT a; END`), this package returns the text and marks the token.
- **Fix:** Inspect the input SQL for missing closing parentheses or `END` keywords, or check whether the query was truncated before formatting (for example by `SQL_FORMATTER_MAX_LOGGED_SQL_BYTES`).

## Indentation stops getting deeper on deeply nested SQL

- **Symptom:** With more than 128 nested parentheses, `CASE` or `BEGIN` blocks, every deeper line has the same indentation.
- **Cause:** `SqlFormatter::format` caps the indentation at 128 levels (`MAX_INDENT_DEPTH`) so that the output stays proportional to the input. PHP indents by the full depth, which makes its output grow with the square of the depth.
- **Fix:** None is needed for well-formed queries nested less than 129 levels; they are formatted exactly like PHP. For deeper input the tokens are all still there, one level of indentation beyond the cap is left out.

## Logged query ends with `/* truncated */`

- **Symptom:** `SqlFormatterService::format_logged_query` stops partway through a long SQL statement and appends `/* truncated */`.
- **Cause:** The SQL byte length exceeded `SQL_FORMATTER_MAX_LOGGED_SQL_BYTES` (default `65536` bytes).
- **Fix:** Raise `SQL_FORMATTER_MAX_LOGGED_SQL_BYTES` for larger queries, or set it to `0` if you want unbounded formatting.

## Literal `\t` characters in strings changed to spaces

- **Symptom:** Calling `SqlFormatter::format` turns a tab character inside a SQL string literal (`'a\tb'`) into spaces (`'a  b'`).
- **Cause:** `doctrine/sql-formatter` uses `\t` as its internal indentation marker and replaces every `\t` with `indent_string` before returning. This port preserves that behaviour for parity.
- **Fix:** Pass `"\t"` to `format_with_indent` if you want tabs preserved, or use `highlight` / `compress` when you do not need re-indentation.

## A string at the very end of the SQL keeps its trailing newline

- **Symptom:** For SQL that ends with a closing quote and one newline, such as `SELECT 'a'\n`, `Tokenizer` returns the quote token `'a'\n` and `highlight()` puts the newline inside the `<span>`.
- **Cause:** The upstream tokenizer patterns end a quoted token with `$`, which also matches before a final newline. Backtick and bracket quotes and quoted variable names behave the same way. This package reproduces PHP.
- **Fix:** Strip the trailing newline from the SQL before formatting when it is not wanted. A space or a second newline before the end already prevents it.

## Non-UTF-8 bytes in SQL literals

- **Symptom:** You have raw database bytes (`&[u8]`) containing invalid UTF-8 sequences that cannot be converted into a Rust `&str`.
- **Cause:** Rust `&str` requires valid UTF-8, whereas PHP strings are raw byte sequences.
- **Fix:** Call `SqlFormatter::html().highlight_bytes(raw_bytes)` (or `escape_html_entities_bytes`) to highlight raw bytes while silently dropping invalid UTF-8 sequences identically to PHP `ENT_IGNORE`.

## `--compress` and `--highlight-only` fail together

- **Symptom:** `sql:format --compress --highlight-only` exits with status `1` and prints `The "--compress" and "--highlight-only" flags cannot be combined.`
- **Cause:** Compression strips comments and collapses whitespace, whereas `--highlight-only` preserves original whitespace.
- **Fix:** Pass only one of `--compress` or `--highlight-only`.
