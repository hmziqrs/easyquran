use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

pub const RING_MAX: usize = 500;

pub const FILE_MAX_BYTES: u64 = 256 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Info => "info",
            Level::Warn => "warn",
            Level::Error => "error",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LogLine {
    pub level: Level,
    pub message: String,
    pub at_ms: f64,
}

static LOG: LazyLock<Mutex<Log>> = LazyLock::new(|| {
    Mutex::new(Log {
        ring: Vec::new(),
        file: None,
    })
});

struct Log {
    ring: Vec<LogLine>,
    file: Option<PathBuf>,
}

impl Log {
    fn push(&mut self, line: LogLine) {
        self.ring.push(line.clone());
        if self.ring.len() > RING_MAX {
            self.ring.remove(0);
        }
        if let Some(Err(error)) = self.file.as_ref().map(|path| append_to_file(path, &line)) {
            eprintln!("log file unwritable ({error}); file logging stopped");
            self.file = None;
        }
    }
}

fn append_to_file(path: &std::path::Path, line: &LogLine) -> std::io::Result<()> {
    if let Ok(metadata) = std::fs::metadata(path)
        && metadata.len() > FILE_MAX_BYTES
    {
        truncate_to_bound(path)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(
        file,
        "{} [{}] {}",
        crate::foundation::time::format_time(line.at_ms),
        line.level.as_str(),
        line.message
    )
}

fn truncate_to_bound(path: &std::path::Path) -> std::io::Result<()> {
    let keep = (FILE_MAX_BYTES / 2) as usize;
    let body = std::fs::read(path)?;
    let start = body.len().saturating_sub(keep);
    let cut = body[start..]
        .iter()
        .position(|b| *b == b'\n')
        .map_or(start, |at| start + at + 1);
    std::fs::write(path, &body[cut.min(body.len())..])?;
    Ok(())
}

pub fn write(level: Level, message: &str) {
    let line = LogLine {
        level,
        message: message.to_owned(),
        at_ms: crate::foundation::time::now_ms(),
    };
    if let Ok(mut log) = LOG.lock() {
        log.push(line);
    }
}

pub fn log_info(message: &str) {
    write(Level::Info, message);
}

pub fn log_warn(message: &str) {
    write(Level::Warn, message);
}

pub fn log_error(message: &str) {
    write(Level::Error, message);
}

pub fn init_file(dir: PathBuf) {
    if let Ok(mut log) = LOG.lock() {
        log.file = Some(dir.join("app.log"));
    }
}

pub fn default_dir() -> Option<PathBuf> {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|home| !home.as_os_str().is_empty())?;
    let base = match std::env::consts::OS {
        "macos" | "ios" => home.join("Library/Application Support"),
        "windows" => std::env::var_os("APPDATA").map(PathBuf::from)?,
        _ => std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or_else(|| home.join(".local/share")),
    };
    let (_, app_id, _) = crate::foundation::manifest_info();
    Some(base.join(app_id.as_ref()).join("logs"))
}

pub fn log_tail(lines: usize) -> Vec<LogLine> {
    LOG.lock()
        .map(|log| {
            let at = log.ring.len().saturating_sub(lines);
            log.ring[at..].to_vec()
        })
        .unwrap_or_default()
}

pub fn clear_log() {
    if let Ok(mut log) = LOG.lock() {
        log.ring.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncates_the_file_back_to_a_bound() {
        let dir = std::env::temp_dir().join(format!("easyquran-log-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("app.log");
        let long = "x".repeat(600);
        let mut filler = LogLine {
            level: Level::Info,
            message: long.clone(),
            at_ms: 0.0,
        };
        for _ in 0..2000 {
            filler.at_ms += 1.0;
            append_to_file(&path, &filler).unwrap();
        }
        append_to_file(&path, &filler).unwrap();
        let size = std::fs::metadata(&path).unwrap().len();
        let line_bytes = long.len() as u64 + 32;
        assert!(size <= FILE_MAX_BYTES + line_bytes, "truncated to {size}");
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(body.lines().all(|line| line.ends_with(&long)));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
