use std::sync::{Arc, Mutex};

use crate::foundation::error::AppError;
use crate::foundation::time;

#[derive(Clone, Debug, PartialEq)]
pub struct RecordedError {
    pub error: AppError,
    pub at_ms: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Breadcrumb {
    pub message: String,
    pub at_ms: f64,
}

pub trait Monitoring: Send + Sync {
    fn record_error(&self, error: &AppError);

    fn breadcrumb(&self, message: &str);

    fn errors(&self) -> Vec<RecordedError>;

    fn breadcrumbs(&self) -> Vec<Breadcrumb>;

    fn clear(&self);
}

const MEMORY_MAX: usize = 200;

#[derive(Debug, Default)]
pub struct MemoryMonitoring {
    errors: Mutex<Vec<RecordedError>>,
    breadcrumbs: Mutex<Vec<Breadcrumb>>,
}

impl Monitoring for MemoryMonitoring {
    fn record_error(&self, error: &AppError) {
        let recorded = RecordedError {
            error: error.clone(),
            at_ms: time::now_ms(),
        };
        let mut errors = self.errors.lock().expect("monitoring errors");
        errors.push(recorded);
        if errors.len() > MEMORY_MAX {
            errors.remove(0);
        }
    }

    fn breadcrumb(&self, message: &str) {
        let crumb = Breadcrumb {
            message: message.to_owned(),
            at_ms: time::now_ms(),
        };
        let mut breadcrumbs = self.breadcrumbs.lock().expect("monitoring breadcrumbs");
        breadcrumbs.push(crumb);
        if breadcrumbs.len() > MEMORY_MAX {
            breadcrumbs.remove(0);
        }
    }

    fn errors(&self) -> Vec<RecordedError> {
        self.errors.lock().expect("monitoring errors").clone()
    }

    fn breadcrumbs(&self) -> Vec<Breadcrumb> {
        self.breadcrumbs
            .lock()
            .expect("monitoring breadcrumbs")
            .clone()
    }

    fn clear(&self) {
        *self.errors.lock().expect("monitoring errors") = Vec::new();
        *self.breadcrumbs.lock().expect("monitoring breadcrumbs") = Vec::new();
    }
}

pub fn sink() -> Arc<dyn Monitoring> {
    static SINK: std::sync::LazyLock<Arc<dyn Monitoring>> = std::sync::LazyLock::new(|| {
        install();
        Arc::new(MemoryMonitoring::default())
    });
    SINK.clone()
}

static CRASHES: Mutex<Vec<String>> = Mutex::new(Vec::new());

const DESCRIPTION_MAX: usize = 100;

pub fn crash_description(message: &str, location: Option<(&str, u32)>) -> String {
    let lower = message.to_ascii_lowercase();
    let sensitive = ["session", "csrf", "token", "secret", "key", "cookie"]
        .iter()
        .any(|word| lower.contains(word));
    let message = if sensitive { "[redacted]" } else { message };
    let full = match location {
        Some((file, line)) => format!("Uncaught: {message} @ {file}:{line}"),
        None => format!("Uncaught: {message}"),
    };
    full.chars().take(DESCRIPTION_MAX).collect()
}

pub fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let payload = info.payload();
            let message = payload
                .downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| payload.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "panic".to_owned());
            let location = info.location().map(|l| (l.file(), l.line()));
            if let Ok(mut crashes) = CRASHES.lock() {
                crashes.push(crash_description(&message, location));
            }
            previous(info);
        }));
    });
}

pub fn report_pending_crashes() {
    let pending = match CRASHES.lock() {
        Ok(mut crashes) => std::mem::take(&mut *crashes),
        Err(_) => return,
    };
    for description in pending {
        crate::services::analytics::exception(&description, true);
    }
}

pub fn record_error(error: &AppError) {
    install();
    sink().record_error(error);
    report_pending_crashes();
}

pub fn breadcrumb(message: &str) {
    sink().breadcrumb(message);
}

#[cfg(test)]
mod tests {
    use super::crash_description;

    #[test]
    fn crash_text_never_carries_secrets() {
        let d = crash_description("bad x-eq-session abc", Some(("src/a.rs", 3)));
        assert_eq!(d, "Uncaught: [redacted] @ src/a.rs:3");
        assert!(crash_description(&"x".repeat(300), None).chars().count() <= 100);
    }
}
