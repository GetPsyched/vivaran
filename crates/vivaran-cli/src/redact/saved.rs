//! Remembers what to hide, because a word that is private in one statement is
//! private in the next.

use std::env;
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

/// The file that holds one entry on each line, or `None` without a home folder.
pub fn path() -> Option<PathBuf> {
    let data = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        // The XDG specification says to ignore a relative path.
        .filter(|path| path.is_absolute())
        .or_else(|| {
            env::home_dir()
                .filter(|home| home.is_absolute())
                .map(|home| home.join(".local/share"))
        })?;
    Some(data.join("vivaran/hidden.txt"))
}

pub fn load(path: &Path) -> Result<Vec<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(entries(&text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error).context("cannot read the saved words to hide"),
    }
}

/// Adds the entries that the file doesn't have yet.
pub fn add(path: &Path, new: &[String]) -> Result<()> {
    let mut known = load(path)?;
    let mut text = String::new();
    for entry in new {
        let lower = entry.to_lowercase();
        if !known.iter().any(|known| known.to_lowercase() == lower) {
            known.push(entry.clone());
            text.push_str(entry);
            text.push('\n');
        }
    }
    if text.is_empty() {
        return Ok(());
    }
    append(path, &text).context("cannot save the words to hide")
}

fn append(path: &Path, text: &str) -> std::io::Result<()> {
    let mut folder = DirBuilder::new();
    folder.recursive(true);
    let mut file = OpenOptions::new();
    file.append(true).create(true);
    // The file lists private words, so only its owner may read it.
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        folder.mode(0o700);
        file.mode(0o600);
    }
    if let Some(parent) = path.parent() {
        folder.create(parent)?;
    }
    let mut file = file.open(path)?;
    // Someone may have edited the file and left out the last line's end.
    let unfinished = fs::read(path)?.last().is_some_and(|last| *last != b'\n');
    let start = if unfinished { "\n" } else { "" };
    file.write_all(format!("{start}{text}").as_bytes())
}

fn entries(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}
