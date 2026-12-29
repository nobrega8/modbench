//! CSV recordings written without the window (`modbench-cli log`), in the
//! format of the app's Record button, so the Trend player opens them.

use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};

use crate::check::format_value;
use crate::mbmap::Register;
use crate::poller::PointResult;

/// What a recording holds for a failed read.
pub const FAILED_CELL: &str = "#failed";

/// One CSV line. Fields with the separator, quotes or line breaks are quoted.
pub fn csv_row<S: AsRef<str>>(fields: &[S], sep: char) -> String {
    let mut line = fields
        .iter()
        .map(|f| {
            let s = f.as_ref();
            if s.contains([sep, '"', '\r', '\n']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(&sep.to_string());
    line.push('\n');
    line
}

/// Time, then one column per register.
pub fn header(registers: &[&Register], sep: char) -> String {
    let mut fields = vec!["time".to_string()];
    fields.extend(registers.iter().map(|r| {
        if r.unit.is_empty() {
            r.name.clone()
        } else {
            format!("{} ({})", r.name, r.unit)
        }
    }));
    csv_row(&fields, sep)
}

/// One cycle; `results` are matched to `registers` by `PointResult::index`
/// against `indexes`.
pub fn row(
    time: DateTime<Local>,
    registers: &[&Register],
    indexes: &[usize],
    results: &[PointResult],
    sep: char,
) -> String {
    let mut fields = vec![time.format("%Y-%m-%d %H:%M:%S%.3f").to_string()];
    fields.extend(registers.iter().zip(indexes).map(|(reg, index)| {
        match results.iter().find(|r| r.index == *index) {
            Some(r) if r.error.is_some() => FAILED_CELL.to_string(),
            Some(r) => match (&r.sentinel, &r.value) {
                (Some(label), _) => label.clone(),
                (None, Some(v)) => format_value(reg, v),
                (None, None) => String::new(),
            },
            // A lost link ends the cycle: the registers after it were not
            // reported, and every column here was asked for.
            None => FAILED_CELL.to_string(),
        }
    }));
    csv_row(&fields, sep)
}

/// When a recording moves on to a new file.
#[derive(Debug, Clone, Copy, Default)]
pub struct Rotation {
    /// Largest size of one file, in bytes.
    pub max_bytes: Option<u64>,
    /// A new file every day.
    pub daily: bool,
}

/// A recording on disk: every file starts with the header, and each row is
/// written at once, so stopping the process loses nothing.
pub struct Recorder {
    base: PathBuf,
    header: String,
    rotation: Rotation,
    part: u32,
    file: File,
    path: PathBuf,
    bytes: u64,
    day: String,
}

/// `log.csv`, then `log-2.csv`, `log-3.csv`, …
fn part_path(base: &Path, part: u32) -> PathBuf {
    if part == 1 {
        return base.to_path_buf();
    }
    let stem = base.file_stem().unwrap_or_default().to_string_lossy();
    let name = match base.extension() {
        Some(ext) => format!("{stem}-{part}.{}", ext.to_string_lossy()),
        None => format!("{stem}-{part}"),
    };
    base.with_file_name(name)
}

/// Opens a new file, never replacing one that is there.
fn create(path: &Path, header: &str) -> std::io::Result<File> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(header.as_bytes())?;
    Ok(file)
}

impl Recorder {
    /// Starts a recording at `base`. An existing file is an error, unless
    /// `append` is set and its header is the same.
    pub fn open(
        base: &Path,
        header: String,
        rotation: Rotation,
        append: bool,
        now: DateTime<Local>,
    ) -> Result<Self, String> {
        let fail = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
        let mut part = 1;
        // Carry on in the last file of an earlier, rotated recording.
        while append && part_path(base, part + 1).exists() {
            part += 1;
        }
        let path = part_path(base, part);
        let (file, bytes) = if append && path.exists() {
            let mut first = String::new();
            BufReader::new(File::open(&path).map_err(|e| fail(&path, e))?)
                .read_line(&mut first)
                .map_err(|e| fail(&path, e))?;
            if first.trim_end() != header.trim_end() {
                return Err(format!(
                    "{}: its columns differ from the ones recorded now",
                    path.display()
                ));
            }
            let file = OpenOptions::new()
                .append(true)
                .open(&path)
                .map_err(|e| fail(&path, e))?;
            let bytes = file.metadata().map_err(|e| fail(&path, e))?.len();
            (file, bytes)
        } else {
            let file = create(&path, &header).map_err(|e| fail(&path, e))?;
            (file, header.len() as u64)
        };
        // An appended file belongs to the day it was last written.
        let day = file
            .metadata()
            .and_then(|m| m.modified())
            .map(DateTime::<Local>::from)
            .unwrap_or(now)
            .format("%F")
            .to_string();
        Ok(Self {
            base: base.to_path_buf(),
            header,
            rotation,
            part,
            file,
            path,
            bytes,
            day,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn write(&mut self, row: &str, now: DateTime<Local>) -> Result<(), String> {
        let day = now.format("%F").to_string();
        let full = self.rotation.max_bytes.is_some_and(|max| {
            // A file holds at least one row, however small the limit.
            self.bytes > self.header.len() as u64 && self.bytes + row.len() as u64 > max
        });
        if full || (self.rotation.daily && day != self.day) {
            self.next_file()?;
        }
        self.day = day;
        self.file
            .write_all(row.as_bytes())
            .map_err(|e| format!("{}: {e}", self.path.display()))?;
        self.bytes += row.len() as u64;
        Ok(())
    }

    fn next_file(&mut self) -> Result<(), String> {
        loop {
            self.part += 1;
            let path = part_path(&self.base, self.part);
            match create(&path, &self.header) {
                Ok(file) => {
                    self.file = file;
                    self.path = path;
                    self.bytes = self.header.len() as u64;
                    return Ok(());
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(format!("{}: {e}", path.display())),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(day: u32) -> DateTime<Local> {
        Local.with_ymd_and_hms(2026, 12, day, 12, 0, 0).unwrap()
    }

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("modbench-rec-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn read(p: &Path) -> String {
        std::fs::read_to_string(p).unwrap()
    }

    #[test]
    fn a_register_the_cycle_never_reached_is_failed() {
        let map = crate::mbmap::parse(include_bytes!("demo.mbmap.json"))
            .map
            .unwrap();
        let line = row(at(1), &[&map.registers[0]], &[0], &[], ',');
        assert_eq!(line, "2026-12-01 12:00:00.000,#failed\n");
    }

    #[test]
    fn quotes_fields_that_need_it() {
        assert_eq!(
            csv_row(&["a", "b;c", "d\"e"], ';'),
            "a;\"b;c\";\"d\"\"e\"\n"
        );
    }

    #[test]
    fn rotates_by_size_without_replacing_files() {
        let d = dir("size");
        let base = d.join("log.csv");
        std::fs::write(d.join("log-2.csv"), "keep").unwrap();
        let rotation = Rotation {
            max_bytes: Some(8),
            daily: false,
        };
        let mut r = Recorder::open(&base, "h\n".into(), rotation, false, at(1)).unwrap();
        r.write("11111\n", at(1)).unwrap();
        r.write("22222\n", at(1)).unwrap();
        assert_eq!(read(&base), "h\n11111\n");
        assert_eq!(read(&d.join("log-2.csv")), "keep");
        assert_eq!(read(&d.join("log-3.csv")), "h\n22222\n");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn appends_only_to_the_same_columns() {
        let d = dir("append");
        let base = d.join("log.csv");
        let none = Rotation::default();
        Recorder::open(&base, "h\n".into(), none, false, at(1))
            .unwrap()
            .write("1\n", at(1))
            .unwrap();
        assert!(Recorder::open(&base, "h\n".into(), none, false, at(1)).is_err());
        assert!(Recorder::open(&base, "other\n".into(), none, true, at(1)).is_err());
        Recorder::open(&base, "h\n".into(), none, true, at(1))
            .unwrap()
            .write("2\n", at(1))
            .unwrap();
        assert_eq!(read(&base), "h\n1\n2\n");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn starts_a_new_file_each_day() {
        let d = dir("daily");
        let base = d.join("log.csv");
        let rotation = Rotation {
            max_bytes: None,
            daily: true,
        };
        // The day of a new file comes from its modification time: now.
        let now = Local::now();
        let mut r = Recorder::open(&base, "h\n".into(), rotation, false, now).unwrap();
        r.write("1\n", now).unwrap();
        r.write("2\n", now + chrono::Duration::days(1)).unwrap();
        assert_eq!(read(&base), "h\n1\n");
        assert_eq!(read(&d.join("log-2.csv")), "h\n2\n");
        std::fs::remove_dir_all(d).unwrap();
    }
}
