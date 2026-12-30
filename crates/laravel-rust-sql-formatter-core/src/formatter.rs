//! SQL pretty-printer, highlighter, and compressor matching `Doctrine\SqlFormatter\SqlFormatter`.
//!
//! Source: `doctrine/sql-formatter` 1.5.4 (commit `9563949f5cd3bd12a17d12fb980528bc141c5806`), MIT License.

use crate::highlighter::{
    CliHighlighter, Highlighter, HtmlHighlighter, NullHighlighter, php_rtrim, php_trim,
};
use crate::token::TokenType;
use crate::tokenizer::{Tokenizer, is_pcre_ws, tokenize_spans};

/// Default two-space indentation string matching `SqlFormatter::format()`'s `$indentString = '  '`.
pub const DEFAULT_INDENT: &str = "  ";

/// Largest indentation depth that [`SqlFormatter::format_with_indent`] emits.
///
/// Every nesting level adds one indent string to each following line, so without a limit `n` nested
/// opening parentheses would produce about `n²/2` bytes of indentation, as in PHP. Lines deeper than
/// this many levels keep this many indent strings; the rest of the output does not change. PHP has
/// no such limit.
pub const MAX_INDENT_DEPTH: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IndentType {
    Block,
    Special,
}

/// Formats, syntax-highlights, and compresses SQL queries identically to
/// `Doctrine\SqlFormatter\SqlFormatter`.
///
/// Unlike PHP, Rust has no `PHP_SAPI` runtime switch; choose a highlighter explicitly via
/// [`SqlFormatter::plain`], [`SqlFormatter::html`], [`SqlFormatter::cli`], or
/// [`SqlFormatter::new`].
#[derive(Debug, Clone)]
pub struct SqlFormatter<H = NullHighlighter> {
    highlighter: H,
    tokenizer: Tokenizer,
}

impl Default for SqlFormatter<NullHighlighter> {
    fn default() -> Self {
        Self::plain()
    }
}

impl SqlFormatter<NullHighlighter> {
    /// Creates a formatter using [`NullHighlighter`] (plain text, no markup or ANSI codes).
    #[must_use]
    pub const fn plain() -> Self {
        Self {
            highlighter: NullHighlighter::new(),
            tokenizer: Tokenizer::new(),
        }
    }
}

impl SqlFormatter<HtmlHighlighter> {
    /// Creates a formatter using the default [`HtmlHighlighter`].
    #[must_use]
    pub fn html() -> Self {
        Self {
            highlighter: HtmlHighlighter::new(),
            tokenizer: Tokenizer::new(),
        }
    }
}

impl SqlFormatter<CliHighlighter> {
    /// Creates a formatter using the default [`CliHighlighter`].
    #[must_use]
    pub fn cli() -> Self {
        Self {
            highlighter: CliHighlighter::new(),
            tokenizer: Tokenizer::new(),
        }
    }
}

impl<H: Highlighter> SqlFormatter<H> {
    /// Creates a formatter with the given [`Highlighter`] (`new SqlFormatter($highlighter)` in PHP).
    #[must_use]
    pub const fn new(highlighter: H) -> Self {
        Self {
            highlighter,
            tokenizer: Tokenizer::new(),
        }
    }

    /// Returns a reference to the configured [`Highlighter`].
    #[must_use]
    pub const fn highlighter(&self) -> &H {
        &self.highlighter
    }

    /// Returns a reference to the [`Tokenizer`].
    #[must_use]
    pub const fn tokenizer(&self) -> &Tokenizer {
        &self.tokenizer
    }

    /// Pretty-prints and highlights `sql` using the default two-space indent
    /// (`SqlFormatter::format($string)` in PHP).
    #[must_use]
    pub fn format(&self, sql: &str) -> String {
        self.format_with_indent(sql, DEFAULT_INDENT)
    }

