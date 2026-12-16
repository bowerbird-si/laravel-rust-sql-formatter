//! SQL tokens and token types matching `Doctrine\SqlFormatter\Token`.
//!
//! Source: `doctrine/sql-formatter` 1.5.4 (commit `9563949f5cd3bd12a17d12fb980528bc141c5806`), MIT License.

use crate::highlighter::HighlightKey;

/// Classification of a SQL token produced by [`crate::Tokenizer`].
///
/// Mirrors the `TOKEN_TYPE_*` constants on `Doctrine\SqlFormatter\Token`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
#[repr(u8)]
pub enum TokenType {
    /// Run of ASCII whitespace characters (`Token::TOKEN_TYPE_WHITESPACE`).
    Whitespace = 0,
    /// Unquoted identifier or word (`Token::TOKEN_TYPE_WORD`).
    Word = 1,
    /// Single-quoted or double-quoted string literal (`Token::TOKEN_TYPE_QUOTE`).
    Quote = 2,
    /// Backtick-quoted or SQL Server bracket-quoted identifier (`Token::TOKEN_TYPE_BACKTICK_QUOTE`).
    BacktickQuote = 3,
    /// General reserved keyword or SQL function (`Token::TOKEN_TYPE_RESERVED`).
    Reserved = 4,
    /// Top-level clause keyword starting a new line and special indent (`Token::TOKEN_TYPE_RESERVED_TOPLEVEL`).
    ReservedToplevel = 5,
    /// Keyword starting a new line inside a clause (`Token::TOKEN_TYPE_RESERVED_NEWLINE`).
    ReservedNewline = 6,
    /// Punctuation or operator boundary (`Token::TOKEN_TYPE_BOUNDARY`).
    Boundary = 7,
    /// Single-line comment starting with `--` or `#` (`Token::TOKEN_TYPE_COMMENT`).
    Comment = 8,
    /// Block comment delimited by `/*` and `*/` (`Token::TOKEN_TYPE_BLOCK_COMMENT`).
    BlockComment = 9,
    /// Decimal numeric literal (`Token::TOKEN_TYPE_NUMBER`).
    Number = 10,
    /// User-defined or bound parameter variable starting with `@` or `:` (`Token::TOKEN_TYPE_VARIABLE`).
    Variable = 11,
}

impl TokenType {
    /// Returns the numeric discriminant matching `Doctrine\SqlFormatter\Token::TOKEN_TYPE_*`.
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// Converts an upstream numeric `TOKEN_TYPE_*` constant into a [`TokenType`].
    #[must_use]
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Whitespace),
            1 => Some(Self::Word),
            2 => Some(Self::Quote),
            3 => Some(Self::BacktickQuote),
            4 => Some(Self::Reserved),
            5 => Some(Self::ReservedToplevel),
            6 => Some(Self::ReservedNewline),
            7 => Some(Self::Boundary),
            8 => Some(Self::Comment),
            9 => Some(Self::BlockComment),
            10 => Some(Self::Number),
            11 => Some(Self::Variable),
            _ => None,
        }
    }

    /// Maps this token type to its [`HighlightKey`], mirroring `Highlighter::TOKEN_TYPE_TO_HIGHLIGHT`.
    ///
    /// Returns `None` for [`TokenType::Whitespace`].
    #[must_use]
    pub const fn highlight_key(self) -> Option<HighlightKey> {
        match self {
            Self::Whitespace => None,
            Self::Boundary => Some(HighlightKey::Boundary),
            Self::Word => Some(HighlightKey::Word),
            Self::BacktickQuote => Some(HighlightKey::BacktickQuote),
            Self::Quote => Some(HighlightKey::Quote),
            Self::Reserved | Self::ReservedToplevel | Self::ReservedNewline => Some(HighlightKey::Reserved),
            Self::Number => Some(HighlightKey::Number),
            Self::Variable => Some(HighlightKey::Variable),
            Self::Comment | Self::BlockComment => Some(HighlightKey::Comment),
        }
    }
}

/// A single SQL token with its [`TokenType`] and source text.
///
/// Mirrors `Doctrine\SqlFormatter\Token`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    token_type: TokenType,
    value: String,
}

impl Token {
    /// Creates a new token with the given type and text value.
    #[must_use]
    pub fn new(token_type: TokenType, value: impl Into<String>) -> Self {
        Self {
            token_type,
            value: value.into(),
        }
    }

    /// Returns the token's raw source text (`Token::value()` in PHP).
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }

    /// Returns the token's [`TokenType`] (`Token::type()` in PHP).
    #[must_use]
    pub const fn token_type(&self) -> TokenType {
        self.token_type
    }

    /// Returns `true` if this token's type appears in `types` (`Token::isOfType()` in PHP).
    #[must_use]
    pub fn is_of_type(&self, types: &[TokenType]) -> bool {
        types.contains(&self.token_type)
    }

    /// Returns `true` if the token value contains a space, newline, or tab
    /// (`Token::hasExtraWhitespace()` in PHP).
    #[must_use]
    pub fn has_extra_whitespace(&self) -> bool {
        self.value.contains(' ') || self.value.contains('\n') || self.value.contains('\t')
    }

    /// Returns a new token with the same [`TokenType`] and a replacement value
    /// (`Token::withValue()` in PHP).
    #[must_use]
    pub fn with_value(&self, value: impl Into<String>) -> Self {
        Self::new(self.token_type, value)
    }
}
