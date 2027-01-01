//! Decides what survives masking: words and dates, but no other digit, and
//! nothing that the statement's owner asks to hide.

use std::collections::HashSet;
use std::ops::Range;

use jiff::civil::{Date, DateTime};
use rust_decimal::Decimal;
use serde::Serialize;

use super::dates::{date_at, typed_date};
use crate::grid::{Cell, Grid, Row, Sheet};

/// Punctuation outside ASCII that can stand between words.
const PUNCTUATION: &[char] = &['₹', '–', '—', '‘', '’', '“', '”', '•', '…', '।'];

/// The words, phrases and dates to hide.
//
// They are private, so it must not implement `Debug`.
#[derive(Clone, Default)]
pub struct Hidden {
    /// Each is a list of words, in lower case.
    phrases: Vec<Vec<String>>,
    /// Day, month and the last two digits of the year, which may be all there is.
    dates: Vec<(i8, i8, i16)>,
}

impl Hidden {
    /// Adds one word, phrase or date. Upper and lower case are the same, longer
    /// words that contain it are hidden too, and a date is hidden in any format.
    pub fn add(&mut self, entry: &str) {
        let phrase: Vec<String> = words(entry).map(|word| normalize(&entry[word])).collect();
        if !phrase.is_empty() {
            self.phrases.push(phrase);
        }
        self.dates
            .extend(typed_date(entry).into_iter().map(short_date));
    }

    fn has_date(&self, dates: &[Date]) -> bool {
        dates
            .iter()
            .any(|date| self.dates.contains(&short_date(*date)))
    }

    /// The words that an entry covers. A word also counts when it is longer
    /// than the entry, such as `Ashadevi` for `asha`.
    fn matches(&self, text: &str, words: &[Range<usize>]) -> Vec<Range<usize>> {
        let normal: Vec<String> = words
            .iter()
            .map(|word| normalize(&text[word.clone()]))
            .collect();
        let mut found = Vec::new();
        for phrase in &self.phrases {
            for (start, candidate) in normal.windows(phrase.len()).enumerate() {
                let matches = match (&phrase[..], candidate) {
                    ([only], [word]) => word.contains(only.as_str()),
                    ([first, middle @ .., last], [start, between @ .., end]) => {
                        start.ends_with(first.as_str())
                            && middle == between
                            && end.starts_with(last.as_str())
                    }
                    _ => false,
                };
                if matches {
                    found.extend_from_slice(&words[start..start + phrase.len()]);
                }
            }
        }
        found
    }
}

fn short_date(date: Date) -> (i8, i8, i16) {
    (date.day(), date.month(), date.year() % 100)
}

/// Masks every cell. Also returns each different word and date that stays
/// readable, in order of appearance.
pub fn mask(grid: &Grid, hidden: &Hidden) -> (Grid, Vec<String>) {
    let mut readable = Readable::default();
    let mut sheets = Vec::new();
    for sheet in &grid.sheets {
        let name = mask_text(&sheet.name, hidden, &mut readable);
        let mut rows = Vec::new();
        for row in &sheet.rows {
            let cells = row.cells.iter().map(|cell| {
                cell.as_ref()
                    .map(|cell| mask_cell(cell, hidden, &mut readable))
            });
            rows.push(Row {
                row: row.row,
                cells: cells.collect(),
            });
        }
        sheets.push(Sheet { name, rows });
    }
    (Grid { sheets }, readable.list)
}

/// Puts each row on its own line, so that a person can read it.
pub fn to_json(grid: &Grid) -> String {
    let mut sheets = Vec::new();
    for sheet in &grid.sheets {
        let mut rows = Vec::new();
        for row in &sheet.rows {
            rows.push(json(row));
        }
        sheets.push(format!(
            "{{\"name\":{},\"rows\":[\n{}\n]}}",
            json(&sheet.name),
            rows.join(",\n")
        ));
    }
    format!("{{\"sheets\":[\n{}\n]}}\n", sheets.join(",\n"))
}

