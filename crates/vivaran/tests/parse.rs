//! The public entry point. All values are invented.

use vivaran::model::CheckStatus;
use vivaran::{Error, ParseOptions, parse};

#[path = "support/xls.rs"]
mod xls;

use xls::{Value, Workbook};

/// The fixtures start after decoding, so this covers a whole file.
#[test]
fn a_supported_statement_is_parsed() {
    let input = Workbook::from_fixture(include_str!(
        "../../../fixtures/in.hdfc_bank.account/xls-2026-01/normal/grid.json"
    ))
    .build();
    let statement = parse(&input, &ParseOptions::default()).unwrap();
    assert_eq!(statement.parser.id, "in.hdfc_bank.account");
    assert_eq!(statement.body.transaction_count(), 4);
    assert_eq!(statement.checks.len(), 6);
    for check in &statement.checks {
        assert_eq!(check.status, CheckStatus::Verified, "{}", check.name);
    }
    assert_eq!(statement.leftovers, []);
}

#[test]
fn an_unknown_statement_is_refused() {
    let input = Workbook::new()
        .sheet("S", vec![(0, 0, Value::Text("Example"))])
        .build();
    let result = parse(&input, &ParseOptions::default());
    assert_eq!(result, Err(Error::UnsupportedLayout));
}

#[test]
fn errors_say_where_but_not_what() {
    let input = Workbook::new()
        .sheet("PRIVATE", vec![(2, 0, Value::Date(-987_654.0))])
        .build();
    let error = parse(&input, &ParseOptions::default()).unwrap_err();
    assert_eq!(error.to_string(), "expected a valid date at sheet 1, row 3");
    assert!(!format!("{error:?}").contains("987"));
    assert!(!format!("{error:?}").contains("PRIVATE"));
}
