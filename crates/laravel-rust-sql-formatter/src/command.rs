//! The `sql:format` console command.

use std::borrow::Cow;
use std::io::Read as _;

use laravel::console::{Console, clap, command};
use laravel::container::Inject;

use crate::config::{ConfigError, HighlighterMode};
use crate::service::SqlFormatterService;

/// Failure from [`SqlFormatCommand::run_with_stdin`].
/// Match `CommandError::ConflictingFlags` to report incompatible options.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum CommandError {
    /// Compression and highlighting alone cannot be combined.
    #[error("The \"--compress\" and \"--highlight-only\" flags cannot be combined.")]
    ConflictingFlags,
    /// The input stream could not be read as UTF-8.
    #[error("Failed to read stdin: {0}")]
    Stdin(#[from] std::io::Error),
    /// An invalid highlighter was requested.
    #[error(transparent)]
    Config(#[from] ConfigError),
}

/// Format, syntax-highlight, or compress a SQL statement from an argument or stdin.
///
/// Replaces the standalone `bin/sql-formatter` script in PHP `doctrine/sql-formatter`.
#[derive(Debug, Clone, clap::Parser)]
#[command(name = "sql:format", about = "Format, highlight, or compress a SQL statement")]
pub struct SqlFormatCommand {
    /// SQL statement to format; omit or pass `-` to read from stdin.
    pub sql: Option<String>,

    /// Highlighter mode: `plain`, `null`, `html`, or `cli`.
    #[arg(long = "highlighter")]
    pub highlighter: Option<String>,

    /// Custom indentation string (defaults to the configured indent).
    #[arg(long = "indent")]
    pub indent: Option<String>,

    /// Strip comments and collapse whitespace instead of pretty-printing.
    #[arg(long = "compress")]
    pub compress: bool,

    /// Preserve original whitespace and apply syntax highlighting only.
    #[arg(long = "highlight-only")]
    pub highlight_only: bool,

    /// Omit the wrapping `<pre>` tag when using the HTML highlighter.
    #[arg(long = "no-pre")]
    pub no_pre: bool,
}

impl SqlFormatCommand {
    /// Executes the command using an optional in-memory stdin override (for tests and
    /// programmatic calls) and returns the rendered output.
    ///
    /// # Errors
    ///
    /// Returns [`CommandError`] when mutually exclusive flags, an unknown highlighter mode, or
    /// unreadable stdin are supplied.
    pub fn run_with_stdin(
        &self,
        service: &SqlFormatterService,
        stdin_override: Option<&str>,
    ) -> Result<String, CommandError> {
        if self.compress && self.highlight_only {
            return Err(CommandError::ConflictingFlags);
        }

        // An argument other than `-` is the statement; otherwise read the override or stdin.
        let input: Cow<'_, str> = match self.sql.as_deref().filter(|s| *s != "-") {
            Some(s) => Cow::Borrowed(s),
            None => match stdin_override {
                Some(s) => Cow::Borrowed(s),
                None => {
                    let mut buf = String::new();
                    std::io::stdin().read_to_string(&mut buf)?;
                    Cow::Owned(buf)
                }
            },
        };

        if self.compress {
            return Ok(service.compress(&input));
        }

        let mode = match &self.highlighter {
            Some(raw) => HighlighterMode::parse(raw)?,
            None => service.mode(),
        };
        let use_pre = if self.no_pre {
            false
        } else {
            service.config().html_use_pre
        };
        let formatter = service.formatter_for(mode, use_pre);

        if self.highlight_only {
            return Ok(formatter.highlight(&input));
        }

        let indent = self.indent.as_deref().unwrap_or(&service.config().indent);
        Ok(formatter.format_with_indent(&input, indent))
    }
}

#[command]
impl SqlFormatCommand {
    async fn handle(
        self,
        console: &mut Console,
        service: Inject<SqlFormatterService>,
    ) -> laravel::Result<u8> {
        match self.run_with_stdin(&service, None) {
            Ok(output) => {
                console.line(output.trim_end_matches('\n'));
                Ok(0)
            }
            Err(err) => {
                console.error(err.to_string());
                Ok(1)
            }
        }
    }
}