fn json(value: &impl Serialize) -> String {
    // It fails only for maps with unusual keys and types that refuse, and a grid
    // has neither.
    serde_json::to_string(value).expect("a grid can always be written as JSON")
}

/// Collects what stays readable, in order of appearance and without repeats.
#[derive(Default)]
struct Readable {
    seen: HashSet<String>,
    list: Vec<String>,
}

impl Readable {
    fn add(&mut self, text: &str) {
        let visible: String = text.chars().filter(|c| !is_invisible(*c)).collect();
        if !visible.is_empty() && self.seen.insert(normalize(&visible)) {
            self.list.push(visible);
        }
    }
}

fn mask_cell(cell: &Cell, hidden: &Hidden, readable: &mut Readable) -> Cell {
    match cell {
        Cell::Text(text) => Cell::Text(mask_text(text, hidden, readable)),
        Cell::Number(number) => {
            let masked: String = number.to_string().chars().map(mask_digit).collect();
            // The largest numbers don't fit once every digit is a 9.
            match Decimal::from_str_exact(&masked) {
                Ok(number) => Cell::Number(number),
                Err(_) => Cell::Text(masked),
            }
        }
        Cell::Date(date) => {
            let (hour, minute, second) = (date.hour(), date.minute(), date.second());
            // Without the fraction of a second, which is a digit like any other.
            let date = date.date().at(hour, minute, second, 0);
            let text = date.to_string();
            let is_shown = date_at(&text, 0).is_some_and(|found| is_shown(&found.dates, hidden))
                && mask_text(&text, hidden, readable) == text;
            Cell::Date(if is_shown { date } else { DateTime::MAX })
        }
        Cell::Bool(value) => Cell::Bool(*value),
        Cell::Error => Cell::Error,
    }
}

fn is_shown(dates: &[Date], hidden: &Hidden) -> bool {
    dates
        .iter()
        .any(|date| (1990..=2099).contains(&date.year()))
        && !hidden.has_date(dates)
}

fn mask_text(text: &str, hidden: &Hidden, readable: &mut Readable) -> String {
    let words: Vec<_> = words(text).collect();
    let mut hide = vec![false; text.len()];
    for word in hidden.matches(text, &words) {
        hide[word].fill(true);
    }
    for address in addresses(text) {
        hide[address].fill(true);
    }

    let mut dates: Vec<Range<usize>> = Vec::new();
    for word in &words {
        // A date can hold several words.
        if dates.last().is_some_and(|date| word.start < date.end) {
            continue;
        }
        let Some(found) = date_at(text, word.start) else {
            continue;
        };
        let last = &words[words.partition_point(|word| word.end < found.end)];
        let range = word.start..last.end;
        if hidden.has_date(&found.dates) || hide[range.clone()].contains(&true) {
            // Part of a date would give away the rest.
            hide[range].fill(true);
        } else if found.end == last.end && is_shown(&found.dates, hidden) {
            // One that ends inside a word would leave the rest of that word out
            // of the list of what stays readable.
            dates.push(range);
        }
    }

    let in_date = |index: usize| dates.iter().any(|date| date.contains(&index));
    let masked = text.char_indices().map(|(index, c)| match c {
        _ if hide[index] => mask_character(c),
        _ if in_date(index) => c,
        _ => mask_digit(c),
    });
    let masked = masked.collect();

    for word in words {
        if let Some(date) = dates.iter().find(|date| date.contains(&word.start)) {
            if date.start == word.start {
                readable.add(&text[date.clone()]);
            }
            continue;
        }
        let shown = &text[word.clone()];
        if !hide[word.start] && !shown.chars().all(char::is_numeric) {
            readable.add(&shown.chars().map(mask_digit).collect::<String>());
        }
    }
    masked
}

