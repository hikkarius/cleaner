//! What the program has sent to the Recycle Bin, and when, so the person can look it up later.
//!
//! One line of JSON for each clean-up, added to the end of a file on this computer. Nothing written
//! before is ever rewritten, so a broken line loses only itself.

use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;

/// One thing that went, by its full Windows path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gone {
    pub path: String,
    pub bytes: u64,
}

/// One clean-up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// Seconds since 1970.
    pub at: u64,
    pub count: u64,
    pub bytes: u64,
    /// The biggest things of it, biggest first, at most [`KEPT_NAMES`].
    pub biggest: Vec<Gone>,
}

/// How many paths one clean-up keeps, so that they can be put back.
const KEPT_NAMES: usize = 10_000;
/// How many of them the window gets.
const SHOWN_NAMES: usize = 50;
/// How many clean-ups the window gets, newest first.
const SHOWN: usize = 200;

/// The past, for the window.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Past {
    /// Everything ever sent to the Recycle Bin.
    pub bytes: u64,
    /// How many clean-ups there were.
    pub times: u64,
    /// The newest of them, newest first.
    pub records: Vec<Record>,
}

impl Record {
    /// What went at `at`; `None` when nothing did.
    pub fn new(at: u64, mut gone: Vec<Gone>) -> Option<Record> {
        if gone.is_empty() {
            return None;
        }
        gone.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.path.cmp(&b.path)));
        let (count, bytes) = (gone.len() as u64, gone.iter().map(|g| g.bytes).sum());
        gone.truncate(KEPT_NAMES);
        Some(Record {
            at,
            count,
            bytes,
            biggest: gone,
        })
    }
}

/// Adds `record` to the end of `file`, making it and its folder if needed.
pub fn add(file: &Path, record: &Record) -> io::Result<()> {
    add_line(file, record)
}

/// Adds `what` to the end of `file` as one line of JSON.
pub(crate) fn add_line(file: &Path, what: &impl Serialize) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    // The line break goes first too: a line cut short by a crash then spoils nothing after it.
    let line = format!("\n{}\n", serde_json::to_string(what)?);
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?
        .write_all(line.as_bytes())
}

/// Every clean-up in `file`, newest first. Lines it can't read are passed over.
fn all(file: &Path) -> Vec<Record> {
    let text = fs::read(file).unwrap_or_default();
    let text = String::from_utf8_lossy(&text);
    let lines = text.lines().rev();
    lines
        .filter_map(|line| serde_json::from_str(line).ok())
        .collect()
}

/// What `file` holds, for the window; an empty past when there is no file yet.
pub fn read(file: &Path) -> Past {
    let records = all(file);
    Past {
        bytes: records.iter().map(|r| r.bytes).sum(),
        times: records.len() as u64,
        records: records
            .into_iter()
            .take(SHOWN)
            .map(|mut record| {
                record.biggest.truncate(SHOWN_NAMES);
                record
            })
            .collect(),
    }
}

/// The clean-ups that the window shows, newest first, with all the paths they keep.
pub fn full(file: &Path) -> Vec<Record> {
    let mut records = all(file);
    records.truncate(SHOWN);
    records
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gone(path: &str, bytes: u64) -> Gone {
        Gone {
            path: path.to_owned(),
            bytes,
        }
    }

    #[test]
    fn a_record_keeps_the_biggest_names_and_the_whole_sum() {
        assert_eq!(Record::new(1, vec![]), None);
        let count = KEPT_NAMES as u64 + 10;
        let all: Vec<Gone> = (0..count).map(|n| gone(&format!("f{n}"), n)).collect();
        let record = Record::new(7, all).expect("something went");
        let sum = count * (count - 1) / 2;
        assert_eq!((record.at, record.count, record.bytes), (7, count, sum));
        assert_eq!(record.biggest.len(), KEPT_NAMES);
        assert_eq!(record.biggest[0].bytes, count - 1);
        // The window gets only the first of them.
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("history.jsonl");
        add(&file, &record).expect("adds");
        assert_eq!(
            read(&file).records[0].biggest,
            record.biggest[..SHOWN_NAMES]
        );
        assert_eq!(full(&file), [record]);
    }

    #[test]
    fn reads_back_newest_first_and_passes_over_a_broken_line() {
        let dir = tempfile::tempdir().expect("temp dir");
        let file = dir.path().join("made/on/need/history.jsonl");
        assert_eq!(read(&file), Past::default());
        let first = Record::new(1, vec![gone(r"C:\a", 10)]).expect("record");
        let second = Record::new(2, vec![gone(r"C:\б", 5), gone(r"C:\c", 1)]).expect("record");
        add(&file, &first).expect("adds");
        // A crash in the middle of a line.
        let mut open = OpenOptions::new().append(true).open(&file).expect("opens");
        open.write_all(b"{\"at\":3,\"cou").expect("writes");
        add(&file, &second).expect("adds");
        let past = read(&file);
        assert_eq!((past.bytes, past.times), (16, 2));
        assert_eq!(past.records, [second, first]);
    }
}
