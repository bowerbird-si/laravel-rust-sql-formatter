//! PHP parity conformance tests against `conformance/fixtures/*.json`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use laravel_rust_sql_formatter_core::{
    CliHighlighter, HighlightKey, Highlighter, HtmlHighlighter, MAX_INDENT_DEPTH, NullHighlighter,
    SqlFormatter, Token, TokenType, Tokenizer,
};
use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
struct FixtureFile {
    cases: Vec<FixtureCase>,
}

#[derive(Debug, Deserialize)]
struct FixtureCase {
    id: String,
    #[serde(rename = "fn")]
    func: String,
    args: Value,
    out: Value,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct ExpectedToken {
    #[serde(rename = "type")]
    token_type: u8,
    value: String,
}

fn load_fixture(name: &str) -> FixtureFile {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/fixtures")
        .join(name);
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read fixture {}: {err}", path.display()));
    serde_json::from_str(&raw)
        .unwrap_or_else(|err| panic!("failed to parse fixture {}: {err}", path.display()))
}

fn decode_hex(hex: &str) -> Vec<u8> {
    assert_eq!(hex.len() % 2, 0, "hex string must have even length");
    let mut out = Vec::with_capacity(hex.len() / 2);
    let bytes = hex.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let pair = std::str::from_utf8(&bytes[i..i + 2]).unwrap_or_else(|err| panic!("hex is ASCII: {err}"));
        out.push(u8::from_str_radix(pair, 16).unwrap_or_else(|err| panic!("valid hex byte {pair}: {err}")));
        i += 2;
    }
    out
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

fn build_html_highlighter(args: &Value) -> HtmlHighlighter {
    let use_pre = args.get("use_pre").and_then(Value::as_bool).unwrap_or(true);
    let mut hl = HtmlHighlighter::new().with_use_pre(use_pre);
    if let Some(map) = args.get("html_attributes").and_then(Value::as_object) {
        let pairs: BTreeMap<HighlightKey, String> = map
            .iter()
            .map(|(k, v)| {
                let key =
                    HighlightKey::from_key_str(k).unwrap_or_else(|| panic!("unknown HighlightKey: {k}"));
                let val = v
                    .as_str()
                    .unwrap_or_else(|| panic!("attribute {k} must be a string"));
                (key, val.to_owned())
            })
            .collect();
        hl = hl.with_attributes(pairs);
    }
    hl
}

fn build_cli_highlighter(args: &Value) -> CliHighlighter {
    let mut hl = CliHighlighter::new();
    if let Some(map) = args.get("escape_sequences").and_then(Value::as_object) {
        let pairs: BTreeMap<HighlightKey, String> = map
            .iter()
            .map(|(k, v)| {
                let key =
                    HighlightKey::from_key_str(k).unwrap_or_else(|| panic!("unknown HighlightKey: {k}"));
                let val = v
                    .as_str()
                    .unwrap_or_else(|| panic!("escape sequence {k} must be a string"));
                (key, val.to_owned())
            })
            .collect();
        hl = hl.with_escape_sequences(pairs);
    }
    hl
}

fn build_boxed_highlighter(args: &Value) -> Box<dyn Highlighter + Send + Sync> {
    match args.get("highlighter").and_then(Value::as_str).unwrap_or("null") {
        "null" => Box::new(NullHighlighter::new()),
        "html" => Box::new(build_html_highlighter(args)),
        "cli" => Box::new(build_cli_highlighter(args)),
        other => panic!("unknown highlighter: {other}"),
    }
}

#[test]
fn tokenizer_conformance_matches_php_fixtures() {
    let fixture = load_fixture("tokenizer.json");
    let tokenizer = Tokenizer::new();
    let mut checked = 0usize;

    for case in fixture.cases {
        if case.func != "tokenizer.tokenize" {
            continue;
        }
        let sql = case.args["sql"].as_str().expect("sql string");
        let mut cursor = tokenizer.tokenize(sql);
        let mut actual = Vec::new();
        while let Some(tok) = cursor.next(None) {
            actual.push(ExpectedToken {
                token_type: tok.token_type().as_u8(),
                value: tok.value().to_owned(),
            });
        }
        let expected: Vec<ExpectedToken> =
            serde_json::from_value(case.out["tokens"].clone()).expect("tokens array");
        assert_eq!(actual, expected, "case {} failed", case.id);
        checked += 1;
    }

    assert!(checked >= 20, "expected tokenizer cases, got {checked}");
}

#[test]
fn token_methods_match_php_fixtures() {
    let fixture = load_fixture("tokenizer.json");
    let mut checked = 0usize;

    for case in fixture.cases {
        if case.func != "token.methods" {
            continue;
        }
        let raw_type = u8::try_from(case.args["type"].as_u64().expect("u64")).expect("u8");
        let token_type = TokenType::from_u8(raw_type).expect("valid token type");
        let value = case.args["value"].as_str().expect("value");
        let check_types: Vec<TokenType> = case.args["check_types"]
            .as_array()
            .expect("check_types")
            .iter()
            .map(|v| {
                TokenType::from_u8(u8::try_from(v.as_u64().expect("u64")).expect("u8"))
                    .expect("valid token type")
            })
            .collect();

        let token = Token::new(token_type, value);
        assert_eq!(
            u64::from(token.token_type().as_u8()),
            case.out["type"].as_u64().expect("type"),
            "case {}",
            case.id
        );
        assert_eq!(
            token.value(),
            case.out["value"].as_str().expect("value"),
            "case {}",
            case.id
        );
        assert_eq!(
            token.is_of_type(&check_types),
            case.out["is_of_type"].as_bool().expect("is_of_type"),
            "case {}",
            case.id
        );
        assert_eq!(
            token.has_extra_whitespace(),
            case.out["has_extra_whitespace"]
                .as_bool()
                .expect("has_extra_whitespace"),
            "case {}",
            case.id
        );
        if let Some(new_val) = case.args.get("with_value").and_then(Value::as_str) {
            let replaced = token.with_value(new_val);
            assert_eq!(
                u64::from(replaced.token_type().as_u8()),
                case.out["with_value"]["type"].as_u64().expect("type"),
                "case {}",
                case.id
            );
            assert_eq!(
                replaced.value(),
                case.out["with_value"]["value"].as_str().expect("value"),
                "case {}",
                case.id
            );
        }
        checked += 1;
    }

    assert!(checked >= 2);
}

#[test]
fn cursor_navigation_matches_php_fixtures() {
    let fixture = load_fixture("tokenizer.json");
    let tokenizer = Tokenizer::new();
    let mut checked = 0usize;

    for case in fixture.cases {
        if case.func != "cursor.navigation" {
            continue;
        }
        let sql = case.args["sql"].as_str().expect("sql");
        let mut cursor = tokenizer.tokenize(sql);
        let ops = case.args["ops"].as_array().expect("ops");
        let expected_steps = case.out["steps"].as_array().expect("steps");
        assert_eq!(ops.len(), expected_steps.len(), "case {}", case.id);

        for (step_idx, (op, exp)) in ops.iter().zip(expected_steps.iter()).enumerate() {
            let except = op
                .get("except")
                .and_then(Value::as_u64)
                .map(|v| TokenType::from_u8(u8::try_from(v).expect("u8")).expect("valid token type"));
            let actual = match op["op"].as_str().expect("op") {
                "next" => cursor.next(except).cloned(),
                "previous" => cursor.previous(except).cloned(),
                "sub_next" => cursor.sub_cursor().next(except).cloned(),
                "sub_previous" => cursor.sub_cursor().previous(except).cloned(),
                other => panic!("unknown op {other}"),
            };

            if exp.is_null() {
                assert!(actual.is_none(), "case {} step {step_idx} expected None", case.id);
            } else {
                let tok = actual.unwrap_or_else(|| panic!("case {} step {step_idx} expected Some", case.id));
                let expected: ExpectedToken = serde_json::from_value(exp.clone()).expect("token");
                assert_eq!(
                    ExpectedToken {
                        token_type: tok.token_type().as_u8(),
                        value: tok.value().to_owned(),
                    },
                    expected,
                    "case {} step {step_idx}",
                    case.id
                );
            }
        }
        checked += 1;
    }

    assert!(checked >= 1);
}

/// `conformance/fixtures/differences.json`: the port's output for the cases where it differs from
/// PHP on purpose.
fn load_differences() -> BTreeMap<String, String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance/fixtures/differences.json");
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    let doc: Value =
        serde_json::from_str(&raw).unwrap_or_else(|err| panic!("failed to parse {}: {err}", path.display()));
    doc["cases"]
        .as_array()
        .unwrap_or_else(|| panic!("{} has no cases array", path.display()))
        .iter()
        .map(|entry| {
            let id = entry["id"]
                .as_str()
                .unwrap_or_else(|| panic!("{}: a case has no id", path.display()));
            let output = entry["output"]
                .as_str()
                .unwrap_or_else(|| panic!("{}: case {id} has no output", path.display()));
            (id.to_owned(), output.to_owned())
        })
        .collect()
}

