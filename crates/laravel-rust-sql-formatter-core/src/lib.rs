//! Rust port of [`doctrine/sql-formatter`](https://github.com/doctrine/sql-formatter) 1.5.4:
//! framework-free SQL tokenizer, pretty-printer, query compressor, and HTML/ANSI syntax
//! highlighters. Community package, not affiliated with Laravel.
//!
//! # Quick start
//!
//! ```
//! use laravel_rust_sql_formatter_core::{CliHighlighter, HtmlHighlighter, SqlFormatter};
//!
//! let sql = "SELECT id, name FROM orders WHERE status = 'paid' AND total >= 100 ORDER BY id DESC";
//!
//! // Plain-text formatting (NullHighlighter)
//! let formatted = SqlFormatter::plain().format(sql);
//! assert!(formatted.starts_with("SELECT\n  id,\n  name\nFROM\n  orders"));
//!
//! // HTML syntax highlighting
//! let html = SqlFormatter::new(HtmlHighlighter::new()).highlight(sql);
//! assert!(html.starts_with("<pre "));
//!
//! // ANSI CLI formatting
//! let cli = SqlFormatter::new(CliHighlighter::new()).format(sql);
//! assert!(cli.ends_with('\n'));
//!
//! // Comment stripping and whitespace compression
//! let compact = SqlFormatter::plain().compress("SELECT /* note */ id -- trailing\nFROM orders");
//! assert_eq!(compact, "SELECT id FROM orders");
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod cursor;
mod formatter;
mod highlighter;
mod html_entities;
mod keywords;
mod token;
mod tokenizer;

pub use cursor::Cursor;
pub use formatter::{DEFAULT_INDENT, MAX_INDENT_DEPTH, SqlFormatter};
pub use highlighter::{CliHighlighter, HighlightKey, Highlighter, HtmlHighlighter, NullHighlighter};
pub use html_entities::{escape_html_entities, escape_html_entities_bytes};
pub use token::{Token, TokenType};
pub use tokenizer::Tokenizer;

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_sql_formatter_core::version().is_empty());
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
