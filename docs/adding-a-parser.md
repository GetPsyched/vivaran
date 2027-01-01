# Adding a parser

Read the [design rules](../CONTRIBUTING.md#design-rules) first. The example to
copy is
[hdfc_account_xls.rs](../crates/vivaran/src/parser/hdfc_account_xls.rs).

## 1. Is it new?

- **A new statement** needs a new parser ID, such as `in.example_bank.account`.
- **A redesign** of one that is supported needs a new layout, in its own module.
  Leave the old one alone, because people still have those files.
- **A mistake** in a parser is fixed in place. From `0.1.0`, that raises its
  [revision](versioning.md).

Name the layout after the file type and the month the statement was generated,
such as `xls-2026-12`.

## 2. Look at the layout

[Mask a real statement](../CONTRIBUTING.md#mask-a-statement) and work from the
result. It keeps the labels, positions and dates, in the same shape as a fixture's
`grid.json`.

List what the file does not show, such as joint holders or a second page. Ask for
a masked file that does, sent privately, or refuse that case. Don't fill the gap from memory.

## 3. Write the fixtures

Add `grid.json` and `expected.json` as [fixtures/README.md](../fixtures/README.md)
describes, with invented values in the real layout:

- a normal month
- one whose balances do not add up
- a description that wraps, if the layout does that
- no transactions, if you know what that looks like

Write `expected.json` by hand, before you run the parser.

## 4. Write the parser

Add one module in `crates/vivaran/src/parser/` with a unit struct that implements
`StatementParser`, and one line in `REGISTRY`.

- **Detect** by something only this layout has. Column names are good, and the
  name of the bank alone is not. Ask for all the columns, so that a renamed or
  missing one is an unsupported layout and not a partial result.
- **Place every value.** Use a field, or `details` if there is none. Leave out
  only page numbers and fixed text that you recognise exactly, and return the rest
  in `leftovers`.
- **Know where the transactions end.** A row between them that isn't one is an
  error.
- **Return the totals** and counts the statement shows, so that they are checked.

If a value deserves a field, add it to the model for every bank, not for yours.

## 5. Test what it refuses

Start from the normal fixture and change one thing at a time: a column, a date,
an amount in both columns, a file that is cut short, and each case from step 2.

## 6. Write it down

Add `docs/parsers/<parser id>.md` with what is odd about the file and what is
refused, and a row in the [README](../README.md#supported-statements).

## 7. Try real statements

Only the owner of a statement does this:

```sh
cargo run -p vivaran-cli -- check private/
```

The parser is finished when every check is `verified` and there are no leftovers
that you can't explain.
