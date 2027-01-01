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

No statement is supported yet, only the base that parsers will share.

## Documentation

| Question | Where |
| --- | --- |
| How does a file become structured data? | [docs/architecture.md](docs/architecture.md) |
| What can I rely on in the output? | [docs/output.md](docs/output.md) |
| What do the version numbers mean? | [docs/versioning.md](docs/versioning.md) |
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
