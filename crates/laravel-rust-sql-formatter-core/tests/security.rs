//! Security, linear-time performance, and HTML escaping regression tests.

use std::time::Instant;

use laravel_rust_sql_formatter_core::{
    Highlighter, HtmlHighlighter, MAX_INDENT_DEPTH, SqlFormatter, TokenType, Tokenizer, escape_html_entities,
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
fn indentation_is_capped_where_php_grows_quadratically() {
    let depth = 300;
    let sql = format!("SELECT {}1{}", "(".repeat(depth), ")".repeat(depth));
    let out = SqlFormatter::plain().format_with_indent(&sql, "\t");

    // Every line of the opening half is indented one level more than the one before, up to the cap;
    // the closing half steps back through the same levels. The innermost `(1)` stays inline.
    let mut expected = String::from("SELECT");
    for level in 1..depth {
        expected.push('\n');
        expected.push_str(&"\t".repeat(level.min(MAX_INDENT_DEPTH)));
        expected.push('(');
    }
    expected.push('\n');
    expected.push_str(&"\t".repeat(MAX_INDENT_DEPTH));
    expected.push_str("(1)");
    for level in (1..depth).rev() {
        expected.push('\n');
        expected.push_str(&"\t".repeat(level.min(MAX_INDENT_DEPTH)));
        expected.push(')');
    }
    assert_eq!(out, expected);
    // PHP's output here has about depth² indentation bytes; this one grows linearly with the input.
    assert!(out.len() <= (2 * depth + 1) * (MAX_INDENT_DEPTH + 3));
}

#[test]
fn stray_token_after_statement_returns_text_where_php_throws() {
    // PHP 8 throws ValueError for each of these: the stray token lowers the indentation below zero
    // right after a newline. The fixtures record that; the port keeps the text formatted so far and
    // marks the stray token as it does for every unmatched token.
    assert_eq!(SqlFormatter::plain().format("a;)"), "a;\n\n)");
    assert_eq!(
        SqlFormatter::plain().format("SELECT a; ELSE b"),
        "SELECT\n  a;\n\nELSE\nb WARNING: unclosed parentheses or section"
    );
    assert_eq!(
        SqlFormatter::new(HtmlHighlighter::new().with_use_pre(false)).format("SELECT 1; )"),
        "<span style=\"font-weight:bold;\">SELECT</span>\n  <span style=\"color: green;\">1</span><span >;</span>\n\n\n<span style=\"background-color: red;\">)</span>"
    );
    assert_eq!(
        SqlFormatter::cli().format("x; END LOOP"),
        "x\x1b[0m;\x1b[0m\n\n\x1b[37mEND\x1b[0m LOOP\x1b[0m\n"
    );
    // Without the newline before it, the stray token is on the current line and PHP does not throw.
    assert_eq!(SqlFormatter::plain().format("a)"), "a)");
}

#[test]
fn closing_quote_takes_a_final_newline_like_the_upstream_regex() {
    // In the upstream patterns `$` also matches before a final newline, so the closing quote is
    // followed by the newline inside the token. Any other trailing byte leaves the quote closed.
    let tokens = |sql: &str| -> Vec<(TokenType, String)> {
        let mut cursor = Tokenizer::new().tokenize(sql);
        let mut out = Vec::new();
        while let Some(token) = cursor.next(None) {
            out.push((token.token_type(), token.value().to_owned()));
        }
        out
    };

    assert_eq!(
        tokens("SELECT 'a'\n"),
        vec![
            (TokenType::ReservedToplevel, "SELECT".to_owned()),
            (TokenType::Whitespace, " ".to_owned()),
            (TokenType::Quote, "'a'\n".to_owned()),
        ]
    );
    assert_eq!(
        tokens("SELECT `a`\n").pop(),
        Some((TokenType::BacktickQuote, "`a`\n".to_owned()))
    );
    assert_eq!(
        tokens("SELECT @'a'\n").pop(),
        Some((TokenType::Variable, "@'a'\n".to_owned()))
    );
    for (sql, trailing) in [
        ("SELECT 'a' \n", " \n"),
        ("SELECT 'a'\n\n", "\n\n"),
        ("SELECT 'a'\r\n", "\r\n"),
    ] {
        let mut found = tokens(sql);
        assert_eq!(
            (found.pop(), found.pop()),
            (
                Some((TokenType::Whitespace, trailing.to_owned())),
                Some((TokenType::Quote, "'a'".to_owned()))
            ),
            "{sql:?}"
        );
    }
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
