//! Integration tests for the `laravel-rust-sql-formatter` Laravel adapter.

use laravel::Application;
use laravel::config::Env;
use laravel_rust_sql_formatter::{
    CommandError, HighlighterMode, SqlFormatCommand, SqlFormatterConfig, SqlFormatterService,
    SqlFormatterServiceProvider,
};

#[test]
fn config_defaults_and_validation() {
    let config = SqlFormatterConfig::default();
    assert!(config.validate().is_ok());
    assert_eq!(config.highlighter_mode(), Ok(HighlighterMode::Plain));
    assert_eq!(config.indent, "  ");
    assert!(config.html_use_pre);
    assert_eq!(config.max_logged_sql_bytes, 65_536);

    let mut bad = SqlFormatterConfig::default();
    bad.highlighter = "markdown".to_owned();
    assert!(bad.validate().is_err());
}

#[test]
#[should_panic(expected = "SQL_FORMATTER_MAX_LOGGED_SQL_BYTES")]
fn config_rejects_invalid_numeric_env_override() {
    let _app = Application::configure()
        .replace_env(Env::default())
        .with_envs([("SQL_FORMATTER_MAX_LOGGED_SQL_BYTES", "not-a-number")])
        .with_providers(|providers| {
            providers.add(SqlFormatterServiceProvider::new());
        })
        .create();
}

#[test]
fn config_rejects_unknown_highlighter_from_env() {
    let app = Application::configure()
        .replace_env(Env::default())
        .with_envs([("SQL_FORMATTER_HIGHLIGHTER", "markdown")])
        .with_providers(|providers| {
            providers.add(SqlFormatterServiceProvider::new());
        })
        .create();

    assert!(app.config().section::<SqlFormatterConfig>().validate().is_err());
}

#[test]
fn service_formats_highlights_compresses_and_truncates_logged_queries() {
    let mut config = SqlFormatterConfig::default();
    config.indent = "    ".to_owned();
    config.html_use_pre = false;
    config.max_logged_sql_bytes = 24;

    let service = SqlFormatterService::new(config).expect("valid config");
    assert_eq!(
        service.format("SELECT id FROM orders"),
        "SELECT\n    id\nFROM\n    orders"
    );
    assert_eq!(
        service.format_plain("SELECT id FROM orders"),
        "SELECT\n    id\nFROM\n    orders"
    );
    assert!(service.format_html("SELECT 1").starts_with("<span "));
    assert!(service.format_cli("SELECT 1").ends_with('\n'));
    assert_eq!(service.highlight("SELECT  1"), "SELECT  1");
    assert_eq!(
        service.compress("SELECT /* c */ 1 -- end\nFROM dual"),
        "SELECT 1 FROM dual"
    );

    // Truncation respects UTF-8 char boundaries and includes timing header
    let long_sql = "SELECT 'café_long_value_exceeding_cap' FROM orders";
    let logged = service.format_logged_query(long_sql, Some(12.5));
    assert!(logged.starts_with("-- 12.50 ms\n"));
    assert!(logged.contains("/* truncated */"));
}

#[test]
fn console_command_supports_format_compress_highlight_and_stdin() {
    let service = SqlFormatterService::new(SqlFormatterConfig::default()).expect("valid config");

    let format_cmd = SqlFormatCommand {
        sql: Some("SELECT a, b FROM items".to_owned()),
        highlighter: Some("plain".to_owned()),
        indent: Some("    ".to_owned()),
        compress: false,
        highlight_only: false,
        no_pre: false,
    };
    let out = format_cmd
        .run_with_stdin(&service, None)
        .expect("format succeeds");
    assert_eq!(out, "SELECT\n    a,\n    b\nFROM\n    items");

    let compress_cmd = SqlFormatCommand {
        sql: Some("-".to_owned()),
        highlighter: None,
        indent: None,
        compress: true,
        highlight_only: false,
        no_pre: false,
    };
    let compressed = compress_cmd
        .run_with_stdin(&service, Some("SELECT /* note */ 1 FROM dual"))
        .expect("compress succeeds");
    assert_eq!(compressed, "SELECT 1 FROM dual");

    let html_cmd = SqlFormatCommand {
        sql: None,
        highlighter: Some("html".to_owned()),
        indent: None,
        compress: false,
        highlight_only: true,
        no_pre: true,
    };
    let highlighted = html_cmd
        .run_with_stdin(&service, Some("SELECT 1"))
        .expect("highlight succeeds");
    assert!(highlighted.starts_with("<span "));
    assert!(!highlighted.contains("<pre"));

    let conflict_cmd = SqlFormatCommand {
        sql: Some("SELECT 1".to_owned()),
        highlighter: None,
        indent: None,
        compress: true,
        highlight_only: true,
        no_pre: false,
    };
    assert!(matches!(
        conflict_cmd.run_with_stdin(&service, None),
        Err(CommandError::ConflictingFlags)
    ));
    let invalid = SqlFormatCommand {
        compress: false,
        highlighter: Some("bad".into()),
        ..conflict_cmd
    };
    assert!(matches!(
        invalid.run_with_stdin(&service, None),
        Err(CommandError::Config(_))
    ));
    let io = CommandError::from(std::io::Error::other("closed"));
    assert!(matches!(io, CommandError::Stdin(_)));
    assert_eq!(io.to_string(), "Failed to read stdin: closed");
}

#[tokio::test]
async fn service_provider_boots_and_resolves_singleton() {
    let app = Application::configure()
        .replace_env(Env::default())
        .with_envs([
            ("SQL_FORMATTER_HIGHLIGHTER", "html"),
            ("SQL_FORMATTER_INDENT", "    "),
            ("SQL_FORMATTER_HTML_USE_PRE", "false"),
            ("SQL_FORMATTER_MAX_LOGGED_SQL_BYTES", "128"),
        ])
        .with_providers(|providers| {
            providers.add(SqlFormatterServiceProvider::new());
        })
        .create();

    let service = app.resolve::<SqlFormatterService>().await;
    let second = app.resolve::<SqlFormatterService>().await;
    assert!(std::ptr::eq(&*service, &*second));
    assert_eq!(service.mode(), HighlighterMode::Html);
    assert_eq!(service.config().indent, "    ");
    assert!(!service.config().html_use_pre);
    assert_eq!(service.config().max_logged_sql_bytes, 128);
    assert_eq!(service.compress("SELECT  /* hi */  1"), "SELECT 1");
}
