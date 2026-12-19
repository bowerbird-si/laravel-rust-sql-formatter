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

The five diverged rows in [`parity.toml`](../parity.toml) are listed here:

1. **No `PHP_SAPI` auto-detection (`formatter.default_highlighter`):** In PHP, `new SqlFormatter()` chooses `CliHighlighter` when `PHP_SAPI === 'cli'` and `HtmlHighlighter` otherwise. Rust has no `PHP_SAPI` runtime switch. Choose a highlighter explicitly with `SqlFormatter::plain()`, `SqlFormatter::html()`, `SqlFormatter::cli()`, or `SqlFormatter::new(...)`, or configure `SQL_FORMATTER_HIGHLIGHTER` in the Laravel adapter.
2. **No standalone PHP script (`cli.binary`):** The PHP package installs a Composer `bin/sql-formatter` script that checks `php_sapi_name()` and reads `argv[1]` or stdin. This Rust package is a library crate plus a Laravel adapter; use the `sql:format` Artisan command (`SqlFormatCommand`) or call `SqlFormatter` directly.
3. **A stray token after a statement returns text (`formatter.format_stray_token_after_statement`):** On PHP 8, `format()` throws `ValueError` when a stray token lowers the indentation below zero right after a newline, because it then repeats the indentation tab a negative number of times. `a;)`, `SELECT a; END`, `SELECT a; ELSE b` and `x; END LOOP` all throw. This port returns the text formatted so far and marks the stray token as an error, as it does for every unmatched `)`. Code that calls `format()` inside a `try`/`catch` for that `ValueError` can drop the handler. Upstream tracks the exception as [doctrine/sql-formatter#141](https://github.com/doctrine/sql-formatter/issues/141).
4. **Indentation stops at 128 levels (`formatter.format_deep_nesting`):** PHP writes the full nesting depth in front of every line, so deeply nested parentheses, `CASE` or `BEGIN` blocks make its output grow with the square of the depth. This port indents lines with at most 128 indent strings (`MAX_INDENT_DEPTH`), so the output stays proportional to the input. Queries nested less than 129 levels are formatted exactly like PHP.

5. **Escaped error values (`highlighter.html_error_value`):** PHP's `HtmlHighlighter::highlightError()` and `highlightErrorMessage()` put their value into the `<span>` unescaped, so a direct call with untrusted text can inject HTML. This port escapes the value with the same HTML 4.01 entities as every other token. `format()` only passes `)` and a constant warning to them, so its output does not change.

`conformance/fixtures/differences.json` holds this port's output for the cases where it differs from PHP on purpose.

## Migration traps

- **Tabs inside string literals during `format`:** Just like PHP `doctrine/sql-formatter`, `format` uses `\t` internally for indentation and replaces every `\t` in the assembled output with `indent_string` at the end. A literal tab inside `'a\tb'` becomes `'a  b'` under the default two-space indent. Use `highlight` or `compress` when literal tabs must remain untouched.
- **Hex (`0x...`) and binary (`0b...`) literals:** In upstream `doctrine/sql-formatter` 1.5.4, the tokenizer uppercases the input before matching lowercase `0x`/`0b` patterns, so `0x1A` and `0b101` tokenize as `TokenType::Word`, not `TokenType::Number`. This port reproduces that exact token classification for byte-identical parity.
- **Single quotes in HTML output:** `HtmlHighlighter` matches PHP `htmlentities(..., ENT_COMPAT | ENT_IGNORE, 'UTF-8')`. Double quotes become `&quot;`, while single quotes (`'`) remain literal `'`. Embed highlighted output inside element content (`<pre>` or `<span>`), not inside single-quoted HTML attributes.
- **A closing quote at the very end of the SQL:** The upstream patterns end a quoted token with `$`, which also matches before a final newline. So in `SELECT 'a'\n` the quote token is `'a'\n`, newline included, and `highlight()` puts the newline inside the `<span>`. The same goes for backtick and bracket quotes and for `@'name'` variables. This port reproduces it.
- **A number before a quote:** The upstream lookahead for numbers lists `"'`` without the brackets of a character class, so a lone quote does not end a number: `12'x'` gives the word `12`. The fractional part is optional in the upstream pattern, so `1.5e3` gives the number `1`, a `.`, and the word `5e3`. This port reproduces both. Upstream tracks scientific notation as [doctrine/sql-formatter#186](https://github.com/doctrine/sql-formatter/issues/186).
- **A two-word keyword without its delimiter:** Upstream matches `UNION ALL` and the other two-word keywords with an atomic group, so `UNION ALLx` and `ORDER BY'x'` give the plain reserved words `UNION` and `ORDER`, which do not start a new line. `UNION SELECT` still gives the top-level `UNION`. This port reproduces it.
