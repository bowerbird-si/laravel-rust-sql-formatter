//! Syntax highlighters matching `Doctrine\SqlFormatter\Highlighter` and its implementations.
//!
//! Source: `doctrine/sql-formatter` 1.5.4 (commit `9563949f5cd3bd12a17d12fb980528bc141c5806`), MIT License.

use std::collections::BTreeMap;

use crate::html_entities::{escape_html_entities, escape_html_entities_bytes};
use crate::token::TokenType;

/// Style keys for [`HtmlHighlighter`] and [`CliHighlighter`].
///
/// Mirrors the `HIGHLIGHT_*` constants on `Highlighter`, `HtmlHighlighter`, and `CliHighlighter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum HighlightKey {
    /// Punctuation and operator boundaries (`Highlighter::HIGHLIGHT_BOUNDARY`).
    Boundary,
    /// Unquoted identifiers (`Highlighter::HIGHLIGHT_WORD`).
    Word,
    /// Backtick and SQL Server bracket identifiers (`Highlighter::HIGHLIGHT_BACKTICK_QUOTE`).
    BacktickQuote,
    /// Single- and double-quoted string literals (`Highlighter::HIGHLIGHT_QUOTE`).
    Quote,
    /// Reserved keywords and SQL functions (`Highlighter::HIGHLIGHT_RESERVED`).
    Reserved,
    /// Numeric literals (`Highlighter::HIGHLIGHT_NUMBER`).
    Number,
    /// `@` and `:` variables (`Highlighter::HIGHLIGHT_VARIABLE`).
    Variable,
    /// Single-line and block comments (`Highlighter::HIGHLIGHT_COMMENT`).
    Comment,
    /// Unmatched parenthesis tokens and error warnings (`Highlighter::HIGHLIGHT_ERROR`).
    Error,
    /// Wrapping `<pre>` tag attributes for [`HtmlHighlighter`] (`HtmlHighlighter::HIGHLIGHT_PRE`).
    Pre,
    /// Function escape sequence key for [`CliHighlighter`] (`CliHighlighter::HIGHLIGHT_FUNCTIONS`).
    Functions,
}

impl HighlightKey {
    /// Returns the upstream string key name used in PHP attribute and escape-sequence maps.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Boundary => "boundary",
            Self::Word => "word",
            Self::BacktickQuote => "backtickQuote",
            Self::Quote => "quote",
            Self::Reserved => "reserved",
            Self::Number => "number",
            Self::Variable => "variable",
            Self::Comment => "comment",
            Self::Error => "error",
            Self::Pre => "pre",
            Self::Functions => "functions",
        }
    }

    /// Parses an upstream string key name into a [`HighlightKey`].
    #[must_use]
    pub fn from_key_str(key: &str) -> Option<Self> {
        match key {
            "boundary" => Some(Self::Boundary),
            "word" => Some(Self::Word),
            "backtickQuote" => Some(Self::BacktickQuote),
            "quote" => Some(Self::Quote),
            "reserved" => Some(Self::Reserved),
            "number" => Some(Self::Number),
            "variable" => Some(Self::Variable),
            "comment" => Some(Self::Comment),
            "error" => Some(Self::Error),
            "pre" => Some(Self::Pre),
            "functions" => Some(Self::Functions),
            _ => None,
        }
    }
}

/// Strategy interface for rendering tokenized SQL into plain text, HTML, ANSI CLI, or a custom
/// format.
///
/// Mirrors `Doctrine\SqlFormatter\Highlighter`.
pub trait Highlighter {
    /// Highlights a single token according to its [`TokenType`] (`Highlighter::highlightToken()`).
    fn highlight_token(&self, token_type: TokenType, value: &str) -> String;

    /// Highlights a token that caused a structural error (`Highlighter::highlightError()`).
    fn highlight_error(&self, value: &str) -> String;

    /// Highlights a diagnostic error message (`Highlighter::highlightErrorMessage()`).
    fn highlight_error_message(&self, value: &str) -> String;

    /// Finalizes the formatted or highlighted SQL output (`Highlighter::output()`).
    fn output(&self, string: &str) -> String;

    /// Highlights raw bytes for binary-safe SQL inputs (default delegates to UTF-8 lossy
    /// conversion; [`HtmlHighlighter`] overrides this to match PHP `ENT_IGNORE` byte stripping).
    fn highlight_token_bytes(&self, token_type: TokenType, value: &[u8]) -> Vec<u8> {
        match std::str::from_utf8(value) {
            Ok(s) => self.highlight_token(token_type, s).into_bytes(),
            Err(_) => {
                let s = String::from_utf8_lossy(value);
                self.highlight_token(token_type, &s).into_bytes()
            }
        }
    }

