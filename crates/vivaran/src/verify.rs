//! Compares parsed data with the balances, totals and counts the statement shows.
//!
//! This is the same for every parser. It never changes the data.

use rust_decimal::Decimal;

use crate::error::{Error, Result};
use crate::model::{
    Body, Check, CheckName, CheckStatus, DepositAccount, Direction, Location, Transaction,
};

/// Also refuses amounts that no statement should hold. `locations` has the
/// place of each transaction.
pub fn verify(body: &Body, locations: &[Location]) -> Result<Vec<Check>> {
    match body {
        Body::DepositAccount(account) => {
            check_amounts(account, locations)?;
            Ok(vec![
                running_balance(account, locations)?,
                closing_balance(account)?,
                total(
                    CheckName::TotalDebits,
                    account.total_debits,
                    account,
                    Direction::Debit,
                )?,
                total(
                    CheckName::TotalCredits,
                    account.total_credits,
                    account,
                    Direction::Credit,
                )?,
                count(
                    CheckName::DebitCount,
                    account.debit_count,
                    account,
                    Direction::Debit,
                ),
                count(
                    CheckName::CreditCount,
                    account.credit_count,
                    account,
                    Direction::Credit,
                ),
            ])
        }
    }
}

fn check_amounts(account: &DepositAccount, locations: &[Location]) -> Result<()> {
    for amount in [
        account.opening_balance,
        account.closing_balance,
        account.overdraft_limit,
        account.total_debits,
        account.total_credits,
    ] {
        check_decimal_places(amount, &account.currency, None)?;
    }
    for amount in [
        account.overdraft_limit,
        account.total_debits,
        account.total_credits,
    ] {
        if amount.is_some_and(|amount| amount < Decimal::ZERO) {
            return Err(unexpected("an amount that is not negative", None));
        }
    }
    for (index, transaction) in account.transactions.iter().enumerate() {
        let location = locations.get(index);
        if transaction.amount < Decimal::ZERO {
            return Err(unexpected("an amount that is not negative", location));
        }
        for amount in [Some(transaction.amount), transaction.balance] {
            check_decimal_places(amount, &transaction.currency, location)?;
        }
    }
    Ok(())
}

fn check_decimal_places(
    amount: Option<Decimal>,
    currency: &str,
    location: Option<&Location>,
) -> Result<()> {
    let allowed = decimal_places(currency).ok_or(unexpected("a known currency", location))?;
    match amount {
        Some(amount) if amount.normalize().scale() > allowed => Err(unexpected(
            "an amount with no more decimal places than its currency has",
            location,
        )),
        _ => Ok(()),
    }
}

/// From ISO 4217. Add a currency when a parser needs it.
fn decimal_places(currency: &str) -> Option<u32> {
    match currency {
        "INR" => Some(2),
        _ => None,
    }
}

/// Every balance shown must follow from the one before it. Reports the first
/// that does not.
fn running_balance(account: &DepositAccount, locations: &[Location]) -> Result<Check> {
    const NAME: CheckName = CheckName::RunningBalance;

    let mut previous = account.opening_balance;
    let mut compared = false;
    for (index, transaction) in account.transactions.iter().enumerate() {
        let location = locations.get(index);
        let computed = match previous {
            Some(balance) if transaction.currency == account.currency => {
                Some(apply(balance, transaction, location)?)
            }
            _ => None,
        };
        if let (Some(computed), Some(stated)) = (computed, transaction.balance) {
            if computed != stated {
                return Ok(discrepancy(NAME, stated, computed, location));
            }
            compared = true;
        }
        previous = transaction.balance.or(computed);
    }
    Ok(if compared {
        check(NAME, CheckStatus::Verified)
    } else {
        check(NAME, CheckStatus::Unverifiable)
    })
}

/// The opening balance and every transaction must add up to the closing
/// balance.
fn closing_balance(account: &DepositAccount) -> Result<Check> {
    const NAME: CheckName = CheckName::ClosingBalance;

    let (Some(opening), Some(stated), true) = (
        account.opening_balance,
        account.closing_balance,
        has_one_currency(account),
    ) else {
        return Ok(check(NAME, CheckStatus::Unverifiable));
    };
    let computed = account
        .transactions
        .iter()
        .try_fold(opening, |balance, t| apply(balance, t, None))?;
    Ok(compare(NAME, stated, computed))
}

/// The transactions in one direction must add up to the total shown.
fn total(
    name: CheckName,
    stated: Option<Decimal>,
    account: &DepositAccount,
    direction: Direction,
) -> Result<Check> {
    let (Some(stated), true) = (stated, has_one_currency(account)) else {
        return Ok(check(name, CheckStatus::Unverifiable));
    };
    let computed = account
        .transactions
        .iter()
        .filter(|transaction| transaction.direction == direction)
        .try_fold(Decimal::ZERO, |sum, t| sum.checked_add(t.amount))
        .ok_or(unexpected(ADDS_UP, None))?;
    Ok(compare(name, stated, computed))
}

