# `in.hdfc_bank.account`

| | |
| --- | --- |
| Institution | HDFC Bank, India |
| Statement | Savings or other deposit account |
| File type | `.xls`, not encrypted |
| Code | [hdfc_account_xls.rs](../../crates/vivaran/src/parser/hdfc_account_xls.rs) |
| Fixtures | [fixtures/in.hdfc_bank.account](../../fixtures/in.hdfc_bank.account) |

## Layouts

| Layout | First seen | How it is recognised |
| --- | --- | --- |
| `xls-2026-01` | January 2026 | The title in the first cell, and a row with exactly the seven column names |

Everything below is from one masked statement, so a case it doesn't show is
refused.

## What is odd

- **Dates are text.** The transactions use `dd/mm/yy`, and the period above them
  uses `dd/mm/yyyy`. Short years are read as 20yy.
- **A transaction can be dated after the period ends.** Interest for the last day
  of March is dated 1 April, with a value date of 31 March. The parser does not
  compare dates with the period.
- **Two blocks share the rows above the transactions.** Column A has the holder
  and their address. Column E has the branch, mixed with details of the account
  and the customer.
- **Address lines have no label.** In column A they run from the holder's name to
  `JOINT HOLDERS :`. In column E they run from `Address :` to the next label,
  known or not. A line with ` :` in it may be a label that the parser doesn't
  know, so it goes to `leftovers`.
- **The phone is the branch's,** though the label doesn't say so, and the email
  below it is the customer's.
- **The customer's tier has no label.** It follows the account number, and is the
  level the bank gives the customer, such as `Example Customer`. It never starts
  with a digit, which could be the rest of the account number.
- **One cell can hold two values,** such as `OD Limit :0.00   Currency :INR`.
  Three spaces separate them. A value with ` :` still in it may hold another
  label, so the cell goes to `leftovers` and that field isn't set.
- **Rows of asterisks** are around the transactions. The one below them is how
  the parser knows where they end.
- **The holder's name includes a title and a run of spaces,** and is kept as
  shown.

## In `details`

These have a value but no field of their own: who generated the statement, the code
of the branch that asked for it, and the tax number of the branch's state.

## Refused, because it was never seen

- Joint holders
- A statement without transactions
- A page header, a wrapped description or any other row between transactions
- A negative balance
- An account number with anything but digits
- A currency other than INR
- An overdraft limit with commas
- A missing summary, or a missing last line, which could mean that the file was
  cut short

If you have one of these, [mask it](../../CONTRIBUTING.md#mask-a-statement) and
share the result privately.
