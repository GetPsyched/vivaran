//! The output model.
//!
//! - Money is a decimal in Rust and a string in JSON, never a float.
//! - A value the statement does not show is `None`, never zero.

use std::fmt;

use jiff::civil::{Date, DateTime};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

/// Raised when a field is removed, renamed or changes meaning.
pub const SCHEMA_VERSION: u32 = 1;

/// The envelope shared by every kind of statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Statement {
    pub schema_version: u32,
    /// Version of this crate that produced the output.
    pub vivaran_version: String,
    pub parser: ParserInfo,
    /// SHA-256 of the input file, in lowercase hex.
    pub source_sha256: String,
    pub institution: String,
    /// When the institution made the statement, in its local time.
    pub generated_at: Option<DateTime>,
    pub period: Option<Period>,
    pub holders: Vec<String>,
    pub customer: Customer,
    /// Written to JSON as `kind` and `body`.
    #[serde(flatten)]
    pub body: Body,
    /// Values the statement shows that have no field of their own.
    pub details: Vec<Detail>,
    pub checks: Vec<Check>,
    pub warnings: Vec<String>,
    /// Text that was not recognised.
    pub leftovers: Vec<Leftover>,
}

/// Which parser produced the output.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ParserInfo {
    /// For example `in.example_bank.account`.
    pub id: String,
    /// The file type and when this design was first seen, for example
    /// `xls-2026-12`.
    pub layout: String,
    /// Raised when the output changes for a file that already parsed.
    pub revision: u32,
}

/// Both dates are inclusive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Period {
    pub start: Date,
    pub end: Date,
}

/// Whom the statement is addressed to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Customer {
    /// The institution's number for the customer, not for the account.
    pub id: Option<String>,
    /// One entry for each line, without a comma at the end.
    pub address: Vec<String>,
    pub email: Option<String>,
    /// The level the institution gives the customer, which can bring benefits
    /// such as better rates. As shown, for example `Example Customer`.
    pub tier: Option<String>,
}

/// A value that was recognised, but has no field of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Detail {
    /// As shown, without the colon after it. `None` if the value has no label.
    pub label: Option<String>,
    pub value: String,
}

/// What the statement contains, by kind of statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "body", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Body {
    DepositAccount(DepositAccount),
}

impl Body {
    /// How many transactions the statement has, whatever its kind.
    #[must_use]
    pub fn transaction_count(&self) -> usize {
        match self {
            Self::DepositAccount(account) => account.transactions.len(),
        }
    }
}

impl From<DepositAccount> for Body {
    fn from(account: DepositAccount) -> Self {
        Self::DepositAccount(account)
    }
}

/// A savings, current or other account that holds the customer's money.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DepositAccount {
    /// As shown, including any masking.
    pub account_number: Option<String>,
    /// As shown, for example `Regular`.
    pub status: Option<String>,
    pub opened_on: Option<Date>,
    /// What the statement says about a nominee, for example `Registered`.
    pub nomination: Option<String>,
    pub branch: Option<Branch>,
    /// ISO 4217 code of the balances. If the statement does not show one, it
    /// is a documented fact of the layout.
    pub currency: String,
    /// Negative when the account is overdrawn.
    #[serde(with = "optional_decimal")]
    pub opening_balance: Option<Decimal>,
    /// Negative when the account is overdrawn.
    #[serde(with = "optional_decimal")]
    pub closing_balance: Option<Decimal>,
    #[serde(with = "optional_decimal")]
    pub overdraft_limit: Option<Decimal>,
    /// The sum of all debits, if shown. It is not added up from
    /// `transactions`, and nor are the next three.
    #[serde(with = "optional_decimal")]
    pub total_debits: Option<Decimal>,
    #[serde(with = "optional_decimal")]
    pub total_credits: Option<Decimal>,
    pub debit_count: Option<u32>,
    pub credit_count: Option<u32>,
    /// In the order the statement shows them.
    pub transactions: Vec<Transaction>,
}

/// The branch that holds the account.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Branch {
    pub name: Option<String>,
    /// One entry for each line, without a comma at the end.
    pub address: Vec<String>,
    /// As shown, including any postal code.
    pub city: Option<String>,
    pub state: Option<String>,
    /// As shown. It can hold more than one number.
    pub phone: Option<String>,
    /// Identifies the branch in transfers between Indian banks.
    pub ifsc: Option<String>,
    /// Identifies the branch on Indian cheques.
    pub micr: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Transaction {
    pub date: Date,
    pub value_date: Option<Date>,
    /// The original text, not cleaned up.
    pub description: String,
    /// Never negative; see `direction`.
    #[serde(with = "rust_decimal::serde::str")]
    pub amount: Decimal,
    /// ISO 4217 code.
    pub currency: String,
    pub direction: Direction,
    /// The running balance after this transaction, if shown.
    #[serde(with = "optional_decimal")]
    pub balance: Option<Decimal>,
    pub reference: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// Money out of the account.
    Debit,
    /// Money into the account.
    Credit,
}

/// The result of comparing the parsed data with a figure the statement shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Check {
    pub name: CheckName,
    pub status: CheckStatus,
    /// On a discrepancy, the figure the statement shows: an amount or a count.
    #[serde(with = "optional_decimal")]
    pub stated: Option<Decimal>,
    /// On a discrepancy, the figure the parsed data adds up to.
    #[serde(with = "optional_decimal")]
    pub computed: Option<Decimal>,
    /// On a discrepancy, where it first appears, if it has one place.
    pub location: Option<Location>,
}

/// What a [`Check`] compares. Written as in JSON, such as `closing_balance`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum CheckName {
    RunningBalance,
    ClosingBalance,
    TotalDebits,
    TotalCredits,
    DebitCount,
    CreditCount,
}

impl fmt::Display for CheckName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::RunningBalance => "running_balance",
            Self::ClosingBalance => "closing_balance",
            Self::TotalDebits => "total_debits",
            Self::TotalCredits => "total_credits",
            Self::DebitCount => "debit_count",
            Self::CreditCount => "credit_count",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatus {
    Verified,
    Discrepancy,
    /// The statement does not show enough to compare.
    Unverifiable,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Leftover {
    pub text: String,
    pub location: Location,
}

/// A place in the input file. Never holds text from the statement, so it is
/// safe to show in an error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Location {
    /// Both start at 1. Sheets have a number because their names can be
    /// private.
    SheetRow { sheet: u32, row: u32 },
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SheetRow { sheet, row } => write!(f, "sheet {sheet}, row {row}"),
        }
    }
}

/// Replaces `rust_decimal::serde::str_option`, which cannot read `null` inside
/// the flattened [`Body`].
mod optional_decimal {
    use rust_decimal::Decimal;
    use serde::{Deserialize, Deserializer, Serializer};

    #[derive(Deserialize)]
    struct Text(#[serde(with = "rust_decimal::serde::str")] Decimal);

    pub fn serialize<S: Serializer>(value: &Option<Decimal>, s: S) -> Result<S::Ok, S::Error> {
        rust_decimal::serde::str_option::serialize(value, s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Decimal>, D::Error> {
        Ok(Option::<Text>::deserialize(d)?.map(|text| text.0))
    }
}
