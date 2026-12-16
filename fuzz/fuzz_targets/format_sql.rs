#![no_main]

use laravel_rust_sql_formatter_core::{SqlFormatter, Tokenizer};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // Cap fuzz input at 64 KiB so the fuzzer explores structure instead of giant allocations.
    if data.len() > 65_536 {
        return;
    }

    let html = SqlFormatter::html();
    let _ = html.highlight_bytes(data);

    if let Ok(sql) = std::str::from_utf8(data) {
        let tokenizer = Tokenizer::new();
        let _ = tokenizer.tokenize(sql);

        let plain = SqlFormatter::plain();
        let _ = plain.format(sql);
        let _ = plain.compress(sql);

        let _ = html.format(sql);
        let _ = html.highlight(sql);

        let cli = SqlFormatter::cli();
        let _ = cli.format(sql);
        let _ = cli.highlight(sql);
    }
});
