//! Linear-time SQL tokenizer matching `Doctrine\SqlFormatter\Tokenizer`.
//!
//! Source: `doctrine/sql-formatter` 1.5.4 (commit `9563949f5cd3bd12a17d12fb980528bc141c5806`), MIT License.

use crate::cursor::Cursor;
use crate::keywords::{FUNCTIONS, RESERVED, RESERVED_NEWLINE, RESERVED_TOPLEVEL};
use crate::token::{Token, TokenType};

/// Linear-time SQL tokenizer producing a [`Cursor`] over [`Token`]s.
///
/// Tokenizing, formatting and compressing require valid UTF-8. For raw bytes use
/// [`crate::SqlFormatter::highlight_bytes`].
///
/// Mirrors `Doctrine\SqlFormatter\Tokenizer` while using a hand-written byte scanner with
/// guaranteed O(n) runtime and no regex backtracking.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tokenizer;

impl Tokenizer {
    /// Creates a new [`Tokenizer`].
    #[must_use]
    pub const fn new() -> Self {
        Self
    }

    /// Tokenizes a SQL string into a [`Cursor`] (`Tokenizer::tokenize()` in PHP).
    #[must_use]
    pub fn tokenize(&self, sql: &str) -> Cursor {
        let spans = tokenize_spans(sql.as_bytes());
        let mut tokens = Vec::with_capacity(spans.len());
        for (token_type, start, end) in spans {
            if let Some(slice) = sql.get(start..end) {
                tokens.push(Token::new(token_type, slice));
            }
        }
        Cursor::new(tokens)
    }
}

/// Tokenizes raw bytes into `(TokenType, start, end)` byte spans in linear time.
#[must_use]
pub(crate) fn tokenize_spans(bytes: &[u8]) -> Vec<(TokenType, usize, usize)> {
    let n = bytes.len();
    let mut spans = Vec::new();
    let mut offset = 0;

    while offset < n {
        let b = bytes[offset];

        // 1. Whitespace: \s+ (ASCII: space, \t, \n, \x0b, \x0c, \r)
        if is_pcre_ws(b) {
            let mut end = offset + 1;
            while end < n && is_pcre_ws(bytes[end]) {
                end += 1;
            }
            spans.push((TokenType::Whitespace, offset, end));
            offset = end;
            continue;
        }

        // 2. Single-line comment: (?:--|#(?!>))[^\n]*+
        if (b == b'-' && bytes.get(offset + 1) == Some(&b'-'))
            || (b == b'#' && bytes.get(offset + 1) != Some(&b'>'))
        {
            let mut end = if b == b'-' { offset + 2 } else { offset + 1 };
            while end < n && bytes[end] != b'\n' {
                end += 1;
            }
            spans.push((TokenType::Comment, offset, end));
            offset = end;
            continue;
        }

        // 3. Block comment: /\*(?:[^*]+|\*(?!/))*+(?:\*|$)(?:/|$)
        if b == b'/' && bytes.get(offset + 1) == Some(&b'*') {
            let mut end = offset + 2;
            while end < n {
                if bytes[end] == b'*' && bytes.get(end + 1) == Some(&b'/') {
                    end += 2;
                    break;
                }
                end += 1;
            }
            spans.push((TokenType::BlockComment, offset, end));
            offset = end;
            continue;
        }

        // 4. Backtick or SQL Server bracket quote
        if b == b'`' || b == b'[' {
            let end = scan_backtick_or_bracket(bytes, offset);
            spans.push((TokenType::BacktickQuote, offset, end));
            offset = end;
            continue;
        }

        // 5. Single or double quoted string
        if b == b'\'' || b == b'"' {
            let end = scan_quote(bytes, offset);
            spans.push((TokenType::Quote, offset, end));
            offset = end;
            continue;
        }

        // 6. Variable: [@:](?:[\w.$]++|backtick_quote|quote)
        if (b == b'@' || b == b':')
            && let Some(end) = try_scan_variable(bytes, offset)
        {
            spans.push((TokenType::Variable, offset, end));
            offset = end;
            continue;
        }

        // 7. Number: decimal integer or float followed by delimiter or EOF.
        // Note: upstream uppercases input before matching `0x`/`0b` without `/i`, so `0x...` and
        // `0b...` never match NUMBER in doctrine/sql-formatter 1.5.4 and tokenize as WORD.
        if b.is_ascii_digit()
            && let Some(end) = try_scan_number(bytes, offset)
        {
            spans.push((TokenType::Number, offset, end));
            offset = end;
            continue;
        }

        // 8. Boundary
        if let Some(len) = match_boundary_at(bytes, offset) {
            spans.push((TokenType::Boundary, offset, offset + len));
            offset += len;
            continue;
        }

        // 9–11. Reserved keywords and SQL functions
        let preceded_by_dot = offset > 0 && bytes[offset - 1] == b'.';

        if !preceded_by_dot && let Some(end) = try_scan_reserved_toplevel(bytes, offset) {
            spans.push((TokenType::ReservedToplevel, offset, end));
            offset = end;
            continue;
        }

        if !preceded_by_dot && let Some(end) = try_scan_reserved_newline(bytes, offset) {
            spans.push((TokenType::ReservedNewline, offset, end));
            offset = end;
            continue;
        }

        if let Some(end) = try_scan_reserved_or_function(bytes, offset, preceded_by_dot) {
            spans.push((TokenType::Reserved, offset, end));
            offset = end;
            continue;
        }

        // 12. Word: .*?(?=$|\s|["'`]|<boundaries>)
        let mut end = offset + 1;
        while end < n && !is_word_or_number_delim(bytes, end) {
            end += 1;
        }
        spans.push((TokenType::Word, offset, end));
        offset = end;
    }

    spans
}

