<div align="center">
  <h1>
    <pre>Vivaran [विवरण]</pre>
  </h1>
  <p>Turn financial statements into typed data.</p>
</div>

## About

**Vivaran** (meaning "description" or "detailed account" in Hindi) is a Rust
library and command-line tool that reads bank, credit card and provident fund
statements and returns their contents as typed data.

## Supported statements

| Institution | Statement | File type | Parser |
| --- | --- | --- | --- |
| HDFC Bank, India | Account | `.xls` | [`in.hdfc_bank.account`](docs/parsers/in.hdfc_bank.account.md) |

Anything else is refused. So is a supported statement that lost or changed its
title, its column names, its summary, its last line, or a value that every
statement needs, such as the account number.

Smaller changes are not refused. If a bank renames the label of its branch, that
field is `null` and the text is in `leftovers`. **Always look at `leftovers`:** if
it isn't empty, a field may be missing.

## Documentation

| Question | Where |
| --- | --- |
| How does a file become structured data? | [docs/architecture.md](docs/architecture.md) |
| What can I rely on in the output? | [docs/output.md](docs/output.md) |
| What do the version numbers mean? | [docs/versioning.md](docs/versioning.md) |
| How do I add a statement? | [docs/adding-a-parser.md](docs/adding-a-parser.md) |
| How are fixtures stored? | [fixtures/README.md](fixtures/README.md) |
| How do I contribute? | [CONTRIBUTING.md](CONTRIBUTING.md) |

## Layout

| Path | Contents |
| --- | --- |
| `crates/vivaran` | The library: output model, decoding, detection, checks and redaction |
| `crates/vivaran-cli` | The `vivaran` command |
| `fixtures` | Spreadsheets with invented values and their expected output |

## Development

```sh
cargo run -p vivaran-cli -- parse statement.xls
cargo run -p vivaran-cli -- check statement.xls more-statements/
cargo run -p vivaran-cli -- redact statement.xls masked.json
```

`parse` prints everything in the statement as JSON. `check` prints only what is
safe to share, and never an amount: the parser, the number of transactions, the
result of each check, where a discrepancy is, and where any unrecognised text
was. It takes several files, and folders of `.xls` files. It numbers them in
order, by name within a folder, because file names can hold account numbers. It
fails if any file can't be parsed or has a discrepancy.

`redact` masks a statement so that support for it can be added. Read
[how to mask a statement](CONTRIBUTING.md#mask-a-statement) first, because words
stay readable unless you hide them.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. It explains how to keep real
statements out of this repository.

## Licence

[MIT](LICENSE)
