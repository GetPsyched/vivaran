//! The public way to mask a file. All values are invented.

#![cfg(feature = "redact")]

use vivaran::redact::{Hidden, redact};
use vivaran::{Error, ParseOptions, parse};

#[path = "support/xls.rs"]
mod xls;

use xls::{Value, Workbook};

#[test]
fn a_file_that_no_parser_knows_is_masked() {
    let input = Workbook::new()
        .sheet(
            "Sheet 7",
            vec![
                (0, 0, Value::Text("Asha Example 4821")),
                (2, 1, Value::Text("From 01/04/2026")),
            ],
        )
        .build();
    let options = ParseOptions::default();
    assert_eq!(parse(&input, &options), Err(Error::UnsupportedLayout));

    let mut hidden = Hidden::default();
    hidden.add("asha");
    let redacted = redact(&input, &options, &hidden).unwrap();
    assert_eq!(
        redacted.json,
        "{\"sheets\":[\n\
         {\"name\":\"Sheet 9\",\"rows\":[\n\
         {\"row\":1,\"cells\":[{\"text\":\"Xxxx Example 9999\"}]},\n\
         {\"row\":3,\"cells\":[null,{\"text\":\"From 01/04/2026\"}]}\n\
         ]}\n\
         ]}\n"
    );
    assert_eq!(
        redacted.readable,
        ["Sheet", "Example", "From", "01/04/2026"]
    );
}

#[test]
fn a_file_that_cannot_be_decoded_is_an_error() {
    let result = redact(b"%PDF", &ParseOptions::default(), &Hidden::default());
    assert_eq!(
        result.err(),
        Some(Error::UnsupportedFormat { found: "a PDF" })
    );
}