    /// Pretty-prints and highlights `sql` using a custom `indent_string`
    /// (`SqlFormatter::format($string, $indentString)` in PHP).
    #[must_use]
    pub fn format_with_indent(&self, sql: &str, indent_string: &str) -> String {
        let mut out = String::with_capacity(sql.len() + sql.len() / 2);

        let mut indent_level: isize = 0;
        let mut newline = false;
        let mut inline_parentheses = false;
        let mut increase_special_indent = false;
        let mut increase_block_indent = false;
        let mut indent_types: Vec<IndentType> = Vec::new();
        let mut inline_count: usize = 0;
        let mut inline_indented = false;
        let mut clause_limit = false;

        let cursor = self.tokenizer.tokenize(sql);
        let tokens = cursor.tokens();
        let mut previous = None;
        for (index, token) in tokens.iter().enumerate() {
            if token.token_type() == TokenType::Whitespace {
                continue;
            }
            let prev_non_ws = previous.replace(token);
            let following = || {
                tokens[index + 1..]
                    .iter()
                    .filter(|t| t.token_type() != TokenType::Whitespace)
            };
            let token_value_upper: Option<String> =
                if prev_non_ws.as_ref().is_some_and(|prev| prev.value() == ".") {
                    None
                } else {
                    Some(token.value().to_ascii_uppercase())
                };

            let mut highlighted = self
                .highlighter
                .highlight_token(token.token_type(), token.value());

            if increase_special_indent {
                indent_level += 1;
                increase_special_indent = false;
                indent_types.push(IndentType::Special);
            }

            if increase_block_indent {
                indent_level += 1;
                increase_block_indent = false;
                indent_types.push(IndentType::Block);
            }

            let added_newline = if newline {
                rtrim_spaces(&mut out);

                if prev_non_ws.as_ref().is_some_and(|prev| prev.value() == ";") {
                    out.push('\n');
                }

                out.push('\n');
                push_tabs(&mut out, indent_level);
                newline = false;
                true
            } else {
                false
            };

            // Comments appear directly where they occur in the source
            if token.is_of_type(&[TokenType::Comment, TokenType::BlockComment]) {
                if token.token_type() == TokenType::BlockComment {
                    let indent = repeat_tabs(indent_level);
                    rtrim_spaces_and_tabs(&mut out);
                    out.push('\n');
                    out.push_str(&indent);
                    highlighted = highlighted.replace('\n', &format!("\n{indent}"));
                }

                out.push_str(&highlighted);
                newline = true;
                continue;
            }

            if inline_parentheses {
                if token.value() == ")" {
                    rtrim_spaces(&mut out);

                    if inline_indented {
                        decrease_indentation_level(&mut out, &mut indent_types, &mut indent_level);
                        rtrim_spaces(&mut out);
                        out.push('\n');
                        push_tabs(&mut out, indent_level);
                    }

                    inline_parentheses = false;
                    out.push_str(&highlighted);
                    out.push(' ');
                    continue;
                }

                if token.value() == "," && inline_count >= 30 {
                    inline_count = 0;
                    newline = true;
                }

                inline_count += token.value().len();
            }

            if token.value() == "(" {
                let mut length: usize = 0;
                for next in following().take(250) {
                    if next.value() == ")" {
                        inline_parentheses = true;
                        inline_count = 0;
                        inline_indented = false;
                        break;
                    }

                    if next.value() == ";" || next.value() == "(" {
                        break;
                    }

                    if next.is_of_type(&[
                        TokenType::ReservedToplevel,
                        TokenType::ReservedNewline,
                        TokenType::Comment,
                        TokenType::BlockComment,
                    ]) {
                        break;
                    }

                    length += next.value().len();
                }

                if inline_parentheses && length > 30 {
                    increase_block_indent = true;
                    inline_indented = true;
                    newline = true;
                }

                // Remove preceding space unless original SQL had whitespace before `(`
                let prev_token = tokens[..index].last();
                if prev_token.is_some_and(|prev| prev.token_type() != TokenType::Whitespace) {
                    rtrim_spaces(&mut out);
                }

                if !inline_parentheses {
                    increase_block_indent = true;
                    newline = true;
                }
            } else if token.value() == ")" {
                rtrim_spaces(&mut out);

                while indent_types.last() == Some(&IndentType::Special) {
                    decrease_indentation_level(&mut out, &mut indent_types, &mut indent_level);
                }

                decrease_indentation_level(&mut out, &mut indent_types, &mut indent_level);

                if indent_level < 0 {
                    indent_level = 0;
                    out.push_str(&self.highlighter.highlight_error(token.value()));
                    continue;
                }

                append_newline_if_not_added(&mut out, added_newline, indent_level);
            } else if token.token_type() == TokenType::ReservedToplevel {
                increase_special_indent = true;

                if indent_types.last() == Some(&IndentType::Special) {
                    decrease_indentation_level(&mut out, &mut indent_types, &mut indent_level);
                }

                newline = true;
                append_newline_if_not_added(&mut out, added_newline, indent_level);

                if token.has_extra_whitespace() {
                    highlighted = collapse_pcre_whitespace(&highlighted);
                }

                if token_value_upper.as_deref() == Some("LIMIT") && !inline_parentheses {
                    clause_limit = true;
                }
            } else if token.value() == ";" {
                if indent_types.last() == Some(&IndentType::Special) {
                    decrease_indentation_level(&mut out, &mut indent_types, &mut indent_level);
                }

                newline = true;
            } else if token_value_upper.as_deref() == Some("CASE") {
                increase_block_indent = true;
            } else if token_value_upper.as_deref() == Some("BEGIN") {
                newline = true;
                increase_block_indent = true;
            } else if token_value_upper.as_deref() == Some("LOOP") {
                if prev_non_ws
                    .as_ref()
                    .is_some_and(|prev| !prev.value().eq_ignore_ascii_case("END"))
                {
                    newline = true;
                    increase_block_indent = true;
                }
            } else if matches!(
                token_value_upper.as_deref(),
                Some("WHEN" | "THEN" | "ELSE" | "END")
            ) {
                let kw = token_value_upper.as_deref();
                if kw != Some("THEN") {
                    decrease_indentation_level(&mut out, &mut indent_types, &mut indent_level);

                    if prev_non_ws
                        .as_ref()
                        .is_some_and(|prev| !prev.value().eq_ignore_ascii_case("CASE"))
                    {
                        append_newline_if_not_added(&mut out, added_newline, indent_level);
                    }
                }

                if matches!(kw, Some("THEN" | "ELSE")) {
                    newline = true;
                    increase_block_indent = true;
                }
            } else if clause_limit
                && token.value() != ","
                && !token.is_of_type(&[TokenType::Number, TokenType::Whitespace])
            {
                clause_limit = false;
            } else if token.value() == "," && !inline_parentheses {
                if clause_limit {
                    newline = false;
                    clause_limit = false;
                } else {
                    newline = true;
                }
            } else if token.token_type() == TokenType::ReservedNewline {
                append_newline_if_not_added(&mut out, added_newline, indent_level);

                if token.has_extra_whitespace() {
                    highlighted = collapse_pcre_whitespace(&highlighted);
                }
            } else if token.token_type() == TokenType::Boundary
                && prev_non_ws
                    .as_ref()
                    .is_some_and(|prev| prev.token_type() == TokenType::Boundary)
            {
                let prev_token = tokens[..index].last();
                if prev_token.is_some_and(|prev| prev.token_type() != TokenType::Whitespace) {
                    rtrim_spaces(&mut out);
                }
            }

            // No space before `.`, `,`, `;`
            if matches!(token.value(), "." | "," | ";") {
                rtrim_spaces(&mut out);
            }

            out.push_str(&highlighted);
            out.push(' ');

            // No space after `(` or `.`
            if matches!(token.value(), "(" | ".") {
                rtrim_spaces(&mut out);
            }

            // No space after unary `-` before a number
            if token.value() != "-" {
                continue;
            }

            let next_non_ws = following().next();
            if !next_non_ws.is_some_and(|next| next.token_type() == TokenType::Number) {
                continue;
            }

            let Some(prev) = prev_non_ws else {
                continue;
            };

            if prev.is_of_type(&[
                TokenType::Quote,
                TokenType::BacktickQuote,
                TokenType::Word,
                TokenType::Number,
            ]) {
                continue;
            }

            rtrim_spaces(&mut out);
        }

        if indent_types.contains(&IndentType::Block) {
            rtrim_spaces(&mut out);
            out.push_str(
                &self
                    .highlighter
                    .highlight_error_message("WARNING: unclosed parentheses or section"),
            );
        }

        let replaced = out.replace('\t', indent_string);
        let trimmed = php_trim(&replaced);
        self.highlighter.output(trimmed)
    }

