//! Quick start example for `laravel-rust-sql-formatter`.

use laravel_rust_sql_formatter::{
    CliHighlighter, HtmlHighlighter, SqlFormatter, SqlFormatterConfig, SqlFormatterService,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let query = "SELECT count(*), `id`, `status` FROM `orders` \
                 WHERE status = 'paid' AND (total >= 100 OR priority = 1) \
                 GROUP BY status ORDER BY id DESC LIMIT 5, 10";

    // Plain-text formatting (NullHighlighter)
    let plain = SqlFormatter::plain().format(query);
    println!("{plain}");

    // HTML syntax highlighting (escapes HTML 4.01 entities matching upstream)
    let html = SqlFormatter::new(HtmlHighlighter::new()).highlight(query);
    assert!(html.starts_with("<pre "));

    // ANSI terminal formatting
    let cli = SqlFormatter::new(CliHighlighter::new()).format(query);
    assert!(cli.ends_with('\n'));

    // Comment stripping and whitespace compression
    let compact = SqlFormatter::plain().compress("SELECT /* note */ id -- inline\nFROM orders;");
    assert_eq!(compact, "SELECT id FROM orders;");

    // Laravel adapter service for formatting logged queries
    let service = SqlFormatterService::new(SqlFormatterConfig::default())?;
    let logged = service.format_logged_query(query, Some(4.25));
    assert!(logged.starts_with("-- 4.25 ms\nSELECT\n"));

    Ok(())
}
