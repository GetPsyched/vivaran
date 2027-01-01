//! The public entry point. All values are invented.

use vivaran::{Error, ParseOptions, parse};

#[path = "support/xls.rs"]
mod xls;

use xls::{Value, Workbook};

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
