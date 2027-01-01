//! Runs the real command. All values are invented.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

#[path = "../../vivaran/tests/support/xls.rs"]
mod xls;

use xls::{Value, Workbook};

fn path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

/// Starts without saved words, and never touches the real ones.
fn redact(input: &Path, output: &Path, answers: &str) -> Output {
    let data = output.with_extension("data");
    let _ = std::fs::remove_dir_all(&data);
    redact_with(&data, input, output, answers)
}

fn redact_with(data: &Path, input: &Path, output: &Path, answers: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_vivaran"))
        .arg("redact")
        .args([input, output])
        .env("XDG_DATA_HOME", data)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // It may stop before it reads the answers.
    let _ = child.stdin.take().unwrap().write_all(answers.as_bytes());
    child.wait_with_output().unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// Writes a statement and returns its path and a free one for the output.
fn statement(name: &str) -> (PathBuf, PathBuf) {
    use Value::{Number, Text};

    let cells = vec![
        (0, 0, Text("Mrs Asha Example")),
        (1, 0, Text("Branch: Sampleton 4821")),
        (2, 0, Text("Email: asha.k@mail.test")),
        (3, 0, Text("Born 17/08/1993, from 01/04/2026")),
        (4, 0, Text("Date")),
        (4, 1, Text("Narration")),
        (4, 2, Text("Withdrawal")),
        (4, 3, Text("Deposit")),
        (4, 4, Text("Balance")),
        (5, 0, Text("17/04/2026")),
        (5, 1, Text("TO MEERA PLACEHOLDER 73512 EXMP0006184")),
        (5, 2, Number(6173.5)),
        (5, 4, Number(28374.25)),
        (6, 0, Text("18/04/2026")),
        (6, 1, Text("Deposit from Examples 12/34/56 03042026")),
        (6, 3, Number(1524.0)),
        (6, 4, Number(29898.25)),
        (7, 1, Text("VIKRAM INVENTED")),
        (9, 0, Text("End of statement for Asha")),
    ];
    let input = path(&format!("{name}-PRIVATE.xls"));
    std::fs::write(&input, Workbook::new().sheet("Savings", cells).build()).unwrap();
    let output = path(&format!("{name}.json"));
    // Left over from an earlier run.
    let _ = std::fs::remove_file(&output);
    (input, output)
}

#[test]
fn keeps_words_and_hides_what_the_person_asks() {
    let (input, output) = statement("masked");
    let answers = "sampleton\n17 Aug 1993\nexample\n\nmeera placeholder\nasha\nyes\n";
    let result = redact(&input, &output, answers);
    assert!(result.status.success());
    assert!(result.stdout.is_empty());

    let messages = stderr(&result);
    assert!(messages.contains("WARNING: words stay readable"));
    assert!(!messages.contains("PRIVATE"));
    let lists: Vec<_> = messages.split("Still readable").skip(1).collect();
    assert_eq!(lists.len(), 3);
    assert!(lists[0].contains("Mrs  Asha  Branch"));
    assert!(lists[0].contains("from  01/04/2026  Date") && !lists[0].contains("1993"));
    assert!(lists[0].contains("MEERA  PLACEHOLDER"));
    assert!(!lists[1].contains("MEERA") && lists[1].contains("Asha"));
    assert!(!lists[2].contains("Asha"));

    let masked = std::fs::read_to_string(&output).unwrap();
    for line in [
        r#"{"row":1,"cells":[{"text":"Mrs Xxxx Xxxxxxx"}]}"#,
        r#"{"row":2,"cells":[{"text":"Branch: Xxxxxxxxx 9999"}]}"#,
        r#"{"row":3,"cells":[{"text":"Email: xxxx.x@xxxx.xxxx"}]}"#,
        r#"{"row":4,"cells":[{"text":"Born 99/99/9999, from 01/04/2026"}]}"#,
        r#"{"row":6,"cells":[{"text":"17/04/2026"},{"text":"TO XXXXX XXXXXXXXXXX 99999 EXMP9999999"},{"number":"9999.9"},null,{"number":"99999.99"}]}"#,
        r#"{"row":7,"cells":[{"text":"18/04/2026"},{"text":"Deposit from Xxxxxxxx 99/99/99 99999999"},null,{"number":"9999"},{"number":"99999.99"}]}"#,
        r#"{"row":8,"cells":[null,{"text":"VIKRAM INVENTED"}]}"#,
        r#"{"row":10,"cells":[{"text":"End of statement for Xxxx"}]}"#,
    ] {
        assert!(masked.contains(line), "{line}");
    }
    for private in [
        "4821", "73512", "6184", "6173", "28374", "1524", "29898", "34/56", "0304", "1993",
    ] {
        assert!(!masked.contains(private), "{private}");
    }
}

#[test]
fn asks_before_a_short_entry_hides_a_lot() {
    for (answer, kept) in [("no", true), ("yes", false)] {
        let (input, output) = statement(&format!("short-{answer}"));
        let result = redact(&input, &output, &format!("e\n{answer}\n\nyes\n"));
        assert!(result.status.success());
        assert!(stderr(&result).contains("That is short"));
        let masked = std::fs::read_to_string(&output).unwrap();
        assert_eq!(masked.contains("Balance"), kept);
    }
}

#[test]
fn writes_nothing_without_a_yes() {
    for (index, answers) in [
        "", "asha\n", "\n", "\nno\n", "\nasha\n", "\n\n", "\nyes", "e\n",
    ]
    .into_iter()
    .enumerate()
    {
        let (input, output) = statement(&format!("cancelled-{index}"));
        let result = redact(&input, &output, answers);
        assert!(!result.status.success());
        assert!(stderr(&result).contains("nothing was written"));
        assert!(!output.exists(), "{answers:?}");
        assert!(!output.with_extension("data").exists(), "{answers:?}");
    }
}

#[test]
fn remembers_what_to_hide() {
    let (input, output) = statement("remembered");
    let data = output.with_extension("data");
    let saved = data.join("vivaran/hidden.txt");

    assert!(
        redact(&input, &output, "asha\n17 Aug 1993\ne\nno\n\nyes\n")
            .status
            .success()
    );
    assert_eq!(
        std::fs::read_to_string(&saved).unwrap(),
        "asha\n17 Aug 1993\n"
    );
    #[cfg(unix)]
    for (path, mode) in [(saved.as_path(), 0o600), (saved.parent().unwrap(), 0o700)] {
        use std::os::unix::fs::PermissionsExt;
        let permissions = std::fs::metadata(path).unwrap().permissions();
        assert_eq!(permissions.mode() & 0o777, mode);
    }

    // As if edited by hand, without an end to the last line.
    std::fs::write(&saved, "asha\n\n17 Aug 1993").unwrap();
    std::fs::remove_file(&output).unwrap();
    let second = redact_with(&data, &input, &output, "ASHA\nmeera\n\nyes\n");
    assert!(second.status.success());
    assert!(stderr(&second).contains("Hiding 2 words"));
    let masked = std::fs::read_to_string(&output).unwrap();
    for hidden in ["Asha", "1993", "MEERA"] {
        assert!(!masked.contains(hidden), "{hidden}");
    }
    assert_eq!(
        std::fs::read_to_string(&saved).unwrap(),
        "asha\n\n17 Aug 1993\nmeera\n"
    );
}

#[test]
fn never_overwrites_a_file() {
    let (input, output) = statement("existing");
    std::fs::write(&output, "keep me").unwrap();
    let result = redact(&input, &output, "\nyes\n");
    assert!(!result.status.success());
    assert!(!stderr(&result).contains("PRIVATE"));
    assert_eq!(std::fs::read_to_string(&output).unwrap(), "keep me");
}

#[test]
fn a_file_it_cannot_decode_leaves_nothing_behind() {
    let (input, output) = (path("PRIVATE.html"), path("nothing.json"));
    std::fs::write(&input, "<table>PRIVATE</table>").unwrap();
    let result = redact(&input, &output, "\nyes\n");
    assert!(!result.status.success());
    assert!(!stderr(&result).contains("PRIVATE"));
    assert!(!output.exists());
}