    /// Adds syntax highlighting while preserving all original whitespace
    /// (`SqlFormatter::highlight()` in PHP).
    #[must_use]
    pub fn highlight(&self, sql: &str) -> String {
        let mut cursor = self.tokenizer.tokenize(sql);
        let mut out = String::with_capacity(sql.len() * 2);

        while let Some(token) = cursor.next(None) {
            out.push_str(
                &self
                    .highlighter
                    .highlight_token(token.token_type(), token.value()),
            );
        }

        self.highlighter.output(&out)
    }

    /// Highlights raw SQL bytes, preserving whitespace and matching PHP's `ENT_IGNORE` handling
    /// for invalid UTF-8 byte sequences when using [`HtmlHighlighter`].
    #[must_use]
    pub fn highlight_bytes(&self, sql: &[u8]) -> Vec<u8> {
        let spans = tokenize_spans(sql);
        let mut out = Vec::with_capacity(sql.len() * 2);

        for (token_type, start, end) in spans {
            let chunk = self
                .highlighter
                .highlight_token_bytes(token_type, &sql[start..end]);
            out.extend_from_slice(&chunk);
        }

        self.highlighter.output_bytes(&out)
    }

    /// Compresses a SQL query by removing comments and collapsing whitespace
    /// (`SqlFormatter::compress()` in PHP).
    #[must_use]
    pub fn compress(&self, sql: &str) -> String {
        let mut result = String::with_capacity(sql.len());
        let mut cursor = self.tokenizer.tokenize(sql);
        let mut whitespace = true;

        while let Some(token) = cursor.next(None) {
            if token.is_of_type(&[TokenType::Comment, TokenType::BlockComment]) {
                continue;
            }

            if token.is_of_type(&[
                TokenType::Reserved,
                TokenType::ReservedNewline,
                TokenType::ReservedToplevel,
            ]) {
                whitespace = false;
                result.push_str(&collapse_pcre_whitespace(token.value()));
                continue;
            }

            if token.token_type() == TokenType::Whitespace {
                if whitespace {
                    continue;
                }
                whitespace = true;
                result.push(' ');
            } else {
                whitespace = false;
                result.push_str(token.value());
            }
        }

        php_rtrim(&result).to_owned()
    }
}

