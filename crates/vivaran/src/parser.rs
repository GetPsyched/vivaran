//! What a parser is, the list of them, and how one is chosen.

use jiff::civil::DateTime;

use crate::error::{Error, Result};
use crate::grid::Grid;
use crate::model::{
    self, Body, Customer, Detail, Leftover, Location, Period, SCHEMA_VERSION, Statement,
};
use crate::verify;

/// Every layout that Vivaran supports. Add a parser with `entry::<P>()`.
pub static REGISTRY: &[Entry] = &[];

/// One layout of one statement.
#[cfg_attr(not(test), expect(dead_code, reason = "no layout is supported yet"))]
pub trait StatementParser {
    type Body: Into<Body>;

    const INFO: ParserInfo;

    /// Whether the content shows this layout. Must not match any other.
    fn detect(grid: &Grid) -> bool;

    /// Called only after [`detect`](Self::detect) returns true.
    fn parse(grid: &Grid) -> Result<(Self::Body, Parsed)>;
}

/// See [`model::ParserInfo`]. This one can be a constant.
#[derive(Debug, Clone, Copy)]
pub struct ParserInfo {
    pub id: &'static str,
    pub layout: &'static str,
    pub revision: u32,
}

impl From<ParserInfo> for model::ParserInfo {
    fn from(info: ParserInfo) -> Self {
        Self {
            id: info.id.to_owned(),
            layout: info.layout.to_owned(),
            revision: info.revision,
        }
    }
}

/// What a parser found besides the body. Shared code adds the hash, the versions and the checks.
pub struct Parsed {
    /// Where each transaction in the body was, in the same order.
    pub transaction_locations: Vec<Location>,
    pub institution: String,
    pub generated_at: Option<DateTime>,
    pub period: Option<Period>,
    pub holders: Vec<String>,
    pub customer: Customer,
    pub details: Vec<Detail>,
    pub warnings: Vec<String>,
    pub leftovers: Vec<Leftover>,
}

/// A [`StatementParser`] as a value, since the trait can't be a `dyn` object.
pub struct Entry {
    info: ParserInfo,
    detect: fn(&Grid) -> bool,
    parse: fn(&Grid) -> Result<(Body, Parsed)>,
}

#[cfg_attr(not(test), expect(dead_code, reason = "no layout is supported yet"))]
pub const fn entry<P: StatementParser>() -> Entry {
    Entry {
        info: P::INFO,
        detect: P::detect,
        parse: |grid| {
            let (body, parsed) = P::parse(grid)?;
            Ok((body.into(), parsed))
        },
    }
}

pub fn parse(registry: &[Entry], grid: &Grid, source_sha256: String) -> Result<Statement> {
    let entry = detect(registry, grid)?;
    let (body, parsed) = (entry.parse)(grid)?;
    let checks = verify::verify(&body, &parsed.transaction_locations)?;
    Ok(Statement {
        schema_version: SCHEMA_VERSION,
        vivaran_version: env!("CARGO_PKG_VERSION").to_owned(),
        parser: entry.info.into(),
        source_sha256,
        institution: parsed.institution,
        generated_at: parsed.generated_at,
        period: parsed.period,
        holders: parsed.holders,
        customer: parsed.customer,
        body,
        details: parsed.details,
        checks,
        warnings: parsed.warnings,
        leftovers: parsed.leftovers,
    })
}