/// The number of transactions in one direction must be the one shown.
fn count(
    name: CheckName,
    stated: Option<u32>,
    account: &DepositAccount,
    direction: Direction,
) -> Check {
    let Some(stated) = stated else {
        return check(name, CheckStatus::Unverifiable);
    };
    let computed = account
        .transactions
        .iter()
        .filter(|transaction| transaction.direction == direction)
        .count();
    compare(name, stated.into(), computed.into())
}

fn has_one_currency(account: &DepositAccount) -> bool {
    account
        .transactions
        .iter()
        .all(|transaction| transaction.currency == account.currency)
}

const ADDS_UP: &str = "amounts small enough to add up";

fn apply(
    balance: Decimal,
    transaction: &Transaction,
    location: Option<&Location>,
) -> Result<Decimal> {
    match transaction.direction {
        Direction::Credit => balance.checked_add(transaction.amount),
        Direction::Debit => balance.checked_sub(transaction.amount),
    }
    .ok_or(unexpected(ADDS_UP, location))
}

fn unexpected(expected: &'static str, location: Option<&Location>) -> Error {
    Error::UnexpectedValue {
        expected,
        location: location.cloned(),
    }
}

fn check(name: CheckName, status: CheckStatus) -> Check {
    Check {
        name,
        status,
        stated: None,
        computed: None,
        location: None,
    }
}

fn compare(name: CheckName, stated: Decimal, computed: Decimal) -> Check {
    if computed == stated {
        check(name, CheckStatus::Verified)
    } else {
        discrepancy(name, stated, computed, None)
    }
}