/// Each email address, and the part before the `@` in each UPI ID. An email
/// domain can be someone's own, but a UPI ID ends with the name of a provider,
/// which has no dot.
///
/// It takes too much when unsure: all of `UPI-asha` in `UPI-asha@bank`.
fn addresses(text: &str) -> impl Iterator<Item = Range<usize>> {
    let is_end = |c: char| c.is_whitespace() || ",;:<>()[]\"/|".contains(c);
    let mut next = 0;
    // Each piece is read once, because a cell can hold thousands of `@`.
    text.split_inclusive(is_end).filter_map(move |piece| {
        let start = next;
        next += piece.len();
        let piece = piece.trim_end_matches(is_end);
        let (_, domain) = piece.split_once('@')?;
        let length = if domain.trim_end_matches('.').contains('.') {
            piece.len()
        } else {
            piece.rfind('@')?
        };
        Some(start..start + length)
    })
}

fn words(text: &str) -> impl Iterator<Item = Range<usize>> {
    let mut start = 0;
    text.split_inclusive(is_separator).filter_map(move |piece| {
        let word = piece.trim_end_matches(is_separator);
        let range = start..start + word.len();
        start += piece.len();
        (!word.is_empty()).then_some(range)
    })
}

fn is_separator(c: char) -> bool {
    c.is_ascii_punctuation() || c.is_whitespace() || c.is_control() || PUNCTUATION.contains(&c)
}

/// Lower case, without characters that nobody can see or type.
fn normalize(word: &str) -> String {
    word.chars()
        .filter(|c| !is_invisible(*c))
        .flat_map(char::to_lowercase)
        .collect()
}

