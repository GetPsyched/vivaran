//! Finds dates in text.

use jiff::civil::Date;

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// Every way to read a date that someone typed, with any separators.
pub fn typed_date(text: &str) -> Vec<Date> {
    match date_fields(text).as_ref().map(|found| &found.fields[..]) {
        Some(&[a, b, c]) => read_fields(a, b, c),
        _ => Vec::new(),
    }
}

fn read_fields(a: &str, b: &str, c: &str) -> Vec<Date> {
    let day_first = make_date(c, b, a);
    let month_first = make_date(c, a, b);
    // `45-12-07` is more likely to be a reference than a date in 2045.
    let year_first = make_date(a, b, c).filter(|_| a.len() == 4);
    [day_first, month_first, year_first]
        .into_iter()
        .flatten()
        .collect()
}

/// A date inside longer text.
pub struct DateInText {
    /// Where the date, and any time straight after it, ends.
    pub end: usize,
    /// Every way to read it.
    pub dates: Vec<Date>,
}

/// The full date that starts at `start`, unless it is part of a longer number.
pub fn date_at(text: &str, start: usize) -> Option<DateInText> {
    let (before, rest) = text.split_at(start);
    let found = date_fields(rest)?;
    let &[a, b, c] = &found.fields[..] else {
        return None;
    };
    let [first, second] = found.separators[..] else {
        return None;
    };
    let numeric = found.fields.iter().all(|field| is_number(field));
    if numeric && (first != second || !matches!(first, "/" | "-" | ".")) {
        return None;
    }

    // `1-03-04-26` and `1,03.04.26` are longer numbers, not dates.
    let joins = |c: char| matches!(c, ',' | '.') || (c != ' ' && second.contains(c));
    let mut previous = before.chars().rev();
    let mut next = rest[found.end..].chars();
    let (previous, earlier) = (previous.next(), previous.next());
    let (following, later) = (next.next(), next.next());
    let is_digit = |c: Option<char>| c.is_some_and(char::is_numeric);
    let time = time_length(&rest[found.end..]);
    if previous.is_some_and(char::is_alphanumeric)
        || (previous.is_some_and(joins) && is_digit(earlier))
        || (time == 0
            && (following.is_some_and(char::is_alphanumeric)
                || (following.is_some_and(joins) && is_digit(later))))
    {
        return None;
    }

    let dates = read_fields(a, b, c);
    (!dates.is_empty()).then_some(DateInText {
        end: start + found.end + time,
        dates,
    })
}

/// How much of the text is a time such as ` 10:30` or `T10:30:15`, or 0.
fn time_length(text: &str) -> usize {
    let start = text.trim_start_matches([',', ' ', 'T']);
    let gap = text.len() - start.len();
    if gap == 0 || gap > 2 {
        return 0;
    }
    let end = start
        .find(|c: char| !c.is_ascii_digit() && c != ':')
        .unwrap_or(start.len());
    let (time, rest) = start.split_at(end);
    let parts: Vec<&str> = time.split(':').collect();
    let valid = matches!(parts.len(), 2 | 3)
        && matches!(parts[0].len(), 1 | 2)
        && parts[1..].iter().all(|part| part.len() == 2)
        && parts
            .iter()
            .zip([24, 60, 60])
            .all(|(part, limit)| part.parse::<u8>().is_ok_and(|value| value < limit))
        && !rest.starts_with(char::is_numeric);
    if valid { gap + end } else { 0 }
}

struct Fields<'a> {
    /// Two or three numbers or names of months.
    fields: Vec<&'a str>,
    /// What is between them.
    separators: Vec<&'a str>,
    end: usize,
}

