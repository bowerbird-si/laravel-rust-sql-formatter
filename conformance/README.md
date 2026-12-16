# Conformance

PHP is the oracle. The pinned PHP project in `php/` runs every case in `cases/` through
`doctrine/sql-formatter` 1.5.4 and writes the results to `fixtures/`. Both the Rust and Go ports
test their implementations against these committed fixtures.

```text
conformance/
├── cases/       inputs, one case per call or scenario, each with a stable id
├── php/         the Composer project that pins doctrine/sql-formatter 1.5.4
├── fixtures/    PHP's output, generated and committed, with provenance
└── generate.sh  the regeneration command named in parity.toml
```

## Case counting rule

`[fixtures] count` in `parity.toml` is the total number of entries in the `cases` array across all
`conformance/fixtures/*.json` files.

## Fixture groups

- `tokenizer.json` — `Tokenizer::tokenize()`, `Token` methods, and `Cursor` navigation
- `format.json` — `SqlFormatter::format()` across `NullHighlighter`, `HtmlHighlighter`, and `CliHighlighter`
- `highlight.json` — `SqlFormatter::highlight()`, HTML entity escaping, and invalid UTF-8 byte inputs (`sql_hex` / `output_hex`)
- `compress.json` — `SqlFormatter::compress()` comment stripping and whitespace collapsing
- `highlighters.json` — direct `HtmlHighlighter`, `CliHighlighter`, and `NullHighlighter` method checks

## Regenerate and check

Regenerate in the pinned image (`[environment] image` in `parity.toml`), then compare:

```sh
scripts/kit parity regenerate
scripts/kit parity check     # fails if the committed fixtures differ from what PHP generates
```

Never edit a fixture by hand. The `php-parity` skill describes cases, diffs, and differences from PHP.
