//! Configuration section for `laravel-rust-sql-formatter`.

use laravel::config::{Env, Section};

/// Default byte cap applied by [`crate::SqlFormatterService::format_logged_query`] (64 KiB).
pub const DEFAULT_MAX_LOGGED_SQL_BYTES: usize = 65_536;

/// Error returned when [`SqlFormatterConfig`] contains invalid settings or environment values.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
#[error("{0}")]
pub struct ConfigError(String);

impl ConfigError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

/// Configured default highlighter mode for [`crate::SqlFormatterService`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum HighlighterMode {
    /// Plain text output via [`laravel_rust_sql_formatter_core::NullHighlighter`].
    #[default]
    Plain,
    /// HTML markup via [`laravel_rust_sql_formatter_core::HtmlHighlighter`].
    Html,
    /// ANSI escape sequences via [`laravel_rust_sql_formatter_core::CliHighlighter`].
    Cli,
}

impl HighlighterMode {
    /// Parses a highlighter name (`plain`, `null`, `html`, or `cli`, ASCII case-insensitive).
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] when `value` is not a recognized mode.
    pub fn parse(value: &str) -> Result<Self, ConfigError> {
        match value.trim().to_ascii_lowercase().as_str() {
            "plain" | "null" => Ok(Self::Plain),
            "html" => Ok(Self::Html),
            "cli" => Ok(Self::Cli),
            other => Err(ConfigError::new(format!(
                "Invalid highlighter mode '{other}': expected one of plain, null, html, cli."
            ))),
        }
    }

    /// Returns the canonical lowercase name of this mode.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Html => "html",
            Self::Cli => "cli",
        }
    }
}

/// Typed Laravel configuration section controlling SQL formatting defaults and query-log limits.
///
/// ```
/// use laravel_rust_sql_formatter::{HighlighterMode, SqlFormatterConfig};
///
/// let config = SqlFormatterConfig::default();
/// config.validate()?;
/// assert_eq!(config.highlighter_mode()?, HighlighterMode::Plain);
/// assert_eq!(config.indent, "  ");
/// # Ok::<(), laravel_rust_sql_formatter::ConfigError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Section)]
#[non_exhaustive]
pub struct SqlFormatterConfig {
    /// Default highlighter mode (`SQL_FORMATTER_HIGHLIGHTER`, default `"plain"`).
    ///
    /// Accepted values: `"plain"` (or `"null"`), `"html"`, `"cli"`.
    #[env("SQL_FORMATTER_HIGHLIGHTER", default = "plain")]
    pub highlighter: String,
    /// Indentation string passed to `SqlFormatter::format_with_indent`
    /// (`SQL_FORMATTER_INDENT`, default `"  "`).
    #[env("SQL_FORMATTER_INDENT", default = "  ")]
    pub indent: String,
    /// Whether `HtmlHighlighter` wraps output in `<pre>` tags
    /// (`SQL_FORMATTER_HTML_USE_PRE`, default `true`).
    #[env("SQL_FORMATTER_HTML_USE_PRE", default = true)]
    pub html_use_pre: bool,
    /// Maximum input bytes formatted by [`crate::SqlFormatterService::format_logged_query`]
    /// (`SQL_FORMATTER_MAX_LOGGED_SQL_BYTES`, default `65536`; `0` disables truncation).
    #[env(with = read_max_logged_sql_bytes, default = DEFAULT_MAX_LOGGED_SQL_BYTES)]
    pub max_logged_sql_bytes: usize,
    #[env(with = read_env_error)]
    env_error: Option<ConfigError>,
}

impl SqlFormatterConfig {
    /// Validates all configured settings and environment overrides.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] when an environment override was malformed or `highlighter` is not
    /// one of `plain`, `null`, `html`, or `cli`.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if let Some(ref err) = self.env_error {
            return Err(err.clone());
        }
        let _ = self.highlighter_mode()?;
        Ok(())
    }

    /// Parses [`Self::highlighter`] into a [`HighlighterMode`].
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError`] when `highlighter` is unrecognized.
    pub fn highlighter_mode(&self) -> Result<HighlighterMode, ConfigError> {
        HighlighterMode::parse(&self.highlighter)
    }
}

fn read_max_logged_sql_bytes(env: &Env) -> Option<usize> {
    env.get::<usize>("SQL_FORMATTER_MAX_LOGGED_SQL_BYTES")
}

fn read_env_error(env: &Env) -> Option<ConfigError> {
    if let Some(raw) = env.get::<String>("SQL_FORMATTER_MAX_LOGGED_SQL_BYTES")
        && !raw.is_empty()
        && raw.parse::<usize>().is_err()
    {
        return Some(ConfigError::new(
            "SQL_FORMATTER_MAX_LOGGED_SQL_BYTES must be a non-negative integer.",
        ));
    }
    None
}