fn is_invisible(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

fn mask_digit(c: char) -> char {
    if c.is_numeric() { '9' } else { c }
}

/// Hides everything except punctuation and spaces, one character for one.
fn mask_character(c: char) -> char {
    match c {
        _ if is_separator(c) => c,
        _ if c.is_numeric() => '9',
        _ if c.is_uppercase() => 'X',
        _ => 'x',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hidden(entries: &[&str]) -> Hidden {
        let mut hidden = Hidden::default();
        for entry in entries {
            hidden.add(entry);
        }
        hidden
    }

    fn masked(text: &str, entries: &[&str]) -> String {
        mask_text(text, &hidden(entries), &mut Readable::default())
    }

    #[test]
    fn keeps_words_and_dates_and_masks_other_digits() {
        for (text, expected) in [
            ("UPI-ASHA EXAMPLE-4821", "UPI-ASHA EXAMPLE-9999"),
            ("विवरण José १२", "विवरण José 99"),
            ("HDFC0001234", "HDFC9999999"),
            ("₹1,23,456.78 Cr", "₹9,99,999.99 Cr"),
            ("On 03/04/26 10:30, 4821", "On 03/04/26 10:30, 9999"),
            ("01/04/2026 To 30/04/2026", "01/04/2026 To 30/04/2026"),
            ("3 Apr 2026 and 2026-04-03", "3 Apr 2026 and 2026-04-03"),
            ("12/34/56 03042026 10:30", "99/99/99 99999999 99:99"),
            ("03/04/1989 03/04/2100", "99/99/9999 99/99/9999"),
            ("Apr 2026", "Apr 9999"),
        ] {
            assert_eq!(masked(text, &[]), expected);
        }
    }

    #[test]
    fn masks_email_addresses_and_the_start_of_upi_ids() {
        for (text, expected) in [
            ("Email:asha.k-1@example.com", "Email:xxxx.x-9@xxxxxxx.xxx"),
            ("UPI/4821/asha@okbank/Lunch", "UPI/9999/xxxx@okbank/Lunch"),
            ("03/04/26-asha@okbank", "99/99/99-xxxx@okbank"),
            (
                "<asha@mail.example.com>, Total",
                "<xxxx@xxxx.xxxxxxx.xxx>, Total",
            ),
            ("Paid asha@okbank. Total", "Paid xxxx@okbank. Total"),
            ("Interest @ 4%", "Interest @ 9%"),
        ] {
            assert_eq!(masked(text, &[]), expected);
        }
    }

    #[test]
    fn hides_what_the_owner_asks() {
        for (entry, text, expected) in [
            (
                "asha",
                "ASHA Ashadevi Natasha Total",
                "XXXX Xxxxxxxx Xxxxxxx Total",
            ),
            ("आशा", "आशा विवरण", "xxx विवरण"),
            ("asha", "As\u{200b}ha", "Xxxxx"),
            (
                "Asha Example",
                "MRSASHA  EXAMPLES, Asha",
                "XXXXXXX  XXXXXXXX, Asha",
            ),
            ("12 E Block", "Flat 12, E Block", "Flat 99, X Xxxxx"),
            ("e", "Date of", "Xxxx of"),
            ("HDFC0001", "HDFC0001234", "XXXX9999999"),
            ("03/04/1985", "DOB 03-Apr-85", "DOB 99-Xxx-99"),
            ("03/04/1985", "DOB 3 April 1985 x", "DOB 9 Xxxxx 9999 x"),
            ("3 Apr 1995", "1995-04-03T10:30", "9999-99-99X99:99"),
            ("1995", "03/04/1995 05/04/2026", "99/99/9999 05/04/2026"),
            ("₹", "Total ₹", "Total ₹"),
        ] {
            assert_eq!(masked(text, &[entry]), expected, "{entry}");
        }
    }

    #[test]
    fn readable_words_have_no_invisible_characters() {
        let mut readable = Readable::default();
        let text = "Pa\u{200b}id \u{200b} paid Total\u{feff}";
        assert_eq!(mask_text(text, &Hidden::default(), &mut readable), text);
        assert_eq!(readable.list, ["Paid", "Total"]);
    }

    #[test]
    fn a_date_that_ends_inside_a_word_is_not_a_date() {
        for (text, entry, expected, words) in [
            (
                "Paid 03/04/26 10:30ASHA",
                "",
                "Paid 99/99/99 99:99ASHA",
                ["Paid", "99ASHA"],
            ),
            (
                "Paid 03/04/26·ASHA",
                "",
                "Paid 99/99/99·ASHA",
                ["Paid", "99·ASHA"],
            ),
            (
                "Paid 03/04/26\u{200b}ASHA",
                "",
                "Paid 99/99/99\u{200b}ASHA",
                ["Paid", "99ASHA"],
            ),
            // A hidden date takes the rest of the word with it.
            (
                "Paid 3 Apr 26·ASHA Total",
                "03/04/2026",
                "Paid 9 Xxx 99xXXXX Total",
                ["Paid", "Total"],
            ),
        ] {
            let mut readable = Readable::default();
            let masked = mask_text(text, &hidden(&[entry]), &mut readable);
            assert_eq!(masked, expected);
            assert_eq!(readable.list, words, "{text}");
        }
    }

    /// Puts dates, times, words and separators together in many ways. A hidden
    /// word has only the letter x once it is masked, and no other word has one.
    #[test]
    fn every_word_in_the_result_is_listed() {
        const PIECES: &[&str] = &[
            "03/04/26",
            "2026-04-03",
            "3 Apr 2026",
            "17/08/93",
            "17 Aug 1993",
            "10:30",
            " 10:30",
            "T10:30:15",
            "4821",
            "ASHA",
            "Paid",
            "Nimmi",
            "आशा",
            "e",
            "@",
            "ok.com",
            " ",
            " ",
            "-",
            "/",
            ".",
            ",",
            ":",
            "·",
            "\u{200b}",
            "\u{feff}",
            "\n",
        ];
        let hidden = hidden(&["nimmi", "17/08/1993"]);
        // A small generator with a fixed seed, so a failure happens every time.
        let mut state = 1_u32;
        let mut next = |limit: usize| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 16) as usize % limit
        };
        for _ in 0..50_000 {
            let text: String = (0..=next(8)).map(|_| PIECES[next(PIECES.len())]).collect();
            let mut readable = Readable::default();
            let masked = normalize(&mask_text(&text, &hidden, &mut readable));
            let listed = normalize(&readable.list.join("\n"));
            for run in masked.split(|c: char| !c.is_alphabetic()) {
                let is_hidden = run.chars().all(|c| c == 'x');
                assert!(is_hidden || listed.contains(run), "{text:?}: {run}");
            }
        }
    }

    #[test]
    fn a_long_cell_of_at_signs_is_masked() {
        let text = "@".repeat(65_535);
        assert_eq!(masked(&text, &[]), text);
        assert_eq!(
            masked(&format!("asha{text}example.com ok@bank"), &[]),
            format!("xxxx{text}xxxxxxx.xxx xx@bank")
        );
    }

    /// Every character that isn't a letter, alone and inside a word.
    #[test]
    fn no_digit_in_any_script_gets_through() {
        let hidden = Hidden::default();
        for c in (0..=u32::from(char::MAX)).filter_map(char::from_u32) {
            if c.is_numeric() {
                for text in [c.to_string(), format!("Date{c}")] {
                    let masked = mask_text(&text, &hidden, &mut Readable::default());
                    assert!(masked.ends_with('9'), "U+{:04X}", u32::from(c));
                }
            }
        }
    }

    #[test]
    fn masks_a_whole_file() {
        let grid: Grid = serde_json::from_str(
            r#"{"sheets":[{"name":"Savings 7","rows":[
{"row":1,"cells":[{"text":"Asha Example"},{"text":"From 01/04/2026 to"}]},
{"row":4,"cells":[{"text":"13/04/26"},{"text":"Paid Asha 4821"},null,{"number":"-1234.5"}]},
{"row":9,"cells":[{"date":"2026-04-30T10:30:00.25"},{"date":"1904-04-30T00:00:00"}]},
{"row":10,"cells":[{"date":"2026-05-17T00:00:00"},{"bool":true},"error"]}
]}]}"#,
        )
        .unwrap();
        let (masked, readable) = mask(&grid, &hidden(&["example", "17 May 2026"]));
        let json = to_json(&masked);
        assert_eq!(
            json,
            r#"{"sheets":[
{"name":"Savings 9","rows":[
{"row":1,"cells":[{"text":"Asha Xxxxxxx"},{"text":"From 01/04/2026 to"}]},
{"row":4,"cells":[{"text":"13/04/26"},{"text":"Paid Asha 9999"},null,{"number":"-9999.9"}]},
{"row":9,"cells":[{"date":"2026-04-30T10:30:00"},{"date":"9999-12-31T23:59:59.999999999"}]},
{"row":10,"cells":[{"date":"9999-12-31T23:59:59.999999999"},{"bool":true},"error"]}
]}
]}
"#
        );
        assert_eq!(serde_json::from_str::<Grid>(&json).unwrap(), masked);
        assert_eq!(
            readable,
            [
                "Savings",
                "Asha",
                "From",
                "01/04/2026",
                "to",
                "13/04/26",
                "Paid",
                "2026-04-30T10:30:00"
            ]
        );
    }

    #[test]
    fn a_masked_number_that_is_too_large_becomes_text() {
        let mask = |number| {
            mask_cell(
                &Cell::Number(number),
                &hidden(&[]),
                &mut Readable::default(),
            )
        };
        assert_eq!(mask(Decimal::MAX), Cell::Text("9".repeat(29)));
        // It must not be rounded to 10 either.
        let long = Decimal::MAX.normalize() / Decimal::from(10_u64.pow(18));
        let Cell::Text(text) = mask(long) else {
            panic!("not text");
        };
        assert!(text.chars().all(|c| matches!(c, '9' | '.')));
    }
}
