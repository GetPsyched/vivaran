//! Asks what to hide and has the person review the rest, before it writes a masked
//! statement.

mod saved;

use std::fs::OpenOptions;
use std::io::{self, BufRead, Write};
use std::path::Path;

use anyhow::{Context, Result, bail};
use vivaran::ParseOptions;
use vivaran::redact::{Hidden, Redacted};

/// Errors leave out the paths, because banks put account numbers in file names.
pub fn run(input: &Path, output: &Path) -> Result<()> {
    let input = crate::read(input)?;
    // Before any question, because the answers would be wasted.
    redact(&input, &Hidden::default())?;
    if output.exists() {
        bail!("the output file already exists");
    }

    let saved_path = saved::path();
    let saved = match &saved_path {
        Some(path) => saved::load(path)?,
        None => Vec::new(),
    };
    if let (Some(path), false) = (&saved_path, saved.is_empty()) {
        eprintln!(
            "Hiding {} words, phrases or dates from earlier runs. To change them, edit {}\n",
            saved.len(),
            path.display()
        );
    }

    let Some((masked, new)) = review(&input, &saved, &mut io::stdin().lock())? else {
        bail!("cancelled, and nothing was written");
    };

    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(output)
        .and_then(|mut file| file.write_all(masked.as_bytes()))
        .context("cannot write the output file")?;

    eprintln!("Written. Read the whole output file before you share it.");

    match saved_path {
        Some(path) => saved::add(&path, &new),
        None => bail!("cannot save the words to hide, because there is no home folder"),
    }
}

fn redact(input: &[u8], hidden: &Hidden) -> Result<Redacted> {
    vivaran::redact::redact(input, &ParseOptions::default(), hidden)
        .context("cannot decode the input file")
}

/// Asks what else to hide until the person agrees to what is left. Returns the
/// masked JSON and the new entries, or `None` if they cancelled or the input ended.
fn review(
    input: &[u8],
    saved: &[String],
    answers: &mut impl BufRead,
) -> Result<Option<(String, Vec<String>)>> {
    eprintln!(
        "\
WARNING: words stay readable, including those in transaction descriptions.

Type what to hide everywhere, one word, phrase or date on each line. Suggestions:
- your name, joint holders and nominee
- your address, branch and employer
- your date of birth
- people named in transaction descriptions

A phrase is hidden only where all of it appears, so give first and last names
their own lines. Longer words that contain yours are hidden too.

Dates stay readable. Other digits, email addresses, and the part before the @ in
a UPI ID are always hidden.

What you type is saved on this computer and hidden in later runs too, once you
agree to write the file. Finish with an empty line."
    );
    let mut hidden = Hidden::default();
    for entry in saved {
        hidden.add(entry);
    }
    let mut new = Vec::new();
    loop {
        match ask(answers)? {
            None => return Ok(None),
            Some(line) if line.is_empty() => break,
            Some(line) => {
                if !add(input, &mut hidden, &mut new, &line, answers)? {
                    return Ok(None);
                }
            }
        }
    }

    loop {
        let redacted = redact(input, &hidden)?;
        print_words(&redacted.readable);
        eprintln!(
            "
WARNING: check the list for names and private dates.
Type something else to hide, \"yes\" to write the file, or \"no\" to cancel."
        );
        loop {
            let Some(line) = ask(answers)? else {
                return Ok(None);
            };
            match line.to_ascii_lowercase().as_str() {
                "" => {}
                "y" | "yes" => return Ok(Some((redacted.json, new))),
                "n" | "no" | "cancel" => return Ok(None),
                _ => {
                    if !add(input, &mut hidden, &mut new, &line, answers)? {
                        return Ok(None);
                    }
                    break;
                }
            }
        }
    }
}

/// Adds the entry, and asks first if it is so short that it could hide most of
/// the file. Returns `false` at the end of the input.
fn add(
    input: &[u8],
    hidden: &mut Hidden,
    new: &mut Vec<String>,
    entry: &str,
    answers: &mut impl BufRead,
) -> Result<bool> {
    let mut with_entry = hidden.clone();
    with_entry.add(entry);
    if entry.chars().count() <= 2 {
        let before = redact(input, hidden)?.readable.len();
        let count = before.saturating_sub(redact(input, &with_entry)?.readable.len());
        if count > 1 {
            eprintln!(
                "That is short, and would hide {count} different words and dates. Type \"yes\" \
                 to hide them all, or anything else to skip it. You can use a longer phrase."
            );
            match ask(answers)? {
                None => return Ok(false),
                Some(line) if line.eq_ignore_ascii_case("yes") => {}
                Some(_) => return Ok(true),
            }
        }
    }
    *hidden = with_entry;
    new.push(entry.to_owned());
    Ok(true)
}

fn print_words(words: &[String]) {
    eprintln!("\nStill readable, in order of appearance:");
    let mut line = String::new();
    for word in words {
        if !line.is_empty() && line.len() + word.len() > 76 {
            eprintln!("{line}");
            line.clear();
        }
        line.push_str("  ");
        line.push_str(word);
    }
    eprintln!("{line}");
}

/// The next line, or `None` at the end of the input.
fn ask(answers: &mut impl BufRead) -> Result<Option<String>> {
    eprint!("> ");
    let mut line = String::new();
    let read = answers
        .read_line(&mut line)
        .context("cannot read your answer")?;
    // A last line without an end could have been cut short.
    Ok(line
        .strip_suffix('\n')
        .filter(|_| read > 0)
        .map(|line| line.trim().to_owned()))
}
