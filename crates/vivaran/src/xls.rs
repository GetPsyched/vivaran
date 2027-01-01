//! Decodes a binary Excel file into a [`Grid`]. Nothing outside this module
//! knows about calamine.

use std::collections::HashSet;
use std::io::Cursor;
use std::panic::catch_unwind;

use calamine::{Data, ExcelDateTime, Reader, Xls, XlsError, XlsOptions};
use jiff::civil::DateTime;
use rust_decimal::Decimal;

use crate::error::{Error, Result};
use crate::grid::{Cell, Grid, Row, Sheet};
use crate::model::Location;

/// The largest input accepted, in bytes.
pub const MAX_INPUT_BYTES: usize = 16 * 1024 * 1024;
/// The most rows with a value accepted, across all sheets.
pub const MAX_ROWS: usize = 100_000;
/// The most cells accepted, counting the blank ones between others. A small
/// file can place cells far apart, so this limits memory.
const MAX_CELLS: usize = 2_000_000;
/// A limit of the `.xls` format itself.
const MAX_COLUMNS: usize = 256;

const TOO_MANY_CELLS: Error = Error::TooLarge {
    limit: "2,000,000 cells",
};

pub fn decode(input: &[u8]) -> Result<Grid> {
    if input.len() > MAX_INPUT_BYTES {
        return Err(Error::TooLarge { limit: "16 MiB" });
    }
    check_format(input)?;

    let mut options = XlsOptions::default();
    options.max_cells = MAX_CELLS;
    // calamine can panic on a damaged file, such as one with an empty MergeCells
    // record, and it reads every sheet here. The panic hook still runs.
    let mut workbook = catch_unwind(|| Xls::new_with_options(Cursor::new(input), options))
        .map_err(|_| Error::Malformed)?
        .map_err(|e| convert_error(&e, input))?;

    let names = workbook.sheet_names();
    // calamine looks sheets up by name, so a repeated name would hide a sheet.
    if names.iter().collect::<HashSet<_>>().len() != names.len() {
        return Err(Error::Malformed);
    }

    let mut budget = Budget {
        rows: MAX_ROWS,
        cells: MAX_CELLS,
    };
    let mut sheets = Vec::new();
    for (index, name) in names.into_iter().enumerate() {
        let range = workbook
            .worksheet_range(&name)
            .map_err(|e| convert_error(&e, input))?;
        let rows = match range.start() {
            Some(start) => decode_rows(range.rows(), start, number(index)?, &mut budget)?,
            None => Vec::new(),
        };
        sheets.push(Sheet { name, rows });
    }
    Ok(Grid { sheets })
}

/// Goes by the content, because some banks name other formats `.xls`.
fn check_format(input: &[u8]) -> Result<()> {
    const COMPOUND_FILE: &[u8] = &[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];

    if input.starts_with(COMPOUND_FILE) {
        return Ok(());
    }
    let text = input.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(input);
    let found = if input.is_empty() {
        "an empty file"
    } else if input.starts_with(b"%PDF") {
        "a PDF"
    } else if input.starts_with(b"PK\x03\x04") {
        "a ZIP archive, such as .xlsx"
    } else if text.trim_ascii_start().starts_with(b"<") {
        "HTML or XML"
    } else {
        "another format"
    };
    Err(Error::UnsupportedFormat { found })
}

/// Drops the details, which can quote the file.
fn convert_error(error: &XlsError, input: &[u8]) -> Error {
    match error {
        XlsError::Password => Error::Encrypted,
        XlsError::CellLimitExceeded { .. } => TOO_MANY_CELLS,
        // An encrypted `.xlsx` is also a compound file, with this stream in
        // place of a workbook.
        XlsError::Cfb(_) if contains_utf16(input, "EncryptedPackage") => Error::Encrypted,
        _ => Error::Malformed,
    }
}

fn contains_utf16(input: &[u8], text: &str) -> bool {
    let needle: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    input.windows(needle.len()).any(|window| window == needle)
}

struct Budget {
    rows: usize,
    cells: usize,
}

