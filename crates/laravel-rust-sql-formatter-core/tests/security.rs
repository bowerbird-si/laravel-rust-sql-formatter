//! Security, linear-time performance, and HTML escaping regression tests.

use std::time::Instant;

use laravel_rust_sql_formatter_core::{
    Highlighter, HtmlHighlighter, SqlFormatter, TokenType, Tokenizer, escape_html_entities,
    escape_html_entities_bytes,
};

#[test]
fn linear_time_large_concat_matches_upstream() {
    let count = 20_000usize;
    let parts: Vec<String> = (0..count).map(|i| format!("cast('foo{i}' as blob)")).collect();
    let in_concat = format!("concat({})", parts.join(", "));
    let out_concat = format!("concat(\n      {}\n    )", parts.join(",\n      "));
    let sql = format!("select iif({in_concat} = {in_concat}, 10, 20) x");
    let expected = format!("select\n  iif(\n    {out_concat} = {out_concat},\n    10,\n    20\n  ) x");

    let start = Instant::now();
    let actual = SqlFormatter::plain().format(&sql);
    let elapsed = start.elapsed();

    assert_eq!(actual, expected);
    assert!(
        elapsed.as_secs() < 5,
        "formatting 20k concat took too long: {elapsed:?}"
    );
}

#[test]
fn linear_time_pathological_inputs_do_not_panic_or_stall() {
    let tokenizer = Tokenizer::new();
    let formatter = SqlFormatter::plain();

    // 100k spaces after a function keyword without '('
    let spaces_after_fn = format!("SELECT count{}x FROM orders", " ".repeat(100_000));
    let start = Instant::now();
    let cursor = tokenizer.tokenize(&spaces_after_fn);
    assert!(cursor.tokens().len() < 20);
    assert!(start.elapsed().as_secs() < 2);

    // Many unmatched closing parens and END keywords, with multibyte UTF-8 right before them
    let unmatched = format!("SELECT '日本語'{} {}", ")".repeat(2_000), "END ".repeat(2_000));
    let out = formatter.format(&unmatched);
    assert!(!out.is_empty());

    // Deeply nested opening parens (unclosed)
    let deep_parens = format!("SELECT {}1", "(".repeat(2_000));
    let out = formatter.format(&deep_parens);
    assert!(out.contains("WARNING: unclosed parentheses or section"));

    // Unclosed quotes and block comments with many backslashes and stars
    let tricky_quote = format!("SELECT '{}{}", "\\".repeat(50_000), "a".repeat(50_000));
    let cursor = tokenizer.tokenize(&tricky_quote);
    assert_eq!(
        cursor.tokens().last().map(|t| t.token_type()),
        Some(TokenType::Quote)
    );

    let tricky_comment = format!("/*{}", "*".repeat(100_000));
    let cursor = tokenizer.tokenize(&tricky_comment);
    assert_eq!(cursor.tokens().len(), 1);
    assert_eq!(cursor.tokens()[0].token_type(), TokenType::BlockComment);
}

#[test]
fn html_highlighter_escapes_xss_and_invalid_utf8() {
    let hl = HtmlHighlighter::new();

    // Escapes <, >, &, " while preserving single quotes (ENT_COMPAT)
    let xss = hl.highlight_token(TokenType::Quote, "'<script>alert(\"x&y\")</script>'");
    assert_eq!(
        xss,
        "<span style=\"color: blue;\">'&lt;script&gt;alert(&quot;x&amp;y&quot;)&lt;/script&gt;'</span>"
    );

    // Direct highlight_error / highlight_error_message also escape HTML special chars
    let err = hl.highlight_error("<img src=x onerror=alert(1)>");
    assert!(!err.contains("<img"));
    assert!(err.contains("&lt;img"));

    // Invalid UTF-8 sequences are dropped silently (ENT_IGNORE)
    let raw = [0xC0, 0xAF, b'<', 0xED, 0xA0, 0x80, b'>', 0xF4, 0x90, 0x80, 0x80];
    assert_eq!(escape_html_entities_bytes(&raw), b"&lt;&gt;");

    // Valid HTML 4.01 named entities vs non-HTML4 Unicode
    assert_eq!(
        escape_html_entities("© € — 'ok' \"q\" 🚀 日本語"),
        "&copy; &euro; &mdash; 'ok' &quot;q&quot; 🚀 日本語"
    );
}