/// PCRE2 `\s` without `/u`: HT, LF, VT, FF, CR, SPACE.
#[inline]
pub(crate) const fn is_pcre_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// PCRE2 `\w` without `/u`: ASCII alphanumerics and `_`.
#[inline]
const fn is_pcre_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Matches the longest boundary at `pos`, mirroring `Tokenizer::$boundaries`.
#[inline]
fn match_boundary_at(bytes: &[u8], pos: usize) -> Option<usize> {
    let b = *bytes.get(pos)?;
    match b {
        b':' => {
            if bytes.get(pos + 1) == Some(&b':') {
                Some(2)
            } else {
                Some(1)
            }
        }
        b'~' => {
            if bytes.get(pos + 1) == Some(&b'*') {
                Some(2)
            } else {
                None
            }
        }
        b',' | b';' | b')' | b'(' | b'.' | b'=' | b'<' | b'>' | b'+' | b'-' | b'*' | b'/' | b'!' | b'^'
        | b'%' | b'|' | b'&' | b'#' => Some(1),
        _ => None,
    }
}

#[inline]
fn is_keyword_delim_or_end(bytes: &[u8], pos: usize) -> bool {
    pos >= bytes.len() || is_pcre_ws(bytes[pos]) || match_boundary_at(bytes, pos).is_some()
}

#[inline]
fn is_word_or_number_delim(bytes: &[u8], pos: usize) -> bool {
    pos >= bytes.len()
        || is_pcre_ws(bytes[pos])
        || matches!(bytes[pos], b'"' | b'\'' | b'`')
        || match_boundary_at(bytes, pos).is_some()
}

fn scan_backtick_or_bracket(bytes: &[u8], offset: usize) -> usize {
    let close = if bytes[offset] == b'`' { b'`' } else { b']' };
    let n = bytes.len();
    let mut i = offset + 1;
    while i < n {
        if bytes[i] == close {
            if bytes.get(i + 1) == Some(&close) {
                i += 2;
                continue;
            }
            return closing_end(bytes, i);
        }
        i += 1;
    }
    n
}

/// Gives the end of a quoted token whose closing delimiter is at `close_at`.
///
/// In the upstream patterns the loop alternative `` `(?:`|$) `` (and `'`, `"`, `]`) also takes a
/// closing delimiter that is followed by `$`, and `$` matches before a final newline. The loop then
/// reads that newline as ordinary content, so `"a"\n` is one quote token that includes the newline.
fn closing_end(bytes: &[u8], close_at: usize) -> usize {
    if bytes.get(close_at + 2).is_none() && bytes.get(close_at + 1) == Some(&b'\n') {
        bytes.len()
    } else {
        close_at + 1
    }
}

fn scan_quote(bytes: &[u8], offset: usize) -> usize {
    let quote = bytes[offset];
    let n = bytes.len();
    let mut i = offset + 1;
    while i < n {
        let b = bytes[i];
        if b == b'\\' {
            i = (i + 2).min(n);
            continue;
        }
        if b == quote {
            if bytes.get(i + 1) == Some(&quote) {
                i += 2;
                continue;
            }
            return closing_end(bytes, i);
        }
        i += 1;
    }
    n
}