fn decode_rows<'a>(
    rows: impl Iterator<Item = &'a [Data]>,
    (first_row, first_column): (u32, u32),
    sheet: u32,
    budget: &mut Budget,
) -> Result<Vec<Row>> {
    let blank_before = first_column as usize;
    let mut decoded = Vec::new();
    for (row, cells) in (first_row + 1..).zip(rows) {
        let Some(last) = cells.iter().rposition(|cell| *cell != Data::Empty) else {
            continue;
        };
        let width = blank_before + last + 1;
        if width > MAX_COLUMNS {
            return Err(Error::Malformed);
        }
        budget.rows = budget.rows.checked_sub(1).ok_or(Error::TooLarge {
            limit: "100,000 rows",
        })?;
        budget.cells = budget.cells.checked_sub(width).ok_or(TOO_MANY_CELLS)?;

        let mut decoded_cells = vec![None; blank_before];
        for cell in &cells[..=last] {
            let cell = decode_cell(cell).map_err(|expected| Error::UnexpectedValue {
                expected,
                location: Some(Location::SheetRow { sheet, row }),
            })?;
            decoded_cells.push(cell);
        }
        decoded.push(Row {
            row,
            cells: decoded_cells,
        });
    }
    Ok(decoded)
}

/// On failure, says what kind of value was expected.
fn decode_cell(cell: &Data) -> std::result::Result<Option<Cell>, &'static str> {
    const DATE: &str = "a valid date";

    Ok(Some(match cell {
        Data::Empty => return Ok(None),
        Data::String(text) | Data::DateTimeIso(text) | Data::DurationIso(text) => {
            Cell::Text(text.clone())
        }
        Data::Int(number) => Cell::Number(Decimal::from(*number)),
        Data::Float(number) => Cell::Number(decimal(*number)?),
        Data::DateTime(serial) if serial.is_duration() => Cell::Number(decimal(serial.as_f64())?),
        Data::DateTime(serial) => Cell::Date(date_time(serial).ok_or(DATE)?),
        Data::Bool(value) => Cell::Bool(*value),
        Data::Error(_) => Cell::Error,
    }))
}

/// Uses the shortest text that reads back as the same float, which is the
/// number a person typed: `0.1`, not `0.1000000000000000055`.
fn decimal(number: f64) -> std::result::Result<Decimal, &'static str> {
    // `Display` for a float never uses an exponent.
    Decimal::from_str_exact(&number.to_string()).map_err(|_| "a number that a decimal can hold")
}

fn date_time(serial: &ExcelDateTime) -> Option<DateTime> {
    // The first and last days Excel can show. calamine moves anything outside
    // them to the nearest one.
    if !(0.0..2_958_466.0).contains(&serial.as_f64()) {
        return None;
    }
    let (year, month, day, hour, minute, second, milli) = serial.to_ymd_hms_milli();
    DateTime::new(
        i16::try_from(year).ok()?,
        i8::try_from(month).ok()?,
        i8::try_from(day).ok()?,
        i8::try_from(hour).ok()?,
        i8::try_from(minute).ok()?,
        i8::try_from(second).ok()?,
        i32::from(milli) * 1_000_000,
    )
    .ok()
}

