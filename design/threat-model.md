# Threat model

`laravel-rust-sql-formatter` tokenizes, formats, compresses, and syntax-highlights SQL statements in plain text, HTML, and ANSI terminal output. Applications often pass user-influenced SQL fragments, ORM-generated queries containing untrusted string literals, or large diagnostic queries into the formatter and render HTML output in debug views or admin panels.

## Trust boundaries

| Trusted | Untrusted |
| --- | --- |
| Application configuration (`SqlFormatterConfig`, `SQL_FORMATTER_*` environment variables) | SQL input strings and raw SQL byte slices passed to `Tokenizer`, `SqlFormatter`, `SqlFormatterService`, and `sql:format` |
| Developer-supplied `HtmlHighlighter` attribute maps and `CliHighlighter` ANSI escape sequences | String literals, comments, identifiers, variable names, and arbitrary bytes embedded inside SQL queries |

Adversaries:

- An attacker who controls data interpolated into logged SQL strings or submits crafted SQL to a developer tool or admin query inspector, attempting HTML injection (XSS) through `HtmlHighlighter` or terminal escape injection through `CliHighlighter`.
- An attacker who sends very large, deeply nested, or syntactically degenerate SQL inputs (such as hundreds of thousands of spaces, quotes, backslashes, stars, or parentheses) to trigger quadratic CPU or memory exhaustion or parser panics.
- A misconfigured or noisy query logger passing multi-megabyte bulk insert statements into application logs.

## Assets

- **HTML output safety:** Untrusted SQL tokens rendered by `HtmlHighlighter` must never break out of text content into executable HTML tags or attributes.
- **Availability and linear cost:** Tokenizing, formatting, highlighting, and compressing arbitrary input must run in time and memory proportional to the input, without regex backtracking or stack overflow.
- **Crash safety:** No untrusted UTF-8 or raw byte input may panic, index out of bounds, or slice mid-UTF-8-codepoint.
- **Log sink hygiene:** Logged query formatting must bound input length safely on UTF-8 character boundaries.

## Threats and mitigations

| Threat | Mitigation | Where |
| --- | --- | --- |
| HTML/XSS injection via SQL literals, identifiers, comments, or errors | `HtmlHighlighter` escapes every token value and error value using the full 252-entry W3C HTML 4.01 named entity table matching PHP's `htmlentities(..., ENT_COMPAT \| ENT_IGNORE, 'UTF-8')`, converting `<`, `>`, `&`, `"`, and HTML4 named entities while dropping invalid UTF-8 byte sequences. | `crates/laravel-rust-sql-formatter-core/src/html_entities.rs`, `crates/laravel-rust-sql-formatter-core/src/highlighter.rs` |
| Trusted markup misuse in `HtmlHighlighter` custom attributes | `HtmlHighlighter::with_attribute` and `with_attributes` emit developer-configured HTML attribute strings verbatim (matching upstream PHP). API docs and `docs/security.md` explicitly mark attribute maps as trusted configuration that must never contain user input. | `crates/laravel-rust-sql-formatter-core/src/highlighter.rs`, `docs/security.md` |
| ReDoS or quadratic CPU exhaustion on large or crafted SQL | `Tokenizer` uses a hand-written single-pass byte scanner (`tokenize_spans`) with binary search over sorted keyword tables and zero regex engines. Lookahead for function parentheses scans whitespace at most once before the next loop step consumes that same whitespace run, guaranteeing O(n) total work. | `crates/laravel-rust-sql-formatter-core/src/tokenizer.rs`, `crates/laravel-rust-sql-formatter-core/tests/security.rs` |
| Quadratic output growth from deeply nested parentheses, `CASE` or `BEGIN` blocks in `format` | PHP writes the full nesting depth in front of every line, so `n` nested parentheses produce about `n²/2` bytes of indentation. This port caps the indentation at 128 levels (`MAX_INDENT_DEPTH`), so the output stays proportional to the input. A documented difference (`formatter.format_deep_nesting`). | `crates/laravel-rust-sql-formatter-core/src/formatter.rs` |
| A stray token after a newline (such as `)` in `a;)`) | PHP 8 throws `ValueError` there, because it repeats the indentation tab a negative number of times. This port keeps the text formatted so far and marks the stray token as an error. A documented difference (`formatter.format_stray_token_after_statement`). | `crates/laravel-rust-sql-formatter-core/src/formatter.rs` |
| UTF-8 boundary panics or out-of-bounds slicing on arbitrary input | Token spans always land on ASCII boundaries or end-of-input; indentation rollback inspects raw bytes before truncating at confirmed ASCII newline/tab offsets; `#![forbid(unsafe_code)]`, `clippy::unwrap_used = "deny"`, and `clippy::expect_used = "deny"` are enforced across all library crates; a libFuzzer target exercises arbitrary byte and UTF-8 inputs. | `crates/laravel-rust-sql-formatter-core/src/formatter.rs`, `fuzz/fuzz_targets/format_sql.rs` |
| Log flooding from giant queries | `SqlFormatterService::format_logged_query` caps formatted input at `SQL_FORMATTER_MAX_LOGGED_SQL_BYTES` (default 64 KiB), truncating on a UTF-8 character boundary and appending `/* truncated */`. | `crates/laravel-rust-sql-formatter/src/service.rs`, `crates/laravel-rust-sql-formatter/src/config.rs` |
| ANSI escape injection in terminal logs | `CliHighlighter` wraps tokens in ANSI SGR color sequences without stripping raw control bytes from SQL text (matching upstream PHP). `docs/security.md` recommends `NullHighlighter` (`plain`) for persisted logs and untrusted terminals. | `crates/laravel-rust-sql-formatter-core/src/highlighter.rs`, `docs/security.md` |

## Assumptions

- `HtmlHighlighter` output is embedded as HTML block content (default `<pre>...</pre>`) or inline HTML (`use_pre = false`), not inside an unquoted or single-quoted HTML attribute, because `ENT_COMPAT` intentionally leaves single quotes (`'`) unescaped to preserve byte-identical parity with `doctrine/sql-formatter`.
- Callers rendering `HtmlHighlighter` output in browsers pair it with standard application security headers (such as Content-Security-Policy) and never forward untrusted input into `HtmlHighlighter::with_attribute`.
- `laravel-rust-sql-formatter` is a formatting and display utility, not a SQL parser, sanitizer, or SQL-injection defence; always use parameterized database queries.

## Pre-release verification

Before releasing, run all PHP conformance fixtures, the linear-time and XSS security tests, and the `format_sql` fuzz target over its committed corpus, and record the release review on the release pull request.