fn try_scan_variable(bytes: &[u8], offset: usize) -> Option<usize> {
    let next = *bytes.get(offset + 1)?;
    if is_pcre_word(next) || next == b'.' || next == b'$' {
        let mut end = offset + 2;
        while end < bytes.len() && (is_pcre_word(bytes[end]) || bytes[end] == b'.' || bytes[end] == b'$') {
            end += 1;
        }
        return Some(end);
    }
    if next == b'`' || next == b'[' {
        return Some(scan_backtick_or_bracket(bytes, offset + 1));
    }
    if next == b'\'' || next == b'"' {
        return Some(scan_quote(bytes, offset + 1));
    }
    None
}

/// Scans `\d+(?:\.\d+)?` followed by the upstream lookahead. The fractional part is optional and not
/// possessive, so `1.5x` gives up `.5` and matches `1`.
fn try_scan_number(bytes: &[u8], offset: usize) -> Option<usize> {
    let n = bytes.len();
    let mut int_end = offset + 1;
    while int_end < n && bytes[int_end].is_ascii_digit() {
        int_end += 1;
    }
    if bytes.get(int_end) == Some(&b'.') && bytes.get(int_end + 1).is_some_and(u8::is_ascii_digit) {
        let mut end = int_end + 2;
        while end < n && bytes[end].is_ascii_digit() {
            end += 1;
        }
        if is_number_end(bytes, end) {
            return Some(end);
        }
    }
    if is_number_end(bytes, int_end) {
        Some(int_end)
    } else {
        None
    }
}

/// The NUMBER lookahead `(?=$|\s|"'`|<boundaries>)`. Upstream wrote `"'`` without the brackets of a
/// character class, so it matches the literal three bytes `"'`` and a lone quote does not end a
/// number.
fn is_number_end(bytes: &[u8], pos: usize) -> bool {
    pos >= bytes.len()
        || is_pcre_ws(bytes[pos])
        || (bytes.get(pos) == Some(&b'"')
            && bytes.get(pos + 1) == Some(&b'\'')
            && bytes.get(pos + 2) == Some(&b'`'))
        || match_boundary_at(bytes, pos).is_some()
}

/// Scans an ASCII identifier word `[A-Za-z0-9_]+` starting at `offset` and copies its uppercase
/// bytes into `buf`. Returns `(end_offset, word_len)` or `None` if empty or longer than `buf`.
fn scan_upper_word(bytes: &[u8], offset: usize, buf: &mut [u8; 40]) -> Option<(usize, usize)> {
    let n = bytes.len();
    let mut i = offset;
    let mut len = 0;
    while i < n && is_pcre_word(bytes[i]) {
        if len >= buf.len() {
            return None;
        }
        buf[len] = bytes[i].to_ascii_uppercase();
        len += 1;
        i += 1;
    }
    if len == 0 { None } else { Some((i, len)) }
}

/// Advances across one or more PCRE whitespace bytes, returning the position of the first
/// non-whitespace byte, or `None` if there is no whitespace at `pos`.
fn skip_ws_required(bytes: &[u8], pos: usize) -> Option<usize> {
    if pos >= bytes.len() || !is_pcre_ws(bytes[pos]) {
        return None;
    }
    let mut i = pos + 1;
    while i < bytes.len() && is_pcre_ws(bytes[i]) {
        i += 1;
    }
    Some(i)
}

/// Checks if `bytes[pos..]` matches `expected_upper` followed by a keyword delimiter or EOF.
fn match_word_then_delim(bytes: &[u8], pos: usize, expected_upper: &[u8]) -> Option<usize> {
    let end = pos + expected_upper.len();
    if !word_matches(bytes, pos, expected_upper) {
        return None;
    }
    if is_keyword_delim_or_end(bytes, end) {
        Some(end)
    } else {
        None
    }
}

/// Checks if `bytes[pos..]` starts with `expected_upper`, ASCII case-insensitively.
fn word_matches(bytes: &[u8], pos: usize, expected_upper: &[u8]) -> bool {
    let end = pos + expected_upper.len();
    end <= bytes.len() && bytes[pos..end].eq_ignore_ascii_case(expected_upper)
}

fn contains_sorted(list: &[&str], upper: &str) -> bool {
    list.binary_search(&upper).is_ok()
}