fn discrepancy(
    name: CheckName,
    stated: Decimal,
    computed: Decimal,
    location: Option<&Location>,
) -> Check {
    Check {
        stated: Some(stated),
        computed: Some(computed),
        location: location.cloned(),
        ..check(name, CheckStatus::Discrepancy)
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use CheckStatus::{Discrepancy, Unverifiable, Verified};
    use Direction::{Credit, Debit};

    fn decimal(text: &str) -> Decimal {
        text.parse().unwrap()
    }

    fn account(
        opening: Option<&str>,
        closing: Option<&str>,
        transactions: &[(Direction, &str, Option<&str>)],
    ) -> DepositAccount {
        DepositAccount {
            account_number: None,
            status: None,
            opened_on: None,
            nomination: None,
            branch: None,
            currency: "INR".to_owned(),
            opening_balance: opening.map(decimal),
            closing_balance: closing.map(decimal),
            overdraft_limit: None,
            total_debits: None,
            total_credits: None,
            debit_count: None,
            credit_count: None,
            transactions: transactions
                .iter()
                .map(|&(direction, amount, balance)| Transaction {
                    date: date(2026, 4, 1),
                    value_date: None,
                    description: "EXAMPLE".to_owned(),
                    amount: decimal(amount),
                    currency: "INR".to_owned(),
                    direction,
                    balance: balance.map(decimal),
                    reference: None,
                })
                .collect(),
        }
    }

    /// The transactions are on rows 11, 12 and so on.
    fn run(account: DepositAccount) -> Result<Vec<Check>> {
        let locations: Vec<_> = (11..)
            .map(|row| Location::SheetRow { sheet: 1, row })
            .take(account.transactions.len())
            .collect();
        verify(&account.into(), &locations)
    }

    /// The running balance, then the closing balance.
    fn statuses(account: DepositAccount) -> [CheckStatus; 2] {
        let checks = run(account).unwrap();
        assert_eq!(checks[0].name, CheckName::RunningBalance);
        assert_eq!(checks[1].name, CheckName::ClosingBalance);
        [checks[0].status, checks[1].status]
    }

    #[test]
    fn balances_that_add_up_are_verified() {
        let account = account(
            Some("100"),
            Some("70.50"),
            &[(Debit, "30.00", Some("70")), (Credit, "0.5", Some("70.50"))],
        );
        assert_eq!(statuses(account), [Verified, Verified]);
    }

    #[test]
    fn an_overdrawn_account_is_verified() {
        let account = account(Some("10"), Some("-5"), &[(Debit, "15", Some("-5"))]);
        assert_eq!(statuses(account), [Verified, Verified]);
    }

    #[test]
    fn a_wrong_running_balance_is_reported_where_it_starts() {
        let account = account(
            Some("100"),
            Some("80"),
            &[
                (Debit, "10", Some("90")),
                (Debit, "10", Some("81")),
                (Debit, "10", Some("99")),
            ],
        );
        let checks = run(account).unwrap();
        let expected = Check {
            name: CheckName::RunningBalance,
            status: Discrepancy,
            stated: Some(decimal("81")),
            computed: Some(decimal("80")),
            location: Some(Location::SheetRow { sheet: 1, row: 12 }),
        };
        assert_eq!(checks[0], expected);
    }

    #[test]
    fn a_wrong_closing_balance_is_reported() {
        let account = account(Some("100"), Some("95"), &[(Debit, "10", None)]);
        let checks = run(account).unwrap();
        assert_eq!(checks[1].status, Discrepancy);
        assert_eq!(checks[1].stated, Some(decimal("95")));
        assert_eq!(checks[1].computed, Some(decimal("90")));
        assert_eq!(checks[1].location, None);
    }

    #[test]
    fn rows_without_a_balance_are_carried_forward() {
        let rows = &[(Debit, "10", None), (Debit, "10", Some("80"))];
        assert_eq!(
            statuses(account(Some("100"), None, rows)),
            [Verified, Unverifiable]
        );
    }

    #[test]
    fn the_first_balance_shown_can_be_the_starting_point() {
        let one = &[(Debit, "10", Some("90"))];
        assert_eq!(
            statuses(account(None, None, one)),
            [Unverifiable, Unverifiable]
        );

        let two = &[(Debit, "10", Some("90")), (Credit, "5", Some("95"))];
        assert_eq!(statuses(account(None, None, two)), [Verified, Unverifiable]);
    }

    #[test]
    fn a_statement_without_transactions_can_still_be_checked() {
        assert_eq!(
            statuses(account(Some("5"), Some("5"), &[])),
            [Unverifiable, Verified]
        );
        assert_eq!(
            statuses(account(Some("5"), Some("6"), &[])),
            [Unverifiable, Discrepancy]
        );
    }

    #[test]
    fn stated_totals_and_counts_are_compared() {
        let rows = &[
            (Debit, "10", None),
            (Credit, "1.5", None),
            (Debit, "2", None),
        ];
        let mut account = account(None, None, rows);
        let statuses = |account: &DepositAccount| {
            let checks = run(account.clone()).unwrap();
            let names: Vec<_> = checks[2..].iter().map(|c| c.name).collect();
            assert_eq!(
                names,
                [
                    CheckName::TotalDebits,
                    CheckName::TotalCredits,
                    CheckName::DebitCount,
                    CheckName::CreditCount
                ]
            );
            checks[2..].iter().map(|c| c.status).collect::<Vec<_>>()
        };
        assert_eq!(statuses(&account), [Unverifiable; 4]);

        account.total_debits = Some(decimal("12.00"));
        account.total_credits = Some(decimal("1.5"));
        account.debit_count = Some(2);
        account.credit_count = Some(1);
        assert_eq!(statuses(&account), [Verified; 4]);

        account.total_debits = Some(decimal("13"));
        account.credit_count = Some(0);
        assert_eq!(
            statuses(&account),
            [Discrepancy, Verified, Verified, Discrepancy]
        );
        let checks = run(account.clone()).unwrap();
        assert_eq!(checks[2].stated, Some(decimal("13")));
        assert_eq!(checks[2].computed, Some(decimal("12")));
        assert_eq!(checks[5].computed, Some(decimal("1")));

        account.total_debits = Some(decimal("-12"));
        assert!(run(account).is_err());
    }

    #[test]
    fn mixed_currencies_are_not_added_up() {
        let mut account = account(Some("5"), Some("6"), &[(Credit, "1", Some("6"))]);
        account.currency = "USD".to_owned();
        assert_eq!(running_balance(&account, &[]).unwrap().status, Unverifiable);
        assert_eq!(closing_balance(&account).unwrap().status, Unverifiable);
        let total = total(
            CheckName::TotalCredits,
            Some(decimal("1")),
            &account,
            Credit,
        );
        assert_eq!(total.unwrap().status, Unverifiable);
    }

    #[test]
    fn amounts_no_statement_should_hold_are_errors() {
        let rows = |amount| account(None, None, &[(Debit, "1", None), (Debit, amount, None)]);

        assert_eq!(
            run(rows("-1")).unwrap_err().to_string(),
            "expected an amount that is not negative at sheet 1, row 12"
        );
        assert_eq!(
            run(rows("1.005")).unwrap_err().to_string(),
            "expected an amount with no more decimal places than its currency has \
             at sheet 1, row 12"
        );
        // Zeros at the end are not extra places.
        assert!(run(rows("1.500")).is_ok());
        assert!(run(account(Some("0.001"), None, &[])).is_err());

        let mut unknown = account(None, None, &[]);
        unknown.currency = "XXX".to_owned();
        assert_eq!(
            run(unknown).unwrap_err().to_string(),
            "expected a known currency"
        );
    }

    #[test]
    fn amounts_too_large_to_add_are_errors() {
        let max = Decimal::MAX.to_string();
        let account = account(Some(&max), None, &[(Credit, &max, None)]);
        assert!(run(account).is_err());
    }
}