    /// Finalizes raw byte output for binary-safe highlighting and formatting.
    fn output_bytes(&self, bytes: &[u8]) -> Vec<u8> {
        match std::str::from_utf8(bytes) {
            Ok(s) => self.output(s).into_bytes(),
            Err(_) => {
                let s = String::from_utf8_lossy(bytes);
                self.output(&s).into_bytes()
            }
        }
    }
}

impl<H: Highlighter + ?Sized> Highlighter for &H {
    fn highlight_token(&self, token_type: TokenType, value: &str) -> String {
        (**self).highlight_token(token_type, value)
    }

    fn highlight_error(&self, value: &str) -> String {
        (**self).highlight_error(value)
    }

    fn highlight_error_message(&self, value: &str) -> String {
        (**self).highlight_error_message(value)
    }

    fn output(&self, string: &str) -> String {
        (**self).output(string)
    }

    fn highlight_token_bytes(&self, token_type: TokenType, value: &[u8]) -> Vec<u8> {
        (**self).highlight_token_bytes(token_type, value)
    }

    fn output_bytes(&self, bytes: &[u8]) -> Vec<u8> {
        (**self).output_bytes(bytes)
    }
}

impl Highlighter for Box<dyn Highlighter + Send + Sync> {
    fn highlight_token(&self, token_type: TokenType, value: &str) -> String {
        (**self).highlight_token(token_type, value)
    }

    fn highlight_error(&self, value: &str) -> String {
        (**self).highlight_error(value)
    }

    fn highlight_error_message(&self, value: &str) -> String {
        (**self).highlight_error_message(value)
    }

    fn output(&self, string: &str) -> String {
        (**self).output(string)
    }

    fn highlight_token_bytes(&self, token_type: TokenType, value: &[u8]) -> Vec<u8> {
        (**self).highlight_token_bytes(token_type, value)
    }

    fn output_bytes(&self, bytes: &[u8]) -> Vec<u8> {
        (**self).output_bytes(bytes)
    }
}

/// Pass-through highlighter that emits plain text without markup or ANSI escape codes.
///
/// Mirrors `Doctrine\SqlFormatter\NullHighlighter`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NullHighlighter;

impl NullHighlighter {
    /// Creates a new [`NullHighlighter`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Highlighter for NullHighlighter {
    fn highlight_token(&self, _token_type: TokenType, value: &str) -> String {
        value.to_owned()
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

    fn highlight_token_bytes(&self, _token_type: TokenType, value: &[u8]) -> Vec<u8> {
        value.to_vec()
    }

    fn output_bytes(&self, bytes: &[u8]) -> Vec<u8> {
        bytes.to_vec()
    }
}

/// HTML syntax highlighter emitting `<span>` elements optionally wrapped in a `<pre>` element.
///
/// Mirrors `Doctrine\SqlFormatter\HtmlHighlighter`. Token text is escaped identically to PHP's
/// `htmlentities($value, ENT_COMPAT | ENT_IGNORE, 'UTF-8')`.
///
/// Custom attributes passed via [`HtmlHighlighter::with_attribute`] or
/// [`HtmlHighlighter::with_attributes`] are trusted developer markup rendered verbatim inside
/// `<span ...>` and `<pre ...>` opening tags; never pass untrusted user input as attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HtmlHighlighter {
    html_attributes: BTreeMap<HighlightKey, String>,
    use_pre: bool,
}

impl Default for HtmlHighlighter {
    fn default() -> Self {
        Self::new()
    }
}

impl HtmlHighlighter {
    /// Creates an [`HtmlHighlighter`] with upstream default inline styles and `<pre>` wrapping
    /// enabled (`new HtmlHighlighter()` in PHP).
    #[must_use]
    pub fn new() -> Self {
        let mut html_attributes = BTreeMap::new();
        html_attributes.insert(HighlightKey::Quote, "style=\"color: blue;\"".to_owned());
        html_attributes.insert(HighlightKey::BacktickQuote, "style=\"color: purple;\"".to_owned());
        html_attributes.insert(HighlightKey::Reserved, "style=\"font-weight:bold;\"".to_owned());
        html_attributes.insert(HighlightKey::Boundary, String::new());
        html_attributes.insert(HighlightKey::Number, "style=\"color: green;\"".to_owned());
        html_attributes.insert(HighlightKey::Word, "style=\"color: #333;\"".to_owned());
        html_attributes.insert(HighlightKey::Error, "style=\"background-color: red;\"".to_owned());
        html_attributes.insert(HighlightKey::Comment, "style=\"color: #aaa;\"".to_owned());
        html_attributes.insert(HighlightKey::Variable, "style=\"color: orange;\"".to_owned());
        html_attributes.insert(
            HighlightKey::Pre,
            "style=\"color: black; background-color: white;\"".to_owned(),
        );

        Self {
            html_attributes,
            use_pre: true,
        }
    }

