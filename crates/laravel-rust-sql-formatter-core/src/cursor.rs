//! Token stream cursor matching `Doctrine\SqlFormatter\Cursor`.
//!
//! Source: `doctrine/sql-formatter` 1.5.4 (commit `9563949f5cd3bd12a17d12fb980528bc141c5806`), MIT License.

use std::sync::Arc;

use crate::token::{Token, TokenType};

/// Bidirectional cursor over a tokenized SQL stream with cheap sub-cursors for lookahead and
/// lookbehind.
///
/// Mirrors `Doctrine\SqlFormatter\Cursor`. Starts positioned before the first token (`-1`), so
/// the first call to [`Cursor::next`] returns token `0`.
#[derive(Debug, Clone)]
pub struct Cursor {
    tokens: Arc<[Token]>,
    position: isize,
}

impl Cursor {
    /// Creates a new cursor positioned before the first token.
    #[must_use]
    pub fn new(tokens: Vec<Token>) -> Self {
        Self {
            tokens: Arc::from(tokens),
            position: -1,
        }
    }

    /// Advances the cursor and returns the next token, optionally skipping tokens of `except`
    /// (`Cursor::next()` in PHP).
    pub fn next(&mut self, except: Option<TokenType>) -> Option<&Token> {
        loop {
            self.position += 1;
            let idx = usize::try_from(self.position).ok()?;
            let token = self.tokens.get(idx)?;
            if except.is_some_and(|skip| token.token_type() == skip) {
                continue;
            }
            return Some(token);
        }
    }

    /// Moves the cursor backward and returns the previous token, optionally skipping tokens of
    /// `except` (`Cursor::previous()` in PHP).
    pub fn previous(&mut self, except: Option<TokenType>) -> Option<&Token> {
        loop {
            self.position -= 1;
            let idx = usize::try_from(self.position).ok()?;
            let token = self.tokens.get(idx)?;
            if except.is_some_and(|skip| token.token_type() == skip) {
                continue;
            }
            return Some(token);
        }
    }

    /// Returns a cloned cursor sharing the underlying token slice at the current position
    /// (`Cursor::subCursor()` in PHP).
    #[must_use]
    pub fn sub_cursor(&self) -> Self {
        Self {
            tokens: Arc::clone(&self.tokens),
            position: self.position,
        }
    }

    /// Returns the full slice of tokens backing this cursor.
    #[must_use]
    pub fn tokens(&self) -> &[Token] {
        &self.tokens
    }
}