/// The PHP fixture's output, or the port's own where the two differ on purpose.
fn expected_output<'a>(case: &'a FixtureCase, differences: &'a BTreeMap<String, String>) -> &'a str {
    differences.get(&case.id).map_or_else(
        || {
            case.out["output"]
                .as_str()
                .unwrap_or_else(|| panic!("case {} has no output", case.id))
        },
        String::as_str,
    )
}

#[test]
fn every_listed_difference_names_a_case() {
    let differences = load_differences();
    let ids: Vec<String> = [
        "tokenizer.json",
        "format.json",
        "highlight.json",
        "compress.json",
        "highlighters.json",
    ]
    .into_iter()
    .flat_map(|group| load_fixture(group).cases)
    .map(|case| case.id)
    .collect();
    for id in differences.keys() {
        assert!(ids.contains(id), "differences.json names the unknown case {id}");
    }
}

/// PHP's output with every line's indentation capped at [`MAX_INDENT_DEPTH`] indent strings, which is
/// what this port emits (the documented difference `formatter.format_deep_nesting`).
fn cap_indentation(php: &str, indent: &str) -> String {
    if indent.is_empty() {
        return php.to_owned();
    }
    let mut out = String::with_capacity(php.len());
    for (i, line) in php.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let mut rest = line;
        let mut depth = 0usize;
        while let Some(stripped) = rest.strip_prefix(indent) {
            rest = stripped;
            depth += 1;
        }
        out.push_str(&indent.repeat(depth.min(MAX_INDENT_DEPTH)));
        out.push_str(rest);
    }
    out
}

