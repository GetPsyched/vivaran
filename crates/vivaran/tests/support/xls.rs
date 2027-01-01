//! Builds small `.xls` files in memory, so that no spreadsheet is committed.
//!
//! Writes only the BIFF8 records the tests need. See [MS-XLS].
//!
//! [MS-XLS]: https://learn.microsoft.com/en-us/openspecs/office_file_formats/ms-xls/

// Several test crates include this file, and each uses a part of it.
#![allow(dead_code)]

use std::io::{Cursor, Write};

const BOF: u16 = 0x0809;
const EOF: u16 = 0x000A;
const FILE_PASS: u16 = 0x002F;
const BOUND_SHEET: u16 = 0x0085;
const XF: u16 = 0x00E0;
const NUMBER: u16 = 0x0203;
const LABEL: u16 = 0x0204;
const BOOL_ERR: u16 = 0x0205;
/// Which cells are merged. It has no cell of its own.
pub const MERGE_CELLS: u16 = 0x00E5;

/// Index of the cell format that shows a number as a date.
const DATE_FORMAT: u16 = 1;

#[derive(Clone, Copy)]
pub enum Value {
    /// ASCII only.
    Text(&'static str),
    Number(f64),
    /// Days since the start of 1900, as Excel counts them.
    Date(f64),
    Bool(bool),
    Error,
}

/// Row and column start at 0.
type Cells = Vec<(u16, u16, Value)>;
/// The type and content of each record.
type Records = Vec<(u16, Vec<u8>)>;

#[derive(Clone)]
pub struct Workbook {
    sheets: Vec<(&'static str, Cells, Records)>,
    shared: Records,
    encrypted: bool,
    stream: &'static str,
}

impl Workbook {
    pub fn new() -> Self {
        Self {
            sheets: Vec::new(),
            shared: Records::new(),
            encrypted: false,
            stream: "Workbook",
        }
    }

    pub fn sheet(mut self, name: &'static str, cells: Cells) -> Self {
        self.sheets.push((name, cells, Records::new()));
        self
    }

    /// Ends the last sheet with one more record, which can be a damaged one.
    pub fn sheet_record(mut self, kind: u16, data: &[u8]) -> Self {
        let (_, _, records) = self.sheets.last_mut().unwrap();
        records.push((kind, data.to_vec()));
        self
    }

    /// Adds a record to the part that all sheets share.
    pub fn shared_record(mut self, kind: u16, data: &[u8]) -> Self {
        self.shared.push((kind, data.to_vec()));
        self
    }

    /// The sheets of a `grid.json`, which must have only text and numbers.
    pub fn from_fixture(json: &str) -> Self {
        let grid: serde_json::Value = serde_json::from_str(json).unwrap();
        // Tests are short, so the memory can stay in use until they end.
        let keep = |value: &serde_json::Value| -> &'static str {
            value.as_str().unwrap().to_owned().leak()
        };
        let mut workbook = Self::new();
        for sheet in grid["sheets"].as_array().unwrap() {
            let mut cells = Vec::new();
            for row in sheet["rows"].as_array().unwrap() {
                let number = u16::try_from(row["row"].as_u64().unwrap()).unwrap() - 1;
                for (column, cell) in (0..).zip(row["cells"].as_array().unwrap()) {
                    if let Some(text) = cell.get("text") {
                        cells.push((number, column, Value::Text(keep(text))));
                    } else if let Some(value) = cell.get("number") {
                        let value = value.as_str().unwrap().parse().unwrap();
                        cells.push((number, column, Value::Number(value)));
                    } else {
                        assert!(cell.is_null());
                    }
                }
            }
            workbook = workbook.sheet(keep(&sheet["name"]), cells);
        }
        workbook
    }

    /// Marks the workbook as encrypted, without encrypting it.
    pub fn encrypted(mut self) -> Self {
        self.encrypted = true;
        self
    }

    /// Stores the workbook under another stream name.
    pub fn stream(mut self, name: &'static str) -> Self {
        self.stream = name;
        self
    }

    pub fn build(&self) -> Vec<u8> {
        let mut out = Vec::new();
        record(&mut out, BOF, &bof(0x0005));
        if self.encrypted {
            record(&mut out, FILE_PASS, &[1, 0, 1, 0, 1, 0]);
        }
        for number_format in [0_u16, 14] {
            let mut xf = vec![0; 20];
            xf[2..4].copy_from_slice(&number_format.to_le_bytes());
            record(&mut out, XF, &xf);
        }

        let mut offsets = Vec::new();
        for (name, _, _) in &self.sheets {
            offsets.push(out.len() + 4);
            let mut data = vec![0, 0, 0, 0, 0, 0];
            data.push(u8::try_from(name.len()).unwrap());
            data.push(0);
            data.extend(name.as_bytes());
            record(&mut out, BOUND_SHEET, &data);
        }
        for (kind, data) in &self.shared {
            record(&mut out, *kind, data);
        }
        record(&mut out, EOF, &[]);

        for ((_, cells, records), offset) in self.sheets.iter().zip(offsets) {
            let start = u32::try_from(out.len()).unwrap();
            out[offset..offset + 4].copy_from_slice(&start.to_le_bytes());
            record(&mut out, BOF, &bof(0x0010));
            for &(row, column, value) in cells {
                write_cell(&mut out, row, column, value);
            }
            for (kind, data) in records {
                record(&mut out, *kind, data);
            }
            record(&mut out, EOF, &[]);
        }

        let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new())).unwrap();
        file.create_stream(self.stream)
            .unwrap()
            .write_all(&out)
            .unwrap();
        file.into_inner().into_inner()
    }
}

fn write_cell(out: &mut Vec<u8>, row: u16, column: u16, value: Value) {
    let format = match value {
        Value::Date(_) => DATE_FORMAT,
        _ => 0,
    };
    let mut data = Vec::new();
    for part in [row, column, format] {
        data.extend(part.to_le_bytes());
    }
    let kind = match value {
        Value::Text(text) => {
            data.extend(u16::try_from(text.len()).unwrap().to_le_bytes());
            data.push(0);
            data.extend(text.as_bytes());
            LABEL
        }
        Value::Number(number) | Value::Date(number) => {
            data.extend(number.to_le_bytes());
            NUMBER
        }
        Value::Bool(value) => {
            data.extend([u8::from(value), 0]);
            BOOL_ERR
        }
        Value::Error => {
            // #REF!
            data.extend([0x17, 1]);
            BOOL_ERR
        }
    };
    record(out, kind, &data);
}

fn bof(kind: u16) -> Vec<u8> {
    let mut data = Vec::new();
    for part in [0x0600, kind, 0x0DBB, 0x07CC, 0, 0, 0, 0] {
        data.extend(part.to_le_bytes());
    }
    data
}

fn record(out: &mut Vec<u8>, kind: u16, data: &[u8]) {
    out.extend(kind.to_le_bytes());
    out.extend(u16::try_from(data.len()).unwrap().to_le_bytes());
    out.extend(data);
}
