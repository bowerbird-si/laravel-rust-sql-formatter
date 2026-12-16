//! Application-scoped SQL formatter service configured from [`crate::SqlFormatterConfig`].

use laravel_rust_sql_formatter_core::{
    CliHighlighter, Highlighter, HtmlHighlighter, NullHighlighter, SqlFormatter,
};

use crate::config::{ConfigError, HighlighterMode, SqlFormatterConfig};

/// Configured SQL formatting, highlighting, compression, and query-logging service bound into
/// the Laravel container.
///
/// ```
/// use laravel_rust_sql_formatter::{SqlFormatterConfig, SqlFormatterService};
///
/// let service = SqlFormatterService::new(SqlFormatterConfig::default())?;
/// let formatted = service.format("SELECT id, total FROM orders WHERE paid = 1");
/// assert!(formatted.starts_with("SELECT\n  id,\n  total\nFROM\n  orders"));
/// # Ok::<(), laravel_rust_sql_formatter::ConfigError>(())
/// ```
#[derive(Debug, Clone)]
pub struct SqlFormatterService {
    config: SqlFormatterConfig,
    mode: HighlighterMode,
}

impl SqlFormatterService {
    /// Creates a new [`SqlFormatterService`] after validating `config`.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] if any setting in `config` is invalid.
    pub fn new(config: SqlFormatterConfig) -> Result<Self, ConfigError> {
        config.validate()?;
        let mode = config.highlighter_mode()?;
        Ok(Self { config, mode })
    }

    /// Returns the validated [`SqlFormatterConfig`].
    #[must_use]
    pub const fn config(&self) -> &SqlFormatterConfig {
        &self.config
    }

    /// Returns the resolved default [`HighlighterMode`].
    #[must_use]
    pub const fn mode(&self) -> HighlighterMode {
        self.mode
    }

    /// Builds a [`SqlFormatter`] using the configured highlighter mode and options.
    #[must_use]
    pub fn formatter(&self) -> SqlFormatter<Box<dyn Highlighter + Send + Sync>> {
        self.formatter_for(self.mode, self.config.html_use_pre)
    }

    /// Builds a [`SqlFormatter`] for an explicit [`HighlighterMode`].
    #[must_use]
    pub fn formatter_for(
        &self,
        mode: HighlighterMode,
        html_use_pre: bool,
    ) -> SqlFormatter<Box<dyn Highlighter + Send + Sync>> {
        let highlighter: Box<dyn Highlighter + Send + Sync> = match mode {
            HighlighterMode::Plain => Box::new(NullHighlighter::new()),
            HighlighterMode::Html => Box::new(HtmlHighlighter::new().with_use_pre(html_use_pre)),
            HighlighterMode::Cli => Box::new(CliHighlighter::new()),
        };
        SqlFormatter::new(highlighter)
    }

    /// Formats `sql` using the service's configured highlighter and indent string.
    ///
    /// PHP equivalent: `SqlFormatter::format()`.
    #[must_use]
    pub fn format(&self, sql: &str) -> String {
        self.formatter().format_with_indent(sql, &self.config.indent)
    }

    /// Formats `sql` as plain text (no markup or ANSI codes) using the configured indent string.
    #[must_use]
    pub fn format_plain(&self, sql: &str) -> String {
        SqlFormatter::plain().format_with_indent(sql, &self.config.indent)
    }

    /// Formats `sql` as HTML using the configured `html_use_pre` setting and indent string.
    #[must_use]
    pub fn format_html(&self, sql: &str) -> String {
        SqlFormatter::new(HtmlHighlighter::new().with_use_pre(self.config.html_use_pre))
            .format_with_indent(sql, &self.config.indent)
    }

    /// Formats `sql` with ANSI terminal colors using the configured indent string.
    #[must_use]
    pub fn format_cli(&self, sql: &str) -> String {
        SqlFormatter::cli().format_with_indent(sql, &self.config.indent)
    }

    /// Highlights `sql` using the configured highlighter while preserving original whitespace.
    ///
    /// PHP equivalent: `SqlFormatter::highlight()`.
    #[must_use]
    pub fn highlight(&self, sql: &str) -> String {
        self.formatter().highlight(sql)
    }

    /// Compresses `sql` by stripping comments and collapsing whitespace.
    ///
    /// PHP equivalent: `SqlFormatter::compress()`.
    #[must_use]
    pub fn compress(&self, sql: &str) -> String {
        SqlFormatter::plain().compress(sql)
    }

    /// Formats a logged database query for debug or slow-query logs.
    ///
    /// When `config.max_logged_sql_bytes` is non-zero and `sql.len()` exceeds that limit, the
    /// input is truncated on a UTF-8 character boundary and annotated with `/* truncated */`
    /// before formatting so oversized statements cannot flood log sinks. When `duration_ms` is
    /// provided, a leading `-- <ms> ms` header line is prepended.
    #[must_use]
    pub fn format_logged_query(&self, sql: &str, duration_ms: Option<f64>) -> String {
        let cap = self.config.max_logged_sql_bytes;
        let truncated_owned: Option<String> = if cap > 0 && sql.len() > cap {
            let cut = floor_char_boundary(sql, cap);
            let mut s = String::with_capacity(cut + 16);
            s.push_str(&sql[..cut]);
            s.push_str(" /* truncated */");
            Some(s)
        } else {
            None
        };

        let target = truncated_owned.as_deref().unwrap_or(sql);
        let formatted = self.format(target);

        match duration_ms {
            Some(ms) if ms.is_finite() => format!("-- {ms:.2} ms\n{formatted}"),
            _ => formatted,
        }
    }
}

fn floor_char_boundary(s: &str, max_bytes: usize) -> usize {
    if max_bytes >= s.len() {
        return s.len();
    }
    let mut i = max_bytes;
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}
