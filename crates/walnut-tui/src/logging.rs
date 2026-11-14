//! Application file logging for debugging and audit logs.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

static LOG_FILE: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Initializes file-based logging in `~/.local/share/walnut/walnut.log`.
pub fn init() -> Option<PathBuf> {
    let mut log_dir = dirs_or_home();
    log_dir.push("walnut");
    if let Err(_) = fs::create_dir_all(&log_dir) {
        return None;
    }
    let log_path = log_dir.join("walnut.log");
    if let Ok(mut lock) = LOG_FILE.lock() {
        *lock = Some(log_path.clone());
    }
    log("INFO", "Walnut logging initialized");
    Some(log_path)
}

fn dirs_or_home() -> PathBuf {
    if let Ok(data_home) = std::env::var("XDG_DATA_HOME") {
        return PathBuf::from(data_home);
    }
    if let Ok(home) = std::env::var("HOME") {
        let mut p = PathBuf::from(home);
        p.push(".local");
        p.push("share");
        return p;
    }
    std::env::temp_dir()
}

/// Logs a message with a timestamp and severity level to the Walnut log file.
pub fn log(level: &str, message: &str) {
    let Ok(lock) = LOG_FILE.lock() else { return };
    let Some(ref path) = *lock else { return };

    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
        let _ = writeln!(file, "[{now}] [{level}] {message}");
    }
}