fn try_scan_reserved_toplevel(bytes: &[u8], offset: usize) -> Option<usize> {
    let mut buf = [0u8; 40];
    let (word_end, word_len) = scan_upper_word(bytes, offset, &mut buf)?;
    let word = std::str::from_utf8(&buf[..word_len]).ok()?;

    // The two-word top-level keywords: ALTER TABLE, DELETE FROM, GROUP BY, ORDER BY,
    // PARTITION BY and UNION ALL.
    let multi_second: Option<&[u8]> = match word {
        "ALTER" => Some(b"TABLE"),
        "DELETE" => Some(b"FROM"),
        "GROUP" => Some(b"BY"),
        "ORDER" => Some(b"BY"),
        "PARTITION" => Some(b"BY"),
        "UNION" => Some(b"ALL"),
        _ => None,
    };

    // Upstream builds `UNION(?>\s+ALL|)` with an atomic group. When the second word is there but
    // fails its lookahead (`UNION ALLx`), the match does not fall back to the head alone, which
    // then matches as a plain reserved word. Without the second word (`UNION SELECT`) the group
    // matches nothing and the head is a top-level word of its own.
    if let Some(second) = multi_second
        && let Some(next_pos) = skip_ws_required(bytes, word_end)
        && word_matches(bytes, next_pos, second)
    {
        return match_word_then_delim(bytes, next_pos, second);
    }

    if !is_keyword_delim_or_end(bytes, word_end) {
        return None;
    }

    // Lookbehind `(?<!\.|\sCHARACTER\s(?=SET\s))`
    if word == "SET"
        && bytes.get(word_end).is_some_and(|&b| is_pcre_ws(b))
        && offset >= 11
        && is_pcre_ws(bytes[offset - 1])
        && bytes[offset - 10..offset - 1].eq_ignore_ascii_case(b"CHARACTER")
        && is_pcre_ws(bytes[offset - 11])
    {
        return None;
    }

    if contains_sorted(RESERVED_TOPLEVEL, word) {
        Some(word_end)
    } else {
        None
    }
}

fn try_scan_reserved_newline(bytes: &[u8], offset: usize) -> Option<usize> {
    let mut buf = [0u8; 40];
    let (word_end, word_len) = scan_upper_word(bytes, offset, &mut buf)?;
    let word = std::str::from_utf8(&buf[..word_len]).ok()?;

    // Multi-word newline keywords: INNER JOIN, LEFT OUTER JOIN, LEFT JOIN, OUTER JOIN,
    // RIGHT OUTER JOIN, RIGHT JOIN. The upstream regex is `LEFT\s+(?>JOIN|OUTER\s+JOIN)`: the
    // group is atomic, so once whitespace follows the head only a complete second word matches.
    // `JOIN` comes first there, so `LEFT JOINX` does not fall back to `OUTER\s+JOIN` either.
    if matches!(word, "LEFT" | "RIGHT")
        && let Some(pos2) = skip_ws_required(bytes, word_end)
    {
        if pos2 + 4 <= bytes.len() && bytes[pos2..pos2 + 4].eq_ignore_ascii_case(b"JOIN") {
            return match_word_then_delim(bytes, pos2, b"JOIN");
        }
        if pos2 + 5 <= bytes.len()
            && bytes[pos2..pos2 + 5].eq_ignore_ascii_case(b"OUTER")
            && let Some(pos3) = skip_ws_required(bytes, pos2 + 5)
        {
            return match_word_then_delim(bytes, pos3, b"JOIN");
        }
        return None;
    }
    if matches!(word, "INNER" | "OUTER")
        && let Some(pos2) = skip_ws_required(bytes, word_end)
    {
        return match_word_then_delim(bytes, pos2, b"JOIN");
    }

    if is_keyword_delim_or_end(bytes, word_end) && contains_sorted(RESERVED_NEWLINE, word) {
        Some(word_end)
    } else {
        None
    }
}

fn try_scan_reserved_or_function(bytes: &[u8], offset: usize, preceded_by_dot: bool) -> Option<usize> {
    let mut buf = [0u8; 40];
    let (word_end, word_len) = scan_upper_word(bytes, offset, &mut buf)?;
    let word = std::str::from_utf8(&buf[..word_len]).ok()?;

    // Branch 1: reserved keyword (disallowed immediately after `.`)
    if !preceded_by_dot && is_keyword_delim_or_end(bytes, word_end) && contains_sorted(RESERVED, word) {
        return Some(word_end);
    }

    // Branch 2: SQL function followed by `\s*(` (upstream does not apply `(?<!\.)` here)
    if contains_sorted(FUNCTIONS, word) {
        let mut p = word_end;
        while p < bytes.len() && is_pcre_ws(bytes[p]) {
            p += 1;
        }
        if bytes.get(p) == Some(&b'(') {
            return Some(word_end);
        }
    }

    None
}