    /// Overrides the HTML attribute string for a single [`HighlightKey`].
    #[must_use]
    pub fn with_attribute(mut self, key: HighlightKey, attributes: impl Into<String>) -> Self {
        self.html_attributes.insert(key, attributes.into());
        self
    }

    /// Overrides HTML attribute strings for multiple [`HighlightKey`] entries.
    #[must_use]
    pub fn with_attributes<I, S>(mut self, attributes: I) -> Self
    where
        I: IntoIterator<Item = (HighlightKey, S)>,
        S: Into<String>,
    {
        for (key, value) in attributes {
            self.html_attributes.insert(key, value.into());
        }
        self
    }

    /// Controls whether [`Highlighter::output`] wraps the result in `<pre ...>...</pre>`
    /// (`$usePre` constructor parameter in PHP, defaults to `true`).
    #[must_use]
    pub const fn with_use_pre(mut self, use_pre: bool) -> Self {
        self.use_pre = use_pre;
        self
    }

    /// Returns whether `<pre>` wrapping is enabled.
    #[must_use]
    pub const fn use_pre(&self) -> bool {
        self.use_pre
    }

    /// Returns the configured HTML attribute string for `token_type`, or `None` for
    /// [`TokenType::Whitespace`] (`HtmlHighlighter::attributes()` in PHP).
    #[must_use]
    pub fn attributes(&self, token_type: TokenType) -> Option<&str> {
        let key = token_type.highlight_key()?;
        self.html_attributes.get(&key).map(String::as_str)
    }

    fn attr_for(&self, key: HighlightKey) -> &str {
        self.html_attributes
            .get(&key)
            .map(String::as_str)
            .unwrap_or_default()
    }
}

impl Highlighter for HtmlHighlighter {
    fn highlight_token(&self, token_type: TokenType, value: &str) -> String {
        let escaped = escape_html_entities(value);

        if token_type == TokenType::Boundary && (escaped == "(" || escaped == ")") {
            return escaped;
        }

        let Some(attributes) = self.attributes(token_type) else {
            return escaped;
        };

        format!("<span {attributes}>{escaped}</span>")
    }

    fn highlight_error(&self, value: &str) -> String {
        let escaped = escape_html_entities(value);
        let attrs = self.attr_for(HighlightKey::Error);
        format!("\n<span {attrs}>{escaped}</span>")
    }

    fn highlight_error_message(&self, value: &str) -> String {
        self.highlight_error(value)
    }

    fn output(&self, string: &str) -> String {
        let trimmed = php_trim(string);
        if !self.use_pre {
            return trimmed.to_owned();
        }
        let pre_attrs = self.attr_for(HighlightKey::Pre);
        format!("<pre {pre_attrs}>{trimmed}</pre>")
    }

    fn highlight_token_bytes(&self, token_type: TokenType, value: &[u8]) -> Vec<u8> {
        let escaped = escape_html_entities_bytes(value);

        if token_type == TokenType::Boundary && (escaped == b"(" || escaped == b")") {
            return escaped;
        }

        let Some(attributes) = self.attributes(token_type) else {
            return escaped;
        };

        let mut out = Vec::with_capacity(escaped.len() + attributes.len() + 14);
        out.extend_from_slice(b"<span ");
        out.extend_from_slice(attributes.as_bytes());
        out.push(b'>');
        out.extend_from_slice(&escaped);
        out.extend_from_slice(b"</span>");
        out
    }

    fn output_bytes(&self, bytes: &[u8]) -> Vec<u8> {
        let trimmed = php_trim_bytes(bytes);
        if !self.use_pre {
            return trimmed.to_vec();
        }
        let pre_attrs = self.attr_for(HighlightKey::Pre);
        let mut out = Vec::with_capacity(trimmed.len() + pre_attrs.len() + 12);
        out.extend_from_slice(b"<pre ");
        out.extend_from_slice(pre_attrs.as_bytes());
        out.push(b'>');
        out.extend_from_slice(trimmed);
        out.extend_from_slice(b"</pre>");
        out
    }
}

/// ANSI terminal syntax highlighter matching `Doctrine\SqlFormatter\CliHighlighter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliHighlighter {
    escape_sequences: BTreeMap<HighlightKey, String>,
}

impl Default for CliHighlighter {
    fn default() -> Self {
        Self::new()
    }
}

