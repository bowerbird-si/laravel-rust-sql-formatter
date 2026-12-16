//! Rust port of doctrine/sql-formatter: SQL tokenizer, pretty-printer, compressor, and HTML/ANSI syntax highlighters.
//!
//! Upstream: <https://github.com/doctrine/sql-formatter>
//!
//! ```
//! assert_eq!(laravel_rust_sql_formatter::version(), env!("CARGO_PKG_VERSION"));
//! ```
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// The version of this crate.
///
/// ```
/// assert!(!laravel_rust_sql_formatter::version().is_empty());
/// ```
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
