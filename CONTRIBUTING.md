# Contributing

## Keep statements private

This repository is public. Real statements are not.

- Never put a real statement in an issue, pull request, commit or test.
- Keep your own statements in `private/`, which Git ignores.
- Invent every name, account number, reference, description and amount you use in
  code, tests, docs and commit messages. Don't alter a real one.
- To show someone how a statement is laid out, mask it first, as described below.
- Errors, warnings about failures, and panics never contain statement contents or
  passwords. They say where the problem is, such as sheet and row, and what kind
  of value was expected.
- A type that holds a password does not implement `Debug`.

### Mask a statement

```sh
cargo run -p vivaran-cli -- redact private/statement.xls private/masked.json
```

Only the owner of the statement should run this, because it shows real words from
it on the screen.

**Words stay readable, including those in transaction descriptions.** The tool
asks what to hide, such as names, your address, branch, employer and date of
birth, and people named in descriptions. Then it lists every word and date that
would stay readable, and you can hide more. It writes the file only after you
type `yes`, and never overwrites one.

It then saves what you typed, so that later runs hide it without asking. The list
is in `$XDG_DATA_HOME/vivaran/hidden.txt`, or `~/.local/share/vivaran/hidden.txt`
if that isn't set. Only your user can read it. Edit or delete it as you like, and
don't share it.

| Kept | Always masked |
| --- | --- |
| Words, in any script | What you asked to hide, also inside longer words |
| Dates from 1990 to 2099, and a time straight after one | Every other digit, so `EXMP0001234` becomes `EXMP9999999` |
| Punctuation, positions and types | Email addresses, and the part before the `@` in a UPI ID |

A date needs separators or the name of a month, such as `03/04/26`, `2026-04-03`
or `3 Apr 2026`. `03042026` is masked, because it may be a reference.

In a cell that holds a date and not text, a hidden date becomes the last day of
9999.

Read the whole result before you move it out of `private/` or share it. The
number of rows and the length of each text are still real.

## Set up

With [Nix](https://nixos.org), `nix-shell` gives you Rust and everything it needs
to build. With [direnv](https://direnv.net) too, `direnv allow` does that whenever
you enter the folder. Without Nix, install Rust from [rustup.rs](https://rustup.rs).

## Checks

Run these before every commit. Each commit must pass them, not only the last one.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo clippy -p vivaran --all-targets --locked -- -D warnings
cargo test -p vivaran --locked
cargo clippy -p vivaran --all-targets --features redact --locked -- -D warnings
cargo test -p vivaran --features redact --locked
```

The last four check the library alone, without and with its optional `redact`
feature. A workspace build turns that on for every crate, and can hide an error
that callers without it would see.

## Design rules

**Values**

- Money is a `Decimal` in Rust and a string in JSON, never a float.
- Spreadsheets can store numbers as floats. Convert them once, while decoding,
  from the float's shortest decimal text.
- Never round. An amount with more decimal places than its currency allows is an
  error.
- A value the statement does not show is `None`, never zero or a default.
- Amounts are never negative. The direction, debit or credit, carries the sign.
- Descriptions keep the original text.

**Detection and parsing**

- Recognise a layout by what is in the file, not by the file's name.
- Refuse a file that no layout matches, or that more than one matches. Never pick
  the closest.
- Map every value to a field, or to `details` if it has none of its own.
  Recognise page numbers and fixed text as known boilerplate, and return the rest
  in `leftovers`. Drop nothing silently.
- When a bank redesigns a statement, add a layout. Don't bend the old one to fit.

**Checks on the result**

- Compare the parsed data with the balances and totals the statement shows.
- Report a discrepancy in the output. Don't adjust the data to hide it.

**Boundaries**

- The library takes bytes and returns owned types. Only the command-line tool
  reads files, prints or exits.
- Input is untrusted. A malformed file is an error, never a panic.
- Don't copy code, patterns or fixtures from Monopoly, which is AGPL-3.0.

## Commits

- Each commit is one idea that makes sense alone, with its tests and docs.
- Start the title with a type, such as `feat:`, `fix:`, `docs:`, `ci:` or
  `test:`. Use the body to say why.
- Ask before adding a dependency.
- Until `0.1.0`, a mistake in an earlier commit is fixed in that commit. After
  that, every change is a new commit.