impl CliHighlighter {
    /// Creates a [`CliHighlighter`] with upstream default ANSI escape sequences
    /// (`new CliHighlighter()` in PHP).
    #[must_use]
    pub fn new() -> Self {
        let mut escape_sequences = BTreeMap::new();
        escape_sequences.insert(HighlightKey::Quote, "\x1b[34;1m".to_owned());
        escape_sequences.insert(HighlightKey::BacktickQuote, "\x1b[35;1m".to_owned());
        escape_sequences.insert(HighlightKey::Reserved, "\x1b[37m".to_owned());
        escape_sequences.insert(HighlightKey::Boundary, String::new());
        escape_sequences.insert(HighlightKey::Number, "\x1b[32;1m".to_owned());
        escape_sequences.insert(HighlightKey::Word, String::new());
        escape_sequences.insert(HighlightKey::Error, "\x1b[31;1;7m".to_owned());
        escape_sequences.insert(HighlightKey::Comment, "\x1b[30;1m".to_owned());
        escape_sequences.insert(HighlightKey::Variable, "\x1b[36;1m".to_owned());
        escape_sequences.insert(HighlightKey::Functions, "\x1b[37m".to_owned());

        Self { escape_sequences }
    }

    /// Overrides the ANSI escape sequence for a single [`HighlightKey`].
    #[must_use]
    pub fn with_escape_sequence(mut self, key: HighlightKey, sequence: impl Into<String>) -> Self {
        self.escape_sequences.insert(key, sequence.into());
        self
    }

    /// Overrides ANSI escape sequences for multiple [`HighlightKey`] entries.
    #[must_use]
    pub fn with_escape_sequences<I, S>(mut self, sequences: I) -> Self
    where
        I: IntoIterator<Item = (HighlightKey, S)>,
        S: Into<String>,
    {
        for (key, value) in sequences {
            self.escape_sequences.insert(key, value.into());
        }
        self
    }

    fn prefix(&self, token_type: TokenType) -> Option<&str> {
        let key = token_type.highlight_key()?;
        self.escape_sequences.get(&key).map(String::as_str)
    }

    fn seq_for(&self, key: HighlightKey) -> &str {
        self.escape_sequences
            .get(&key)
            .map(String::as_str)
            .unwrap_or_default()
    }
}

impl Highlighter for CliHighlighter {
    fn highlight_token(&self, token_type: TokenType, value: &str) -> String {
        if token_type == TokenType::Boundary && (value == "(" || value == ")") {
            return value.to_owned();
        }

        let Some(prefix) = self.prefix(token_type) else {
            return value.to_owned();
        };

        format!("{prefix}{value}\x1b[0m")
    }

    fn highlight_error(&self, value: &str) -> String {
        let prefix = self.seq_for(HighlightKey::Error);
        format!("\n{prefix}{value}\x1b[0m")
    }

    fn highlight_error_message(&self, value: &str) -> String {
        self.highlight_error(value)
    }

    fn output(&self, string: &str) -> String {
        format!("{string}\n")
    }

    fn highlight_token_bytes(&self, token_type: TokenType, value: &[u8]) -> Vec<u8> {
        if token_type == TokenType::Boundary && (value == b"(" || value == b")") {
            return value.to_vec();
        }

        let Some(prefix) = self.prefix(token_type) else {
            return value.to_vec();
        };

        let mut out = Vec::with_capacity(prefix.len() + value.len() + 4);
        out.extend_from_slice(prefix.as_bytes());
        out.extend_from_slice(value);
        out.extend_from_slice(b"\x1b[0m");
        out
    }

    fn output_bytes(&self, bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(bytes.len() + 1);
        out.extend_from_slice(bytes);
        out.push(b'\n');
        out
    }
}

/// Trims the exact ASCII byte set trimmed by PHP's `trim($str)` (`" \n\r\t\v\x00"`).
#[inline]
pub(crate) fn php_trim(s: &str) -> &str {
    s.trim_matches([' ', '\n', '\r', '\t', '\x0b', '\x00'])
}

/// Trims the exact ASCII byte set trimmed by PHP's `rtrim($str)` (`" \n\r\t\v\x00"`).
#[inline]
pub(crate) fn php_rtrim(s: &str) -> &str {
    s.trim_end_matches([' ', '\n', '\r', '\t', '\x0b', '\x00'])
}

/// Byte-slice equivalent of [`php_trim`].
#[inline]
pub(crate) fn php_trim_bytes(mut b: &[u8]) -> &[u8] {
    while let Some(&first) = b.first() {
        if is_php_trim_byte(first) {
            b = &b[1..];
        } else {
            break;
        }
    }
    while let Some(&last) = b.last() {
        if is_php_trim_byte(last) {
            b = &b[..b.len() - 1];
        } else {
            break;
        }
    }
    b
}

#[inline]
const fn is_php_trim_byte(b: u8) -> bool {
    matches!(b, b' ' | b'\n' | b'\r' | b'\t' | 0x0b | 0x00)
}