fn detect<'a>(registry: &'a [Entry], grid: &Grid) -> Result<&'a Entry> {
    let matches: Vec<&Entry> = registry.iter().filter(|e| (e.detect)(grid)).collect();
    match matches[..] {
        [] => Err(Error::UnsupportedLayout),
        [entry] => Ok(entry),
        _ => Err(Error::AmbiguousLayout {
            layouts: matches
                .iter()
                .map(|e| format!("{}/{}", e.info.id, e.info.layout))
                .collect(),
        }),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::grid::{Cell, Row, Sheet};
    use crate::model::{CheckStatus, DepositAccount};

    /// Recognises a sheet whose first cell is "Example A", and reads nothing.
    pub struct ExampleA;

    impl StatementParser for ExampleA {
        type Body = DepositAccount;

        const INFO: ParserInfo = ParserInfo {
            id: "in.example_a.account",
            layout: "xls-2026-12",
            revision: 1,
        };

        fn detect(grid: &Grid) -> bool {
            first_cell(grid).is_some_and(|text| text.starts_with("Example A"))
        }

        fn parse(grid: &Grid) -> Result<(DepositAccount, Parsed)> {
            let body = DepositAccount {
                account_number: None,
                status: None,
                opened_on: None,
                nomination: None,
                branch: None,
                currency: "INR".to_owned(),
                opening_balance: None,
                closing_balance: None,
                overdraft_limit: None,
                total_debits: None,
                total_credits: None,
                debit_count: None,
                credit_count: None,
                transactions: vec![],
            };
            let parsed = Parsed {
                transaction_locations: vec![],
                institution: "Example A".to_owned(),
                generated_at: None,
                period: None,
                holders: vec![],
                customer: Customer::default(),
                details: vec![Detail {
                    label: None,
                    value: "an invented detail".to_owned(),
                }],
                warnings: vec!["an invented warning".to_owned()],
                leftovers: vec![Leftover {
                    text: first_cell(grid).unwrap_or_default().to_owned(),
                    location: Location::SheetRow { sheet: 1, row: 1 },
                }],
            };
            Ok((body, parsed))
        }
    }

    /// Recognises any sheet that mentions "B", so it can overlap with
    /// [`ExampleA`].
    struct ExampleB;

    impl StatementParser for ExampleB {
        type Body = DepositAccount;

        const INFO: ParserInfo = ParserInfo {
            id: "in.example_b.account",
            layout: "xls-2026-11",
            revision: 1,
        };

        fn detect(grid: &Grid) -> bool {
            first_cell(grid).is_some_and(|text| text.contains('B'))
        }

        fn parse(_: &Grid) -> Result<(DepositAccount, Parsed)> {
            Err(Error::UnexpectedValue {
                expected: "an invented value",
                location: None,
            })
        }
    }

    static EXAMPLES: &[Entry] = &[entry::<ExampleA>(), entry::<ExampleB>()];

    fn first_cell(grid: &Grid) -> Option<&str> {
        match grid.sheets.first()?.rows.first()?.cells.first()? {
            Some(Cell::Text(text)) => Some(text),
            _ => None,
        }
    }

    fn parse_text(text: &str) -> Result<Statement> {
        let grid = Grid {
            sheets: vec![Sheet {
                name: "S".to_owned(),
                rows: vec![Row {
                    row: 1,
                    cells: vec![Some(Cell::Text(text.to_owned()))],
                }],
            }],
        };
        parse(EXAMPLES, &grid, "00".to_owned())
    }

    #[test]
    fn the_only_match_is_used_and_the_envelope_is_filled_in() {
        let statement = parse_text("Example A").unwrap();
        assert_eq!(statement.schema_version, 1);
        assert_eq!(statement.vivaran_version, env!("CARGO_PKG_VERSION"));
        assert_eq!(statement.parser, ExampleA::INFO.into());
        assert_eq!(statement.source_sha256, "00");
        assert_eq!(statement.institution, "Example A");
        assert!(matches!(statement.body, Body::DepositAccount(_)));
        assert_eq!(statement.details[0].value, "an invented detail");
        assert_eq!(statement.warnings, ["an invented warning"]);
        assert_eq!(statement.leftovers[0].text, "Example A");
        assert!(!statement.checks.is_empty());
        assert!(
            statement
                .checks
                .iter()
                .all(|check| check.status == CheckStatus::Unverifiable)
        );
    }

    #[test]
    fn no_match_is_refused() {
        assert_eq!(parse_text("Something else"), Err(Error::UnsupportedLayout));
    }

    #[test]
    fn several_matches_are_refused() {
        let error = parse_text("Example A and B").unwrap_err();
        assert_eq!(
            error.to_string(),
            "more than one parser recognises this statement: \
             in.example_a.account/xls-2026-12, in.example_b.account/xls-2026-11"
        );
    }

    #[test]
    fn a_parser_error_is_returned() {
        let error = parse_text("B").unwrap_err();
        assert_eq!(error.to_string(), "expected an invented value");
    }
}
