//! The CSV record of every reading, off until the user turns it on.
//!
//! One line per sample, written only while the switch on the Config page is on.
//! The text itself is [`sensor_hub::csv`]; this module owns the file, the size
//! rotation and the switch, and it never lets a failure reach the interface.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use sensor_hub::{csv, Snapshot};

/// How large the current file may grow before it is set aside, in bytes.
const MAX_BYTES: u64 = 5 * 1024 * 1024;

/// Writes a reading to a file at most once per second.
#[derive(Debug)]
pub struct Logger {
    /// Whether a reading is written right now.
    enabled: bool,
    /// What the switch said when it was last saved, so [`Logger::flush`] only
    /// touches the disk when the user changed something.
    persisted: bool,
    /// `%APPDATA%\pc-monitor\registro.csv`.
    path: Option<PathBuf>,
}

impl Default for Logger {
    fn default() -> Self {
        Self::new()
    }
}

impl Logger {
    /// Opens the log, remembering whether it was on last time.
    pub fn new() -> Self {
        let enabled = read_switch().as_deref() == Some("ligado");
        Self {
            enabled,
            persisted: enabled,
            path: store_path(),
        }
    }

    /// The switch itself, for the checkbox on the Config page.
    pub fn enabled_mut(&mut self) -> &mut bool {
        &mut self.enabled
    }

    /// Saves the switch after the user changed it; cheap when nothing did.
    pub fn flush(&mut self) {
        if self.persisted == self.enabled {
            return;
        }
        self.persisted = self.enabled;
        let Some(path) = switch_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, if self.enabled { "ligado" } else { "desligado" });
    }

    /// `registro.csv · 128 KB`, for the Config page.
    pub fn summary(&self) -> Option<String> {
        let path = self.path.as_ref()?;
        let name = path.file_name()?.to_string_lossy().into_owned();
        let size = fs::metadata(path).map(|meta| meta.len()).unwrap_or(0);
        Some(format!("{name} · {}", size_text(size)))
    }

    /// The folder holding the file, for the button that opens it.
    pub fn folder(&self) -> Option<PathBuf> {
        Some(self.path.as_ref()?.parent()?.to_path_buf())
    }

    /// Appends one row, setting the current file aside first when it got big.
    pub fn record(&mut self, snapshot: &Snapshot) {
        if !self.enabled {
            return;
        }
        let Some(path) = self.path.clone() else {
            return;
        };
        self.rotate(&path);

        let fresh = fs::metadata(&path).map(|meta| meta.len() == 0).unwrap_or(true);
        let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) else {
            return;
        };
        if fresh {
            let _ = writeln!(file, "{}", csv::HEADER);
        }
        let _ = writeln!(file, "{}", csv::row(snapshot, &stamp()));
    }

    /// Moves the file aside once it passes [`MAX_BYTES`], keeping one previous.
    fn rotate(&self, path: &PathBuf) {
        let Ok(meta) = fs::metadata(path) else {
            return;
        };
        if meta.len() < MAX_BYTES {
            return;
        }
        let previous = path.with_extension("antigo.csv");
        let _ = fs::remove_file(&previous);
        let _ = fs::rename(path, &previous);
    }
}

/// `%APPDATA%\pc-monitor`, where the app keeps its few files.
fn base() -> Option<PathBuf> {
    let mut path = PathBuf::from(std::env::var_os("APPDATA")?);
    path.push("pc-monitor");
    Some(path)
}

/// `%APPDATA%\pc-monitor\registro.csv`.
fn store_path() -> Option<PathBuf> {
    Some(base()?.join("registro.csv"))
}

/// `%APPDATA%\pc-monitor\registro.txt`, holding the switch.
fn switch_path() -> Option<PathBuf> {
    Some(base()?.join("registro.txt"))
}

/// The switch as it was left, if the file is readable.
fn read_switch() -> Option<String> {
    std::fs::read_to_string(switch_path()?)
        .ok()
        .map(|text| text.trim().to_owned())
}

/// `512 B`, `128 KB`, `2,4 MB`.
fn size_text(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    let count = bytes as f64;
    if count >= MB {
        format!("{} MB", format!("{:.1}", count / MB).replace('.', ","))
    } else if count >= KB {
        format!("{:.0} KB", count / KB)
    } else {
        format!("{count:.0} B")
    }
}

/// The local wall clock, as `2026-12-01 21:18:20`.
fn stamp() -> String {
    let mut time = LocalTime::default();
    unsafe { GetLocalTime(&mut time) };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        time.year, time.month, time.day, time.hour, time.minute, time.second
    )
}

/// `kernel32` `SYSTEMTIME`, field for field.
#[repr(C)]
#[derive(Debug, Default)]
struct LocalTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLocalTime(time: *mut LocalTime);
}