fn number(index: usize) -> Result<u32> {
    u32::try_from(index + 1).map_err(|_| Error::Malformed)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::test_xls::{MERGE_CELLS, Value, Workbook};

    fn text(value: &str) -> Option<Cell> {
        Some(Cell::Text(value.to_owned()))
    }

    fn decode_one(value: Value) -> Result<Cell> {
        let grid = decode(&Workbook::new().sheet("S", vec![(0, 0, value)]).build())?;
        Ok(grid.sheets[0].rows[0].cells[0].clone().unwrap())
    }

    #[test]
    fn keeps_positions_types_and_blanks() {
        let input = Workbook::new()
            .sheet(
                "First",
                vec![
                    (4, 1, Value::Text("Example")),
                    (4, 3, Value::Number(1234.5)),
                    (6, 1, Value::Date(46_023.0)),
                    (7, 1, Value::Bool(true)),
                    (8, 1, Value::Error),
                ],
            )
            .sheet("Empty", vec![])
            .build();

        let row = |row, cells| Row { row, cells };
        let day = date(2026, 1, 1).at(0, 0, 0, 0);
        assert_eq!(
            decode(&input).unwrap().sheets,
            [
                Sheet {
                    name: "First".to_owned(),
                    rows: vec![
                        row(
                            5,
                            vec![
                                None,
                                text("Example"),
                                None,
                                Some(Cell::Number("1234.5".parse().unwrap())),
                            ],
                        ),
                        row(7, vec![None, Some(Cell::Date(day))]),
                        row(8, vec![None, Some(Cell::Bool(true))]),
                        row(9, vec![None, Some(Cell::Error)]),
                    ],
                },
                Sheet {
                    name: "Empty".to_owned(),
                    rows: vec![],
                },
            ]
        );
    }

    #[test]
    fn floats_become_their_shortest_decimal() {
        for (float, expected) in [
            (0.1, "0.1"),
            (1_234_567.89, "1234567.89"),
            (-0.5, "-0.5"),
            (100.0, "100"),
            // A computed value is kept as stored, not rounded.
            (0.300_000_000_000_000_04, "0.30000000000000004"),
        ] {
            assert_eq!(
                decode_one(Value::Number(float)),
                Ok(Cell::Number(expected.parse().unwrap()))
            );
        }
    }

    #[test]
    fn impossible_numbers_and_dates_are_errors() {
        for value in [
            Value::Number(f64::NAN),
            Value::Number(f64::INFINITY),
            Value::Number(1e300),
            Value::Number(1e-300),
            Value::Date(-1.0),
            Value::Date(1e12),
        ] {
            let error = decode_one(value).unwrap_err();
            assert!(
                matches!(&error, Error::UnexpectedValue { location: Some(l), .. }
                    if l.to_string() == "sheet 1, row 1"),
                "{error:?}"
            );
        }
    }

    #[test]
    fn a_grid_survives_json() {
        let input = Workbook::new()
            .sheet(
                "S",
                vec![
                    (0, 0, Value::Text("x")),
                    (0, 2, Value::Number(1.5)),
                    (1, 0, Value::Date(46_023.5)),
                    (2, 0, Value::Bool(false)),
                    (3, 0, Value::Error),
                ],
            )
            .build();
        let grid = decode(&input).unwrap();
        let json = serde_json::to_string(&grid).unwrap();
        assert!(json.contains(r#"[{"text":"x"},null,{"number":"1.5"}]"#));
        assert_eq!(serde_json::from_str::<Grid>(&json).unwrap(), grid);
    }

    #[test]
    fn other_formats_are_named() {
        for (input, expected) in [
            (&b""[..], "an empty file"),
            (b"%PDF-1.7", "a PDF"),
            (b"PK\x03\x04rest", "a ZIP archive, such as .xlsx"),
            (b"\xEF\xBB\xBF\r\n <html>", "HTML or XML"),
            (b"Date,Amount", "another format"),
        ] {
            assert_eq!(
                decode(input),
                Err(Error::UnsupportedFormat { found: expected })
            );
        }
    }

    #[test]
    fn encrypted_files_are_recognised() {
        let workbook = Workbook::new().sheet("S", vec![]);
        assert_eq!(
            decode(&workbook.clone().encrypted().build()),
            Err(Error::Encrypted)
        );
        assert_eq!(
            decode(&workbook.stream("EncryptedPackage").build()),
            Err(Error::Encrypted)
        );
    }

    #[test]
    fn a_compound_file_without_a_workbook_is_malformed() {
        let input = Workbook::new().stream("WordDocument").build();
        assert_eq!(decode(&input), Err(Error::Malformed));
    }

    #[test]
    fn repeated_sheet_names_are_malformed() {
        let input = Workbook::new()
            .sheet("S", vec![(0, 0, Value::Text("hidden"))])
            .sheet("S", vec![])
            .build();
        assert_eq!(decode(&input), Err(Error::Malformed));
    }

    #[test]
    fn size_limits_are_enforced() {
        let too_big = vec![0; MAX_INPUT_BYTES + 1];
        assert_eq!(decode(&too_big), Err(Error::TooLarge { limit: "16 MiB" }));

        // Two cells in opposite corners: a tiny file, a huge grid.
        let corners = vec![(0, 0, Value::Text("a")), (u16::MAX, 255, Value::Text("b"))];
        assert_eq!(
            decode(&Workbook::new().sheet("S", corners).build()),
            Err(TOO_MANY_CELLS)
        );

        // One narrow column far to the right, where the blanks add up.
        let far = (0..10_000).map(|row| (row, 255, Value::Bool(true)));
        assert_eq!(
            decode(&Workbook::new().sheet("S", far.collect()).build()),
            Err(TOO_MANY_CELLS)
        );

        let column = || (0..=u16::MAX).map(|row| (row, 0, Value::Bool(true)));
        let rows = Workbook::new()
            .sheet("A", column().collect())
            .sheet("B", column().collect());
        assert_eq!(
            decode(&rows.build()),
            Err(Error::TooLarge {
                limit: "100,000 rows"
            })
        );
    }

    #[test]
    fn a_column_beyond_the_format_is_malformed() {
        let input = Workbook::new().sheet("S", vec![(0, 256, Value::Bool(true))]);
        assert_eq!(decode(&input.build()), Err(Error::Malformed));
    }

    #[test]
    fn a_panic_in_calamine_is_malformed() {
        let input = Workbook::new()
            .sheet("S", vec![(0, 0, Value::Text("Example"))])
            .sheet_record(MERGE_CELLS, &[])
            .build();
        assert_eq!(decode(&input), Err(Error::Malformed));
    }

    /// The result does not matter, only that there is one.
    #[test]
    fn damaged_files_never_panic() {
        // Excel writes these records, and the tests above don't need them.
        let (sst, label_sst, rk, mul_rk, formula) = (0x00FC, 0x00FD, 0x027E, 0x00BD, 0x0006);
        let input = Workbook::new()
            .sheet(
                "S",
                vec![
                    (0, 0, Value::Text("Example")),
                    (1, 1, Value::Number(1.5)),
                    (2, 2, Value::Date(46_023.0)),
                    (3, 3, Value::Error),
                ],
            )
            // Two shared texts, `ab` and `c`. The second has a format.
            .shared_record(
                sst,
                &[
                    2, 0, 0, 0, 2, 0, 0, 0, 2, 0, 0, b'a', b'b', 1, 0, 8, 1, 0, b'c', 0, 0, 0, 0,
                ],
            )
            // Each starts with its row, column and format.
            .sheet_record(label_sst, &[4, 0, 0, 0, 0, 0, 1, 0, 0, 0])
            .sheet_record(rk, &[5, 0, 0, 0, 0, 0, 22, 0, 0, 0])
            .sheet_record(
                mul_rk,
                &[6, 0, 0, 0, 0, 0, 26, 0, 0, 0, 0, 0, 30, 0, 0, 0, 1, 0],
            )
            // `1+2`, with 1 as its last result.
            .sheet_record(
                formula,
                &[
                    7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xF0, 0x3F, 0, 0, 0, 0, 0, 0, 7, 0, 0x1E,
                    1, 0, 0x1E, 2, 0, 3,
                ],
            )
            .sheet_record(MERGE_CELLS, &[1, 0, 0, 0, 1, 0, 0, 0, 1, 0])
            .build();
        let number = |value: i32| Some(Cell::Number(value.into()));
        let rows = &decode(&input).unwrap().sheets[0].rows;
        assert_eq!(rows[4].cells, [text("c")]);
        assert_eq!(rows[5].cells, [number(5)]);
        assert_eq!(rows[6].cells, [number(6), number(7)]);
        assert_eq!(rows[7].cells, [number(1)]);

        // One thread per kind of damage, because there are many files to try.
        std::thread::scope(|scope| {
            let input = &input;
            scope.spawn(move || {
                for length in 0..input.len() {
                    let _ = decode(&input[..length]);
                }
            });
            for mask in [0x01, 0x80, 0xFF] {
                scope.spawn(move || {
                    for index in 0..input.len() {
                        let mut damaged = input.clone();
                        damaged[index] ^= mask;
                        let _ = decode(&damaged);
                    }
                });
            }
        });
    }
}