#[inline]
fn rtrim_spaces(out: &mut String) {
    while out.ends_with(' ') {
        out.pop();
    }
}

#[inline]
fn rtrim_spaces_and_tabs(out: &mut String) {
    while out.ends_with(' ') || out.ends_with('\t') {
        out.pop();
    }
}

/// Number of tabs that indent a line at `indent_level`: the level, capped at [`MAX_INDENT_DEPTH`].
#[inline]
fn indent_width(indent_level: isize) -> usize {
    usize::try_from(indent_level).unwrap_or(0).min(MAX_INDENT_DEPTH)
}

#[inline]
fn push_tabs(out: &mut String, indent_level: isize) {
    for _ in 0..indent_width(indent_level) {
        out.push('\t');
    }
}

#[inline]
fn repeat_tabs(indent_level: isize) -> String {
    "\t".repeat(indent_width(indent_level))
}

#[inline]
fn append_newline_if_not_added(out: &mut String, added_newline: bool, indent_level: isize) {
    if added_newline {
        return;
    }
    rtrim_spaces_and_tabs(out);
    out.push('\n');
    push_tabs(out, indent_level);
}

fn decrease_indentation_level(
    out: &mut String,
    indent_types: &mut Vec<IndentType>,
    indent_level: &mut isize,
) {
    indent_types.pop();
    *indent_level -= 1;

    // PHP 8 throws `ValueError` when the level drops below zero right after a newline (as for
    // `a;)`), because it then repeats the tab a negative number of times. This port keeps the text
    // formatted so far and the caller marks the unmatched token (see "Differences from PHP").
    let Ok(level) = usize::try_from(*indent_level) else {
        return;
    };

    // The last line is indented one level deeper than the new level.
    let line_tabs = (level + 1).min(MAX_INDENT_DEPTH);
    let tail_len = line_tabs + 1;
    let bytes = out.as_bytes();
    let tail = if tail_len >= bytes.len() {
        bytes
    } else {
        &bytes[bytes.len() - tail_len..]
    };

    let mut trimmed = tail;
    while trimmed.last() == Some(&b'\t') {
        trimmed = &trimmed[..trimmed.len() - 1];
    }
    if trimmed != b"\n" {
        return;
    }

    let mut rtrim_len = line_tabs;
    while rtrim_len + 2 <= bytes.len() && bytes[bytes.len() - (rtrim_len + 2)] == b'\n' {
        rtrim_len += 1;
    }

    let new_len = out.len().saturating_sub(rtrim_len);
    out.truncate(new_len);
    push_tabs(out, *indent_level);
}

fn collapse_pcre_whitespace(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut in_ws = false;
    for ch in input.chars() {
        if ch.is_ascii() && is_pcre_ws(ch as u8) {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            in_ws = false;
            out.push(ch);
        }
    }
    out
}