#[test]
fn format_conformance_matches_php_fixtures() {
    let fixture = load_fixture("format.json");
    let differences = load_differences();
    assert!(!fixture.cases.is_empty());
    let mut php_throws = 0usize;
    let mut capped = 0usize;

    for case in fixture.cases {
        let sql = case.args["sql"].as_str().expect("sql");
        let indent = case.args.get("indent").and_then(Value::as_str).unwrap_or("  ");
        let formatter = SqlFormatter::new(build_boxed_highlighter(&case.args));
        let actual = formatter.format_with_indent(sql, indent);

        if let Some(exception) = case.out.get("exception").and_then(Value::as_str) {
            // PHP 8 throws here; the port returns text instead (formatter.format_stray_token_after_statement).
            assert_eq!(exception, "ValueError", "case {}", case.id);
            assert_eq!(
                actual,
                expected_output(&case, &differences),
                "case {} failed",
                case.id
            );
            php_throws += 1;
            continue;
        }

        let expected = case.out["output"].as_str().expect("output");
        if actual != expected {
            assert_eq!(
                actual,
                cap_indentation(expected, indent),
                "case {} failed",
                case.id
            );
            capped += 1;
        }
    }

    assert!(
        php_throws >= 4,
        "expected cases where PHP throws, got {php_throws}"
    );
    assert!(
        capped >= 1,
        "expected a case deeper than MAX_INDENT_DEPTH, got {capped}"
    );
}

#[test]
fn highlight_conformance_matches_php_fixtures() {
    let fixture = load_fixture("highlight.json");
    assert!(!fixture.cases.is_empty());

    for case in fixture.cases {
        let formatter = SqlFormatter::new(build_boxed_highlighter(&case.args));
        if let Some(hex) = case.args.get("sql_hex").and_then(Value::as_str) {
            let input = decode_hex(hex);
            let actual = formatter.highlight_bytes(&input);
            let expected_hex = case.out["output_hex"].as_str().expect("output_hex");
            assert_eq!(encode_hex(&actual), expected_hex, "case {} failed", case.id);
        } else {
            let sql = case.args["sql"].as_str().expect("sql");
            let actual = formatter.highlight(sql);
            let expected = case.out["output"].as_str().expect("output");
            assert_eq!(actual, expected, "case {} failed", case.id);
        }
    }
}

#[test]
fn compress_conformance_matches_php_fixtures() {
    let fixture = load_fixture("compress.json");
    assert!(!fixture.cases.is_empty());
    let formatter = SqlFormatter::plain();

    for case in fixture.cases {
        let sql = case.args["sql"].as_str().expect("sql");
        let actual = formatter.compress(sql);
        let expected = case.out["output"].as_str().expect("output");
        assert_eq!(actual, expected, "case {} failed", case.id);
    }
}