/// The parts of the date that the text seems to start with.
fn date_fields(text: &str) -> Option<Fields<'_>> {
    let mut fields = Vec::new();
    let mut separators = Vec::new();
    let mut end = 0;
    let mut rest = text;
    while fields.len() < 3 {
        let length = if rest.starts_with(|c: char| c.is_ascii_digit()) {
            rest.find(|c: char| !c.is_ascii_digit())
        } else {
            rest.find(|c: char| !c.is_ascii_alphabetic())
        };
        let (field, after) = rest.split_at(length.unwrap_or(rest.len()));
        if !is_number(field) && month_number(field).is_none() {
            break;
        }
        fields.push(field);
        end = text.len() - after.len();
        rest = after.trim_start_matches(['/', '-', '.', ',', ' ']);
        let separator = &after[..after.len() - rest.len()];
        if separator.len() > 2 {
            break;
        }
        separators.push(separator);
    }
    if fields.len() < 2 {
        return None;
    }
    separators.truncate(fields.len() - 1);
    Some(Fields {
        fields,
        separators,
        end,
    })
}

fn is_number(field: &str) -> bool {
    !field.is_empty() && field.bytes().all(|byte| byte.is_ascii_digit())
}

fn month_number(field: &str) -> Option<i8> {
    let field = field.to_ascii_lowercase();
    let index = MONTHS.iter().position(|month| {
        field == *month || field == month[..3] || field == "sept" && *month == "september"
    })?;
    i8::try_from(index + 1).ok()
}

fn make_date(year: &str, month: &str, day: &str) -> Option<Date> {
    let year = match (is_number(year), year.len()) {
        (true, 2) => match year.parse::<i16>().ok()? {
            short @ 90.. => 1900 + short,
            short => 2000 + short,
        },
        (true, 4) => year.parse().ok()?,
        _ => return None,
    };
    let month = match month_number(month) {
        Some(month) => month,
        None if month.len() <= 2 => month.parse().ok()?,
        None => return None,
    };
    if day.len() > 2 {
        return None;
    }
    Date::new(year, month, day.parse().ok()?).ok()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn reads_typed_dates() {
        let day = date(1993, 8, 17);
        for text in [
            "17/08/1993",
            "08/17/1993",
            "1993-08-17",
            "17-Aug-93",
            "17AUG1993",
            "17 August 1993",
            "Aug 17, 1993",
            "17 08 1993",
        ] {
            assert_eq!(typed_date(text), [day], "{text}");
        }
        // Either order could be meant.
        assert_eq!(typed_date("03/04/1993").len(), 2);
        for text in ["", "17 Aug", "31/02/1993", "17081993", "Mayank 3"] {
            assert!(typed_date(text).is_empty(), "{text}");
        }
    }

    /// The date that starts the text, with any time.
    fn in_text(text: &str) -> Option<&str> {
        date_at(text, 0).map(|found| &text[..found.end])
    }

    #[test]
    fn finds_dates_in_longer_text() {
        for (text, expected) in [
            ("03/04/26", "03/04/26"),
            ("2026-04-03.", "2026-04-03"),
            ("3 Apr 2026 TO", "3 Apr 2026"),
            ("03APR2026", "03APR2026"),
            ("Apr 3, 2026", "Apr 3, 2026"),
            ("01/04/2026-30/04/2026", "01/04/2026"),
            ("03/04/26 10:30:15 4821", "03/04/26 10:30:15"),
            ("2026-04-03T10:30", "2026-04-03T10:30"),
            ("03/04/26 10:99", "03/04/26"),
            ("03/04/26 4821", "03/04/26"),
        ] {
            assert_eq!(in_text(text), Some(expected), "{text}");
        }
        for text in [
            "12/34/56",
            "03042026",
            "03 04 2026",
            "03/04",
            "03/04-26",
            "31/02/2026",
            "45-12-07",
            "03-04-26-4821",
            "10.10.20.30",
            "03/04/264",
            "03/04/26A",
            "Mary 3 2026",
        ] {
            assert_eq!(in_text(text), None, "{text}");
        }
        assert!(date_at("1-03-04-26", 2).is_none());
        assert!(date_at("A03/04/26", 1).is_none());
        assert!(date_at("On 03/04/26", 3).is_some());
    }
}
