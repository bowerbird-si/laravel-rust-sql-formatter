//! Rust port of [`doctrine/sql-formatter`](https://github.com/doctrine/sql-formatter) 1.5.4:
//! SQL tokenizer, pretty-printer, compressor, and HTML/ANSI syntax highlighters, with a Laravel
//! for Rust service provider, configuration section, query-log formatter, and `sql:format`
//! console command. Community package, not affiliated with Laravel.
//!
//! # Quick start
//!
//! ```
//! use laravel_rust_sql_formatter::{HtmlHighlighter, SqlFormatter};
//!
//! let sql = "SELECT id, total FROM orders WHERE status = 'paid' ORDER BY id DESC";
//! let formatted = SqlFormatter::plain().format(sql);
//! assert!(formatted.starts_with("SELECT\n  id,\n  total\nFROM\n  orders"));
//!
//! let html = SqlFormatter::new(HtmlHighlighter::new()).highlight(sql);
//! assert!(html.starts_with("<pre "));
//! ```
//!
//! Register [`SqlFormatterServiceProvider`] on your Laravel for Rust application to bind
//! [`SqlFormatterService`] from [`SqlFormatterConfig`] and register the `sql:format` command:
//!
//! ```
//! use laravel::Application;
//! use laravel_rust_sql_formatter::SqlFormatterServiceProvider;
//!
//! let _app = Application::configure()
//!     .with_providers(|providers| {
//!         providers.add(SqlFormatterServiceProvider::new());
//!     })
//!     .create();
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod command;
mod config;
mod provider;
mod service;

pub use laravel_rust_sql_formatter_core::*;

pub use command::{CommandError, SqlFormatCommand};
pub use config::{ConfigError, DEFAULT_MAX_LOGGED_SQL_BYTES, HighlighterMode, SqlFormatterConfig};
pub use provider::SqlFormatterServiceProvider;
pub use service::SqlFormatterService;

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_sql_formatter::version().is_empty());
/// ```
#[must_use]
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_is_set() {
        assert_eq!(super::version(), env!("CARGO_PKG_VERSION"));
    }
}
