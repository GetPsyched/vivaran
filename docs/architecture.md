# Architecture

## From file to output

```text
bytes ─► decode ─► detect ─► parse ─► verify ─► Statement
         xls.rs    parser.rs  parsers  verify.rs  model.rs
```

There are no parsers yet, so every readable file stops at detection with
`UnsupportedLayout`.

### 1. Decode

`xls::decode` turns bytes into a `Grid`: sheets, rows and typed cells, with the
row numbers a spreadsheet shows.

- The format comes from the content, because some banks name other formats
  `.xls`. Only binary Excel files are supported.
- Numbers become decimals here, and nowhere else. A spreadsheet stores a float,
  so the decoder takes the shortest text that reads back as the same float.
- An encrypted file is refused.

### 2. Detect

Every parser looks at the grid and says whether it shows its layout. Exactly one
must match. None is `UnsupportedLayout`, and several is `AmbiguousLayout`.

### 3. Parse

The matching parser returns the body, and a `Parsed` with what every statement can
show, such as the period and the holders, and any details, warnings and leftovers.
It can also fail with `UnexpectedValue`, which says where the problem is and what
kind of value was expected, but not what was there.

### 4. Verify

Shared code refuses negative amounts and amounts with too many decimal places,
then runs the [checks](output.md#checks). It never changes the data.

## Parsers

A parser is a unit struct that implements `StatementParser`, one for each layout.
The body it returns depends on the kind of statement, not on the bank.

The trait has an associated type and a constant, so it can't be a `dyn` object.
`entry::<P>()` turns a parser into a registry entry made of function pointers.

The trait is private. Callers only see `parse`, the output model, and
`redact` if they turn it on.

## Crates

| Crate | Does | Must not |
| --- | --- | --- |
| `vivaran` | Turns bytes into a `Statement`, or masks them | Read files, print, prompt or exit |
| `vivaran-cli` | Reads files, asks questions and prints the result | Know about any statement |

## Redaction

The optional `redact` feature masks the decoded grid, so it works on any readable
file, whether or not a parser knows it. Support for a new layout starts from the
result.

The library can't know which words are private. It returns every word and date
that is still readable, and the caller must have a person review them before the
masked JSON is shared. `vivaran redact` does this on the command line.

The masked JSON is for people writing parsers. Its format can change, and
`schema_version` doesn't cover it.

## Untrusted input

A statement is a file from outside. A malformed one is an error, never a panic.
One test damages every byte of a small workbook in several ways to check this.

calamine itself can panic on a damaged file. `xls::decode` catches that and
returns `Malformed`, with two limits:

- The panic hook still runs first. Unless the program replaces it, calamine's
  message is printed to stderr.
- It can't work in a program built with `panic = "abort"`, which ends at once.

| Limit | Value |
| --- | --- |
| Input size | 16 MiB |
| Rows with a value, across all sheets | 100,000 |
| Cells, including the blanks between others | 2,000,000 |

Cells are counted from where they are, not from the size a sheet declares.

One gap remains. Many cells can share one long text, and each gets its own copy,
so a file built for the purpose can still use far more memory than its size: one
of 1.06 MB made `parse` use about 13 GB. If you parse files from strangers, limit
the memory of the process too.

## Dependencies that matter

**calamine** reads the spreadsheet. Only `xls.rs` uses it, so it can be replaced
there. Its errors can quote the file, so they are converted and not passed on.
It also writes to the `log` crate, which can include names defined in the
workbook. A program that turns on logging should leave out `calamine`.
