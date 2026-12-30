//! Compiled tests verifying every Rust code snippet in `docs/*.md` and `docs/home.toml`.

use laravel::Application;
use laravel::config::Env;
use laravel_rust_sql_formatter::{
    CliHighlighter, CommandError, HighlightKey, Highlighter, HighlighterMode, HtmlHighlighter,
    SqlFormatCommand, SqlFormatter, SqlFormatterConfig, SqlFormatterService, SqlFormatterServiceProvider,
    TokenType, Tokenizer,
};

#[tokio::test]
async fn docs_getting_started_and_home_examples() {
    let sql = "SELECT /* recent */ id, total FROM orders WHERE paid = 1 ORDER BY id DESC";
    let formatted = SqlFormatter::plain().format(sql);
    let compact = SqlFormatter::plain().compress(sql);
    assert!(formatted.starts_with("SELECT\n"));
    assert!(formatted.contains("/* recent */"));
    assert_eq!(
        compact,
        "SELECT id, total FROM orders WHERE paid = 1 ORDER BY id DESC"
    );

    let highlighter = HtmlHighlighter::new()
        .with_use_pre(false)
        .with_attribute(HighlightKey::Reserved, r#"class="sql-kw""#)
        .with_attribute(HighlightKey::Quote, r#"class="sql-str""#);
    let html = SqlFormatter::new(highlighter).format("SELECT 'hi' FROM dual");
    assert!(html.contains(r#"class="sql-kw""#));
    assert!(html.contains(r#"class="sql-str""#));

    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(SqlFormatterServiceProvider::new());
        })
        .create();
    let service = app.resolve::<SqlFormatterService>().await;
    let logged = service.format_logged_query("SELECT id FROM orders WHERE active = 1", Some(2.4));
    assert!(logged.starts_with("-- 2.40 ms\nSELECT\n"));
}

#[test]
fn docs_formatting_and_highlighting_examples() {
    let four_spaces = SqlFormatter::plain().format_with_indent(
        "SELECT id, total FROM orders WHERE status = 'paid' AND total >= 100",
        "    ",
    );
    assert!(four_spaces.contains("SELECT\n    id,\n    total"));

    let inline_html = SqlFormatter::new(HtmlHighlighter::new().with_use_pre(false)).highlight("SELECT 1");
    assert!(inline_html.starts_with("<span "));

    let html = HtmlHighlighter::new()
        .with_use_pre(false)
        .with_attribute(HighlightKey::Reserved, r#"class="sql-kw""#)
        .with_attribute(HighlightKey::Number, r#"class="sql-num""#);
    let cli = CliHighlighter::new()
        .with_escape_sequence(HighlightKey::Reserved, "\x1b[1;33m")
        .with_escape_sequence(HighlightKey::Number, "\x1b[36m");
    let sql = "SELECT id FROM orders WHERE total > 10";
    assert!(SqlFormatter::new(html).format(sql).contains(r#"class="sql-num""#));
    assert!(
        SqlFormatter::new(cli)
            .format(sql)
            .contains("\x1b[1;33mSELECT\x1b[0m")
    );

    let raw_sql = b"SELECT \"\xed\x18\x0e\x98\xa4\x7a\x45\" AS BINARY";
    let bin_html = SqlFormatter::html().highlight_bytes(raw_sql);
    assert!(bin_html.starts_with(b"<pre "));

    let compressed = SqlFormatter::plain().compress(
        "-- audit query\nSELECT /* fields */ id, payload #> '{a}'\nFROM events\nLEFT\n  OUTER JOIN accounts ON events.account_id = accounts.id;",
    );
    assert_eq!(
        compressed,
        "SELECT id, payload #> '{a}' FROM events LEFT OUTER JOIN accounts ON events.account_id = accounts.id;"
    );

    let mut cursor = Tokenizer::new().tokenize("SELECT id FROM orders");
    let mut tokens = Vec::new();
    while let Some(token) = cursor.next(Some(TokenType::Whitespace)) {
        tokens.push((token.token_type(), token.value().to_owned()));
    }
    assert_eq!(tokens.len(), 4);
    assert_eq!(tokens[0].0, TokenType::ReservedToplevel);
}

#[tokio::test]
async fn docs_cookbook_and_config_examples() -> Result<(), CommandError> {
    // Recipe 1: slow query with byte cap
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
    let logged = service.format_logged_query("SELECT id FROM orders", Some(18.25));
    assert!(logged.starts_with("-- 18.25 ms\nSELECT\n"));

    // Recipe 2: CSP-friendly HTML debug panel
    let debug_hl = HtmlHighlighter::new().with_attributes([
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
    let panel = SqlFormatter::new(debug_hl).format("SELECT 'ok' FROM orders");
    assert!(panel.starts_with(r#"<pre class="sql-pre">"#));

    // Recipe 3: sql:format stdin
    let default_service = SqlFormatterService::new(SqlFormatterConfig::default())?;
    let command = SqlFormatCommand {
        sql: Some("-".to_owned()),
        highlighter: Some("plain".to_owned()),
        indent: Some("    ".to_owned()),
        compress: false,
        highlight_only: false,
        no_pre: false,
    };
    let piped_out = command.run_with_stdin(&default_service, Some("SELECT id FROM orders"))?;
    assert_eq!(piped_out, "SELECT\n    id\nFROM\n    orders");

    // Recipe 4: custom redacting highlighter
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
    let redacted =
        SqlFormatter::new(RedactingHighlighter).format("SELECT * FROM accounts WHERE token = 's3cr3t'");
    assert!(redacted.contains("'[REDACTED]'"));
    assert!(!redacted.contains("s3cr3t"));

    // Config reference validation
    let mut cfg = SqlFormatterConfig::default();
    cfg.highlighter = "cli".to_owned();
    cfg.validate()?;
    assert_eq!(cfg.highlighter_mode()?, HighlighterMode::Cli);

    Ok(())
}
