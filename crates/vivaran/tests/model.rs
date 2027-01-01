//! Pins the JSON shape that callers depend on. All values are invented.

use serde_json::{Value, json};
use vivaran::Statement;
use vivaran::jiff::civil::Date;
use vivaran::model::{Body, CheckName};
use vivaran::rust_decimal::Decimal;

fn full_statement() -> Value {
    json!({
        "schema_version": 1,
        "vivaran_version": "0.0.0",
        "parser": { "id": "in.example_bank.account", "layout": "xls-2026-12", "revision": 1 },
        "source_sha256": "00",
        "institution": "Example Bank",
        "generated_at": "2026-05-01T10:30:00",
        "period": { "start": "2026-04-01", "end": "2026-04-30" },
        "holders": ["A Person"],
        "customer": { "id": "00", "address": ["1 Example Road"], "email": "a@example.com", "tier": "Example Customer" },
        "kind": "deposit_account",
        "body": {
            "account_number": "XXXX0000",
            "status": "Regular",
            "opened_on": "2020-01-02",
            "nomination": "Registered",
            "branch": {
                "name": "Example Branch",
                "address": ["2 Example Road", "Example Area"],
                "city": "Example City 000000",
                "state": "Example State",
                "phone": "00000000",
                "ifsc": "EXMP0000000",
                "micr": "000000000"
            },
            "currency": "INR",
            "opening_balance": "100.00",
            "closing_balance": "90.10",
            "overdraft_limit": "0.00",
            "total_debits": "10.00",
            "total_credits": "0.10",
            "debit_count": 1,
            "credit_count": 1,
            "transactions": [
                {
                    "date": "2026-04-02",
                    "value_date": "2026-04-03",
                    "description": "EXAMPLE  SHOP",
                    "amount": "10.00",
                    "currency": "INR",
                    "direction": "debit",
                    "balance": "90.00",
                    "reference": "REF0"
                },
                {
                    "date": "2026-04-05",
                    "value_date": null,
                    "description": "EXAMPLE REFUND",
                    "amount": "0.10",
                    "currency": "INR",
                    "direction": "credit",
                    "balance": null,
                    "reference": null
                }
            ]
        },
        "details": [
            { "label": "Example label", "value": "example" },
            { "label": null, "value": "unlabelled" }
        ],
        "checks": [
            {
                "name": "closing_balance",
                "status": "verified",
                "stated": null,
                "computed": null,
                "location": null
            },
            {
                "name": "running_balance",
                "status": "discrepancy",
                "stated": "90.00",
                "computed": "91.00",
                "location": { "type": "sheet_row", "sheet": 1, "row": 7 }
            }
        ],
        "warnings": ["an invented warning"],
        "leftovers": [{
            "text": "unknown line",
            "location": { "type": "sheet_row", "sheet": 1, "row": 9 }
        }]
    })
}

fn read(json: &Value) -> serde_json::Result<Statement> {
    serde_json::from_str(&json.to_string())
}

fn assert_round_trips(json: &Value) {
    let statement = read(json).unwrap();
    assert_eq!(&serde_json::to_value(&statement).unwrap(), json);
    assert_eq!(read(json).unwrap(), statement);
}

#[test]
fn a_full_statement_round_trips() {
    assert_round_trips(&full_statement());
}

#[test]
fn a_statement_that_shows_little_round_trips() {
    let mut json = full_statement();
    json["generated_at"] = Value::Null;
    json["period"] = Value::Null;
    json["holders"] = json!([]);
    json["customer"] = json!({ "id": null, "address": [], "email": null, "tier": null });
    json["details"] = json!([]);
    json["body"] = json!({
        "account_number": null,
        "status": null,
        "opened_on": null,
        "nomination": null,
        "branch": null,
        "currency": "INR",
        "opening_balance": null,
        "closing_balance": null,
        "overdraft_limit": null,
        "total_debits": null,
        "total_credits": null,
        "debit_count": null,
        "credit_count": null,
        "transactions": []
    });
    assert_round_trips(&json);
}

#[test]
fn money_is_never_read_from_a_json_number() {
    for field in [
        "opening_balance",
        "closing_balance",
        "overdraft_limit",
        "total_debits",
        "total_credits",
    ] {
        let mut json = full_statement();
        json["body"][field] = json!(1.5);
        assert!(read(&json).is_err(), "{field}");
    }
    let mut json = full_statement();
    json["body"]["transactions"][0]["amount"] = json!(1.5);
    assert!(read(&json).is_err());
}

/// A caller can name these types without adding the crates they come from.
#[test]
fn types_from_other_crates_can_be_named() {
    let statement = read(&full_statement()).unwrap();
    let Body::DepositAccount(account) = statement.body else {
        panic!("another kind of statement");
    };
    let date: Date = account.transactions[0].date;
    let amount: Decimal = account.transactions[0].amount;
    assert_eq!(date.to_string(), "2026-04-02");
    assert_eq!(amount.to_string(), "10.00");
}

#[test]
fn check_names_are_written_as_in_json() {
    for (name, expected) in [
        (CheckName::RunningBalance, "running_balance"),
        (CheckName::ClosingBalance, "closing_balance"),
        (CheckName::TotalDebits, "total_debits"),
        (CheckName::TotalCredits, "total_credits"),
        (CheckName::DebitCount, "debit_count"),
        (CheckName::CreditCount, "credit_count"),
    ] {
        assert_eq!(name.to_string(), expected);
        assert_eq!(serde_json::to_value(name).unwrap(), expected);
    }
}
