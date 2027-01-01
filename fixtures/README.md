# Fixtures

Each case is a spreadsheet with invented values and the output it must produce:

```text
fixtures/<parser id>/<layout>/<case>/
    grid.json       the decoded spreadsheet
    expected.json   the output
```

`cargo test` finds every case. There are none yet, because no layout is
supported.

## `grid.json`

```json
{ "sheets": [{ "name": "Sheet1", "rows": [
  { "row": 1, "cells": [{ "text": "Date" }, null, { "text": "Balance" }] },
  { "row": 3, "cells": [{ "date": "2026-04-01T00:00:00" }, null, { "number": "90.5" }] }
] }] }
```

- `row` is the number a spreadsheet shows. Leave out blank rows.
- `cells` starts at column A. A blank cell is `null`.
- A cell is `text`, `number`, `date` or `bool`, or the string `"error"` for a
  failed formula. A number is written as a string.

## `expected.json`

Write it by hand from `grid.json`. Copying the parser's output only proves that
the parser agrees with itself, so there is no command that does it.

- `source_sha256` is 64 zeros, because there is no source file.
- Leave out `vivaran_version`, which changes with every release.
- Write amounts with the digits that `grid.json` has: `90.5`, not `90.50`.

## Rules

- Invent every value. Never alter a real one.
- Amounts must add up, unless the case is about a discrepancy.
