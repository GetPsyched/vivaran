# Versioning

Every output carries four independent versions.

| Version | Question it answers | Changes when |
| --- | --- | --- |
| Crate, `vivaran_version` | Will my code still compile? | Normal Cargo rules |
| Schema, `schema_version` | Can I still read the JSON? | A field is removed, renamed or changes meaning |
| Layout, `parser.layout` | Which design of the statement is this? | The bank redesigns it; named once, never edited |
| Revision, `parser.revision` | Would parsing this file again give different data? | Output changes for a file that already parsed |

## Before `0.1.0`

The crate stays at `0.0.0` and unpublished, and the schema and every revision
stay at 1. Nobody has stored any output yet, so there is nothing to protect.

From `0.1.0`, the rules in the table apply to every change. `0.1.0` means that a
stranger can parse one real statement type and trust the result.

## Examples

These show the rules from `0.1.0` on.

**Crate.** A public Rust function gets a new required argument. Code that calls
it no longer compiles, so the crate goes from `0.1.4` to `0.2.0`. The JSON is the
same, so nothing else changes.

**Schema.** `holders` is renamed to `account_holders`. A program that reads the
old name stops working, so the schema goes from 1 to 2. The Rust field was
renamed too, so the crate version also changes. Adding an optional field does not
raise the schema, because old readers can ignore it.

**Layout.** A bank moves its date column and renames two others in March 2027.
The new design becomes the layout `xls-2027-03`, at revision 1. The old layout
`xls-2026-12` stays as it is, because people still have those files.

**Revision.** A parser cut long descriptions short, and now keeps all of the
text. The same file gives different data, so that layout goes from revision 1 to
2. Anyone who stored output from revision 1 knows to parse those files again. A
change that only makes the parser faster does not raise it.

## Names

- A parser ID is the country, the institution and the kind of statement, such as
  `in.example_bank.account`.
- A layout name is the file type and when that design was first seen, such as
  `xls-2026-12`.

## Plan for `0.1.0`

None of this exists yet. Releases will use
[release-plz](https://release-plz.dev), with a changelog drafted from commit
titles.