#[test]
fn highlighters_conformance_matches_php_fixtures() {
    let fixture = load_fixture("highlighters.json");
    let differences = load_differences();
    let mut differing = 0usize;
    assert!(!fixture.cases.is_empty());

    for case in fixture.cases {
        let method = case.args["method"].as_str().expect("method");
        if differences.contains_key(&case.id) {
            differing += 1;
        }
        match case.func.as_str() {
            "highlighter.html" => {
                let hl = build_html_highlighter(&case.args);
                match method {
                    "highlight_token" => {
                        let ty = TokenType::from_u8(
                            u8::try_from(case.args["type"].as_u64().expect("u64")).expect("u8"),
                        )
                        .expect("token type");
                        let val = case.args["value"].as_str().expect("value");
                        assert_eq!(
                            hl.highlight_token(ty, val),
                            expected_output(&case, &differences),
                            "case {}",
                            case.id
                        );
                    }
                    "attributes" => {
                        let ty = TokenType::from_u8(
                            u8::try_from(case.args["type"].as_u64().expect("u64")).expect("u8"),
                        )
                        .expect("token type");
                        assert_eq!(hl.attributes(ty), case.out["output"].as_str(), "case {}", case.id);
                    }
                    "highlight_error" => {
                        let val = case.args["value"].as_str().expect("value");
                        assert_eq!(
                            hl.highlight_error(val),
                            expected_output(&case, &differences),
                            "case {}",
                            case.id
                        );
                    }
                    "highlight_error_message" => {
                        let val = case.args["value"].as_str().expect("value");
                        assert_eq!(
                            hl.highlight_error_message(val),
                            expected_output(&case, &differences),
                            "case {}",
                            case.id
                        );
                    }
                    "output" => {
                        let val = case.args["value"].as_str().expect("value");
                        assert_eq!(
                            hl.output(val),
                            expected_output(&case, &differences),
                            "case {}",
                            case.id
                        );
                    }
                    other => panic!("unknown method {other}"),
                }
            }
            "highlighter.cli" => {
                let hl = build_cli_highlighter(&case.args);
                match method {
                    "highlight_token" => {
                        let ty = TokenType::from_u8(
                            u8::try_from(case.args["type"].as_u64().expect("u64")).expect("u8"),
                        )
                        .expect("token type");
                        let val = case.args["value"].as_str().expect("value");
                        assert_eq!(
                            hl.highlight_token(ty, val),
                            expected_output(&case, &differences),
                            "case {}",
                            case.id
                        );
                    }
                    "highlight_error" => {
                        let val = case.args["value"].as_str().expect("value");
                        assert_eq!(
                            hl.highlight_error(val),
                            expected_output(&case, &differences),
                            "case {}",
                            case.id
                        );
                    }
                    "highlight_error_message" => {
                        let val = case.args["value"].as_str().expect("value");
                        assert_eq!(
                            hl.highlight_error_message(val),
                            expected_output(&case, &differences),
                            "case {}",
                            case.id
                        );
                    }
                    "output" => {
                        let val = case.args["value"].as_str().expect("value");
                        assert_eq!(
                            hl.output(val),
                            expected_output(&case, &differences),
                            "case {}",
                            case.id
                        );
                    }
                    other => panic!("unknown method {other}"),
                }
            }
            "highlighter.null" => {
                let hl = NullHighlighter::new();
                match method {
                    "highlight_token" => {
                        let ty = TokenType::from_u8(
                            u8::try_from(case.args["type"].as_u64().expect("u64")).expect("u8"),
                        )
                        .expect("token type");
                        let val = case.args["value"].as_str().expect("value");
                        assert_eq!(
                            hl.highlight_token(ty, val),
                            expected_output(&case, &differences),
                            "case {}",
                            case.id
                        );
                    }
                    "highlight_error" => {
                        let val = case.args["value"].as_str().expect("value");
                        assert_eq!(
                            hl.highlight_error(val),
                            expected_output(&case, &differences),
                            "case {}",
                            case.id
                        );
                    }
                    "highlight_error_message" => {
                        let val = case.args["value"].as_str().expect("value");
                        assert_eq!(
                            hl.highlight_error_message(val),
                            expected_output(&case, &differences),
                            "case {}",
                            case.id
                        );
                    }
                    "output" => {
                        let val = case.args["value"].as_str().expect("value");
                        assert_eq!(
                            hl.output(val),
                            expected_output(&case, &differences),
                            "case {}",
                            case.id
                        );
                    }
                    other => panic!("unknown method {other}"),
                }
            }
            other => panic!("unknown func {other}"),
        }
    }

    assert!(
        differing >= 2,
        "expected cases where the port escapes a value PHP passes through, got {differing}"
    );
}

struct BracketHighlighter;

impl Highlighter for BracketHighlighter {
    fn highlight_token(&self, token_type: TokenType, value: &str) -> String {
        if token_type == TokenType::ReservedToplevel {
            format!("[KW:{value}]")
        } else {
            value.to_owned()
        }
    }

    fn highlight_error(&self, value: &str) -> String {
        format!("[ERR:{value}]")
    }

    fn highlight_error_message(&self, value: &str) -> String {
        format!(" [MSG:{value}]")
    }

    fn output(&self, string: &str) -> String {
        format!("<<{string}>>")
    }
}

#[test]
fn custom_highlighter_trait_works() {
    let formatter = SqlFormatter::new(BracketHighlighter);
    assert_eq!(
        formatter.highlight("SELECT id FROM orders"),
        "<<[KW:SELECT] id [KW:FROM] orders>>"
    );
    assert_eq!(
        formatter.format("SELECT (1"),
        "<<[KW:SELECT]\n  (\n    1 [MSG:WARNING: unclosed parentheses or section]>>"
    );
}
